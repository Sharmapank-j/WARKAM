//! Declarative Harness Profiles, Capability Bundles, Recipes, and User Patch Overlays.
//!
//! Security boundary: ProtectedPolicyKernel invariants, PermissionEngine, PathGuard,
//! AuditLedger, and mandatory Observer hard gates are structurally absent from patches
//! and profiles and can never be disabled or weakened via configuration files.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::{OperatingMode, WarkamConfig};
use crate::error::{Result, WarkamError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilityBundle {
    pub id: String,
    pub description: String,
    pub capabilities: Vec<String>,
}

impl CapabilityBundle {
    pub fn builtins() -> Vec<Self> {
        vec![
            Self {
                id: "core-compute".into(),
                description: "Deterministic math parser and SHA-256 hashing".into(),
                capabilities: vec!["compute.eval_math".into(), "compute.sha256".into()],
            },
            Self {
                id: "data-inspect".into(),
                description: "Structured JSON inspection and lexical text metrics".into(),
                capabilities: vec!["json.inspect".into(), "text.analyze".into()],
            },
            Self {
                id: "workspace-read".into(),
                description: "PathGuard-contained workspace directory listing and file reads"
                    .into(),
                capabilities: vec!["fs.list".into(), "fs.read".into()],
            },
            Self {
                id: "workspace-write".into(),
                description: "Explicit-permission workspace file writes and deletes".into(),
                capabilities: vec!["fs.write".into(), "fs.delete".into()],
            },
            Self {
                id: "discovery".into(),
                description: "Read-only host OS/environment capability probing".into(),
                capabilities: vec!["env.probe_os".into()],
            },
            Self {
                id: "simulation".into(),
                description: "Bounded retry verification simulator".into(),
                capabilities: vec!["sim.flaky_probe".into()],
            },
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarnessProfile {
    #[serde(default = "default_schema_v1")]
    pub schema_version: u32,
    pub id: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub mode: OperatingMode,
    #[serde(default)]
    pub privacy_strict: bool,
    #[serde(default = "default_true")]
    pub offline_only: bool,
    #[serde(default = "default_two")]
    pub max_parallel_agents: usize,
    #[serde(default = "default_two_u32")]
    pub max_retries: u32,
    #[serde(default = "default_budget_16k")]
    pub context_budget_bytes: usize,
    #[serde(default)]
    pub cost_limit_usd: f64,
    #[serde(default)]
    pub preferred_provider: Option<String>,
    #[serde(default)]
    pub enabled_bundles: Vec<String>,
    #[serde(default)]
    pub disabled_capabilities: Vec<String>,
    #[serde(default)]
    pub extra_capabilities: Vec<String>,
    #[serde(default)]
    pub enabled_hooks: Vec<String>,
}

fn default_schema_v1() -> u32 {
    1
}
fn default_true() -> bool {
    true
}
fn default_two() -> usize {
    2
}
fn default_two_u32() -> u32 {
    2
}
fn default_budget_16k() -> usize {
    16_384
}

impl HarnessProfile {
    pub fn all_builtins() -> Vec<Self> {
        let default_hooks = vec![
            "arg_guard".to_string(),
            "secret_redactor".to_string(),
            "metrics".to_string(),
        ];
        vec![
            Self {
                schema_version: 1,
                id: "minimal".into(),
                description: "Lean <4KB context budget, deterministic-first for small local models"
                    .into(),
                mode: OperatingMode::Quick,
                privacy_strict: true,
                offline_only: true,
                max_parallel_agents: 1,
                max_retries: 1,
                context_budget_bytes: 4096,
                cost_limit_usd: 0.0,
                preferred_provider: None,
                enabled_bundles: vec!["core-compute".into(), "data-inspect".into()],
                disabled_capabilities: vec!["fs.write".into(), "fs.delete".into()],
                extra_capabilities: Vec::new(),
                enabled_hooks: default_hooks.clone(),
            },
            Self {
                schema_version: 1,
                id: "balanced".into(),
                description: "Default AutoAdaptive profile for general desktop and local workflows"
                    .into(),
                mode: OperatingMode::AutoAdaptive,
                privacy_strict: false,
                offline_only: true,
                max_parallel_agents: 2,
                max_retries: 2,
                context_budget_bytes: 16_384,
                cost_limit_usd: 0.0,
                preferred_provider: None,
                enabled_bundles: vec![
                    "core-compute".into(),
                    "data-inspect".into(),
                    "workspace-read".into(),
                    "workspace-write".into(),
                    "discovery".into(),
                ],
                disabled_capabilities: Vec::new(),
                extra_capabilities: Vec::new(),
                enabled_hooks: default_hooks.clone(),
            },
            Self {
                schema_version: 1,
                id: "coding".into(),
                description:
                    "Deep workspace engineering profile with full filesystem and inspection bundles"
                        .into(),
                mode: OperatingMode::DeepIntelligence,
                privacy_strict: false,
                offline_only: true,
                max_parallel_agents: 3,
                max_retries: 2,
                context_budget_bytes: 24_576,
                cost_limit_usd: 0.0,
                preferred_provider: None,
                enabled_bundles: vec![
                    "core-compute".into(),
                    "data-inspect".into(),
                    "workspace-read".into(),
                    "workspace-write".into(),
                    "discovery".into(),
                    "simulation".into(),
                ],
                disabled_capabilities: Vec::new(),
                extra_capabilities: Vec::new(),
                enabled_hooks: default_hooks.clone(),
            },
            Self {
                schema_version: 1,
                id: "research".into(),
                description: "Expanded context and synthesis budget for research workflows".into(),
                mode: OperatingMode::Research,
                privacy_strict: false,
                offline_only: true,
                max_parallel_agents: 3,
                max_retries: 2,
                context_budget_bytes: 32_768,
                cost_limit_usd: 0.0,
                preferred_provider: None,
                enabled_bundles: vec![
                    "core-compute".into(),
                    "data-inspect".into(),
                    "workspace-read".into(),
                    "discovery".into(),
                ],
                disabled_capabilities: Vec::new(),
                extra_capabilities: Vec::new(),
                enabled_hooks: default_hooks.clone(),
            },
            Self {
                schema_version: 1,
                id: "android".into(),
                description: "Resource-saver mobile profile restricting heavy parallel concurrency"
                    .into(),
                mode: OperatingMode::ResourceSaver,
                privacy_strict: true,
                offline_only: true,
                max_parallel_agents: 1,
                max_retries: 1,
                context_budget_bytes: 8192,
                cost_limit_usd: 0.0,
                preferred_provider: None,
                enabled_bundles: vec![
                    "core-compute".into(),
                    "data-inspect".into(),
                    "workspace-read".into(),
                    "discovery".into(),
                ],
                disabled_capabilities: vec!["fs.delete".into()],
                extra_capabilities: Vec::new(),
                enabled_hooks: default_hooks.clone(),
            },
            Self {
                schema_version: 1,
                id: "headless".into(),
                description:
                    "Server/CLI non-interactive profile for automation and CI verification".into(),
                mode: OperatingMode::AutoAdaptive,
                privacy_strict: true,
                offline_only: true,
                max_parallel_agents: 2,
                max_retries: 2,
                context_budget_bytes: 16_384,
                cost_limit_usd: 0.0,
                preferred_provider: None,
                enabled_bundles: vec![
                    "core-compute".into(),
                    "data-inspect".into(),
                    "workspace-read".into(),
                    "discovery".into(),
                    "simulation".into(),
                ],
                disabled_capabilities: Vec::new(),
                extra_capabilities: Vec::new(),
                enabled_hooks: default_hooks,
            },
        ]
    }

    pub fn builtin(id: &str) -> Option<Self> {
        let lower = id.trim().to_lowercase();
        Self::all_builtins().into_iter().find(|p| p.id == lower)
    }

    pub fn from_file(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path)?;
        parse_by_extension(path, &raw)
    }

    /// Resolves a profile from an explicit file path, workspace `profiles/<name>.toml`,
    /// data_dir `profiles/<name>.toml`, or built-in defaults.
    pub fn resolve(name_or_path: &str, workspace_root: &Path, data_dir: &Path) -> Result<Self> {
        let trimmed = name_or_path.trim();
        let direct = Path::new(trimmed);
        if direct.is_file() {
            return Self::from_file(direct);
        }
        let stem = trimmed.trim_end_matches(".toml").trim_end_matches(".json");
        let candidates = [
            workspace_root.join("profiles").join(format!("{stem}.toml")),
            workspace_root.join("profiles").join(format!("{stem}.json")),
            data_dir.join("profiles").join(format!("{stem}.toml")),
            data_dir.join("profiles").join(format!("{stem}.json")),
        ];
        for cand in candidates {
            if cand.is_file() {
                return Self::from_file(&cand);
            }
        }
        Self::builtin(stem).ok_or_else(|| {
            WarkamError::NotFound(format!(
                "harness profile '{name_or_path}' (checked paths and builtins: minimal, balanced, coding, research, android, headless)"
            ))
        })
    }
}

/// Declarative user overlay (`patch.toml` or `patch.json`) applied after a profile.
/// Security boundaries (ProtectedPolicyKernel, PermissionEngine, PathGuard, AuditLedger,
/// Observer hard gates) are intentionally omitted and cannot be weakened by patches.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HarnessPatch {
    #[serde(default = "default_schema_v1")]
    pub schema_version: u32,
    #[serde(default)]
    pub mode: Option<OperatingMode>,
    #[serde(default)]
    pub preferred_provider: Option<String>,
    #[serde(default)]
    pub offline_only: Option<bool>,
    #[serde(default)]
    pub privacy_strict: Option<bool>,
    #[serde(default)]
    pub max_parallel_agents: Option<usize>,
    #[serde(default)]
    pub max_retries: Option<u32>,
    #[serde(default)]
    pub context_budget_bytes: Option<usize>,
    #[serde(default)]
    pub max_cost_usd: Option<f64>,
    #[serde(default)]
    pub disable_capabilities: Vec<String>,
    #[serde(default)]
    pub enable_capabilities: Vec<String>,
    #[serde(default)]
    pub disable_providers: Vec<String>,
    #[serde(default)]
    pub enable_hooks: Vec<String>,
    #[serde(default)]
    pub disable_hooks: Vec<String>,
}

impl HarnessPatch {
    pub fn from_file(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path)?;
        parse_by_extension(path, &raw)
    }

    pub fn discover_default(
        workspace_root: &Path,
        data_dir: &Path,
    ) -> Result<Option<(PathBuf, Self)>> {
        for cand in [
            workspace_root.join("patch.toml"),
            data_dir.join("patch.toml"),
            workspace_root.join("patch.json"),
            data_dir.join("patch.json"),
        ] {
            if cand.is_file() {
                let patch = Self::from_file(&cand)?;
                return Ok(Some((cand, patch)));
            }
        }
        Ok(None)
    }
}

/// Reusable declarative task recipe (`recipes/*.toml`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipeStep {
    pub capability_id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default = "default_json_obj")]
    pub args: Value,
}

