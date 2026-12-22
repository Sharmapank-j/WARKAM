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
        let (head, raw_body) = raw.split_once("\r\n\r\n").unwrap_or((raw.as_str(), ""));
        let status = head
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(0);
        let is_chunked = head.lines().any(|l| {
            let lower = l.to_lowercase();
            lower.starts_with("transfer-encoding:") && lower.contains("chunked")
        });
        let resp_body = if is_chunked {
            decode_chunked(raw_body)?
        } else {
            raw_body.to_string()
        };
        Ok::<(u16, String), WarkamError>((status, resp_body))
    };

    tokio::time::timeout(timeout, fut)
        .await
        .map_err(|_| WarkamError::Timeout(format!("HTTP request to {addr} timed out")))?
}

/// Decodes HTTP/1.1 `Transfer-Encoding: chunked` payloads cleanly.
pub fn decode_chunked(mut input: &str) -> Result<String> {
    let mut out = String::new();
    while let Some((size_line, rest)) = input.split_once("\r\n") {
        let hex_len = size_line.split(';').next().unwrap_or("").trim();
        let len = usize::from_str_radix(hex_len, 16)
            .map_err(|_| WarkamError::Validation(format!("invalid chunk size '{hex_len}'")))?;
        if len == 0 {
            break;
        }
        if rest.len() < len {
            return Err(WarkamError::Validation(
                "truncated chunked HTTP body".to_string(),
            ));
        }
        out.push_str(&rest[..len]);
        input = rest[len..].strip_prefix("\r\n").unwrap_or(&rest[len..]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_chunked_body() {
        let raw = "5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
        assert_eq!(decode_chunked(raw).ok().as_deref(), Some("hello world"));
    }
}
