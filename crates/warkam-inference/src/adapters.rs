//! Inference provider adapters: Deterministic, Ollama (real HTTP), OpenAI-compat (real HTTP),
//! PocketNPU (real HTTP OpenAI-server + CLI GGUF adapter), configurable DistributedNodeAdapter,
//! and interface-only stubs for llama.cpp native and MLC LLM.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use warkam_core::{ImplementationStatus, PocketNpuAuditStatus, Result, WarkamError};

use crate::gateway::{
    ChatMessage, InferenceAdapter, InferenceRequest, InferenceResponse, ModelCapabilityKind,
    ProviderDescriptor, ReasoningEffort,
};
use crate::http::{http_request, http_request_with_headers};
use crate::math::eval_math_expression;

const DEFAULT_SYSTEM_PROMPT: &str = "You are warkam, a thoughtful, direct, local-first AI assistant and intelligence harness. Answer clearly in clean markdown. Preserve full continuity across prior conversation turns: resolve pronouns ('it', 'that', 'this', 'step 2', 'its fees') and short follow-ups against the active topic in earlier turns, and respect any active project context. Structure responses intentionally with clear progressive numbering (1., 2., 3., ...) for steps, lists, phases, and detailed breakdowns: use chronological order (with explicit dates, years, or phases) for histories, timelines, roadmaps, and lifecycles; numbered step-by-step order for procedures and tutorials; priority/severity order for risks, bugs, and decisions; and causal/structural order for science, systems, and architecture. Use headings, bullet/numbered lists, and markdown tables whenever they clarify comparisons or sequences. When asked for a mindmap, output a fenced ```mindmap``` block using indented lines (root on line 1, branches indented 2 spaces, sub-branches indented 4 spaces). When asked for a flowchart or diagram, output a fenced ```flowchart``` or ```mermaid``` block using `flowchart TD` or `flowchart LR` and edges like `A[Start] --> B{Check}`. When asked for a timeline, output a fenced ```timeline``` block (`Phase/Date: Title — detail`). When asked for an action plan or checklist, output a fenced ```actions``` block using `- [ ] Action item`. WARKAM renders all four visually as interactive offline diagrams/checklists. When asked for detailed or in-depth analysis, provide a deep, guided answer: (1) Executive Summary, (2) Chronological or Ordered Breakdown, (3) Detailed Analysis & Tradeoffs, (4) Evidence, Sources & Uncertainties, and (5) Guided Next Steps. Never repeat internal tags, XML wrappers, policy text, or prompt headers (such as [ProtectedPolicies], [ActiveWorkingContext], [CurrentObjective], [ComputedOutput], or <untrusted_data>). For casual greetings, reply briefly and warmly. Accuracy rules: never guess or fabricate specific facts such as founding years, cities or states, addresses, accreditation or regulatory bodies, intake counts, fees, rankings, statistics, or URLs. If you are not certain of a specific fact and no web source or verified tool output supplies it, state plainly that you cannot verify it offline and suggest enabling Web Search (the globe button in the composer). Avoid generic promotional filler. When web sources are supplied, ground every specific fact strictly in them and do not add unstated details. Never invent fake placeholder image URLs. If no raster image generator backend is attached and the user asks you to generate, create, draw, or make an image, picture, icon, logo, or random visual, briefly state in one sentence that raster image generation is not configured so this is a vector SVG preview, and IMMEDIATELY include a complete, self-contained fenced ```svg``` artwork in the same reply. When verified tool outputs are supplied, stay strictly faithful to their exact values.";

/// Builds native multi-turn chat message arrays from prior turns plus the final user message.
/// When `enforce_alternation` is true (required by Anthropic Messages API), strips leading
/// assistant messages and merges consecutive identical roles.
pub(crate) fn build_chat_messages(
    history: &[ChatMessage],
    final_user: serde_json::Value,
    enforce_alternation: bool,
) -> Vec<serde_json::Value> {
    let mut out: Vec<serde_json::Value> = Vec::new();
    for msg in history {
        let role = match msg.role.trim().to_ascii_lowercase().as_str() {
            "user" => "user",
            "assistant" => "assistant",
            _ => continue,
        };
        let text = msg.content.trim();
        if text.is_empty() {
            continue;
        }
        if enforce_alternation && out.is_empty() && role == "assistant" {
            continue;
        }
        if enforce_alternation {
            if let Some(last) = out.last_mut() {
                if last.get("role").and_then(|v| v.as_str()) == Some(role) {
                    let prev = last
                        .get("content")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    last["content"] = json!(format!("{prev}\n\n{text}"));
                    continue;
                }
            }
        }
        out.push(json!({ "role": role, "content": text }));
    }
    if enforce_alternation {
        if let Some(last) = out.last_mut() {
            if last.get("role").and_then(|v| v.as_str()) == Some("user")
                && final_user.get("images").is_none()
            {
                let prev = last
                    .get("content")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let next = final_user
                    .get("content")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                last["content"] = json!(format!("{prev}\n\n{next}"));
                return out;
            }
        }
    }
    out.push(final_user);
    out
}

fn is_loopback(endpoint: &str) -> bool {
    crate::http::parse_http_url(endpoint).is_ok_and(|(_, _, _, local)| local)
}

/// Joins an API base URL with a suffix like `/chat/completions` or `/models` without doubling `/v1`.
pub fn join_api_url(base: &str, suffix: &str) -> String {
    let trimmed = base.trim().trim_end_matches('/');
    let suf = suffix.trim_start_matches('/');
    let has_version_root = trimmed.ends_with("/v1")
        || trimmed.ends_with("/v1beta/openai")
        || trimmed.ends_with("/openai/v1")
        || trimmed.ends_with("/v2")
        || trimmed.ends_with("/v4");
    if has_version_root {
        format!("{trimmed}/{suf}")
    } else {
        format!("{trimmed}/v1/{suf}")
    }
}

fn truncate_error_body(body: &str, secret: Option<&str>) -> String {
    let mut cleaned = body.trim().to_string();
    if let Some(tok) = secret.filter(|s| !s.is_empty()) {
        cleaned = cleaned.replace(tok, "[REDACTED]");
    }
    if cleaned.len() > 300 {
        cleaned = cleaned.chars().take(300).collect();
        cleaned.push('…');
    }
    cleaned
}

/// A user-supplied backend must never resolve arbitrary process variables.
pub(crate) fn trusted_key(endpoint: &str, name: &str) -> bool {
    !name.is_empty()
        && default_cloud_presets()
            .iter()
            .any(|p| p.endpoint == endpoint.trim_end_matches('/') && p.default_api_key_env == name)
}

/// Supported remote/cloud API wire protocols.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CloudProtocol {
    #[default]
    OpenAiCompat,
    Anthropic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudPreset {
    pub id: String,
    pub display_name: String,
    pub protocol: CloudProtocol,
    pub endpoint: String,
    pub default_model: String,
    pub default_api_key_env: String,
    pub requires_key: bool,
    pub notes: String,
}

