//! Pure-Rust async HTTP/1.1 client for local servers plus OS-native TLS via system `curl`
//! (`--config -` stdin secrets, never argv or disk) for explicit opt-in HTTPS cloud APIs.

use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use warkam_core::{Result, WarkamError};

fn validate_url_chars(url: &str) -> Result<()> {
    if url.is_empty()
        || url.len() > 2048
        || url.chars().any(|c| {
            c.is_control() || c.is_ascii_whitespace() || matches!(c, '"' | '\'' | '\\' | '<' | '>')
        })
    {
        return Err(WarkamError::Validation(
            "invalid characters in endpoint URL".to_string(),
        ));
    }
    Ok(())
}

pub fn parse_http_url(url: &str) -> Result<(String, u16, String, bool)> {
    validate_url_chars(url)?;
    let (rest, default_port) = if let Some(r) = url.strip_prefix("http://") {
        (r, 80u16)
    } else if let Some(r) = url.strip_prefix("https://") {
        (r, 443u16)
    } else {
        return Err(WarkamError::Validation(format!(
            "unsupported URL scheme in '{url}'"
        )));
    };
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if host_port.is_empty() || host_port.contains('@') {
        return Err(WarkamError::Validation(format!(
            "invalid host authority in URL '{url}'"
        )));
    }
    let (host, port) = if host_port.starts_with('[') {
        let Some(end) = host_port.find(']') else {
            return Err(WarkamError::Validation(format!(
                "invalid IPv6 host in URL '{url}'"
            )));
        };
        let h = &host_port[1..end];
        let tail = &host_port[end + 1..];
        let p = if tail.is_empty() {
            default_port
        } else if let Some(ps) = tail.strip_prefix(':') {
            ps.parse::<u16>()
                .map_err(|_| WarkamError::Validation(format!("invalid port in URL '{url}'")))?
        } else {
            return Err(WarkamError::Validation(format!(
                "invalid host authority in URL '{url}'"
            )));
        };
        (h.to_string(), p)
    } else {
        match host_port.rsplit_once(':') {
            Some((h, p)) => (
                h.to_string(),
                p.parse::<u16>()
                    .map_err(|_| WarkamError::Validation(format!("invalid port in URL '{url}'")))?,
            ),
            None => (host_port.to_string(), default_port),
        }
    };
    if host.is_empty() {
        return Err(WarkamError::Validation(format!(
            "missing host in URL '{url}'"
        )));
    }
    let is_local = host == "127.0.0.1" || host == "localhost" || host == "::1";
    Ok((host, port, path.to_string(), is_local))
}

fn escape_curl_config(value: &str) -> Result<String> {
    if value.chars().any(|c| c == '\r' || c == '\n' || c == '\0') {
        return Err(WarkamError::Validation(
            "header or URL contains invalid control character".to_string(),
        ));
    }
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(ch),
        }
    }
    Ok(out)
}

fn system_curl_path() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        let sys = PathBuf::from(r"C:\Windows\System32\curl.exe");
        if sys.is_file() {
            return Some(sys);
        }
        return Some(PathBuf::from("curl.exe"));
    }
    for cand in ["/usr/bin/curl", "/bin/curl"] {
        let p = PathBuf::from(cand);
        if p.is_file() {
            return Some(p);
        }
    }
    if cfg!(target_os = "android") {
        None
    } else {
        Some(PathBuf::from("curl"))
    }
}

struct TempBodyFile(PathBuf);

impl TempBodyFile {
    fn create(content: &str) -> Result<Self> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("warkam_body_{pid}_{nanos}_{seq}.json"));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&path)?;
        let guard = Self(path);
        std::io::Write::write_all(&mut file, content.as_bytes())?;
        Ok(guard)
    }
}

impl Drop for TempBodyFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

