//! Transient synthesis only. No image data, provider reasoning or partial
//! answers belong in the durable task journal.
use crate::public_text::PublicText;
use base64::{engine::general_purpose::STANDARD, Engine};
use http_body_util::{BodyExt, Full};
use hyper::{body::Bytes, client::conn::http1, Request};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tokio::io::AsyncReadExt;
use warkam_core::{Result, WarkamError};

const MAX_TEXT: usize = 256 * 1024;
#[derive(Clone, Default)]
pub struct Preview(Arc<Mutex<PublicText>>);
impl std::fmt::Debug for Preview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Preview")
    }
}
impl Preview {
    pub fn after(&self, offset: usize) -> Option<String> {
        let data = self.0.lock().ok()?;
        data.visible()
            .get(offset..)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    }
    fn append(&self, text: &str) {
        if let Ok(mut current) = self.0.lock() {
            current.push(text);
        }
    }
    fn finish(&self) {
        if let Ok(mut current) = self.0.lock() {
            current.finish();
        }
    }
}

#[derive(Clone, Default)]
pub struct Generation {
    pub preview: Option<Preview>,
    images: Arc<Vec<String>>,
}
impl std::fmt::Debug for Generation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Generation")
            .field("image_count", &self.images.len())
            .finish()
    }
}
impl Generation {
    pub fn new(images: Vec<String>, preview: Option<Preview>) -> Result<Self> {
        if images.len() > 3 || images.iter().map(String::len).sum::<usize>() > 6 * 1024 * 1024 {
            return Err(invalid(
                "Use up to three images within the attachment limit.",
            ));
        }
        for image in &images {
            let bytes = STANDARD
                .decode(image)
                .map_err(|_| invalid("Invalid encoded image."))?;
            if bytes.len() < 24
                || !(bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.starts_with(&[255, 216, 255]))
            {
                return Err(invalid("Expected a PNG or JPEG image."));
            }
        }
        Ok(Self {
            preview,
            images: Arc::new(images),
        })
    }
    pub fn images(&self) -> &[String] {
        &self.images
    }
}
fn invalid(text: &str) -> WarkamError {
    WarkamError::Validation(text.into())
}

/// Consume partial UTF-8 from a local runner without displaying partial characters.
/// PocketNPU 0.1.1 appends a separate performance report in streaming mode.
pub(crate) async fn cli_text(
    cmd: &mut tokio::process::Command,
    preview: Option<&Preview>,
    pocket: bool,
) -> Result<String> {
    use std::process::Stdio;
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut out = child
        .stdout
        .take()
        .ok_or_else(|| invalid("No model output pipe"))?;
    let mut bytes = Vec::new();
    let mut sent = 0;
    let mut buf = [0; 4096];
    let marker = "\n\n=== PocketNPU Phase 6 Generation ===";
    loop {
        let n = out.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
        if bytes.len() > MAX_TEXT {
            return Err(invalid("Model output too large"));
        }
        let text = match std::str::from_utf8(&bytes[sent..]) {
            Ok(text) => text,
            Err(e) if e.error_len().is_none() => continue,
            Err(_) => return Err(invalid("Invalid model output encoding")),
        };
        let end = if !pocket {
            text.len()
        } else if let Some(end) = text.find(marker) {
            end
        } else {
            let keep = (1..marker.len())
                .rev()
                .find(|n| text.ends_with(&marker[..*n]))
                .unwrap_or(0);
            text.len() - keep
        };
        let ready = &text[..end];
        if let Some(view) = preview {
            view.append(&ready.replace("\r\n", "\n"));
        }
        sent += ready.len();
    }
    if !child.wait().await?.success() {
        return Err(invalid(
            "Local runner failed. Check model compatibility and memory.",
        ));
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| invalid("Invalid model output encoding"))?;
    let text = if pocket {
        text.split_once(marker).map_or(text, |pair| pair.0)
    } else {
        text
    };
    if let Some(view) = preview {
        if sent < text.len() {
            view.append(&text[sent..]);
        }
        view.finish();
    }
    let cleaned = text.replace("\r\n", "\n");
    let cleaned = cleaned.trim();
    if cleaned.is_empty() {
        return Err(invalid("Empty model output"));
    }
    Ok(cleaned.to_owned())
}

struct ChatFrames<'a> {
    preview: &'a Preview,
    model: &'a str,
    content: String,
    last: Value,
    done: bool,
}