fn default_json_obj() -> Value {
    Value::Object(serde_json::Map::new())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarnessRecipe {
    #[serde(default = "default_schema_v1")]
    pub schema_version: u32,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub default_profile: Option<String>,
    #[serde(default)]
    pub mode: Option<OperatingMode>,
    pub objective_template: String,
    #[serde(default)]
    pub default_vars: BTreeMap<String, String>,
    #[serde(default)]
    pub allow_write: bool,
    #[serde(default)]
    pub steps: Vec<RecipeStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderedRecipe {
    pub name: String,
    pub objective: String,
    pub profile: Option<String>,
    pub mode: Option<OperatingMode>,
    pub allow_write: bool,
    pub steps: Vec<RecipeStep>,
}

impl HarnessRecipe {
    pub fn from_file(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path)?;
        parse_by_extension(path, &raw)
    }

    pub fn resolve(name_or_path: &str, workspace_root: &Path, data_dir: &Path) -> Result<Self> {
        let trimmed = name_or_path.trim();
        let direct = Path::new(trimmed);
        if direct.is_file() {
            return Self::from_file(direct);
        }
        let stem = trimmed.trim_end_matches(".toml").trim_end_matches(".json");
        for cand in [
            workspace_root.join("recipes").join(format!("{stem}.toml")),
            workspace_root.join("recipes").join(format!("{stem}.json")),
            data_dir.join("recipes").join(format!("{stem}.toml")),
            data_dir.join("recipes").join(format!("{stem}.json")),
        ] {
            if cand.is_file() {
                return Self::from_file(&cand);
            }
        }
        Err(WarkamError::NotFound(format!(
            "recipe '{name_or_path}' (checked file path and recipes/)"
        )))
    }

    pub fn render(&self, overrides: &HashMap<String, String>) -> Result<RenderedRecipe> {
        let mut vars = self.default_vars.clone();
        for (k, v) in overrides {
            vars.insert(k.clone(), v.clone());
        }
        let objective = interpolate_str(&self.objective_template, &vars);
        let steps = self
            .steps
            .iter()
            .map(|s| RecipeStep {
                capability_id: s.capability_id.clone(),
                label: if s.label.is_empty() {
                    format!("Recipe step {}", s.capability_id)
                } else {
                    interpolate_str(&s.label, &vars)
                },
                args: interpolate_json(&s.args, &vars),
            })
            .collect();
        Ok(RenderedRecipe {
            name: self.name.clone(),
            objective,
            profile: self.default_profile.clone(),
            mode: self.mode,
            allow_write: self.allow_write,
            steps,
        })
    }
}

/// Applies resolved profile settings and optional user patch onto `WarkamConfig` safely.
pub fn apply_profile_and_patch(
    cfg: &mut WarkamConfig,
    profile: Option<&HarnessProfile>,
    patch: Option<&HarnessPatch>,
    patch_source: Option<String>,
) {
    if let Some(p) = profile {
        cfg.active_profile = p.id.clone();
        cfg.mode = p.mode;
        cfg.privacy_strict = p.privacy_strict;
        cfg.offline_only = p.offline_only;
        cfg.max_parallel_agents = p.max_parallel_agents.max(1);
        cfg.max_retries = p.max_retries;
        cfg.default_context_budget_bytes = p.context_budget_bytes.max(1024);
        cfg.default_cost_limit_usd = p.cost_limit_usd.max(0.0);
        if p.preferred_provider.is_some() {
            cfg.preferred_provider = p.preferred_provider.clone();
        }
        cfg.disabled_capabilities = p.disabled_capabilities.clone();
        if !p.enabled_hooks.is_empty() {
            cfg.enabled_hooks = p.enabled_hooks.clone();
        }
    }

    if let Some(pt) = patch {
        if let Some(m) = pt.mode {
            cfg.mode = m;
        }
        if let Some(pref) = &pt.preferred_provider {
            cfg.preferred_provider = if pref.trim().is_empty() {
                None
            } else {
                Some(pref.clone())
            };
        }
        if let Some(off) = pt.offline_only {
            cfg.offline_only = off;
        }
        if let Some(priv_s) = pt.privacy_strict {
            cfg.privacy_strict = priv_s;
        }
        if let Some(agents) = pt.max_parallel_agents {
            cfg.max_parallel_agents = agents.max(1);
        }
        if let Some(retries) = pt.max_retries {
            cfg.max_retries = retries.min(10);
        }
        if let Some(budget) = pt.context_budget_bytes {
            cfg.default_context_budget_bytes = budget.max(1024);
        }
        if let Some(cost) = pt.max_cost_usd {
            cfg.default_cost_limit_usd = cost.max(0.0);
        }
        for cap in &pt.disable_capabilities {
            if !cfg.disabled_capabilities.contains(cap) {
                cfg.disabled_capabilities.push(cap.clone());
            }
        }
        cfg.disabled_capabilities
            .retain(|c| !pt.enable_capabilities.contains(c));
        for prov in &pt.disable_providers {
            if !cfg.disabled_providers.contains(prov) {
                cfg.disabled_providers.push(prov.clone());
            }
        }
        for h in &pt.enable_hooks {
            if !cfg.enabled_hooks.contains(h) {
                cfg.enabled_hooks.push(h.clone());
            }
        }
        cfg.enabled_hooks.retain(|h| !pt.disable_hooks.contains(h));
        cfg.applied_patch = patch_source;
    }
}

fn parse_by_extension<T: serde::de::DeserializeOwned>(path: &Path, raw: &str) -> Result<T> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("toml")
        .to_lowercase();
    if ext == "json" {
        Ok(serde_json::from_str(raw)?)
    } else {
        toml::from_str(raw).map_err(|e| {
            WarkamError::Validation(format!("TOML parse error in {}: {e}", path.display()))
        })
    }
}

