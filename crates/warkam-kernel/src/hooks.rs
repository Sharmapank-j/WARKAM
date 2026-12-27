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
    fn is_boundary_before(s: &str, pos: usize) -> bool {
        if pos == 0 {
            return true;
        }
        s[..pos]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric() && c != '_' && c != '-')
    }

    fn redact_prefixed(
        input: &str,
        prefix: &str,
        replacement: &str,
        min_tail_len: usize,
    ) -> String {
        let mut out = String::with_capacity(input.len());
        let mut cursor = 0usize;
        while let Some(rel) = input[cursor..].find(prefix) {
            let pos = cursor + rel;
            let tail = &input[pos..];
            let end_rel = tail
                .find(|c: char| {
                    c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ';' | ')' | ']' | '}')
                })
                .unwrap_or(tail.len());
            let token_len = end_rel;
            let valid =
                Self::is_boundary_before(input, pos) && token_len >= prefix.len() + min_tail_len;
            if valid {
                out.push_str(&input[cursor..pos]);
                out.push_str(replacement);
                cursor = pos + token_len;
            } else {
                out.push_str(&input[cursor..pos + prefix.len()]);
                cursor = pos + prefix.len();
            }
        }
        out.push_str(&input[cursor..]);
        out
    }

    fn redact_pem_blocks(input: &str) -> String {
        let mut out = input.to_string();
        let mut search_from = 0usize;
        while let Some(rel_start) = out[search_from..].find("-----BEGIN ") {
            let start = search_from + rel_start;
            let header_body = start + "-----BEGIN ".len();
            let Some(hdr_end_rel) = out[header_body..].find("-----") else {
                break;
            };
            let after_hdr = header_body + hdr_end_rel + 5;
            if !out[header_body..after_hdr].contains("PRIVATE KEY") {
                search_from = after_hdr;
                continue;
            }
            if let Some(end_rel) = out[after_hdr..].find("-----END ") {
                let end_start = after_hdr + end_rel;
                let end_finish = out[end_start..]
                    .find('\n')
                    .map(|n| end_start + n)
                    .unwrap_or(out.len());
                out.replace_range(start..end_finish, "[REDACTED_PRIVATE_KEY]");
                search_from = start + "[REDACTED_PRIVATE_KEY]".len();
            } else {
                out.replace_range(start.., "[REDACTED_PRIVATE_KEY]");
                break;
            }
        }
        out
    }

    fn redact_bearer_tokens(input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        let mut cursor = 0usize;
        let lower = input.to_ascii_lowercase();
        while let Some(rel) = lower[cursor..].find("bearer ") {
            let pos = cursor + rel;
            if !Self::is_boundary_before(input, pos) {
                out.push_str(&input[cursor..pos + 7]);
                cursor = pos + 7;
                continue;
            }
            let tok_start = pos + 7;
            let tail = &input[tok_start..];
            let tok_end_rel = tail
                .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ';'))
                .unwrap_or(tail.len());
            if tok_end_rel >= 8 {
                out.push_str(&input[cursor..tok_start]);
                out.push_str("[REDACTED_TOKEN]");
                cursor = tok_start + tok_end_rel;
            } else {
                out.push_str(&input[cursor..tok_start]);
                cursor = tok_start;
            }
        }
        out.push_str(&input[cursor..]);
        out
    }

    fn redact_url_userinfo(input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        let mut cursor = 0usize;
        while let Some(rel) = input[cursor..].find("://") {
            let scheme_end = cursor + rel + 3;
            let tail = &input[scheme_end..];
            let authority_end = tail
                .find(|c: char| {
                    matches!(c, '/' | '?' | '#' | ' ' | '\n' | '\r' | '\t' | '"' | '\'')
                })
                .unwrap_or(tail.len());
            let authority = &tail[..authority_end];
            if let Some(at_pos) = authority.rfind('@') {
                if authority[..at_pos].contains(':') {
                    out.push_str(&input[cursor..scheme_end]);
                    out.push_str("[REDACTED_CREDS]@");
                    out.push_str(&authority[at_pos + 1..]);
                    cursor = scheme_end + authority_end;
                    continue;
                }
            }
            out.push_str(&input[cursor..scheme_end]);
            cursor = scheme_end;
        }
        out.push_str(&input[cursor..]);
        out
    }

    fn scrub_str(input: &str) -> String {
        let mut out = Self::redact_pem_blocks(input);
        out = Self::redact_url_userinfo(&out);
        out = Self::redact_bearer_tokens(&out);
        for (prefix, min_tail) in [
            ("gho_", 8),
            ("ghp_", 8),
            ("github_pat_", 8),
            ("sk-proj-", 8),
            ("sk-", 12),
            ("AKIA", 12),
            ("ASIA", 12),
            ("eyJ", 20),
        ] {
            out = Self::redact_prefixed(&out, prefix, "[REDACTED_TOKEN]", min_tail);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_redaction_covers_aws_jwt_bearer_pem_and_url_creds_without_false_positives() {
        let sample = concat!(
            "task-123456789012345 disk-space ok ",
            "gh=ghp_1234567890abcdef ",
            "oai=sk-proj-1234567890abcdef ",
            "aws=AKIAIOSFODNN7EXAMPLE ",
            "auth=Bearer eyJhbGciOiJIUzI1NiJ9.abcdef1234.sig ",
            "url=https://alice:s3cr3t@example.com/api ",
            "jwt=eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.payload.signature"
        );
        let scrubbed = SecretRedactionHook::scrub_str(sample);
        assert!(scrubbed.contains("task-123456789012345"));
        assert!(scrubbed.contains("disk-space ok"));
        assert!(!scrubbed.contains("ghp_1234567890abcdef"));
        assert!(!scrubbed.contains("sk-proj-1234567890abcdef"));
        assert!(!scrubbed.contains("AKIAIOSFODNN7EXAMPLE"));
        assert!(!scrubbed.contains("eyJhbGciOiJIUzI1NiJ9"));
        assert!(!scrubbed.contains("alice:s3cr3t"));
        assert!(scrubbed.contains("Bearer [REDACTED_TOKEN]"));
        assert!(scrubbed.contains("https://[REDACTED_CREDS]@example.com/api"));

        let pem = "hdr\n-----BEGIN PRIVATE KEY-----\nMIIBVQIBADANBgkqhkiG9w0BAQ\n-----END PRIVATE KEY-----\ntail";
        let pem_scrubbed = SecretRedactionHook::scrub_str(pem);
        assert!(!pem_scrubbed.contains("MIIBVQIBADAN"));
        assert!(pem_scrubbed.contains("[REDACTED_PRIVATE_KEY]"));
        assert!(pem_scrubbed.contains("tail"));
    }
}