impl ChatFrames<'_> {
    fn line(&mut self, line: &[u8]) -> Result<()> {
        if line.iter().all(u8::is_ascii_whitespace) {
            return Ok(());
        }
        let frame: Value = serde_json::from_slice(line)?;
        if self.done || frame.get("error").is_some() || frame["model"].as_str() != Some(self.model)
        {
            return Err(invalid("Invalid response from selected model"));
        }
        // Only public assistant content. Never forward thinking or tool calls.
        let delta = frame["message"]["content"].as_str().unwrap_or_default();
        if self.content.len() + delta.len() > MAX_TEXT {
            return Err(invalid("Model output too large"));
        }
        self.content.push_str(delta);
        self.preview.append(delta);
        self.done = frame["done"] == true;
        self.last = frame;
        Ok(())
    }
}

pub(crate) async fn ollama_chat(
    url: &str,
    body: String,
    model: &str,
    preview: &Preview,
) -> Result<Value> {
    let (host, port, path, local) = crate::http::parse_http_url(url)?;
    if !local {
        return Err(invalid("Live generation requires a local Ollama endpoint"));
    }
    let socket = tokio::net::TcpStream::connect((host.as_str(), port)).await?;
    let (mut client, conn) = http1::handshake(hyper_util::rt::TokioIo::new(socket))
        .await
        .map_err(|_| invalid("Ollama connection failed"))?;
    let _connection = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(conn));
    let request = Request::post(path)
        .header("host", format!("{host}:{port}"))
        .header("content-type", "application/json")
        .body(Full::new(Bytes::from(body)))
        .map_err(|_| invalid("Invalid Ollama request"))?;
    let response = client
        .send_request(request)
        .await
        .map_err(|_| invalid("Ollama disconnected"))?;
    if !response.status().is_success() {
        return Err(invalid("Ollama rejected the chat request"));
    }
    let single = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.starts_with("application/json"));
    let mut stream = response.into_body();
    let mut frames = ChatFrames {
        preview,
        model,
        content: String::new(),
        last: Value::Null,
        done: false,
    };
    let mut pending = Vec::new();
    let mut size = 0;
    while let Some(frame) = stream.frame().await {
        let Ok(data) = frame
            .map_err(|_| invalid("Interrupted Ollama response"))?
            .into_data()
        else {
            continue;
        };
        size += data.len();
        if size > 8 * 1024 * 1024 {
            return Err(invalid("Ollama response too large"));
        }
        pending.extend_from_slice(&data);
        if !single {
            let mut start = 0;
            for (i, b) in pending.iter().enumerate() {
                if *b == b'\n' {
                    frames.line(&pending[start..i])?;
                    start = i + 1;
                }
            }
            pending.drain(..start);
        }
    }
    frames.line(&pending)?;
    if !frames.done && (!single || frames.last.get("done").is_some()) {
        return Err(invalid("Incomplete Ollama response"));
    }
    preview.finish();
    frames.last["message"] = json!({"content":frames.content});
    Ok(frames.last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_reasoning_and_rejects_wrong_model_before_preview() {
        let view = Preview::default();
        let mut frames = ChatFrames {
            preview: &view,
            model: "selected",
            content: String::new(),
            last: Value::Null,
            done: false,
        };
        frames
            .line(br#"{"model":"selected","message":{"thinking":"internal"},"done":false}"#)
            .unwrap();
        assert!(view.after(0).is_none());
        assert!(frames
            .line(br#"{"model":"other","message":{"content":"wrong"}}"#)
            .is_err());
        assert!(view.after(0).is_none());
        frames
            .line(br#"{"model":"selected","message":{"content":"hello"},"done":true}"#)
            .unwrap();
        assert_eq!(view.after(2).as_deref(), Some("llo"));
        assert!(frames
            .line(br#"{"model":"selected","message":{"content":"late"}}"#)
            .is_err());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn native_stream_handles_split_utf8_and_excludes_runner_report() {
        for pocket in [true, false] {
            let view = Preview::default();
            let mut command = tokio::process::Command::new("sh");
            command.arg("-c").arg(if pocket {
                r"printf 'answer \316'; sleep 0.05; printf '\224\n\n=== PocketNPU Phase 6 Generation ===\nLatency'"
            } else {
                r"printf 'answer \316'; sleep 0.05; printf '\224'"
            });
            let text = cli_text(&mut command, Some(&view), pocket).await.unwrap();
            assert_eq!(text, "answer Δ");
            assert_eq!(view.after(0).as_deref(), Some("answer Δ"));
        }
    }
}
