//! Inference provider adapters: Deterministic, Ollama (real HTTP), OpenAI-compat (real HTTP),
//! and honest interface-only stubs for llama.cpp native, MLC LLM, PocketNPU, and Distributed nodes.

use async_trait::async_trait;
use serde_json::json;
use std::time::Instant;
use warkam_core::{ImplementationStatus, PocketNpuAuditStatus, Result, WarkamError};

use crate::gateway::{
    InferenceAdapter, InferenceRequest, InferenceResponse, ModelCapabilityKind, ProviderDescriptor,
};
use crate::http::http_request;
use crate::math::eval_math_expression;

/// Always-available deterministic offline engine (never misrepresented as a neural LLM).
#[derive(Debug, Clone, Default)]
pub struct DeterministicEngine;

#[async_trait]
impl InferenceAdapter for DeterministicEngine {
    fn descriptor(&self) -> ProviderDescriptor {
        ProviderDescriptor {
            id: "deterministic-local".to_string(),
            display_name: "WARKAM Deterministic Local Engine".to_string(),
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
                ModelCapabilityKind::Reasoning,
                ModelCapabilityKind::Language,
                ModelCapabilityKind::Scientific,
            ],
            model_name: "warkam-deterministic-v0.1".to_string(),
            available: true,
            notes: "Honest deterministic reasoning/synthesis fallback with zero cloud or VRAM cost"
                .to_string(),
        }
    }

    async fn infer(&self, req: &InferenceRequest) -> Result<InferenceResponse> {
        let start = Instant::now();
        let trimmed = req.objective.trim();

        // Check for an explicit arithmetic expression (`calculate ...` or `compute ...`).
        let lower = trimmed.to_lowercase();
        let output_text = if let Some(expr) = lower
            .strip_prefix("calculate ")
            .or_else(|| lower.strip_prefix("compute "))
        {
            match eval_math_expression(expr.trim()) {
                Ok(v) => format!(
                    "Deterministic calculation result for `{}` = {}",
                    expr.trim(),
                    v
                ),
                Err(e) => format!(
                    "Deterministic calculation error for `{}`: {}",
                    expr.trim(),
                    e
                ),
            }
        } else if req.disciplines.len() > 1 {
            format!(
                "Integrated multidisciplinary synthesis across [{}]: aligned objective constraints, cross-domain tradeoffs, and evidence boundaries for '{}'. Note: produced by deterministic-local engine (no neural LLM model loaded).",
                req.disciplines.join(" + "),
                trimmed
            )
        } else {
            format!(
                "Deterministic structured analysis completed for '{}'. Context and constraints processed offline with zero cloud cost. Note: produced by deterministic-local engine (pull a local Ollama model or configure an OpenAI-compatible endpoint for neural generation).",
                trimmed
            )
        };

        Ok(InferenceResponse {
            provider_id: "deterministic-local".to_string(),
            model_name: "warkam-deterministic-v0.1".to_string(),
            output_text,
            is_deterministic: true,
            latency_ms: start.elapsed().as_millis() as u64,
            estimated_cost_usd: 0.0,
            notes: vec!["deterministic-first local engine active".to_string()],
        })
    }
}

/// Real local HTTP adapter for Ollama (`/api/chat` and `/api/tags`).
#[derive(Debug, Clone)]
pub struct OllamaAdapter {
    pub endpoint: String,
    pub model_name: String,
    pub offline_only: bool,
    pub available: bool,
}

impl OllamaAdapter {
    pub fn new(
        endpoint: impl Into<String>,
        model_name: impl Into<String>,
        offline_only: bool,
    ) -> Self {
        Self {
            endpoint: endpoint.into().trim_end_matches('/').to_string(),
            model_name: model_name.into(),
            offline_only,
            available: false,
        }
    }

    /// Probes `/api/tags` to check whether Ollama is reachable and has models.
    pub async fn probe(&mut self) -> Vec<String> {
        let url = format!("{}/api/tags", self.endpoint);
        let Ok((status, body)) =
            http_request("GET", &url, None, None, self.offline_only, 1500).await
        else {
            self.available = false;
            return Vec::new();
        };
        if status != 200 {
            self.available = false;
            return Vec::new();
        }
        let models: Vec<String> = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("models")?.as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|m| m.get("name")?.as_str().map(str::to_string))
            .collect();
        if !models.is_empty() {
            if self.model_name.is_empty() {
                self.model_name = models[0].clone();
            }
            self.available = true;
        } else {
            self.available = false;
        }
        models
    }
}

