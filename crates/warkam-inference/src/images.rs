//! Honest raster image-generation adapter for OpenAI-compatible `/v1/images/generations` endpoints
//! (local `sd-server`/LocalAI/ComfyUI shim or explicit opt-in cloud APIs). Never fabricates images.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Instant;
use warkam_core::{Result, WarkamError};

use crate::adapters::join_api_url;
use crate::http::{http_request_with_headers, parse_http_url};

pub const ALLOWED_IMAGE_SIZES: &[&str] = &[
    "256x256",
    "512x512",
    "768x768",
    "1024x1024",
    "1024x1792",
    "1792x1024",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageBackendPreset {
    pub id: String,
    pub display_name: String,
    pub endpoint: String,
    pub default_model: String,
    pub default_api_key_env: String,
    pub is_local: bool,
    pub notes: String,
}

pub fn default_image_presets() -> Vec<ImageBackendPreset> {
    vec![
        ImageBackendPreset {
            id: "sd-server".into(),
            display_name: "Local sd-server (stable-diffusion.cpp)".into(),
            endpoint: "http://127.0.0.1:7860/v1".into(),
            default_model: "sd-local".into(),
            default_api_key_env: "".into(),
            is_local: true,
            notes: "Self-hosted OpenAI-compatible local raster image server (zero cloud cost)"
                .into(),
        },
        ImageBackendPreset {
            id: "localai".into(),
            display_name: "LocalAI / Self-Hosted Bridge".into(),
            endpoint: "http://127.0.0.1:8080/v1".into(),
            default_model: "stablediffusion".into(),
            default_api_key_env: "".into(),
            is_local: true,
            notes: "Self-hosted /v1/images/generations endpoint on localhost".into(),
        },
        ImageBackendPreset {
            id: "openai".into(),
            display_name: "OpenAI Images API".into(),
            endpoint: "https://api.openai.com/v1".into(),
            default_model: "gpt-image-1".into(),
            default_api_key_env: "OPENAI_API_KEY".into(),
            is_local: false,
            notes: "Opt-in cloud raster generation; requires Allow cloud API calls".into(),
        },
        ImageBackendPreset {
            id: "custom".into(),
            display_name: "Custom OpenAI-Compatible Image API".into(),
            endpoint: "".into(),
            default_model: "".into(),
            default_api_key_env: "".into(),
            is_local: false,
            notes: "Any local or HTTPS /v1/images/generations backend".into(),
        },
    ]
}

/// Non-secret disk schema — API keys never touch disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageBackendRecord {
    pub preset: String,
    pub display_name: String,
    pub endpoint: String,
    pub model: String,
    #[serde(default)]
    pub api_key_env: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageGenerationOutput {
    pub mime_type: String,
    pub image_base64: String,
    pub provider: String,
    pub model: String,
    pub latency_ms: u64,
    pub revised_prompt: Option<String>,
}

#[derive(Clone)]
pub struct ImageGenerationAdapter {
    pub record: ImageBackendRecord,
    session_api_key: Option<String>,
    pub allow_remote: bool,
}

impl std::fmt::Debug for ImageGenerationAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImageGenerationAdapter")
            .field("record", &self.record)
            .field(
                "session_api_key",
                &self.session_api_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("allow_remote", &self.allow_remote)
            .finish()
    }
}

impl ImageGenerationAdapter {
    pub fn new(
        record: ImageBackendRecord,
        session_api_key: Option<String>,
        allow_remote: bool,
    ) -> Self {
        Self {
            record,
            session_api_key: session_api_key.filter(|s| !s.trim().is_empty()),
            allow_remote,
        }
    }

    pub fn is_local(&self) -> bool {
        parse_http_url(&self.record.endpoint).is_ok_and(|(_, _, _, local)| local)
    }

    pub fn resolve_api_key(&self) -> (Option<String>, &'static str) {
        if let Some(ref k) = self.session_api_key {
            return (Some(k.clone()), "session");
        }
        if let Some(ref var) = self.record.api_key_env {
            let trimmed = var.trim();
            if crate::adapters::trusted_key(&self.record.endpoint, trimmed) {
                if let Ok(val) = std::env::var(trimmed) {
                    if !val.trim().is_empty() {
                        return (Some(val), "env");
                    }
                }
            }
        }
        (None, "none")
    }

