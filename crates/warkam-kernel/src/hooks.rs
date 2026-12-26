//! Built-in LifecycleHook providers and HookRegistry for `PreTool`, `PostTool`, `PreModel`, and `PostVerify`.

use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use warkam_core::{
    HookDecision, LifecycleHook, PostToolHookContext, PostVerifyHookContext, PreModelHookContext,
    PreToolHookContext, Result,
};

/// Enforces disabled capabilities and validates required inputs deterministically before tool execution.
#[derive(Debug, Clone)]
pub struct ArgValidationHook {
    pub disabled_capabilities: Vec<String>,
}

impl ArgValidationHook {
    pub fn new(disabled_capabilities: Vec<String>) -> Self {
        Self {
            disabled_capabilities,
        }
    }
}

impl LifecycleHook for ArgValidationHook {
    fn hook_id(&self) -> &str {
        "arg_guard"
    }

    fn pre_tool(&self, ctx: &PreToolHookContext) -> HookDecision {
        if self
            .disabled_capabilities
            .iter()
            .any(|c| c == &ctx.capability_id)
        {
            return HookDecision::Deny(format!(
                "capability '{}' disabled by active profile/patch",
                ctx.capability_id
            ));
        }
        if ctx.capability_id == "compute.eval_math" {
            let empty_expr = ctx
                .args
                .get("expr")
                .and_then(Value::as_str)
                .is_none_or(|s| s.trim().is_empty());
            if empty_expr {
                return HookDecision::Deny(
                    "compute.eval_math requires a non-empty 'expr' argument".into(),
                );
            }
        }
        if matches!(
            ctx.capability_id.as_str(),
            "fs.read" | "fs.write" | "fs.delete"
        ) {
            let missing = ctx
                .args
                .get("path")
                .and_then(Value::as_str)
                .is_none_or(|s| s.trim().is_empty());
            if missing {
                return HookDecision::Deny(format!(
                    "{} requires a non-empty relative 'path' argument",
                    ctx.capability_id
                ));
            }
        }
        HookDecision::Allow
    }
}

/// Redacts common credential token patterns from tool outputs and prompts before model/audit fan-out.
#[derive(Debug, Clone, Default)]
pub struct SecretRedactionHook;

impl SecretRedactionHook {
    fn scrub_str(input: &str) -> String {
        let mut out = input.to_string();
        for prefix in ["gho_", "ghp_", "github_pat_", "sk-proj-", "sk-"] {
            while let Some(pos) = out.find(prefix) {
                let tail = &out[pos..];
                let end = tail
                    .find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ',')
                    .unwrap_or(tail.len());
                out.replace_range(pos..pos + end, "[REDACTED_TOKEN]");
            }
        }
        out
    }

    fn scrub_value(val: &mut Value) {
        match val {
            Value::String(s) => *s = Self::scrub_str(s),
            Value::Array(arr) => {
                for item in arr {
                    Self::scrub_value(item);
                }
            }
            Value::Object(map) => {
                for v in map.values_mut() {
                    Self::scrub_value(v);
                }
            }
            _ => {}
        }
    }
}

impl LifecycleHook for SecretRedactionHook {
    fn hook_id(&self) -> &str {
        "secret_redactor"
    }

    fn post_tool(&self, ctx: &mut PostToolHookContext) -> Result<()> {
        Self::scrub_value(&mut ctx.output);
        Ok(())
    }

    fn pre_model(&self, ctx: &mut PreModelHookContext) -> HookDecision {
        ctx.prompt = Self::scrub_str(&ctx.prompt);
        HookDecision::Allow
    }
}

/// Counts deterministic lifecycle hook invocations across execution without leaking contents.
#[derive(Debug, Default)]
pub struct TelemetryMetricsHook {
    pub tool_checks: AtomicU64,
    pub model_checks: AtomicU64,
    pub verify_checks: AtomicU64,
}

impl LifecycleHook for TelemetryMetricsHook {
    fn hook_id(&self) -> &str {
        "metrics"
    }

    fn pre_tool(&self, _ctx: &PreToolHookContext) -> HookDecision {
        self.tool_checks.fetch_add(1, Ordering::Relaxed);
        HookDecision::Allow
    }

    fn pre_model(&self, _ctx: &mut PreModelHookContext) -> HookDecision {
        self.model_checks.fetch_add(1, Ordering::Relaxed);
        HookDecision::Allow
    }

    fn post_verify(&self, _ctx: &PostVerifyHookContext) -> Result<()> {
        self.verify_checks.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

/// Ordered registry running enabled `LifecycleHook` providers.
#[derive(Default, Clone)]
pub struct HookRegistry {
    hooks: Vec<Arc<dyn LifecycleHook>>,
}

impl std::fmt::Debug for HookRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ids: Vec<&str> = self.hooks.iter().map(|h| h.hook_id()).collect();
        f.debug_struct("HookRegistry").field("hooks", &ids).finish()
    }
}

impl HookRegistry {
    pub fn empty() -> Self {
        Self { hooks: Vec::new() }
    }

    pub fn builtin_for(enabled_ids: &[String], disabled_capabilities: &[String]) -> Self {
        let candidates: Vec<Arc<dyn LifecycleHook>> = vec![
            Arc::new(ArgValidationHook::new(disabled_capabilities.to_vec())),
            Arc::new(SecretRedactionHook),
            Arc::new(TelemetryMetricsHook::default()),
        ];
        let hooks = if enabled_ids.is_empty() {
            Vec::new()
        } else {
            candidates
                .into_iter()
                .filter(|h| enabled_ids.iter().any(|id| id == h.hook_id()))
                .collect()
        };
        Self { hooks }
    }

    pub fn register(&mut self, hook: Arc<dyn LifecycleHook>) {
        self.hooks.push(hook);
    }

    pub fn hook_ids(&self) -> Vec<String> {
        self.hooks.iter().map(|h| h.hook_id().to_string()).collect()
    }

    pub fn run_pre_tool(&self, mut ctx: PreToolHookContext) -> HookDecision {
        let mut modified = false;
        for hook in &self.hooks {
            match hook.pre_tool(&ctx) {
                HookDecision::Allow => {}
                HookDecision::ModifyArgs(next_args) => {
                    ctx.args = next_args;
                    modified = true;
                }
                HookDecision::Deny(reason) => {
                    return HookDecision::Deny(format!("[hook:{}] {reason}", hook.hook_id()));
                }
            }
        }
        if modified {
            HookDecision::ModifyArgs(ctx.args)
        } else {
            HookDecision::Allow
        }
    }

    pub fn run_post_tool(&self, ctx: &mut PostToolHookContext) -> Result<()> {
        for hook in &self.hooks {
            hook.post_tool(ctx)?;
        }
        Ok(())
    }

    pub fn run_pre_model(&self, ctx: &mut PreModelHookContext) -> HookDecision {
        for hook in &self.hooks {
            if let HookDecision::Deny(reason) = hook.pre_model(ctx) {
                return HookDecision::Deny(format!("[hook:{}] {reason}", hook.hook_id()));
            }
        }
        HookDecision::Allow
    }

    pub fn run_post_verify(&self, ctx: &PostVerifyHookContext) -> Result<()> {
        for hook in &self.hooks {
            hook.post_verify(ctx)?;
        }
        Ok(())
    }
}
