//! CPU llama.cpp via the external llama-completion tool. No linked native libraries.
use crate::{
    InferenceAdapter, InferenceRequest, InferenceResponse, ModelCapabilityKind, ProviderDescriptor,
};
use async_trait::async_trait;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use warkam_core::{ImplementationStatus, Result, WarkamError};

#[derive(Debug, Clone)]
pub struct LlamaCppAdapter {
    pub binary: PathBuf,
    pub model: PathBuf,
}

#[async_trait]
impl InferenceAdapter for LlamaCppAdapter {
    fn descriptor(&self) -> ProviderDescriptor {
        ProviderDescriptor {
            id: "llama-cpp".into(),
            display_name: "llama.cpp · local CPU".into(),
            status: ImplementationStatus::Experimental,
            local: true,
            requires_network: false,
            privacy_preserving: true,
            cost_per_1k_tokens_usd: 0.0,
            estimated_vram_mb: 0,
            estimated_latency_ms: 1200,
            relative_accuracy: 0.8,
            energy_score: 0.7,
            supported_capabilities: vec![
                ModelCapabilityKind::Language,
                ModelCapabilityKind::Reasoning,
                ModelCapabilityKind::Coding,
            ],
            model_name: self
                .model
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            available: self.binary.is_file() && self.model.is_file() && !self.model.is_symlink(),
            notes: "Loads the selected GGUF for each call. Uses llama-completion on CPU.".into(),
        }
    }
    async fn infer(&self, req: &InferenceRequest) -> Result<InferenceResponse> {
        let started = Instant::now();
        let desc = self.descriptor();
        if !desc.available {
            return Err(WarkamError::NotFound(
                "Local llama.cpp files missing".into(),
            ));
        }
        let fail = |message: &str| WarkamError::InferenceError {
            provider: "llama-cpp".into(),
            message: message.into(),
        };
        let prompt = match req.system_prefix.as_deref() {
            Some(prefix) if !prefix.trim().is_empty() => format!("{prefix}\n\n{}", req.prompt),
            _ => req.prompt.clone(),
        };
        let timeout_ms = req.reasoning_effort.timeout_ms(120_000);
        let mut cmd = tokio::process::Command::new(&self.binary);
        cmd.kill_on_drop(true)
            .arg("-m")
            .arg(&self.model)
            .args([
                "--no-conversation",
                "--no-display-prompt",
                "--simple-io",
                "--no-perf",
                "--no-warmup",
                "-ngl",
                "0",
                "-c",
                "4096",
                "-n",
            ])
            .arg(req.max_tokens.to_string())
            .arg("--temp")
            .arg(req.temperature.to_string())
            .arg("-p")
            .arg(&prompt)
            .stdin(std::process::Stdio::null());
        let out = tokio::time::timeout(Duration::from_millis(timeout_ms), cmd.output())
            .await
            .map_err(|_| fail("llama.cpp timed out"))?
            .map_err(|_| {
                fail("Cannot start llama-completion. Check executable permissions and platform.")
            })?;
        let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if !out.status.success() || text.is_empty() {
            return Err(fail(
                "No usable output. Check the GGUF, context size and available memory.",
            ));
        }
        let tokens_used = InferenceResponse::estimate_tokens(&prompt)
            .saturating_add(InferenceResponse::estimate_tokens(&text));
        Ok(InferenceResponse {
            provider_id: desc.id,
            model_name: desc.model_name,
            output_text: text,
            is_deterministic: false,
            latency_ms: started.elapsed().as_millis() as u64,
            estimated_cost_usd: 0.0,
            tokens_used,
            notes: vec![format!("effort={}", req.reasoning_effort.as_str())],
        })
    }
}
