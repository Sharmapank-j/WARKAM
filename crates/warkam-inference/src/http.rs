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
        let header_end = buf
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .ok_or_else(|| WarkamError::InferenceError {
                provider: addr.clone(),
                message: "malformed HTTP response: missing header terminator".to_string(),
            })?;
        let head = std::str::from_utf8(&buf[..header_end]).map_err(|error| {
            WarkamError::InferenceError {
                provider: addr.clone(),
                message: format!("malformed HTTP response headers: {error}"),
            }
        })?;
        let raw_body = &buf[header_end + 4..];
        let status = head
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or_else(|| WarkamError::InferenceError {
                provider: addr.clone(),
                message: "malformed HTTP response: invalid status line".to_string(),
            })?;
        let is_chunked = head.lines().any(|l| {
            let lower = l.to_lowercase();
            lower.starts_with("transfer-encoding:") && lower.contains("chunked")
        });
        let resp_body = if is_chunked {
            decode_chunked(raw_body)?
        } else {
            raw_body.to_vec()
        };
        let resp_body = String::from_utf8_lossy(&resp_body).into_owned();
        Ok::<(u16, String), WarkamError>((status, resp_body))
    };

    tokio::time::timeout(timeout, fut)
        .await
        .map_err(|_| WarkamError::Timeout(format!("HTTP request to {addr} timed out")))?
}

/// Decodes HTTP/1.1 `Transfer-Encoding: chunked` payloads without assuming
/// that chunk boundaries align with UTF-8 character boundaries.
pub fn decode_chunked(mut input: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let line_end = input
            .windows(2)
            .position(|window| window == b"\r\n")
            .ok_or_else(|| WarkamError::Validation("malformed chunked HTTP body".to_string()))?;
        let size_line = std::str::from_utf8(&input[..line_end]).map_err(|error| {
            WarkamError::Validation(format!("invalid chunk size line: {error}"))
        })?;
        let hex_len = size_line.split(';').next().unwrap_or("").trim();
        let len = usize::from_str_radix(hex_len, 16)
            .map_err(|_| WarkamError::Validation(format!("invalid chunk size '{hex_len}'")))?;
        let rest = &input[line_end + 2..];
        if len == 0 {
            let mut trailers = rest;
            loop {
                let trailer_end = trailers
                    .windows(2)
                    .position(|window| window == b"\r\n")
                    .ok_or_else(|| {
                        WarkamError::Validation(
                            "malformed chunked HTTP body: missing trailer terminator".to_string(),
                        )
                    })?;
                if trailer_end == 0 {
                    if trailers.len() != 2 {
                        return Err(WarkamError::Validation(
                            "malformed chunked HTTP body: trailing bytes after final chunk"
                                .to_string(),
                        ));
                    }
                    return Ok(out);
                }
                if trailers[..trailer_end]
                    .iter()
                    .position(|byte| *byte == b':')
                    .unwrap_or(0)
                    == 0
                {
                    return Err(WarkamError::Validation(
                        "malformed chunked HTTP body: invalid trailer field".to_string(),
                    ));
                }
                trailers = &trailers[trailer_end + 2..];
            }
        }
        if rest.len() < len || rest.len() - len < 2 {
            return Err(WarkamError::Validation(
                "truncated chunked HTTP body".to_string(),
            ));
        }
        let (chunk, suffix) = rest.split_at(len);
        if !suffix.starts_with(b"\r\n") {
            return Err(WarkamError::Validation(
                "malformed chunked HTTP body: missing chunk terminator".to_string(),
            ));
        }
        out.extend_from_slice(chunk);
        input = &suffix[2..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_chunked_body() {
        let raw = b"5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
        assert_eq!(
            decode_chunked(raw).ok().as_deref(),
            Some(&b"hello world"[..])
        );
    }

    #[test]
    fn decodes_utf8_characters_split_across_chunks() {
        let raw = b"1\r\n\xc3\r\n1\r\n\xa9\r\n0\r\n\r\n";
        let decoded = decode_chunked(raw).expect("decode split UTF-8 chunks");

        assert_eq!(String::from_utf8(decoded).as_deref(), Ok("é"));
    }

    #[test]
    fn rejects_truncated_chunked_body() {
        assert!(decode_chunked(b"5\r\nhey").is_err());
    }

    #[test]
    fn rejects_missing_chunk_terminator() {
        assert!(decode_chunked(b"1\r\nx!!0\r\n\r\n").is_err());
    }

    #[test]
    fn accepts_trailers_after_last_chunk() {
        let raw = b"1\r\nx\r\n0\r\nX-Checksum: ok\r\n\r\n";

        assert_eq!(
            decode_chunked(raw).expect("decode chunk with trailer"),
            b"x"
        );
    }

    #[test]
    fn rejects_truncated_trailer_section() {
        assert!(decode_chunked(b"0\r\n").is_err());
        assert!(decode_chunked(b"0\r\nX-Checksum: ok\r\n").is_err());
        assert!(decode_chunked(b"0\r\n\r\nunexpected").is_err());
        assert!(decode_chunked(b"0\r\n: invalid\r\n\r\n").is_err());
    }
}
