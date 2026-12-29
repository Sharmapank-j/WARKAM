//! CPU llama.cpp via external llama-completion (text) and llama-mtmd-cli + mmproj (vision).
//! No linked native libraries; image bytes stay in ephemeral temp files cleaned up on drop.
use crate::{
    InferenceAdapter, InferenceRequest, InferenceResponse, ModelCapabilityKind, ProviderDescriptor,
};
use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use warkam_core::{ImplementationStatus, Result, WarkamError};

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(1);

struct TempImageDir {
    dir: PathBuf,
    files: Vec<PathBuf>,
}

impl TempImageDir {
    fn from_base64_images(images: &[String]) -> Result<Self> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let seq = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "warkam_mtmd_{}_{}_{}",
            std::process::id(),
            nanos,
            seq
        ));
        fs::create_dir(&dir)?;
        let mut guard = Self {
            dir,
            files: Vec::with_capacity(images.len()),
        };
        for (idx, encoded) in images.iter().enumerate() {
            let bytes = STANDARD
                .decode(encoded)
                .map_err(|_| WarkamError::Validation("Invalid encoded image.".into()))?;
            let ext = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                "png"
            } else if bytes.starts_with(&[255, 216, 255]) {
                "jpg"
            } else {
                return Err(WarkamError::Validation(
                    "Expected a PNG or JPEG image.".into(),
                ));
            };
            let path = guard.dir.join(format!("img_{idx}.{ext}"));
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)?;
            use std::io::Write;
            file.write_all(&bytes)?;
            file.sync_all()?;
            if path.to_string_lossy().contains(',') {
                return Err(WarkamError::Validation(
                    "Temporary image path contains an unsupported comma character.".into(),
                ));
            }
            guard.files.push(path);
        }
        Ok(guard)
    }

    fn joined_paths(&self) -> String {
        self.files
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(",")
    }
}

impl Drop for TempImageDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[derive(Debug, Clone)]
pub struct LlamaCppAdapter {
    pub binary: PathBuf,
    pub model: PathBuf,
    pub mtmd_binary: Option<PathBuf>,
    pub mmproj: Option<PathBuf>,
}

impl LlamaCppAdapter {
    pub fn supports_vision(&self) -> bool {
        self.mtmd_binary
            .as_ref()
            .is_some_and(|p| p.is_file() && !p.is_symlink())
            && self
                .mmproj
                .as_ref()
                .is_some_and(|p| p.is_file() && !p.is_symlink())
    }
}

#[async_trait]
impl InferenceAdapter for LlamaCppAdapter {
    fn descriptor(&self) -> ProviderDescriptor {
        let vision = self.supports_vision();
        let mut caps = vec![
            ModelCapabilityKind::Language,
            ModelCapabilityKind::Reasoning,
            ModelCapabilityKind::Coding,
        ];
        if vision {
            caps.push(ModelCapabilityKind::Vision);
        }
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
            supported_capabilities: caps,
            model_name: self
                .model
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            available: self.binary.is_file() && self.model.is_file() && !self.model.is_symlink(),
            notes: if vision {
                "Loads the selected GGUF on CPU using llama-completion (text) and llama-mtmd-cli + mmproj (vision).".into()
            } else {
                "Loads the selected GGUF for each call. Uses llama-completion on CPU.".into()
            },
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
        let system_prompt = crate::adapters::build_system_message(req);
        let prompt = if req.messages.is_empty() {
            req.prompt.clone()
        } else {
            let mut joined = String::from("Conversation so far:\n");
            for m in &req.messages {
                let role = if m.role.eq_ignore_ascii_case("assistant") {
                    "Assistant"
                } else {
                    "User"
                };
                joined.push_str(&format!("{role}: {}\n\n", m.content.trim()));
            }
            joined.push_str(&format!("User: {}", req.prompt.trim()));
            joined
        };
        let timeout_ms = req.reasoning_effort.timeout_ms(120_000);
        let visual = !req.generation.images().is_empty();
        let ngl = llama_ngl_layers();
        let text = if visual {
            let (Some(mtmd), Some(mmproj)) = (&self.mtmd_binary, &self.mmproj) else {
                return Err(WarkamError::Validation(
                    "Vision requires llama-mtmd-cli and a matching mmproj GGUF file.".into(),
                ));
            };
            if !self.supports_vision() {
                return Err(WarkamError::Validation(
                    "Configured llama-mtmd-cli or mmproj file is unavailable.".into(),
                ));
            }
            let temp_images = TempImageDir::from_base64_images(req.generation.images())?;
            let joined = temp_images.joined_paths();
            let mut cmd = tokio::process::Command::new(mtmd);
            // Do not pass --log-disable: llama-mtmd-cli b13751 emits empty stdout when enabled.
            // Logs go to stderr which cli_text discards via Stdio::null().
            cmd.kill_on_drop(true)
                .arg("-m")
                .arg(&self.model)
                .arg("--mmproj")
                .arg(mmproj)
                .arg("--image")
                .arg(&joined)
                .args([
                    "-ngl",
                    &ngl,
                    "--no-mmproj-offload",
                    "--no-perf",
                    "--no-warmup",
                    "-c",
                ])
                .arg(req.native_context(&prompt).to_string())
                .arg("-n")
                .arg(req.max_tokens.to_string())
                .arg("--temp")
                .arg(req.temperature.to_string())
                .args([
                    "--top-p",
                    "0.9",
                    "--repeat-penalty",
                    "1.12",
                    "--repeat-last-n",
                    "128",
                ])
                .arg("-sys")
                .arg(&system_prompt)
                .arg("-p")
                .arg(&prompt)
                .stdin(std::process::Stdio::null());
            tokio::time::timeout(
                Duration::from_millis(timeout_ms),
                crate::generation::cli_text(&mut cmd, req.generation.preview.as_ref(), false),
            )
            .await
            .map_err(|_| fail("llama.cpp vision timed out"))??
        } else {
            let mut cmd = tokio::process::Command::new(&self.binary);
            // Use single-turn conversation mode so llama-completion applies the model's chat
            // template and -sys system message instead of raw base-model text completion.
            cmd.kill_on_drop(true)
                .arg("-m")
                .arg(&self.model)
                .args([
                    "-cnv",
                    "--single-turn",
                    "--no-display-prompt",
                    "--simple-io",
                    "--no-perf",
                    "--no-warmup",
                    "-ngl",
                    &ngl,
                    "-c",
                ])
                .arg(req.native_context(&prompt).to_string())
                .arg("-n")
                .arg(req.max_tokens.to_string())
                .arg("--temp")
                .arg(req.temperature.to_string())
                .args([
                    "--top-p",
                    "0.9",
                    "--repeat-penalty",
                    "1.12",
                    "--repeat-last-n",
                    "128",
                ])
                .arg("-sys")
                .arg(&system_prompt)
                .arg("-p")
                .arg(&prompt)
                .stdin(std::process::Stdio::null());
            tokio::time::timeout(
                Duration::from_millis(timeout_ms),
                crate::generation::cli_text(&mut cmd, req.generation.preview.as_ref(), false),
            )
            .await
            .map_err(|_| fail("llama.cpp timed out"))??
        };
        let text = strip_end_tokens(&text);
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
            notes: vec![
                format!("effort={}", req.reasoning_effort.as_str()),
                if visual {
                    "backend=llama-mtmd-cli".into()
                } else {
                    "backend=llama-completion".into()
                },
            ],
        })
    }
}