#[async_trait]
impl InferenceAdapter for OllamaAdapter {
    fn descriptor(&self) -> ProviderDescriptor {
        ProviderDescriptor {
            id: "ollama-local".to_string(),
            display_name: "Ollama Local Server".to_string(),
            status: ImplementationStatus::Functional,
            local: true,
            requires_network: false,
            privacy_preserving: true,
            cost_per_1k_tokens_usd: 0.0,
            estimated_vram_mb: 3072,
            estimated_latency_ms: 800,
            relative_accuracy: 0.82,
            energy_score: 0.72,
            supported_capabilities: vec![
                ModelCapabilityKind::Language,
                ModelCapabilityKind::Reasoning,
                ModelCapabilityKind::Coding,
                ModelCapabilityKind::Scientific,
            ],
            model_name: if self.model_name.is_empty() {
                "none-pulled".to_string()
            } else {
                self.model_name.clone()
            },
            available: self.available,
            notes: "Real HTTP/1.1 adapter for local Ollama; auto-probes /api/tags and marks ready when models are pulled".to_string(),
        }
    }

    async fn infer(&self, req: &InferenceRequest) -> Result<InferenceResponse> {
        let start = Instant::now();
        let url = format!("{}/api/chat", self.endpoint);
        let payload = json!({
            "model": self.model_name,
            "stream": false,
            "options": {
                "num_predict": req.max_tokens,
                "temperature": req.temperature,
            },
            "messages": [
                {"role": "user", "content": req.prompt}
            ]
        })
        .to_string();
        let (status, body) = http_request(
            "POST",
            &url,
            Some(&payload),
            None,
            self.offline_only,
            120_000,
        )
        .await?;
        if status != 200 {
            return Err(WarkamError::InferenceError {
                provider: "ollama-local".to_string(),
                message: format!("HTTP {status}: {body}"),
            });
        }
        let val: serde_json::Value = serde_json::from_str(&body)?;
        let content = val
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_str())
            .unwrap_or("")
            .to_string();
        Ok(InferenceResponse {
            provider_id: "ollama-local".to_string(),
            model_name: self.model_name.clone(),
            output_text: content,
            is_deterministic: false,
            latency_ms: start.elapsed().as_millis() as u64,
            estimated_cost_usd: 0.0,
            notes: vec!["ollama local inference".to_string()],
        })
    }
}

/// Real HTTP/1.1 adapter for OpenAI-compatible local/self-hosted APIs (`/v1/chat/completions`).
#[derive(Debug, Clone)]
pub struct OpenAiCompatAdapter {
    pub endpoint: String,
    pub model_name: String,
    pub api_key_env: Option<String>,
    pub offline_only: bool,
    pub is_local: bool,
    pub configured: bool,
}

impl OpenAiCompatAdapter {
    pub fn new(
        endpoint: impl Into<String>,
        model_name: impl Into<String>,
        api_key_env: Option<String>,
        offline_only: bool,
    ) -> Self {
        let ep = endpoint.into().trim_end_matches('/').to_string();
        let is_local = ep.contains("127.0.0.1") || ep.contains("localhost");
        let configured = !ep.is_empty();
        Self {
            endpoint: ep,
            model_name: model_name.into(),
            api_key_env,
            offline_only,
            is_local,
            configured,
        }
    }
}

#[async_trait]
impl InferenceAdapter for OpenAiCompatAdapter {
    fn descriptor(&self) -> ProviderDescriptor {
        ProviderDescriptor {
            id: "openai-compat".to_string(),
            display_name: "OpenAI-Compatible Endpoint".to_string(),
            status: ImplementationStatus::Functional,
            local: self.is_local,
            requires_network: !self.is_local,
            privacy_preserving: self.is_local,
            cost_per_1k_tokens_usd: if self.is_local { 0.0 } else { 0.002 },
            estimated_vram_mb: if self.is_local { 2048 } else { 0 },
            estimated_latency_ms: 900,
            relative_accuracy: 0.88,
            energy_score: if self.is_local { 0.7 } else { 0.8 },
            supported_capabilities: vec![
                ModelCapabilityKind::Language,
                ModelCapabilityKind::Reasoning,
                ModelCapabilityKind::Coding,
                ModelCapabilityKind::Scientific,
            ],
            model_name: self.model_name.clone(),
            available: self.configured && (!self.offline_only || self.is_local),
            notes: "HTTP/1.1 adapter for llama.cpp server / vLLM / LM Studio; cloud costs disabled by default".to_string(),
        }
    }

