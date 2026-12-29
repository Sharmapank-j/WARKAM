//! Universal Model Gateway (11) and Intelligent Inference Router (12).

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use warkam_core::{
    AgentRole, ImplementationStatus, Result, SquadId, WarkamConfig, WarkamError, WorkUnitId,
};
use warkam_resources::ModelTier;

use crate::adapters::{
    DeterministicEngine, DistributedNodeAdapter, LlamaCppNativeAdapter, MlcLlmAdapter,
    OllamaAdapter, OpenAiCompatAdapter, PocketNpuAdapter,
};

/// Effort level for zero-reload mid-flight reasoning escalation on constrained hardware.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ReasoningEffort {
    Low,
    #[default]
    Medium,
    High,
    XHigh,
}

impl ReasoningEffort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::XHigh => "xhigh",
        }
    }

    pub fn escalate(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High | Self::XHigh => Self::XHigh,
        }
    }

    pub fn timeout_ms(self, base_ms: u64) -> u64 {
        match self {
            Self::Low => base_ms,
            Self::Medium => base_ms,
            Self::High => base_ms.saturating_mul(3) / 2,
            Self::XHigh => base_ms.saturating_mul(2),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelCapabilityKind {
    Language,
    Reasoning,
    Coding,
    Specialist,
    Vision,
    Audio,
    Video,
    Embedding,
    Reranking,
    Generative,
    Scientific,
    Deterministic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderDescriptor {
    pub id: String,
    pub display_name: String,
    pub status: ImplementationStatus,
    pub local: bool,
    pub requires_network: bool,
    pub privacy_preserving: bool,
    pub cost_per_1k_tokens_usd: f64,
    pub estimated_vram_mb: u64,
    pub estimated_latency_ms: u64,
    pub relative_accuracy: f64,
    pub energy_score: f64,
    pub supported_capabilities: Vec<ModelCapabilityKind>,
    pub model_name: String,
    pub available: bool,
    pub notes: String,
}

/// Native multi-turn chat message passed through model adapters that support role arrays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceRequest {
    #[serde(skip)]
    pub generation: crate::Generation,
    #[serde(skip)]
    pub resource_profile: Option<warkam_core::ResourceProfile>,
    pub objective: String,
    pub prompt: String,
    #[serde(default)]
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub num_ctx: Option<u32>,
    pub disciplines: Vec<String>,
    pub required_capability: ModelCapabilityKind,
    pub max_tokens: u32,
    pub temperature: f32,
    #[serde(default)]
    pub reasoning_effort: ReasoningEffort,
    #[serde(default)]
    pub system_prefix: Option<String>,
    #[serde(default)]
    pub prefix_cache_key: Option<String>,
    #[serde(default)]
    pub squad_id: Option<SquadId>,
    #[serde(default)]
    pub work_unit_id: Option<WorkUnitId>,
}

impl InferenceRequest {
    /// Native runners share the context window between prompt and completion.
    /// Use a conservative byte bound plus template overhead, subject to the
    /// host profile. The model may enforce a smaller trained context.
    pub(crate) fn native_context(&self, prompt: &str) -> usize {
        use warkam_core::ResourceProfile;
        let ceiling = match self.resource_profile {
            Some(ResourceProfile::Critical) | None => 2048,
            Some(ResourceProfile::Constrained) => 4096,
            Some(ResourceProfile::Balanced) => 8192,
            Some(ResourceProfile::HighCapacity) => 16384,
        };
        let history_bytes: usize = self.messages.iter().map(|m| m.content.len() + 16).sum();
        let system_tokens = (2_750usize
            .saturating_add(self.system_prefix.as_deref().map_or(0, str::len)))
        .div_ceil(3);
        let vision_tokens = self.generation.images().len().saturating_mul(1024);
        prompt
            .len()
            .saturating_add(history_bytes)
            .saturating_add(system_tokens)
            .saturating_add(self.max_tokens as usize)
            .saturating_add(vision_tokens)
            .saturating_add(128)
            .clamp(1024, ceiling)
            .next_power_of_two()
    }
}

impl Default for InferenceRequest {
    fn default() -> Self {
        Self {
            generation: Default::default(),
            resource_profile: None,
            objective: String::new(),
            prompt: String::new(),
            messages: Vec::new(),
            num_ctx: None,
            disciplines: Vec::new(),
            required_capability: ModelCapabilityKind::Language,
            max_tokens: 1024,
            temperature: 0.15,
            reasoning_effort: ReasoningEffort::Medium,
            system_prefix: None,
            prefix_cache_key: None,
            squad_id: None,
            work_unit_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceResponse {
    pub provider_id: String,
    pub model_name: String,
    pub output_text: String,
    pub is_deterministic: bool,
    pub latency_ms: u64,
    pub estimated_cost_usd: f64,
    #[serde(default)]
    pub tokens_used: u64,
    pub notes: Vec<String>,
}

#[test]
fn native_window_reserves_generation_space_within_the_device_profile() {
    let mut req = InferenceRequest::default();
    assert_eq!(req.native_context("Say hello"), 2048);
    assert_eq!(req.native_context(&"a".repeat(9000)), 2048);
    req.resource_profile = Some(warkam_core::ResourceProfile::Balanced);
    assert_eq!(req.native_context(&"a".repeat(2000)), 4096);
    assert_eq!(req.native_context(&"a".repeat(9000)), 8192);
    // Regression: GGUF load probe uses max_tokens=8 and must still leave room for DEFAULT_SYSTEM_PROMPT.
    req.resource_profile = None;
    req.max_tokens = 8;
    assert!(req.native_context("Reply with OK") >= 1024);
}

impl InferenceResponse {
    /// Pure-Rust fallback token estimator (~4 chars/token) when a backend omits usage counts.
    pub fn estimate_tokens(text: &str) -> u64 {
        if text.is_empty() {
            0
        } else {
            (text.len() as u64).div_ceil(4).max(1)
        }
    }
}

#[async_trait]
pub trait InferenceAdapter: Send + Sync {
    fn descriptor(&self) -> ProviderDescriptor;
    async fn infer(&self, req: &InferenceRequest) -> Result<InferenceResponse>;
}

#[derive(Debug, Clone)]
pub struct RoutingContext {
    pub preferred_tier: ModelTier,
    pub require_local_only: bool,
    pub require_privacy: bool,
    pub cost_limit_usd: f64,
    pub available_vram_mb: Option<u64>,
    pub preferred_provider: Option<String>,
    pub required_capability: ModelCapabilityKind,
    pub agent_role: Option<AgentRole>,
    pub capability_tier_override: Option<ModelTier>,
}

impl Default for RoutingContext {
    fn default() -> Self {
        Self {
            preferred_tier: ModelTier::SmallLocal,
            require_local_only: true,
            require_privacy: true,
            cost_limit_usd: 0.0,
            available_vram_mb: None,
            preferred_provider: None,
            required_capability: ModelCapabilityKind::Language,
            agent_role: None,
            capability_tier_override: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingDecision {
    pub selected_provider_id: String,
    pub selected_model: String,
    pub score: f64,
    pub rationale: String,
}

/// Multi-factor router optimizing capability, accuracy, latency, memory, energy, privacy, cost, and history.
#[derive(Debug, Default)]
pub struct IntelligentInferenceRouter {
    historical_success_rates: std::sync::Mutex<HashMap<String, (u32, u32)>>,
}

impl IntelligentInferenceRouter {
    pub fn record_outcome(&self, provider_id: &str, succeeded: bool) {
        let mut stats = self
            .historical_success_rates
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let entry = stats.entry(provider_id.to_string()).or_insert((0, 0));
        entry.1 += 1;
        if succeeded {
            entry.0 += 1;
        }
    }

    pub fn route(
        &self,
        providers: &[ProviderDescriptor],
        ctx: &RoutingContext,
    ) -> Result<RoutingDecision> {
        let rates = self
            .historical_success_rates
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let effective_tier = ctx.capability_tier_override.unwrap_or(ctx.preferred_tier);
        let mut best: Option<(f64, &ProviderDescriptor, String)> = None;
        let mut preferred: Option<(f64, &ProviderDescriptor, String)> = None;

        for p in providers {
            if let Some(id) = ctx.preferred_provider.as_deref() {
                if (matches!(id, "llama-cpp" | "pocketnpu") || id.starts_with("cloud:"))
                    && p.id != id
                {
                    continue;
                }
            } else if p.id.starts_with("cloud:") {
                // Never auto-route to paid remote cloud providers unless explicitly selected.
                continue;
            }
            if !p.available {
                continue;
            }
            if ctx.require_local_only && !p.local {
                continue;
            }
            if ctx.require_privacy && !p.privacy_preserving {
                continue;
            }
            if !p.local
                && (ctx.preferred_provider.as_deref() != Some(p.id.as_str())
                    || !ctx.cost_limit_usd.is_finite()
                    || ctx.cost_limit_usd <= 0.0
                    || !p.cost_per_1k_tokens_usd.is_finite()
                    || p.cost_per_1k_tokens_usd <= 0.0)
            {
                continue;
            }
            if p.cost_per_1k_tokens_usd > 0.0 && ctx.cost_limit_usd <= 0.0 {
                continue;
            }
            if let Some(vram) = ctx.available_vram_mb {
                if p.estimated_vram_mb > vram {
                    continue;
                }
            }
            if !p.supported_capabilities.contains(&ctx.required_capability) {
                continue;
            }

            let (acc_weight, energy_weight, latency_cap) = match ctx.agent_role {
                Some(AgentRole::Master | AgentRole::ChiefObserver | AgentRole::SquadLead) => {
                    (52.0, 10.0, 10.0)
                }
                Some(AgentRole::Worker) => (34.0, 20.0, 20.0),
                None => (40.0, 15.0, 15.0),
            };

            let mut score = p.relative_accuracy * acc_weight;
            score += p.energy_score * energy_weight;
            score += (1000.0 / (p.estimated_latency_ms.max(1) as f64)).min(latency_cap);
            if p.cost_per_1k_tokens_usd == 0.0 {
                score += 15.0;
            }
            if effective_tier == ModelTier::Deterministic && p.id == "deterministic-local" {
                score += 50.0;
            } else if effective_tier != ModelTier::Deterministic
                && p.id != "deterministic-local"
                && p.relative_accuracy >= 0.75
            {
                score += 25.0;
            }
            if ctx.preferred_provider.as_deref() == Some(p.id.as_str()) {
                score += 30.0;
            }
            if let Some((ok, total)) = rates.get(&p.id) {
                if *total > 0 {
                    score += (*ok as f64 / *total as f64) * 10.0;
                }
            }

            let rationale = format!(
                "local={}, cost=${:.4}/1k, vram={}MB, est_latency={}ms, tier={:?}, role={:?}",
                p.local,
                p.cost_per_1k_tokens_usd,
                p.estimated_vram_mb,
                p.estimated_latency_ms,
                effective_tier,
                ctx.agent_role
            );

            if ctx.preferred_provider.as_deref() == Some(p.id.as_str()) {
                preferred = Some((score, p, rationale.clone()));
            }

            match &best {
                Some((b_score, _, _)) if score <= *b_score => {}
                _ => best = Some((score, p, rationale)),
            }
        }

        let (score, p, rationale) =
            preferred
                .or(best)
                .ok_or_else(|| WarkamError::InferenceError {
                    provider: "router".to_string(),
                    message: "no eligible inference provider matched constraints".to_string(),
                })?;
        let rationale = match ctx.preferred_provider.as_deref() {
            Some(requested) if requested != p.id => {
                format!("preferred provider {requested} unavailable or ineligible; {rationale}")
            }
            _ => rationale,
        };

        Ok(RoutingDecision {
            selected_provider_id: p.id.clone(),
            selected_model: p.model_name.clone(),
            score,
            rationale,
        })
    }
}

/// Provider-independent gateway holding adapters and routing requests.
pub struct UniversalModelGateway {
    adapters: Vec<Arc<dyn InferenceAdapter>>,
    pub router: IntelligentInferenceRouter,
}

impl std::fmt::Debug for UniversalModelGateway {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<String> = self.adapters.iter().map(|a| a.descriptor().id).collect();
        f.debug_struct("UniversalModelGateway")
            .field("adapters", &names)
            .finish()
    }
}

impl UniversalModelGateway {
    pub fn new(adapters: Vec<Arc<dyn InferenceAdapter>>) -> Self {
        Self {
            adapters,
            router: IntelligentInferenceRouter::default(),
        }
    }

    pub fn unload(&mut self, id: &str) {
        self.adapters.retain(|a| a.descriptor().id != id);
    }

    pub fn select_file_model(&mut self, adapter: Arc<dyn InferenceAdapter>) {
        self.unload(&adapter.descriptor().id);
        self.adapters.push(adapter);
    }

    pub fn upsert_adapter(&mut self, adapter: Arc<dyn InferenceAdapter>) {
        self.unload(&adapter.descriptor().id);
        self.adapters.push(adapter);
    }

    pub fn set_pocket_model(&mut self, adapter: PocketNpuAdapter) {
        self.adapters.retain(|a| a.descriptor().id != "pocketnpu");
        self.adapters.push(Arc::new(adapter));
    }

    pub fn set_local_model(&mut self, adapter: OllamaAdapter) {
        self.adapters
            .retain(|a| a.descriptor().id != "ollama-local");
        self.adapters.push(Arc::new(adapter));
    }

    /// Creates a lightweight shared clone of the gateway's adapter handles for concurrent worker tasks.
    pub fn clone_shared(&self) -> Self {
        Self::new(self.adapters.clone())
    }

    pub fn list_providers(&self) -> Vec<ProviderDescriptor> {
        self.adapters.iter().map(|a| a.descriptor()).collect()
    }

    pub fn route(&self, ctx: &RoutingContext) -> Result<RoutingDecision> {
        let descriptors = self.list_providers();
        self.router.route(&descriptors, ctx)
    }

    pub async fn infer_routed(
        &self,
        ctx: &RoutingContext,
        req: &InferenceRequest,
    ) -> Result<(RoutingDecision, InferenceResponse)> {
        self.infer_routed_shared(ctx, req).await
    }

    /// Concurrent shared-reference routed inference safe for parallel worker execution.
    pub async fn infer_routed_shared(
        &self,
        ctx: &RoutingContext,
        req: &InferenceRequest,
    ) -> Result<(RoutingDecision, InferenceResponse)> {
        let decision = self.route(ctx)?;
        let adapter = self
            .adapters
            .iter()
            .find(|a| a.descriptor().id == decision.selected_provider_id)
            .ok_or_else(|| {
                WarkamError::NotFound(format!("provider {}", decision.selected_provider_id))
            })?;
        let descriptor = adapter.descriptor();
        if !descriptor.local {
            // Conservative byte-based estimate with a minimum charge of one block.
            // Provider rates are estimates, not a billing guarantee.
            let bytes = req.prompt.len()
                + req.system_prefix.as_ref().map_or(0, String::len)
                + req.messages.iter().map(|m| m.content.len()).sum::<usize>();
            let blocks = (bytes + req.max_tokens as usize).div_ceil(1000).max(1);
            let estimate = blocks as f64 * descriptor.cost_per_1k_tokens_usd;
            if !estimate.is_finite() || estimate > ctx.cost_limit_usd {
                return Err(WarkamError::BudgetExhausted(
                    "Remote estimate exceeds the remaining task budget".into(),
                ));
            }
        }
        if !req.generation.images().is_empty() {
            let desc = adapter.descriptor();
            let allowed = decision.selected_provider_id == "ollama-local"
                || desc
                    .supported_capabilities
                    .contains(&ModelCapabilityKind::Vision);
            if !allowed {
                return Err(WarkamError::Validation(
                    "Select a local Ollama vision model or llama.cpp with llama-mtmd-cli and mmproj for images.".into(),
                ));
            }
        }
        match adapter.infer(req).await {
            Ok(resp) => {
                self.router
                    .record_outcome(&decision.selected_provider_id, true);
                Ok((decision, resp))
            }
            Err(err) => {
                self.router
                    .record_outcome(&decision.selected_provider_id, false);
                Err(err)
            }
        }
    }
}

/// Pluggable registry building `UniversalModelGateway` without hardcoding adapters inside kernel init.
#[derive(Default)]
pub struct ProviderRegistry {
    custom_adapters: Vec<Arc<dyn InferenceAdapter>>,
}

impl std::fmt::Debug for ProviderRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderRegistry")
            .field("custom_count", &self.custom_adapters.len())
            .finish()
    }
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, adapter: Arc<dyn InferenceAdapter>) {
        self.custom_adapters.push(adapter);
    }

    /// Probes local adapters and assembles the gateway while honoring `disabled_providers`.
    pub async fn build_gateway(self, config: &WarkamConfig) -> UniversalModelGateway {
        let mut ollama = OllamaAdapter::new(
            config.ollama_endpoint.clone(),
            config.ollama_model.clone().unwrap_or_default(),
            config.offline_only,
        );
        let _pulled_models = ollama.probe().await;

        let mut pocketnpu = PocketNpuAdapter::new(
            config.pocketnpu_endpoint.clone(),
            config.pocketnpu_binary.clone(),
            config.pocketnpu_model.clone(),
            config.offline_only,
        );
        let _pocketnpu_ready = pocketnpu.probe().await;

        let openai_ep = config.openai_compat_endpoint.clone().unwrap_or_default();
        let openai_model = config
            .openai_compat_model
            .clone()
            .unwrap_or_else(|| "unconfigured".into());

        let builtins: Vec<Arc<dyn InferenceAdapter>> = vec![
            Arc::new(DeterministicEngine),
            Arc::new(ollama),
            Arc::new(OpenAiCompatAdapter::new(
                openai_ep,
                openai_model,
                Some("WARKAM_OPENAI_API_KEY".into()),
                config.offline_only,
            )),
            Arc::new(pocketnpu),
            Arc::new(LlamaCppNativeAdapter),
            Arc::new(MlcLlmAdapter),
            Arc::new(DistributedNodeAdapter::default()),
        ];

        let mut adapters = Vec::new();
        for adapter in builtins.into_iter().chain(self.custom_adapters) {
            let desc = adapter.descriptor();
            // Deterministic local engine stays available as offline safety fallback unless shadowed intentionally.
            let is_disabled = desc.id != "deterministic-local"
                && config.disabled_providers.iter().any(|d| d == &desc.id);
            if !is_disabled {
                adapters.push(adapter);
            }
        }
        UniversalModelGateway::new(adapters)
    }
}

/// Shared contract check ensuring any `InferenceAdapter` provides valid metadata and consistent bounds.
pub fn verify_adapter_descriptor(desc: &ProviderDescriptor) -> Result<()> {
    if desc.id.trim().is_empty() || desc.display_name.trim().is_empty() {
        return Err(WarkamError::Validation(
            "InferenceAdapter descriptor requires non-empty id and display_name".into(),
        ));
    }
    if desc.cost_per_1k_tokens_usd < 0.0 || !(0.0..=1.0).contains(&desc.relative_accuracy) {
        return Err(WarkamError::Validation(format!(
            "InferenceAdapter '{}' reported out-of-range cost or relative_accuracy",
            desc.id
        )));
    }
    if desc.supported_capabilities.is_empty() {
        return Err(WarkamError::Validation(format!(
            "InferenceAdapter '{}' must declare at least one ModelCapabilityKind",
            desc.id
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn router_prefers_deterministic_for_low_tier_and_neural_for_small_local() {
        let det = ProviderDescriptor {
            id: "deterministic-local".into(),
            display_name: "Det".into(),
            status: ImplementationStatus::Tested,
            local: true,
            requires_network: false,
            privacy_preserving: true,
            cost_per_1k_tokens_usd: 0.0,
            estimated_vram_mb: 0,
            estimated_latency_ms: 2,
            relative_accuracy: 0.65,
            energy_score: 1.0,
            supported_capabilities: vec![
                ModelCapabilityKind::Deterministic,
                ModelCapabilityKind::Language,
            ],
            model_name: "det".into(),
            available: true,
            notes: "".into(),
        };
        let ollama = ProviderDescriptor {
            id: "ollama-local".into(),
            display_name: "Ollama".into(),
            status: ImplementationStatus::Functional,
            local: true,
            requires_network: false,
            privacy_preserving: true,
            cost_per_1k_tokens_usd: 0.0,
            estimated_vram_mb: 2048,
            estimated_latency_ms: 800,
            relative_accuracy: 0.82,
            energy_score: 0.72,
            supported_capabilities: vec![
                ModelCapabilityKind::Language,
                ModelCapabilityKind::Reasoning,
            ],
            model_name: "qwen2.5:1.5b".into(),
            available: true,
            notes: "".into(),
        };
        let router = IntelligentInferenceRouter::default();
        let d_ctx = RoutingContext {
            preferred_tier: ModelTier::Deterministic,
            require_local_only: true,
            require_privacy: true,
            cost_limit_usd: 0.0,
            available_vram_mb: Some(5000),
            preferred_provider: None,
            required_capability: ModelCapabilityKind::Language,
            agent_role: Some(AgentRole::Worker),
            capability_tier_override: None,
        };
        assert_eq!(
            router
                .route(&[det.clone(), ollama.clone()], &d_ctx)
                .map(|d| d.selected_provider_id)
                .ok()
                .as_deref(),
            Some("deterministic-local")
        );
        let selected_provider_ctx = RoutingContext {
            preferred_provider: Some("ollama-local".into()),
            ..d_ctx.clone()
        };
        assert_eq!(
            router
                .route(&[det.clone(), ollama.clone()], &selected_provider_ctx)
                .map(|decision| decision.selected_provider_id)
                .ok()
                .as_deref(),
            Some("ollama-local")
        );
        let mut remote = ollama.clone();
        remote.local = false;
        remote.id = "cloud:test".into();
        remote.cost_per_1k_tokens_usd = 0.002;
        let mut ctx = RoutingContext {
            require_local_only: false,
            require_privacy: false,
            preferred_provider: Some(remote.id.clone()),
            ..d_ctx.clone()
        };
        let providers = &[remote];
        for invalid in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            ctx.cost_limit_usd = invalid;
            assert!(router.route(providers, &ctx).is_err());
        }
        ctx.cost_limit_usd = 0.01;
        assert!(router.route(providers, &ctx).is_ok());
        ctx.preferred_provider = Some("ollama-local".into());
        assert!(router.route(providers, &ctx).is_err());
        let n_ctx = RoutingContext {
            preferred_tier: ModelTier::SmallLocal,
            ..d_ctx
        };
        assert_eq!(
            router
                .route(&[det, ollama], &n_ctx)
                .map(|d| d.selected_provider_id)
                .ok()
                .as_deref(),
            Some("ollama-local")
        );
    }
}