fn llama_ngl_layers() -> String {
    std::env::var("WARKAM_LLAMA_NGL")
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
        .map(|n| n.min(999).to_string())
        .unwrap_or_else(|| "0".to_string())
}

fn strip_end_tokens(raw: &str) -> String {
    let mut s = raw.replace("\r\n", "\n").trim().to_string();
    for tok in ["[end of text]", "<|eot_id|>", "<|im_end|>", "</s>"] {
        if let Some(stripped) = s.strip_suffix(tok) {
            s = stripped.trim().to_string();
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_trailing_cli_end_tokens() {
        assert_eq!(
            strip_end_tokens("Hi there! [end of text]\r\n\r\n"),
            "Hi there!"
        );
        assert_eq!(strip_end_tokens("Done.</s>"), "Done.");
    }

    #[test]
    fn descriptor_reports_vision_only_when_mtmd_and_mmproj_exist() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("warkam_llama_test_{nanos}"));
        if fs::create_dir_all(&dir).is_err() {
            panic!("failed to create test dir");
        }
        let bin = dir.join("llama-completion");
        let model = dir.join("model.gguf");
        let mtmd = dir.join("llama-mtmd-cli");
        let mmproj = dir.join("mmproj.gguf");
        let _ = fs::write(&bin, b"");
        let _ = fs::write(&model, b"");

        let text_only = LlamaCppAdapter {
            binary: bin.clone(),
            model: model.clone(),
            mtmd_binary: Some(mtmd.clone()),
            mmproj: None,
        };
        assert!(!text_only.supports_vision());
        assert!(!text_only
            .descriptor()
            .supported_capabilities
            .contains(&ModelCapabilityKind::Vision));

        let _ = fs::write(&mtmd, b"");
        let _ = fs::write(&mmproj, b"");
        let vision = LlamaCppAdapter {
            binary: bin,
            model,
            mtmd_binary: Some(mtmd),
            mmproj: Some(mmproj),
        };
        assert!(vision.supports_vision());
        assert!(vision
            .descriptor()
            .supported_capabilities
            .contains(&ModelCapabilityKind::Vision));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn temp_image_dir_writes_valid_image_and_cleans_up_on_drop() {
        let mut png = Vec::from(&b"\x89PNG\r\n\x1a\n"[..]);
        png.extend_from_slice(&[0u8; 24]);
        let encoded = STANDARD.encode(&png);
        let dir_path = match TempImageDir::from_base64_images(&[encoded]) {
            Ok(temp) => {
                assert_eq!(temp.files.len(), 1);
                assert!(temp.files[0].is_file());
                temp.dir.clone()
            }
            Err(err) => panic!("expected temp image creation to succeed: {err}"),
        };
        assert!(!dir_path.exists());
    }
}
