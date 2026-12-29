//! Runtime configuration, operating modes, and resource profiles.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// User-selectable operating mode. Default is always `AutoAdaptive`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OperatingMode {
    #[default]
    AutoAdaptive,
    Quick,
    Balanced,
    DeepIntelligence,
    MaximumQuality,
    Research,
    ResourceSaver,
    Offline,
}

impl std::fmt::Display for OperatingMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::AutoAdaptive => "auto_adaptive",
            Self::Quick => "quick",
            Self::Balanced => "balanced",
            Self::DeepIntelligence => "deep_intelligence",
            Self::MaximumQuality => "maximum_quality",
            Self::Research => "research",
            Self::ResourceSaver => "resource_saver",
            Self::Offline => "offline",
        };
        f.write_str(s)
    }
}

/// Hardware pressure profile used by Elastic Intelligence and Resource-Adaptive Knowledge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceProfile {
    Critical,
    Constrained,
    Balanced,
    HighCapacity,
}

impl std::fmt::Display for ResourceProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Critical => "critical",
            Self::Constrained => "constrained",
            Self::Balanced => "balanced",
            Self::HighCapacity => "high_capacity",
        };
        f.write_str(s)
    }
}

/// Top-level runtime configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WarkamConfig {
    pub data_dir: PathBuf,
    pub workspace_root: PathBuf,
    pub mode: OperatingMode,
    pub privacy_strict: bool,
    pub offline_only: bool,
    pub max_parallel_agents: usize,
    pub max_retries: u32,
    pub default_context_budget_bytes: usize,
    pub default_cost_limit_usd: f64,
    pub ollama_endpoint: String,
    pub ollama_model: Option<String>,
    pub openai_compat_endpoint: Option<String>,
    pub openai_compat_model: Option<String>,
    #[serde(default)]
    pub allow_cloud_inference: bool,
    /// Opt-in zero-execution isolated Python AST syntax verification inside Observer.
    #[serde(default)]
    pub enable_python_ast_check: bool,
    #[serde(default)]
    pub pocketnpu_endpoint: Option<String>,
    #[serde(default)]
    pub pocketnpu_binary: Option<PathBuf>,
    #[serde(default)]
    pub pocketnpu_model: Option<PathBuf>,
    pub allow_privileged_actions: bool,
    #[serde(default = "default_active_profile")]
    pub active_profile: String,
    #[serde(default)]
    pub preferred_provider: Option<String>,
    #[serde(default)]
    pub disabled_capabilities: Vec<String>,
    #[serde(default)]
    pub disabled_providers: Vec<String>,
    #[serde(default = "default_enabled_hooks")]
    pub enabled_hooks: Vec<String>,
    #[serde(default)]
    pub applied_patch: Option<String>,
}

fn default_active_profile() -> String {
    "balanced".to_string()
}

fn default_enabled_hooks() -> Vec<String> {
    vec![
        "arg_guard".to_string(),
        "secret_redactor".to_string(),
        "metrics".to_string(),
    ]
}

impl Default for WarkamConfig {
    fn default() -> Self {
        Self {
            data_dir: PathBuf::from(".warkam"),
            workspace_root: PathBuf::from("."),
            mode: OperatingMode::AutoAdaptive,
            privacy_strict: false,
            offline_only: true,
            max_parallel_agents: 2,
            max_retries: 2,
            default_context_budget_bytes: 32_768,
            default_cost_limit_usd: 0.0,
            ollama_endpoint: "http://127.0.0.1:11434".to_string(),
            ollama_model: None,
            openai_compat_endpoint: None,
            openai_compat_model: None,
            allow_cloud_inference: false,
            enable_python_ast_check: false,
            pocketnpu_endpoint: Some("http://127.0.0.1:8080".to_string()),
            pocketnpu_binary: None,
            pocketnpu_model: None,
            allow_privileged_actions: false,
            active_profile: default_active_profile(),
            preferred_provider: None,
            disabled_capabilities: Vec::new(),
            disabled_providers: Vec::new(),
            enabled_hooks: default_enabled_hooks(),
            applied_patch: None,
        }
    }
}