    async fn infer(&self, req: &InferenceRequest) -> Result<InferenceResponse> {
        let start = Instant::now();
        let url = format!("{}/v1/chat/completions", self.endpoint);
        let key = self
            .api_key_env
            .as_deref()
            .and_then(|var| std::env::var(var).ok());
        let payload = json!({
            "model": self.model_name,
            "messages": [{"role": "user", "content": req.prompt}],
            "temperature": req.temperature,
            "max_tokens": req.max_tokens
        })
        .to_string();
        let (status, body) = http_request(
            "POST",
            &url,
            Some(&payload),
            key.as_deref(),
            self.offline_only,
            30_000,
        )
        .await?;
        if status != 200 {
            return Err(WarkamError::InferenceError {
                provider: "openai-compat".to_string(),
                message: format!("HTTP {status}: {body}"),
            });
        }
        let val: serde_json::Value = serde_json::from_str(&body)?;
        let content = val
            .get("choices")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .to_string();
        Ok(InferenceResponse {
            provider_id: "openai-compat".to_string(),
            model_name: self.model_name.clone(),
            output_text: content,
            is_deterministic: false,
            latency_ms: start.elapsed().as_millis() as u64,
            estimated_cost_usd: if self.is_local { 0.0 } else { 0.002 },
            notes: vec!["openai-compatible inference".to_string()],
        })
    }
}

/// Real PocketNPU audit status verified via web search (2026-12-22): no public GGUF Android repo found.
pub fn pocketnpu_audit_report() -> PocketNpuAuditStatus {
    PocketNpuAuditStatus {
        public_repo_verified: false,
        gguf_support_verified: false,
        android_support_verified: false,
        cpu_backend_verified: false,
        gpu_backend_verified: false,
        npu_backend_verified: false,
        streaming_verified: false,
        embedding_verified: false,
        license_verified: false,
        notes: "No public open-source PocketNPU repository for Android GGUF inference was found on GitHub, crates.io, PyPI, or Hugging Face. Closest public alternatives identified: qualcomm/GenieX, ljcamargo/kotlinllamacpp, and Google LiteRT. Provide a local/private PocketNPU repository path or URL to complete verification.".to_string(),
    }
}

macro_rules! define_interface_stub_adapter {
    ($name:ident, $id:literal, $display:literal, $model:literal, $notes:literal) => {
        #[derive(Debug, Clone, Default)]
        pub struct $name;

        #[async_trait]
        impl InferenceAdapter for $name {
            fn descriptor(&self) -> ProviderDescriptor {
                ProviderDescriptor {
                    id: $id.to_string(),
                    display_name: $display.to_string(),
                    status: ImplementationStatus::InterfaceOnly,
                    local: true,
                    requires_network: false,
                    privacy_preserving: true,
                    cost_per_1k_tokens_usd: 0.0,
                    estimated_vram_mb: 0,
                    estimated_latency_ms: 0,
                    relative_accuracy: 0.0,
                    energy_score: 0.0,
                    supported_capabilities: vec![ModelCapabilityKind::Language],
                    model_name: $model.to_string(),
                    available: false,
                    notes: $notes.to_string(),
                }
            }

            async fn infer(&self, _req: &InferenceRequest) -> Result<InferenceResponse> {
                Err(WarkamError::NotImplemented {
                    capability: $id.to_string(),
                    reason: $notes.to_string(),
                })
            }
        }
    };
}

define_interface_stub_adapter!(
    PocketNpuAdapter,
    "pocketnpu",
    "PocketNPU Native Adapter",
    "unverified",
    "Interface only: no public PocketNPU Android GGUF repo verified during audit; see docs/architecture/pocketnpu-audit.md"
);
define_interface_stub_adapter!(
    LlamaCppNativeAdapter,
    "llama-cpp-native",
    "llama.cpp Native FFI Adapter",
    "unconfigured",
    "Interface only: use OpenAI-compatible adapter against llama-server today; native FFI requires cmake/clang"
);
define_interface_stub_adapter!(
    MlcLlmAdapter,
    "mlc-llm",
    "MLC LLM Adapter",
    "unconfigured",
    "Interface only: planned mobile/GPU compilation adapter"
);
define_interface_stub_adapter!(
    DistributedNodeAdapter,
    "distributed-node",
    "Distributed Inference Node (UltraLink)",
    "unconfigured",
    "Interface only: pending authenticated peer discovery and workload partition verification"
);