async fn https_request_via_curl(
    method: &str,
    url: &str,
    host: &str,
    body: Option<&str>,
    headers: &[(String, String)],
    timeout_ms: u64,
) -> Result<(u16, String)> {
    let Some(curl_bin) = system_curl_path() else {
        return Err(WarkamError::NotImplemented {
            capability: "https-tls-client".to_string(),
            reason: "system curl with TLS is unavailable on this platform; pure-Rust core omits bundled TLS to keep zero C toolchain requirements".to_string(),
        });
    };

    let secs = timeout_ms.div_ceil(1000).max(5);
    let mut cfg = String::new();
    cfg.push_str(&format!("url = \"{}\"\n", escape_curl_config(url)?));
    cfg.push_str(&format!("request = \"{}\"\n", escape_curl_config(method)?));
    cfg.push_str("proto = \"=https\"\n");
    cfg.push_str("proto-redir = \"=https\"\n");
    cfg.push_str("max-redirs = 0\n");
    cfg.push_str(&format!("max-time = {secs}\n"));
    cfg.push_str("connect-timeout = 15\n");
    cfg.push_str("silent\n");
    cfg.push_str("show-error\n");
    cfg.push_str("header = \"Content-Type: application/json\"\n");
    for (k, v) in headers {
        let line = format!("{k}: {v}");
        cfg.push_str(&format!("header = \"{}\"\n", escape_curl_config(&line)?));
    }

    let _temp_body = if let Some(payload) = body {
        let file = TempBodyFile::create(payload)?;
        let path_str = file.0.display().to_string();
        cfg.push_str(&format!(
            "data-binary = \"@{}\"\n",
            escape_curl_config(&path_str)?
        ));
        Some(file)
    } else {
        None
    };

    cfg.push_str("write-out = \"\\n%{http_code}\"\n");

    let mut cmd = tokio::process::Command::new(&curl_bin);
    cmd.args([
        "--disable",
        "--globoff",
        "--max-filesize",
        "33554432",
        "--config",
        "-",
    ])
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .kill_on_drop(true);
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd.spawn().map_err(|e| WarkamError::InferenceError {
        provider: host.to_string(),
        message: format!("failed to launch system TLS client (curl): {e}"),
    })?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(cfg.as_bytes()).await?;
        let _ = stdin.shutdown().await;
    }

    let output = tokio::time::timeout(
        Duration::from_millis(timeout_ms.saturating_add(5_000)),
        child.wait_with_output(),
    )
    .await
    .map_err(|_| WarkamError::Timeout(format!("HTTPS request to {host} timed out")))?
    .map_err(|e| WarkamError::InferenceError {
        provider: host.to_string(),
        message: format!("TLS client wait error: {e}"),
    })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let safe_err = stderr.lines().next().unwrap_or("request failed").trim();
        return Err(WarkamError::InferenceError {
            provider: host.to_string(),
            message: format!("HTTPS request failed: {safe_err}"),
        });
    }

    let raw = String::from_utf8_lossy(&output.stdout).into_owned();
    let Some((resp_body, code_str)) = raw.rsplit_once('\n') else {
        return Err(WarkamError::InferenceError {
            provider: host.to_string(),
            message: "malformed HTTPS response: missing status trailer".to_string(),
        });
    };
    let status = code_str
        .trim()
        .parse::<u16>()
        .map_err(|_| WarkamError::InferenceError {
            provider: host.to_string(),
            message: "malformed HTTPS status code".to_string(),
        })?;
    Ok((status, resp_body.to_string()))
}

pub async fn http_request(
    method: &str,
    url: &str,
    body: Option<&str>,
    auth_bearer: Option<&str>,
    offline_only: bool,
    timeout_ms: u64,
) -> Result<(u16, String)> {
    let mut headers = Vec::new();
    if let Some(tok) = auth_bearer {
        headers.push(("Authorization".to_string(), format!("Bearer {tok}")));
    }
    http_request_with_headers(method, url, body, &headers, offline_only, timeout_ms).await
}

pub async fn http_request_with_headers(
    method: &str,
    url: &str,
    body: Option<&str>,
    headers: &[(String, String)],
    offline_only: bool,
    timeout_ms: u64,
) -> Result<(u16, String)> {
    let (host, port, path, is_local) = parse_http_url(url)?;
    if offline_only && !is_local {
        return Err(WarkamError::Unauthorized(format!(
            "offline_only mode blocks outbound non-local inference request to '{host}'"
        )));
    }
    if url.starts_with("https://") {
        return https_request_via_curl(method, url, &host, body, headers, timeout_ms).await;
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
        for (k, v) in headers {
            if k.contains(['\r', '\n']) || v.contains(['\r', '\n']) {
                return Err(WarkamError::Validation(
                    "header contains invalid control character".to_string(),
                ));
            }
            req.push_str(&format!("{k}: {v}\r\n"));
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

    #[test]
    fn parses_https_urls_and_rejects_injection() {
        let (host, port, path, local) =
            parse_http_url("https://api.openai.com/v1/chat/completions").expect("parse https");
        assert_eq!(host, "api.openai.com");
        assert_eq!(port, 443);
        assert_eq!(path, "/v1/chat/completions");
        assert!(!local);
        assert!(parse_http_url("https://user:pass@api.openai.com/v1").is_err());
        assert!(parse_http_url("https://api.openai.com/v1\nheader=evil").is_err());
        assert_eq!(
            escape_curl_config("a\"b\\c").ok().as_deref(),
            Some("a\\\"b\\\\c")
        );
        assert!(escape_curl_config("bad\nline").is_err());
    }
}