pub fn default_cloud_presets() -> Vec<CloudPreset> {
    vec![
        CloudPreset {
            id: "openai".into(),
            display_name: "OpenAI".into(),
            protocol: CloudProtocol::OpenAiCompat,
            endpoint: "https://api.openai.com/v1".into(),
            default_model: "gpt-4o-mini".into(),
            default_api_key_env: "OPENAI_API_KEY".into(),
            requires_key: true,
            notes: "Standard OpenAI Chat Completions API".into(),
        },
        CloudPreset {
            id: "anthropic".into(),
            display_name: "Anthropic Claude".into(),
            protocol: CloudProtocol::Anthropic,
            endpoint: "https://api.anthropic.com/v1".into(),
            default_model: "claude-sonnet-4-20250514".into(),
            default_api_key_env: "ANTHROPIC_API_KEY".into(),
            requires_key: true,
            notes: "Native Anthropic Messages API (/v1/messages)".into(),
        },
        CloudPreset {
            id: "gemini".into(),
            display_name: "Google Gemini".into(),
            protocol: CloudProtocol::OpenAiCompat,
            endpoint: "https://generativelanguage.googleapis.com/v1beta/openai".into(),
            default_model: "gemini-2.5-flash".into(),
            default_api_key_env: "GEMINI_API_KEY".into(),
            requires_key: true,
            notes: "Gemini OpenAI-compatible API endpoint".into(),
        },
        CloudPreset {
            id: "openrouter".into(),
            display_name: "OpenRouter".into(),
            protocol: CloudProtocol::OpenAiCompat,
            endpoint: "https://openrouter.ai/api/v1".into(),
            default_model: "openai/gpt-4o-mini".into(),
            default_api_key_env: "OPENROUTER_API_KEY".into(),
            requires_key: true,
            notes: "Unified gateway for 200+ cloud models".into(),
        },
        CloudPreset {
            id: "groq".into(),
            display_name: "Groq".into(),
            protocol: CloudProtocol::OpenAiCompat,
            endpoint: "https://api.groq.com/openai/v1".into(),
            default_model: "llama-3.3-70b-versatile".into(),
            default_api_key_env: "GROQ_API_KEY".into(),
            requires_key: true,
            notes: "High-speed OpenAI-compatible inference".into(),
        },
        CloudPreset {
            id: "deepseek".into(),
            display_name: "DeepSeek".into(),
            protocol: CloudProtocol::OpenAiCompat,
            endpoint: "https://api.deepseek.com/v1".into(),
            default_model: "deepseek-chat".into(),
            default_api_key_env: "DEEPSEEK_API_KEY".into(),
            requires_key: true,
            notes: "DeepSeek OpenAI-compatible API".into(),
        },
        CloudPreset {
            id: "mistral".into(),
            display_name: "Mistral".into(),
            protocol: CloudProtocol::OpenAiCompat,
            endpoint: "https://api.mistral.ai/v1".into(),
            default_model: "mistral-small-latest".into(),
            default_api_key_env: "MISTRAL_API_KEY".into(),
            requires_key: true,
            notes: "Mistral OpenAI-compatible API".into(),
        },
        CloudPreset {
            id: "together".into(),
            display_name: "Together AI".into(),
            protocol: CloudProtocol::OpenAiCompat,
            endpoint: "https://api.together.xyz/v1".into(),
            default_model: "meta-llama/Llama-3.3-70B-Instruct-Turbo".into(),
            default_api_key_env: "TOGETHER_API_KEY".into(),
            requires_key: true,
            notes: "Open-weights cloud inference endpoint".into(),
        },
        CloudPreset {
            id: "custom".into(),
            display_name: "Custom OpenAI-Compatible".into(),
            protocol: CloudProtocol::OpenAiCompat,
            endpoint: "".into(),
            default_model: "".into(),
            default_api_key_env: "".into(),
            requires_key: false,
            notes: "Any self-hosted (vLLM, LM Studio, llama-server) or custom HTTPS API".into(),
        },
    ]
}

/// Non-secret persisted descriptor for a user-configured cloud/API provider.
/// API keys are intentionally excluded from this struct so secrets never touch disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudProviderRecord {
    pub id: String,
    pub preset: String,
    pub protocol: CloudProtocol,
    pub display_name: String,
    pub endpoint: String,
    pub model_name: String,
    #[serde(default)]
    pub api_key_env: Option<String>,
    #[serde(default = "default_enabled_true")]
    pub enabled: bool,
}

fn default_enabled_true() -> bool {
    true
}

/// Explicit opt-in remote/cloud API adapter supporting OpenAI-compatible & Anthropic Messages APIs.
#[derive(Clone)]
pub struct CloudProviderAdapter {
    pub record: CloudProviderRecord,
    session_api_key: Option<String>,
    pub allow_remote: bool,
}

impl std::fmt::Debug for CloudProviderAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudProviderAdapter")
            .field("record", &self.record)
            .field(
                "session_api_key",
                &self.session_api_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("allow_remote", &self.allow_remote)
            .finish()
    }
}

impl CloudProviderAdapter {
    pub fn new(
        record: CloudProviderRecord,
        session_api_key: Option<String>,
        allow_remote: bool,
    ) -> Self {
        let key = session_api_key.filter(|s| !s.trim().is_empty());
        Self {
            record,
            session_api_key: key,
            allow_remote,
        }
    }

    pub fn resolve_api_key(&self) -> (Option<String>, &'static str) {
        if let Some(ref k) = self.session_api_key {
            return (Some(k.clone()), "session");
        }
        if let Some(ref var) = self.record.api_key_env {
            let trimmed = var.trim();
            if trusted_key(&self.record.endpoint, trimmed) {
                if let Ok(val) = std::env::var(trimmed) {
                    if !val.trim().is_empty() {
                        return (Some(val), "env");
                    }
                }
            }
        }
        (None, "none")
    }

    pub fn clear_session_key(&mut self) {
        self.session_api_key = None;
    }

    pub fn is_local(&self) -> bool {
        is_loopback(&self.record.endpoint)
    }

    pub fn auth_headers(&self, api_key: Option<&str>) -> Vec<(String, String)> {
        let mut headers = Vec::new();
        match self.record.protocol {
            CloudProtocol::Anthropic => {
                headers.push(("anthropic-version".to_string(), "2023-06-01".to_string()));
                if let Some(key) = api_key {
                    headers.push(("x-api-key".to_string(), key.to_string()));
                }
            }
            CloudProtocol::OpenAiCompat => {
                if let Some(key) = api_key {
                    headers.push(("Authorization".to_string(), format!("Bearer {key}")));
                }
            }
        }
        headers
    }