    pub async fn generate(&self, prompt: &str, size: &str) -> Result<ImageGenerationOutput> {
        let trimmed = prompt.trim();
        if trimmed.is_empty() {
            return Err(WarkamError::Validation(
                "Image prompt must not be empty.".into(),
            ));
        }
        if !ALLOWED_IMAGE_SIZES.contains(&size) {
            return Err(WarkamError::Validation(format!(
                "Unsupported image size '{size}'."
            )));
        }
        let local = self.is_local();
        let offline = !local && !self.allow_remote;
        let url = join_api_url(&self.record.endpoint, "images/generations");
        let (key, _) = self.resolve_api_key();
        let mut headers = Vec::new();
        if let Some(ref tok) = key {
            headers.push(("Authorization".to_string(), format!("Bearer {tok}")));
        }
        let payload = json!({
            "model": self.record.model,
            "prompt": trimmed,
            "n": 1,
            "size": size,
            "response_format": "b64_json",
        })
        .to_string();

        let start = Instant::now();
        let (status, body) =
            http_request_with_headers("POST", &url, Some(&payload), &headers, offline, 120_000)
                .await?;
        if status != 200 {
            let mut msg = body.trim().to_string();
            if let Some(ref tok) = key {
                msg = msg.replace(tok, "[REDACTED]");
            }
            if msg.len() > 260 {
                msg = msg.chars().take(260).collect();
                msg.push('…');
            }
            return Err(WarkamError::InferenceError {
                provider: self.record.display_name.clone(),
                message: format!("HTTP {status}: {msg}"),
            });
        }
        let val: serde_json::Value = serde_json::from_str(&body)?;
        let item =
            val.get("data")
                .and_then(|d| d.get(0))
                .ok_or_else(|| WarkamError::InferenceError {
                    provider: self.record.display_name.clone(),
                    message: "Image backend returned no data items.".into(),
                })?;
        let b64 = item
            .get("b64_json")
            .and_then(|v| v.as_str())
            .ok_or_else(|| WarkamError::InferenceError {
                provider: self.record.display_name.clone(),
                message: "Image backend did not return base64 image data (b64_json).".into(),
            })?;
        let raw = STANDARD
            .decode(b64.trim())
            .map_err(|_| WarkamError::InferenceError {
                provider: self.record.display_name.clone(),
                message: "Invalid base64 image payload from backend.".into(),
            })?;
        let mime_type = if raw.starts_with(b"\x89PNG\r\n\x1a\n") {
            "image/png"
        } else if raw.starts_with(&[0xFF, 0xD8, 0xFF]) {
            "image/jpeg"
        } else if raw.len() >= 12 && raw.starts_with(b"RIFF") && &raw[8..12] == b"WEBP" {
            "image/webp"
        } else {
            return Err(WarkamError::InferenceError {
                provider: self.record.display_name.clone(),
                message: "Returned bytes are not a valid PNG, JPEG, or WebP image.".into(),
            });
        };
        Ok(ImageGenerationOutput {
            mime_type: mime_type.to_string(),
            image_base64: b64.trim().to_string(),
            provider: self.record.display_name.clone(),
            model: self.record.model.clone(),
            latency_ms: start.elapsed().as_millis() as u64,
            revised_prompt: item
                .get("revised_prompt")
                .and_then(|v| v.as_str())
                .map(str::to_string),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn image_adapter_parses_local_b64_png_and_redacts_key() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let mut png = Vec::from(&b"\x89PNG\r\n\x1a\n"[..]);
        png.extend_from_slice(&[0u8; 24]);
        let b64 = STANDARD.encode(&png);
        let b64_resp = b64.clone();

        let srv = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.expect("accept");
            let mut buf = [0u8; 4096];
            let _ = sock.read(&mut buf).await;
            let body =
                json!({ "data": [{ "b64_json": b64_resp, "revised_prompt": "blue square" }] })
                    .to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = sock.write_all(resp.as_bytes()).await;
        });

        let adapter = ImageGenerationAdapter::new(
            ImageBackendRecord {
                preset: "sd-server".into(),
                display_name: "Fixture SD".into(),
                endpoint: format!("http://{addr}/v1"),
                model: "sd-fixture".into(),
                api_key_env: None,
            },
            Some("sk-img-secret".into()),
            false,
        );
        assert!(!format!("{adapter:?}").contains("sk-img-secret"));
        let out = adapter
            .generate("a blue square", "512x512")
            .await
            .expect("generate");
        let _ = srv.await;
        assert_eq!(out.mime_type, "image/png");
        assert_eq!(out.image_base64, b64);
        assert_eq!(out.revised_prompt.as_deref(), Some("blue square"));
    }
}