fn interpolate_str(template: &str, vars: &BTreeMap<String, String>) -> String {
    let mut out = template.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("{{{{{k}}}}}"), v);
    }
    out
}

fn interpolate_json(val: &Value, vars: &BTreeMap<String, String>) -> Value {
    match val {
        Value::String(s) => Value::String(interpolate_str(s, vars)),
        Value::Array(arr) => Value::Array(arr.iter().map(|v| interpolate_json(v, vars)).collect()),
        Value::Object(map) => {
            let mut next = serde_json::Map::new();
            for (k, v) in map {
                next.insert(k.clone(), interpolate_json(v, vars));
            }
            Value::Object(next)
        }
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_and_patch_resolve_and_never_weaken_bounded_retries() {
        let Some(profile) = HarnessProfile::builtin("minimal") else {
            panic!("minimal builtin exists");
        };
        assert_eq!(profile.context_budget_bytes, 4096);

        let Ok(patch) = toml::from_str::<HarnessPatch>(
            r#"
            preferred_provider = "ollama-local"
            disable_capabilities = ["env.probe_os"]
            disable_providers = ["pocketnpu"]
            disable_hooks = ["metrics"]
            max_retries = 99
            "#,
        ) else {
            panic!("valid patch toml");
        };

        let mut cfg = WarkamConfig::default();
        apply_profile_and_patch(
            &mut cfg,
            Some(&profile),
            Some(&patch),
            Some("patch.toml".into()),
        );
        assert_eq!(cfg.active_profile, "minimal");
        assert_eq!(cfg.preferred_provider.as_deref(), Some("ollama-local"));
        assert!(cfg
            .disabled_capabilities
            .contains(&"env.probe_os".to_string()));
        assert!(cfg.disabled_providers.contains(&"pocketnpu".to_string()));
        assert!(!cfg.enabled_hooks.contains(&"metrics".to_string()));
        assert_eq!(cfg.max_retries, 10);
    }

    #[test]
    fn recipe_renders_variables_into_objective_and_steps() {
        let Ok(recipe) = toml::from_str::<HarnessRecipe>(
            r#"
            name = "math-verify"
            objective_template = "Calculate {{expr}} for {{label}}"
            [default_vars]
            expr = "6 * 7"
            label = "baseline"
            [[steps]]
            capability_id = "compute.eval_math"
            label = "Evaluate {{expr}}"
            args = { expr = "{{expr}}" }
            "#,
        ) else {
            panic!("valid recipe toml");
        };

        let mut overrides = HashMap::new();
        overrides.insert("label".into(), "release check".into());
        let Ok(rendered) = recipe.render(&overrides) else {
            panic!("recipe renders");
        };
        assert_eq!(rendered.objective, "Calculate 6 * 7 for release check");
        assert_eq!(rendered.steps[0].args["expr"], "6 * 7");
    }
}