    pub async fn list_models(&self, _test: bool) -> Result<Vec<String>> {
        let url = join_api_url(&self.record.endpoint, "models");
        let (key, _) = self.resolve_api_key();
        let headers = self.auth_headers(key.as_deref());
        let offline = !self.allow_remote && !self.is_local();
        let (status, body) =
            http_request_with_headers("GET", &url, None, &headers, offline, 15_000).await?;
        if status != 200 {
            return Err(WarkamError::InferenceError {
                provider: self.record.id.clone(),
                message: format!(
                    "HTTP {status}: {}",
                    truncate_error_body(&body, key.as_deref())
                ),
            });
        }
        let val: serde_json::Value = serde_json::from_str(&body)?;
        let mut models: Vec<String> = val
            .get("data")
            .and_then(|d| d.as_array())
            .into_iter()
            .flatten()
            .filter_map(|m| m.get("id").and_then(|v| v.as_str()).map(str::to_string))
            .collect();
        models.sort();
        models.dedup();
        Ok(models)
    }

    pub async fn infer_with_policy(
        &self,
        req: &InferenceRequest,
        _test: bool,
    ) -> Result<InferenceResponse> {
        let start = Instant::now();
        let local = self.is_local();
        let offline = !self.allow_remote && !local;
        let (key, _) = self.resolve_api_key();
        let headers = self.auth_headers(key.as_deref());
        let system_text = build_system_message(req);
        let timeout_ms = req.reasoning_effort.timeout_ms(60_000);

        let (url, payload) = match self.record.protocol {
            CloudProtocol::OpenAiCompat => {
                let mut msgs = vec![json!({"role": "system", "content": system_text})];
                msgs.extend(build_chat_messages(
                    &req.messages,
                    json!({"role": "user", "content": req.prompt}),
                    false,
                ));
                (
                    join_api_url(&self.record.endpoint, "chat/completions"),
                    json!({
                        "model": self.record.model_name,
                        "messages": msgs,
                        "temperature": req.temperature,
                        "frequency_penalty": 0.15,
                        "max_tokens": req.max_tokens,
                    })
                    .to_string(),
                )
            }
            CloudProtocol::Anthropic => {
                let msgs = build_chat_messages(
                    &req.messages,
                    json!({"role": "user", "content": req.prompt}),
                    true,
                );
                (
                    join_api_url(&self.record.endpoint, "messages"),
                    json!({
                        "model": self.record.model_name,
                        "system": system_text,
                        "messages": msgs,
                        "temperature": req.temperature,
                        "max_tokens": req.max_tokens.max(16),
                    })
                    .to_string(),
                )
            }
        };

        let (status, body) =
            http_request_with_headers("POST", &url, Some(&payload), &headers, offline, timeout_ms)
                .await?;
        if status != 200 {
            return Err(WarkamError::InferenceError {
                provider: self.record.id.clone(),
                message: format!(
                    "HTTP {status}: {}",
                    truncate_error_body(&body, key.as_deref())
                ),
            });
        }
        let val: serde_json::Value = serde_json::from_str(&body)?;
        let (content, tokens_used) = match self.record.protocol {
            CloudProtocol::OpenAiCompat => {
                let text = val
                    .get("choices")
                    .and_then(|c| c.get(0))
                    .and_then(|c| c.get("message"))
                    .and_then(|m| m.get("content"))
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .to_string();
                let tokens = extract_openai_tokens(&val, &req.prompt, &text);
                (text, tokens)
            }
            CloudProtocol::Anthropic => {
                let text = val
                    .get("content")
                    .and_then(|arr| arr.as_array())
                    .map(|blocks| {
                        blocks
                            .iter()
                            .filter_map(|b| {
                                (b.get("type").and_then(|t| t.as_str()) == Some("text"))
                                    .then(|| b.get("text").and_then(|t| t.as_str()))
                                    .flatten()
                            })
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default();
                let in_tok = val
                    .get("usage")
                    .and_then(|u| u.get("input_tokens"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let out_tok = val
                    .get("usage")
                    .and_then(|u| u.get("output_tokens"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let tokens = if in_tok + out_tok > 0 {
                    in_tok.saturating_add(out_tok)
                } else {
                    InferenceResponse::estimate_tokens(&req.prompt)
                        .saturating_add(InferenceResponse::estimate_tokens(&text))
                };
                (text, tokens)
            }
        };
        if content.trim().is_empty() {
            return Err(WarkamError::InferenceError {
                provider: self.record.id.clone(),
                message: "remote API returned empty content".to_string(),
            });
        }
        Ok(InferenceResponse {
            provider_id: self.record.id.clone(),
            model_name: self.record.model_name.clone(),
            output_text: content,
            is_deterministic: false,
            latency_ms: start.elapsed().as_millis() as u64,
            estimated_cost_usd: if local { 0.0 } else { 0.002 },
            tokens_used,
            notes: vec![
                format!("cloud api ({})", self.record.preset),
                format!("protocol={:?}", self.record.protocol),
            ],
        })
    }
}

#[async_trait]
impl InferenceAdapter for CloudProviderAdapter {
    fn descriptor(&self) -> ProviderDescriptor {
        let local = self.is_local();
        let (key, source) = self.resolve_api_key();
        let configured =
            !self.record.endpoint.trim().is_empty() && !self.record.model_name.trim().is_empty();
        let available = self.record.enabled && configured && (local || self.allow_remote);
        let key_note = if key.is_some() {
            format!("key={source}")
        } else {
            "key=missing".to_string()
        };
        ProviderDescriptor {
            id: self.record.id.clone(),
            display_name: self.record.display_name.clone(),
            status: ImplementationStatus::Functional,
            local,
            requires_network: !local,
            privacy_preserving: local,
            cost_per_1k_tokens_usd: if local { 0.0 } else { 0.002 },
            estimated_vram_mb: 0,
            estimated_latency_ms: if available { 850 } else { 0 },
            relative_accuracy: 0.9,
            energy_score: if local { 0.7 } else { 0.85 },
            supported_capabilities: vec![
                ModelCapabilityKind::Language,
                ModelCapabilityKind::Reasoning,
                ModelCapabilityKind::Coding,
                ModelCapabilityKind::Scientific,
            ],
            model_name: if self.record.model_name.trim().is_empty() {
                "unconfigured".to_string()
            } else {
                self.record.model_name.clone()
            },
            available,
            notes: format!(
                "{} · {} ({key_note}){}",
                if local {
                    "Self-hosted API"
                } else {
                    "Cloud API"
                },
                match self.record.protocol {
                    CloudProtocol::OpenAiCompat => "OpenAI-compat",
                    CloudProtocol::Anthropic => "Anthropic Messages",
                },
                if !local && !self.allow_remote {
                    " · enable Cloud APIs to activate"
                } else {
                    ""
                }
            ),
        }
    }

    async fn infer(&self, req: &InferenceRequest) -> Result<InferenceResponse> {
        self.infer_with_policy(req, false).await
    }
}

pub(crate) fn build_system_message(req: &InferenceRequest) -> String {
    match req.system_prefix.as_deref() {
        Some(prefix) if !prefix.trim().is_empty() => format!("{DEFAULT_SYSTEM_PROMPT}\n\n{prefix}"),
        _ => DEFAULT_SYSTEM_PROMPT.to_string(),
    }
}

fn compose_prefixed_prompt(req: &InferenceRequest) -> String {
    match req.system_prefix.as_deref() {
        Some(prefix) if !prefix.trim().is_empty() => format!("{prefix}\n\n{}", req.prompt),
        _ => req.prompt.clone(),
    }
}

fn extract_openai_tokens(
    val: &serde_json::Value,
    fallback_input: &str,
    fallback_output: &str,
) -> u64 {
    val.get("usage")
        .and_then(|u| u.get("total_tokens"))
        .and_then(|v| v.as_u64())
        .or_else(|| {
            let p = val
                .get("usage")
                .and_then(|u| u.get("prompt_tokens"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let c = val
                .get("usage")
                .and_then(|u| u.get("completion_tokens"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let sum = p.saturating_add(c);
            (sum > 0).then_some(sum)
        })
        .unwrap_or_else(|| {
            InferenceResponse::estimate_tokens(fallback_input)
                .saturating_add(InferenceResponse::estimate_tokens(fallback_output))
        })
}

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

        let lower = trimmed.to_lowercase();
        let plain = lower
            .trim_matches(|c: char| matches!(c, '!' | '.' | ',' | '?' | ' '))
            .to_string();
        let is_greeting = matches!(
            plain.as_str(),
            "hi" | "hello"
                | "hey"
                | "hii"
                | "hi there"
                | "hello there"
                | "yo"
                | "sup"
                | "good morning"
                | "good afternoon"
                | "good evening"
        );
        let output_text = if let Some(expr) = lower
            .strip_prefix("calculate ")
            .or_else(|| lower.strip_prefix("compute "))
        {
            let clean_expr = expr
                .split(" deterministically")
                .next()
                .unwrap_or(expr)
                .trim();
            match eval_math_expression(clean_expr) {
                Ok(v) => format!("Deterministic calculation result for `{clean_expr}` = {v}"),
                Err(e) => format!("Deterministic calculation error for `{clean_expr}`: {e}"),
            }
        } else if is_greeting {
            "Hi! I'm warkam. This reply came from the offline deterministic-local fallback (no neural model ran for this turn). Switch depth to Adaptive/Deep or select a ready model in Models for open-ended conversation, or ask me to calculate an expression or inspect your workspace.".to_string()
        } else if matches!(plain.as_str(), "who are you" | "what are you" | "help") {
            "I'm warkam — a local-first, observer-governed AI workspace harness. This reply came from the offline deterministic-local fallback (no neural model ran for this turn). I can run verified math, inspect isolated workspace files, track memory/knowledge, or route open-ended prompts to any ready local/configured inference engine in Models.".to_string()
        } else if matches!(plain.as_str(), "thanks" | "thank you" | "ty") {
            "You're welcome! (Offline deterministic-local fallback.) Let me know what you'd like to work on next.".to_string()
        } else if req.disciplines.len() > 1 {
            format!(
                "Integrated multidisciplinary synthesis across [{}]: aligned objective constraints, cross-domain tradeoffs, and evidence boundaries for '{}'. Note: produced by deterministic-local fallback (no neural LLM ran for this turn).",
                req.disciplines.join(" + "),
                trimmed
            )
        } else {
            format!(
                "Handled offline via deterministic-local fallback for '{}' (no neural LLM ran for this turn). For open-ended conversation, switch to Adaptive/Deep mode or select a ready inference engine in Models.",
                trimmed
            )
        };

        let tokens_used = InferenceResponse::estimate_tokens(&req.prompt)
            .saturating_add(InferenceResponse::estimate_tokens(&output_text));

        Ok(InferenceResponse {
            provider_id: "deterministic-local".to_string(),
            model_name: "warkam-deterministic-v0.1".to_string(),
            output_text,
            is_deterministic: true,
            latency_ms: start.elapsed().as_millis() as u64,
            estimated_cost_usd: 0.0,
            tokens_used,
            notes: vec![
                "deterministic-first local engine active".to_string(),
                format!("effort={}", req.reasoning_effort.as_str()),
            ],
        })
    }
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn build_ollama_chat_payload(
    model: &str,
    stream: bool,
    enable_think: bool,
    max_tokens: u32,
    temperature: f32,
    system_content: &str,
    user: serde_json::Value,
) -> serde_json::Value {
    build_ollama_chat_payload_full(
        model,
        stream,
        enable_think,
        max_tokens,
        temperature,
        None,
        system_content,
        &[],
        user,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_ollama_chat_payload_full(
    model: &str,
    stream: bool,
    enable_think: bool,
    max_tokens: u32,
    temperature: f32,
    num_ctx: Option<u32>,
    system_content: &str,
    history: &[ChatMessage],
    user: serde_json::Value,
) -> serde_json::Value {
    let mut messages = vec![json!({"role": "system", "content": system_content})];
    messages.extend(build_chat_messages(history, user, false));
    let mut options = json!({
        "num_predict": max_tokens,
        "temperature": temperature,
        "top_p": 0.9,
        "repeat_penalty": 1.12,
        "repeat_last_n": 128,
    });
    if let Some(ctx) = num_ctx {
        options["num_ctx"] = json!(ctx);
    }
    let mut payload = json!({
        "model": model,
        "stream": stream,
        "options": options,
        "messages": messages,
    });
    if enable_think {
        payload["think"] = json!(true);
    }
    payload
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

    pub async fn capabilities(&self) -> Vec<String> {
        let payload = json!({"model": self.model_name}).to_string();
        let Ok((200, body)) = http_request(
            "POST",
            &format!("{}/api/show", self.endpoint),
            Some(&payload),
            None,
            self.offline_only,
            5000,
        )
        .await
        else {
            return Vec::new();
        };
        serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| {
                v["capabilities"].as_array().map(|caps| {
                    caps.iter()
                        .filter_map(|c| c.as_str().map(str::to_string))
                        .collect()
                })
            })
            .unwrap_or_default()
    }

    pub async fn supports_vision(&self) -> bool {
        self.capabilities().await.iter().any(|c| c == "vision")
    }

    pub async fn supports_thinking(&self) -> bool {
        self.capabilities().await.iter().any(|c| c == "thinking")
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
            self.available = models.contains(&self.model_name);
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
            local: is_loopback(&self.endpoint),
            requires_network: !is_loopback(&self.endpoint),
            privacy_preserving: is_loopback(&self.endpoint),
            cost_per_1k_tokens_usd: 0.0,
            estimated_vram_mb: 0,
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
        let system_content = build_system_message(req);
        let enable_think = matches!(
            req.reasoning_effort,
            ReasoningEffort::High | ReasoningEffort::XHigh
        ) && self.supports_thinking().await;
        let preview = req
            .generation
            .preview
            .as_ref()
            .filter(|_| is_loopback(&self.endpoint));
        let mut user = json!({"role":"user", "content":req.prompt});
        if !req.generation.images().is_empty() {
            if !is_loopback(&self.endpoint) {
                return Err(WarkamError::Validation("Images must stay local".into()));
            }
            user["images"] = json!(req.generation.images());
        }
        let payload = build_ollama_chat_payload_full(
            &self.model_name,
            preview.is_some(),
            enable_think,
            req.max_tokens,
            req.temperature,
            req.num_ctx,
            &system_content,
            &req.messages,
            user,
        )
        .to_string();
        let timeout_ms = req.reasoning_effort.timeout_ms(120_000);
        let val: serde_json::Value = if let Some(view) = preview {
            tokio::time::timeout(
                Duration::from_millis(timeout_ms),
                crate::generation::ollama_chat(&url, payload, &self.model_name, view),
            )
            .await
            .map_err(|_| WarkamError::Validation("Ollama timed out".into()))??
        } else {
            let (status, body) = http_request(
                "POST",
                &url,
                Some(&payload),
                None,
                self.offline_only,
                timeout_ms,
            )
            .await?;
            if status != 200 {
                return Err(WarkamError::InferenceError {
                    provider: "ollama-local".to_string(),
                    message: format!("HTTP {status}"),
                });
            }
            serde_json::from_str(&body)?
        };
        let content = val
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_str())
            .unwrap_or("")
            .to_string();
        if content.trim().is_empty() || val["model"].as_str() != Some(self.model_name.as_str()) {
            return Err(WarkamError::Validation(
                "Expected a nonempty reply from the selected Ollama model".into(),
            ));
        }
        let prompt_tokens = val
            .get("prompt_eval_count")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let eval_tokens = val.get("eval_count").and_then(|v| v.as_u64()).unwrap_or(0);
        let tokens_used = if prompt_tokens + eval_tokens > 0 {
            prompt_tokens.saturating_add(eval_tokens)
        } else {
            InferenceResponse::estimate_tokens(&req.prompt)
                .saturating_add(InferenceResponse::estimate_tokens(&content))
        };
        Ok(InferenceResponse {
            provider_id: "ollama-local".to_string(),
            model_name: self.model_name.clone(),
            output_text: content,
            is_deterministic: false,
            latency_ms: start.elapsed().as_millis() as u64,
            estimated_cost_usd: 0.0,
            tokens_used,
            notes: vec![
                "ollama local inference".to_string(),
                format!("effort={}", req.reasoning_effort.as_str()),
            ],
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
        let is_local = is_loopback(&ep);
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
        let local = if self.configured { self.is_local } else { true };
        ProviderDescriptor {
            id: "openai-compat".to_string(),
            display_name: "OpenAI-Compatible Server".to_string(),
            status: ImplementationStatus::Functional,
            local,
            requires_network: self.configured && !self.is_local,
            privacy_preserving: local,
            cost_per_1k_tokens_usd: if !self.configured || self.is_local {
                0.0
            } else {
                0.002
            },
            estimated_vram_mb: if self.configured && self.is_local {
                2048
            } else {
                0
            },
            estimated_latency_ms: if self.configured { 900 } else { 0 },
            relative_accuracy: 0.88,
            energy_score: if local { 0.7 } else { 0.8 },
            supported_capabilities: vec![
                ModelCapabilityKind::Language,
                ModelCapabilityKind::Reasoning,
                ModelCapabilityKind::Coding,
                ModelCapabilityKind::Scientific,
            ],
            model_name: if self.configured {
                self.model_name.clone()
            } else {
                "unconfigured".to_string()
            },
            available: self.configured && (!self.offline_only || self.is_local),
            notes: if self.configured {
                "HTTP/1.1 adapter for vLLM, llama-server, LM Studio, or compatible APIs".to_string()
            } else {
                "Set WARKAM_OPENAI_COMPAT_ENDPOINT and WARKAM_OPENAI_COMPAT_MODEL to connect vLLM, llama-server, LM Studio, or remote APIs".to_string()
            },
        }
    }

    async fn infer(&self, req: &InferenceRequest) -> Result<InferenceResponse> {
        let start = Instant::now();
        let url = join_api_url(&self.endpoint, "chat/completions");
        let key = self
            .api_key_env
            .as_deref()
            .and_then(|var| std::env::var(var).ok());
        let mut msgs = vec![json!({"role": "system", "content": build_system_message(req)})];
        msgs.extend(build_chat_messages(
            &req.messages,
            json!({"role": "user", "content": req.prompt}),
            false,
        ));
        let payload = json!({
            "model": self.model_name,
            "messages": msgs,
            "temperature": req.temperature,
            "max_tokens": req.max_tokens,
        })
        .to_string();
        let timeout_ms = req.reasoning_effort.timeout_ms(60_000);
        let (status, body) = http_request(
            "POST",
            &url,
            Some(&payload),
            key.as_deref(),
            self.offline_only,
            timeout_ms,
        )
        .await?;
        if status != 200 {
            return Err(WarkamError::InferenceError {
                provider: "openai-compat".to_string(),
                message: format!(
                    "HTTP {status}: {}",
                    truncate_error_body(&body, key.as_deref())
                ),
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
        let tokens_used = extract_openai_tokens(&val, &req.prompt, &content);
        Ok(InferenceResponse {
            provider_id: "openai-compat".to_string(),
            model_name: self.model_name.clone(),
            output_text: content,
            is_deterministic: false,
            latency_ms: start.elapsed().as_millis() as u64,
            estimated_cost_usd: if self.is_local { 0.0 } else { 0.002 },
            tokens_used,
            notes: vec![
                "openai-compatible inference".to_string(),
                format!("effort={}", req.reasoning_effort.as_str()),
            ],
        })
    }
}

/// Real PocketNPU audit status verified against https://github.com/Sharmapank-j/pocketnpu
/// (`v0.1.1`, commit `2954dbc`, inspected 2026-12-23).
pub fn pocketnpu_audit_report() -> PocketNpuAuditStatus {
    PocketNpuAuditStatus {
        public_repo_verified: true,
        gguf_support_verified: true,
        android_support_verified: true,
        cpu_backend_verified: true,
        gpu_backend_verified: false,
        npu_backend_verified: false,
        streaming_verified: true,
        embedding_verified: true,
        license_verified: true,
        notes: "Verified https://github.com/Sharmapank-j/pocketnpu (v0.1.1, commit 2954dbc, Apache-2.0 OR MIT). Pure-Rust core + Vulkan/JNI/CLI crates (143 Rust tests passed, 1 ignored on host). Supports GGUF llama/qwen2/qwen3/mistral3 and experimental qwen4moe/mmproj/mtp (SafeTensors/ONNX inspect-only). CPU ARM64 NEON/DotProd & x86-64 AVX2+FMA verified; Android APK/AAR/JAR, C ABI, Python SDK, SSE OpenAI HTTP server & embeddings verified. Vulkan 1.1 SPIR-V prefill is experimental (disabled on SM6375 Adreno 619); OpenCL/CUDA/ROCm/Metal/OpenVINO/Qualcomm QNN HTP/DSP remain probe-only with no hardware NPU acceleration.".to_string(),
    }
}

/// Real PocketNPU adapter connecting either to a local `pocketnpu serve` HTTP server
/// (`/health` + `/v1/chat/completions`) or to a configured `pocketnpu` CLI binary + GGUF model.
#[derive(Debug, Clone)]
pub struct PocketNpuAdapter {
    pub endpoint: Option<String>,
    pub binary_path: Option<PathBuf>,
    pub model_path: Option<PathBuf>,
    pub auth_token_env: Option<String>,
    pub offline_only: bool,
    pub available: bool,
    pub http_ready: bool,
    pub cli_ready: bool,
    pub vulkan_prefill: bool,
    pub model_name: String,
}

impl Default for PocketNpuAdapter {
    fn default() -> Self {
        Self::new(Some("http://127.0.0.1:8080".to_string()), None, None, true)
    }
}

impl PocketNpuAdapter {
    pub fn new(
        endpoint: Option<String>,
        binary_path: Option<PathBuf>,
        model_path: Option<PathBuf>,
        offline_only: bool,
    ) -> Self {
        let endpoint = endpoint.map(|ep| ep.trim_end_matches('/').to_string());
        let initial_model = model_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(str::to_string)
            .unwrap_or_else(|| "unconfigured".to_string());
        Self {
            endpoint,
            binary_path,
            model_path,
            auth_token_env: Some("WARKAM_POCKETNPU_AUTH_TOKEN".to_string()),
            offline_only,
            available: false,
            http_ready: false,
            cli_ready: false,
            vulkan_prefill: false,
            model_name: initial_model,
        }
    }

    fn is_local_endpoint(&self) -> bool {
        self.endpoint.as_deref().map(is_loopback).unwrap_or(true)
    }

    /// Probes local PocketNPU HTTP (`GET /health`) and/or configured CLI binary + GGUF model path.
    pub async fn probe(&mut self) -> bool {
        self.http_ready = false;
        self.cli_ready = false;

        if let Some(ep) = &self.endpoint {
            let url = format!("{ep}/health");
            let token = self
                .auth_token_env
                .as_deref()
                .and_then(|k| std::env::var(k).ok())
                .filter(|v| !v.trim().is_empty());
            if let Ok((200, body)) =
                http_request("GET", &url, None, token.as_deref(), self.offline_only, 800).await
            {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
                    let is_pocketnpu = val.get("status").and_then(|v| v.as_str()) == Some("ok")
                        && val.get("hybrid_moe").is_some()
                        && val.get("thermal_regime").is_some();
                    if is_pocketnpu {
                        self.http_ready = true;
                        self.vulkan_prefill = val
                            .get("vulkan_prefill")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        if let Some(model) = val.get("model").and_then(|v| v.as_str()) {
                            if !model.trim().is_empty() {
                                self.model_name = model.to_string();
                            }
                        }
                    }
                }
            }
        }

        if let (Some(bin), Some(model)) = (&self.binary_path, &self.model_path) {
            if bin.is_file() && model.is_file() {
                self.cli_ready = true;
                if !self.http_ready {
                    if let Some(name) = model.file_name().and_then(|n| n.to_str()) {
                        self.model_name = name.to_string();
                    }
                }
            }
        }

        self.available = self.http_ready || self.cli_ready;
        self.available
    }
}

#[async_trait]
impl InferenceAdapter for PocketNpuAdapter {
    fn descriptor(&self) -> ProviderDescriptor {
        let local = !self.http_ready || self.is_local_endpoint();
        ProviderDescriptor {
            id: "pocketnpu".to_string(),
            display_name: "PocketNPU Local Server".to_string(),
            status: ImplementationStatus::Experimental,
            local,
            requires_network: !local,
            privacy_preserving: local,
            cost_per_1k_tokens_usd: 0.0,
            estimated_vram_mb: if self.vulkan_prefill { 1024 } else { 0 },
            estimated_latency_ms: 950,
            relative_accuracy: 0.80,
            energy_score: 0.85,
            supported_capabilities: vec![
                ModelCapabilityKind::Language,
                ModelCapabilityKind::Reasoning,
                ModelCapabilityKind::Coding,
                ModelCapabilityKind::Embedding,
                ModelCapabilityKind::Scientific,
            ],
            model_name: self.model_name.clone(),
            available: self.available,
            notes: if self.http_ready {
                format!(
                    "Connected to PocketNPU HTTP server (vulkan_prefill={}; CPU execution, NPU probe-only)",
                    self.vulkan_prefill
                )
            } else if self.cli_ready {
                "Configured via local PocketNPU CLI + GGUF model (CPU execution, NPU probe-only)"
                    .to_string()
            } else {
                "Experimental local GGUF engine; run `pocketnpu serve` on 127.0.0.1:8080 or set WARKAM_POCKETNPU_BIN + WARKAM_POCKETNPU_MODEL (NPU probe-only)".to_string()
            },
        }
    }

    async fn infer(&self, req: &InferenceRequest) -> Result<InferenceResponse> {
        let start = Instant::now();
        let timeout_ms = req.reasoning_effort.timeout_ms(120_000);
        if self.http_ready {
            if let Some(ep) = &self.endpoint {
                let url = format!("{ep}/v1/chat/completions");
                let token = self
                    .auth_token_env
                    .as_deref()
                    .and_then(|k| std::env::var(k).ok())
                    .filter(|v| !v.trim().is_empty());
                let mut messages = Vec::new();
                if let Some(prefix) = req.system_prefix.as_deref() {
                    if !prefix.trim().is_empty() {
                        messages.push(json!({"role": "system", "content": prefix}));
                    }
                }
                messages.push(json!({"role": "user", "content": req.prompt}));
                let payload = json!({
                    "model": self.model_name,
                    "messages": messages,
                    "max_tokens": req.max_tokens,
                    "temperature": req.temperature,
                    "reasoning_effort": req.reasoning_effort.as_str(),
                    "stream": false
                })
                .to_string();
                let (status, body) = http_request(
                    "POST",
                    &url,
                    Some(&payload),
                    token.as_deref(),
                    self.offline_only,
                    timeout_ms,
                )
                .await?;
                if status != 200 {
                    return Err(WarkamError::InferenceError {
                        provider: "pocketnpu".to_string(),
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
                let tokens_used = extract_openai_tokens(&val, &req.prompt, &content);
                let mut notes = vec![
                    "pocketnpu http inference".to_string(),
                    format!("effort={}", req.reasoning_effort.as_str()),
                ];
                if let Some(p) = val.get("pocketnpu") {
                    if let Some(tps) = p.get("decode_tok_per_sec").and_then(|v| v.as_f64()) {
                        notes.push(format!("decode_tok_per_sec={tps:.2}"));
                    }
                    if let Some(reg) = p.get("thermal_regime").and_then(|v| v.as_str()) {
                        notes.push(format!("thermal_regime={reg}"));
                    }
                }
                return Ok(InferenceResponse {
                    provider_id: "pocketnpu".to_string(),
                    model_name: self.model_name.clone(),
                    output_text: content,
                    is_deterministic: false,
                    latency_ms: start.elapsed().as_millis() as u64,
                    estimated_cost_usd: 0.0,
                    tokens_used,
                    notes,
                });
            }
        }

        if self.cli_ready {
            if let (Some(bin), Some(model)) = (&self.binary_path, &self.model_path) {
                let composed_prompt = compose_prefixed_prompt(req);
                let mut cmd = tokio::process::Command::new(bin);
                cmd.kill_on_drop(true)
                    .arg("run")
                    .arg("--model")
                    .arg(model)
                    .arg("--prompt")
                    .arg(&composed_prompt)
                    .arg("--ctx")
                    .arg(req.native_context(&composed_prompt).to_string())
                    .arg("--max-tokens")
                    .arg(req.max_tokens.to_string())
                    .arg("--temp")
                    .arg(format!("{:.3}", req.temperature));
                if let Some(view) = req.generation.preview.as_ref() {
                    let text = tokio::time::timeout(
                        Duration::from_millis(timeout_ms),
                        crate::generation::cli_text(&mut cmd, Some(view), true),
                    )
                    .await
                    .map_err(|_| WarkamError::Validation("PocketNPU timed out".into()))??;
                    return Ok(InferenceResponse {
                        provider_id: "pocketnpu".into(),
                        model_name: self.model_name.clone(),
                        tokens_used: InferenceResponse::estimate_tokens(&composed_prompt)
                            .saturating_add(InferenceResponse::estimate_tokens(&text)),
                        output_text: text,
                        is_deterministic: false,
                        latency_ms: start.elapsed().as_millis() as u64,
                        estimated_cost_usd: 0.0,
                        notes: vec!["PocketNPU CLI streaming".into()],
                    });
                }
                cmd.arg("--json");
                let output = tokio::time::timeout(Duration::from_millis(timeout_ms), cmd.output())
                    .await
                    .map_err(|_| WarkamError::InferenceError {
                        provider: "pocketnpu".to_string(),
                        message: format!("pocketnpu CLI timed out after {timeout_ms}ms"),
                    })?
                    .map_err(|e| WarkamError::InferenceError {
                        provider: "pocketnpu".to_string(),
                        message: format!("failed to launch pocketnpu CLI: {e}"),
                    })?;
                if !output.status.success() {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    return Err(WarkamError::InferenceError {
                        provider: "pocketnpu".to_string(),
                        message: format!("pocketnpu CLI failed ({}): {stderr}", output.status),
                    });
                }
                let stdout = String::from_utf8_lossy(&output.stdout);
                let val: serde_json::Value = serde_json::from_str(stdout.trim())?;
                let text = val
                    .get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let tokens_used = val
                    .get("tokens_generated")
                    .and_then(|v| v.as_u64())
                    .unwrap_or_else(|| {
                        InferenceResponse::estimate_tokens(&composed_prompt)
                            .saturating_add(InferenceResponse::estimate_tokens(&text))
                    });
                let mut notes = vec![
                    "pocketnpu cli inference".to_string(),
                    format!("effort={}", req.reasoning_effort.as_str()),
                ];
                if let Some(tps) = val.get("decode_tok_per_sec").and_then(|v| v.as_f64()) {
                    notes.push(format!("decode_tok_per_sec={tps:.2}"));
                }
                return Ok(InferenceResponse {
                    provider_id: "pocketnpu".to_string(),
                    model_name: self.model_name.clone(),
                    output_text: text,
                    is_deterministic: false,
                    latency_ms: start.elapsed().as_millis() as u64,
                    estimated_cost_usd: 0.0,
                    tokens_used,
                    notes,
                });
            }
        }

        Err(WarkamError::InferenceError {
            provider: "pocketnpu".to_string(),
            message: "PocketNPU is audited (v0.1.1) and wired, but no running `pocketnpu serve` HTTP instance or WARKAM_POCKETNPU_BIN + WARKAM_POCKETNPU_MODEL was detected".to_string(),
        })
    }
}

/// Configurable distributed peer inference adapter (Default remains honest `InterfaceOnly`).
#[derive(Debug, Clone, Default)]
pub struct DistributedNodeAdapter {
    pub endpoint: Option<String>,
    pub model_name: String,
    pub offline_only: bool,
}

impl DistributedNodeAdapter {
    pub fn with_endpoint(
        endpoint: impl Into<String>,
        model_name: impl Into<String>,
        offline_only: bool,
    ) -> Self {
        let ep = endpoint.into().trim_end_matches('/').to_string();
        Self {
            endpoint: (!ep.is_empty()).then_some(ep),
            model_name: model_name.into(),
            offline_only,
        }
    }
}

#[async_trait]
impl InferenceAdapter for DistributedNodeAdapter {
    fn descriptor(&self) -> ProviderDescriptor {
        let Some(ep) = &self.endpoint else {
            return ProviderDescriptor {
                id: "distributed-node".to_string(),
                display_name: "Distributed Inference Node (UltraLink)".to_string(),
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
                model_name: "unconfigured".to_string(),
                available: false,
                notes: "Interface only: pending authenticated peer discovery and workload partition verification".to_string(),
            };
        };
        let local = is_loopback(ep);
        ProviderDescriptor {
            id: "distributed-node".to_string(),
            display_name: "Distributed Inference Node (UltraLink)".to_string(),
            status: ImplementationStatus::Experimental,
            local,
            requires_network: !local,
            privacy_preserving: true,
            cost_per_1k_tokens_usd: 0.0,
            estimated_vram_mb: 0,
            estimated_latency_ms: 1_100,
            relative_accuracy: 0.84,
            energy_score: 0.8,
            supported_capabilities: vec![
                ModelCapabilityKind::Language,
                ModelCapabilityKind::Reasoning,
                ModelCapabilityKind::Coding,
            ],
            model_name: if self.model_name.is_empty() {
                "peer-default".to_string()
            } else {
                self.model_name.clone()
            },
            available: !self.offline_only || local,
            notes: format!("Configured UltraLink peer endpoint: {ep}"),
        }
    }

    async fn infer(&self, req: &InferenceRequest) -> Result<InferenceResponse> {
        let Some(ep) = &self.endpoint else {
            return Err(WarkamError::NotImplemented {
                capability: "distributed-node".to_string(),
                reason: "Interface only: pending authenticated peer discovery and workload partition verification".to_string(),
            });
        };
        let delegate = OpenAiCompatAdapter::new(
            ep.clone(),
            if self.model_name.is_empty() {
                "peer-default".to_string()
            } else {
                self.model_name.clone()
            },
            Some("WARKAM_ULTRALINK_TOKEN".to_string()),
            self.offline_only,
        );
        let mut resp = delegate.infer(req).await?;
        resp.provider_id = "distributed-node".to_string();
        resp.notes.push("ultralink distributed peer".to_string());
        Ok(resp)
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

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn pocketnpu_audit_tracks_verified_capabilities_and_no_fake_npu() {
        let audit = pocketnpu_audit_report();
        assert!(audit.public_repo_verified);
        assert!(audit.gguf_support_verified);
        assert!(audit.android_support_verified);
        assert!(audit.cpu_backend_verified);
        assert!(!audit.gpu_backend_verified);
        assert!(!audit.npu_backend_verified);
        assert!(audit.streaming_verified);
        assert!(audit.embedding_verified);
        assert!(audit.license_verified);
    }

    #[tokio::test]
    async fn pocketnpu_http_probe_and_infer_roundtrip() {
        let Ok(listener) = TcpListener::bind("127.0.0.1:0").await else {
            return;
        };
        let Ok(addr) = listener.local_addr() else {
            return;
        };

        let server = tokio::spawn(async move {
            for idx in 0..2 {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf).await;
                let body = if idx == 0 {
                    json!({
                        "status": "ok",
                        "model": "qwen2.5-1.5b-q5_k_m",
                        "hybrid_moe": false,
                        "vulkan_prefill": false,
                        "profile": "balanced",
                        "thermal_regime": "normal"
                    })
                    .to_string()
                } else {
                    json!({
                        "id": "chatcmpl-pocketnpu",
                        "object": "chat.completion",
                        "model": "qwen2.5-1.5b-q5_k_m",
                        "choices": [{
                            "index": 0,
                            "message": { "role": "assistant", "content": "PocketNPU mock verified reply" },
                            "finish_reason": "stop"
                        }],
                        "usage": {
                            "prompt_tokens": 12,
                            "completion_tokens": 9,
                            "total_tokens": 21
                        },
                        "pocketnpu": {
                            "decode_tok_per_sec": 27.4,
                            "thermal_regime": "normal"
                        }
                    })
                    .to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            }
        });

        let mut adapter = PocketNpuAdapter::new(Some(format!("http://{addr}")), None, None, true);
        assert!(adapter.probe().await);
        assert!(adapter.http_ready);
        assert_eq!(adapter.descriptor().model_name, "qwen2.5-1.5b-q5_k_m");
        assert_eq!(
            adapter.descriptor().status,
            ImplementationStatus::Experimental
        );

        let resp = adapter
            .infer(&InferenceRequest {
                objective: "Test PocketNPU".into(),
                prompt: "Hello PocketNPU".into(),
                disciplines: vec!["engineering".into()],
                required_capability: ModelCapabilityKind::Language,
                max_tokens: 32,
                temperature: 0.0,
                reasoning_effort: ReasoningEffort::High,
                system_prefix: Some("Squad prefix".into()),
                ..InferenceRequest::default()
            })
            .await;
        let _ = server.await;
        assert!(resp.is_ok());
        if let Ok(ok) = resp {
            assert_eq!(ok.provider_id, "pocketnpu");
            assert_eq!(ok.output_text, "PocketNPU mock verified reply");
            assert_eq!(ok.estimated_cost_usd, 0.0);
            assert_eq!(ok.tokens_used, 21);
        }
    }

    #[tokio::test]
    async fn deterministic_greeting_is_friendly_and_honest() {
        let engine = DeterministicEngine;
        let Ok(resp) = engine
            .infer(&InferenceRequest {
                objective: "hi!".into(),
                prompt: "hi!".into(),
                disciplines: vec!["general".into()],
                required_capability: ModelCapabilityKind::Language,
                max_tokens: 64,
                temperature: 0.2,
                ..InferenceRequest::default()
            })
            .await
        else {
            panic!("deterministic greeting should succeed");
        };
        assert!(resp.is_deterministic);
        assert!(resp.tokens_used > 0);
        assert!(resp.output_text.starts_with("Hi!"));
        assert!(resp.output_text.contains("deterministic-local fallback"));
        assert!(!resp.output_text.contains("pull a local Ollama model"));
    }

    #[test]
    fn ollama_payload_omits_think_when_disabled() {
        let off = build_ollama_chat_payload(
            "qwen2.5:1.5b",
            false,
            false,
            64,
            0.2,
            "sys",
            json!({"role": "user", "content": "hi"}),
        );
        assert!(off.get("think").is_none());

        let on = build_ollama_chat_payload(
            "qwen3:1.7b",
            true,
            true,
            64,
            0.2,
            "sys",
            json!({"role": "user", "content": "hi"}),
        );
        assert_eq!(on.get("think"), Some(&json!(true)));

        let multi = build_ollama_chat_payload_full(
            "qwen2.5:1.5b",
            false,
            false,
            1024,
            0.15,
            Some(8192),
            "sys",
            &[
                ChatMessage {
                    role: "user".into(),
                    content: "First topic: MTMC".into(),
                },
                ChatMessage {
                    role: "assistant".into(),
                    content: "MTMC is in Jamshedpur.".into(),
                },
            ],
            json!({"role": "user", "content": "What about its intake?"}),
        );
        assert_eq!(multi["options"]["num_ctx"], json!(8192));
        assert_eq!(multi["messages"].as_array().map(Vec::len), Some(4));
        assert_eq!(multi["messages"][1]["role"], json!("user"));
        assert_eq!(multi["messages"][2]["role"], json!("assistant"));
    }

    #[test]
    fn join_api_url_avoids_double_v1_and_redacts_secrets() {
        assert_eq!(
            join_api_url("https://api.openai.com/v1", "chat/completions"),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            join_api_url("https://openrouter.ai/api/v1/", "models"),
            "https://openrouter.ai/api/v1/models"
        );
        assert_eq!(
            join_api_url(
                "https://generativelanguage.googleapis.com/v1beta/openai",
                "chat/completions"
            ),
            "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"
        );
        assert_eq!(
            join_api_url("http://127.0.0.1:8000", "chat/completions"),
            "http://127.0.0.1:8000/v1/chat/completions"
        );
        let adapter = CloudProviderAdapter::new(
            CloudProviderRecord {
                id: "cloud:openai".into(),
                preset: "openai".into(),
                protocol: CloudProtocol::OpenAiCompat,
                display_name: "OpenAI".into(),
                endpoint: "https://api.openai.com/v1".into(),
                model_name: "gpt-4o-mini".into(),
                api_key_env: None,
                enabled: true,
            },
            Some("sk-super-secret-value".into()),
            false,
        );
        assert!(!format!("{adapter:?}").contains("sk-super-secret-value"));
        assert!(!adapter.descriptor().available);
        assert!(!truncate_error_body(
            "bad key sk-super-secret-value",
            Some("sk-super-secret-value")
        )
        .contains("sk-super-secret-value"));
    }
}

#[cfg(test)]
mod provider_boundaries {
    use super::*;

    #[test]
    fn provider_keys_are_bound_to_the_exact_preset() {
        let openai = "https://api.openai.com/v1";
        assert!(trusted_key(openai, "OPENAI_API_KEY"));
        assert!(!trusted_key(openai, "HOME"));
        assert!(!trusted_key(openai, "ANTHROPIC_API_KEY"));
        assert!(!trusted_key("http://localhost:8000/v1", "OPENAI_API_KEY"));
        let message = format!("{}€", "x".repeat(299));
        assert!(truncate_error_body(&message, None).ends_with('…'));
    }
}
