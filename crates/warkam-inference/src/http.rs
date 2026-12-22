//! Minimal pure-Rust async HTTP/1.1 client for local Ollama & OpenAI-compatible servers (zero C deps).

use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use warkam_core::{Result, WarkamError};

pub fn parse_http_url(url: &str) -> Result<(String, u16, String, bool)> {
    if let Some(rest) = url.strip_prefix("http://") {
        let (host_port, path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, "/"),
        };
        let (host, port) = match host_port.rsplit_once(':') {
            Some((h, p)) => (
                h.to_string(),
                p.parse::<u16>()
                    .map_err(|_| WarkamError::Validation(format!("invalid port in URL '{url}'")))?,
            ),
            None => (host_port.to_string(), 80),
        };
        let is_local = host == "127.0.0.1" || host == "localhost" || host == "::1";
        Ok((host, port, path.to_string(), is_local))
    } else if url.starts_with("https://") {
        Err(WarkamError::NotImplemented {
            capability: "https-tls-client".to_string(),
            reason: "pure-Rust v0.1 build omits TLS/ring to keep zero C toolchain requirements; use local http:// endpoint or enable future tls feature".to_string(),
        })
    } else {
        Err(WarkamError::Validation(format!(
            "unsupported URL scheme in '{url}'"
        )))
    }
}

pub async fn http_request(
    method: &str,
    url: &str,
    body: Option<&str>,
    auth_bearer: Option<&str>,
    offline_only: bool,
    timeout_ms: u64,
) -> Result<(u16, String)> {
    let (host, port, path, is_local) = parse_http_url(url)?;
    if offline_only && !is_local {
        return Err(WarkamError::Unauthorized(format!(
            "offline_only mode blocks outbound non-local inference request to '{host}'"
        )));
    }
    let addr = format!("{host}:{port}");
    let timeout = Duration::from_millis(timeout_ms);

    let fut = async {
        let mut stream =
            TcpStream::connect(&addr)
                .await
                .map_err(|e| WarkamError::InferenceError {
                    provider: addr.clone(),
                    message: format!("connect failed: {e}"),
                })?;
        let payload = body.unwrap_or("");
        let mut req = format!(
            "{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
            payload.len()
        );
        if let Some(tok) = auth_bearer {
            req.push_str(&format!("Authorization: Bearer {tok}\r\n"));
        }
        req.push_str("\r\n");
        req.push_str(payload);

        stream.write_all(req.as_bytes()).await?;
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await?;
        let raw = String::from_utf8_lossy(&buf).to_string();
        let (head, resp_body) = raw.split_once("\r\n\r\n").unwrap_or((raw.as_str(), ""));
        let status = head
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(0);
        Ok::<(u16, String), WarkamError>((status, resp_body.to_string()))
    };

    tokio::time::timeout(timeout, fut)
        .await
        .map_err(|_| WarkamError::Timeout(format!("HTTP request to {addr} timed out")))?
}