impl WarkamConfig {
    /// Applies explicit local-first environment overrides without modifying defaults in unit tests.
    pub fn apply_env_overrides(&mut self) {
        if let Ok(ep) = std::env::var("WARKAM_OLLAMA_ENDPOINT") {
            let trimmed = ep.trim();
            if !trimmed.is_empty() {
                self.ollama_endpoint = trimmed.to_string();
            }
        }
        if let Ok(model) = std::env::var("WARKAM_OLLAMA_MODEL") {
            let trimmed = model.trim();
            if !trimmed.is_empty() {
                self.ollama_model = Some(trimmed.to_string());
            }
        }
        if let Ok(ep) = std::env::var("WARKAM_OPENAI_COMPAT_ENDPOINT") {
            let trimmed = ep.trim();
            if !trimmed.is_empty() {
                self.openai_compat_endpoint = Some(trimmed.to_string());
            }
        }
        if let Ok(model) = std::env::var("WARKAM_OPENAI_COMPAT_MODEL") {
            let trimmed = model.trim();
            if !trimmed.is_empty() {
                self.openai_compat_model = Some(trimmed.to_string());
            }
        }
        if let Ok(raw) = std::env::var("WARKAM_TASK_BUDGET_USD") {
            self.default_cost_limit_usd = raw
                .parse::<f64>()
                .ok()
                .filter(|amount| amount.is_finite() && *amount > 0.0)
                .unwrap_or(0.0);
        }
        if let Ok(flag) = std::env::var("WARKAM_ALLOW_CLOUD") {
            let lower = flag.trim().to_ascii_lowercase();
            if matches!(lower.as_str(), "1" | "true" | "yes") {
                self.allow_cloud_inference = true;
                self.offline_only = false;
            }
        }
        if let Ok(ep) = std::env::var("WARKAM_POCKETNPU_ENDPOINT") {
            let trimmed = ep.trim();
            if !trimmed.is_empty() {
                self.pocketnpu_endpoint = Some(trimmed.to_string());
            }
        }
        if let Ok(bin) = std::env::var("WARKAM_POCKETNPU_BIN") {
            let trimmed = bin.trim();
            if !trimmed.is_empty() {
                self.pocketnpu_binary = Some(PathBuf::from(trimmed));
            }
        }
        if let Ok(model) = std::env::var("WARKAM_POCKETNPU_MODEL") {
            let trimmed = model.trim();
            if !trimmed.is_empty() {
                self.pocketnpu_model = Some(PathBuf::from(trimmed));
            }
        }
        if let Ok(prof) = std::env::var("WARKAM_PROFILE") {
            let trimmed = prof.trim();
            if !trimmed.is_empty() {
                self.active_profile = trimmed.to_string();
            }
        }
    }
}

/// Resource limits and consumption accounting for a single task.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskBudget {
    pub max_inference_calls: u32,
    pub inference_calls_used: u32,
    pub max_tool_calls: u32,
    pub tool_calls_used: u32,
    pub max_context_bytes: usize,
    pub max_cost_usd: f64,
    pub cost_usd_used: f64,
    pub max_wall_time_ms: u64,
    pub wall_time_ms_used: u64,
    pub max_retries: u32,
    pub retries_used: u32,
}

impl Default for TaskBudget {
    fn default() -> Self {
        Self {
            max_inference_calls: 12,
            inference_calls_used: 0,
            max_tool_calls: 32,
            tool_calls_used: 0,
            max_context_bytes: 16_384,
            max_cost_usd: 0.0,
            cost_usd_used: 0.0,
            max_wall_time_ms: 120_000,
            wall_time_ms_used: 0,
            max_retries: 2,
            retries_used: 0,
        }
    }
}
