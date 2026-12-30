//! Real sandboxed headless browser automation controller over localhost Chrome DevTools Protocol (CDP).
//!
//! Uses system-installed Chrome / Edge / Chromium with an isolated ephemeral `--user-data-dir`,
//! zero new Rust crates, zero `unsafe` Rust, and strict anti-SSRF / emergency-stop / audit guards.
//! Never accesses user browser cookies/profiles and never attempts to solve or bypass CAPTCHAs.

use crate::api::{err_response, ApiResult, SharedKernel};
use axum::{http::StatusCode, Extension, Json};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::net::IpAddr;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use uuid::Uuid;
use warkam_core::{DataTrustLevel, Result, WarkamError};
use warkam_inference::{InferenceRequest, ModelCapabilityKind, RoutingContext};
use warkam_security::PromptBoundaryGuard;

const VIEWPORT_W: u32 = 1280;
const VIEWPORT_H: u32 = 720;
const MAX_WS_FRAME_BYTES: usize = 16 * 1024 * 1024;
const CDP_TIMEOUT_MS: u64 = 15_000;

static SESSION_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserElement {
    #[serde(rename = "ref")]
    pub ref_id: usize,
    pub tag: String,
    pub role: String,
    pub text: String,
    pub href: Option<String>,
    pub input_type: Option<String>,
    pub placeholder: Option<String>,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserSnapshot {
    pub running: bool,
    pub browser_binary: Option<String>,
    pub url: String,
    pub title: String,
    pub scroll_x: f64,
    pub scroll_y: f64,
    pub scroll_height: f64,
    pub inner_height: f64,
    pub viewport_width: u32,
    pub viewport_height: u32,
    #[serde(default)]
    pub cursor_x: f64,
    #[serde(default)]
    pub cursor_y: f64,
    #[serde(default)]
    pub last_action: Option<String>,
    #[serde(default)]
    pub cursor_seq: u64,
    pub text_excerpt: String,
    pub elements: Vec<BrowserElement>,
    pub screenshot_png_base64: Option<String>,
    pub captcha_detected: bool,
    pub captcha_reason: Option<String>,
}

/// Minimal pure-Rust RFC 6455 loopback client tailored for `127.0.0.1` CDP JSON-RPC messages.
struct LoopbackWs {
    stream: TcpStream,
    read_buf: Vec<u8>,
    next_id: u64,
}

impl LoopbackWs {
    async fn connect(ws_url: &str) -> Result<Self> {
        let rest = ws_url
            .strip_prefix("ws://")
            .ok_or_else(|| WarkamError::CapabilityFailed("CDP URL must use ws://".into()))?;
        let (host_port, path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, "/"),
        };
        let (host, port_str) = host_port
            .rsplit_once(':')
            .ok_or_else(|| WarkamError::CapabilityFailed("CDP URL missing port".into()))?;
        if host != "127.0.0.1" && host != "localhost" {
            return Err(WarkamError::Unauthorized(
                "CDP WebSocket restricted strictly to loopback".into(),
            ));
        }
        let port = port_str
            .parse::<u16>()
            .map_err(|_| WarkamError::CapabilityFailed("Invalid CDP port".into()))?;

        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .map_err(|e| WarkamError::CapabilityFailed(format!("CDP connect failed: {e}")))?;

        let key = STANDARD.encode(Uuid::new_v4().as_bytes());
        let handshake = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        );
        stream.write_all(handshake.as_bytes()).await?;

        let mut buf = Vec::with_capacity(1024);
        let mut tmp = [0u8; 512];
        let header_end = loop {
            let n = stream.read(&mut tmp).await?;
            if n == 0 {
                return Err(WarkamError::CapabilityFailed(
                    "CDP closed socket during handshake".into(),
                ));
            }
            buf.extend_from_slice(&tmp[..n]);
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos;
            }
            if buf.len() > 16 * 1024 {
                return Err(WarkamError::CapabilityFailed(
                    "CDP handshake response too large".into(),
                ));
            }
        };
        let head = String::from_utf8_lossy(&buf[..header_end]);
        if !head.starts_with("HTTP/1.1 101") && !head.starts_with("HTTP/1.0 101") {
            return Err(WarkamError::CapabilityFailed(format!(
                "CDP upgrade rejected: {}",
                head.lines().next().unwrap_or("")
            )));
        }
        let leftover = buf[header_end + 4..].to_vec();
        Ok(Self {
            stream,
            read_buf: leftover,
            next_id: 1,
        })
    }

    async fn read_exact_buf(&mut self, len: usize) -> Result<Vec<u8>> {
        while self.read_buf.len() < len {
            let mut tmp = [0u8; 8192];
            let n = self.stream.read(&mut tmp).await?;
            if n == 0 {
                return Err(WarkamError::CapabilityFailed(
                    "CDP WebSocket disconnected".into(),
                ));
            }
            self.read_buf.extend_from_slice(&tmp[..n]);
        }
        let out = self.read_buf.drain(..len).collect();
        Ok(out)
    }

    async fn send_frame(&mut self, opcode: u8, payload: &[u8]) -> Result<()> {
        let mut frame = Vec::with_capacity(payload.len() + 14);
        frame.push(0x80 | opcode);
        let len = payload.len();
        if len < 126 {
            frame.push(0x80 | (len as u8));
        } else if len <= 65_535 {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(len as u64).to_be_bytes());
        }
        let mask_uuid = Uuid::new_v4();
        let mask = &mask_uuid.as_bytes()[..4];
        frame.extend_from_slice(mask);
        for (i, &b) in payload.iter().enumerate() {
            frame.push(b ^ mask[i & 3]);
        }
        self.stream.write_all(&frame).await?;
        Ok(())
    }

    async fn recv_text_message(&mut self) -> Result<String> {
        let mut assembled = Vec::new();
        let mut in_fragment = false;
        loop {
            let head = self.read_exact_buf(2).await?;
            let fin = (head[0] & 0x80) != 0;
            let opcode = head[0] & 0x0f;
            let masked = (head[1] & 0x80) != 0;
            let mut len = (head[1] & 0x7f) as usize;
            if len == 126 {
                let ext = self.read_exact_buf(2).await?;
                len = u16::from_be_bytes([ext[0], ext[1]]) as usize;
            } else if len == 127 {
                let ext = self.read_exact_buf(8).await?;
                let raw = u64::from_be_bytes([
                    ext[0], ext[1], ext[2], ext[3], ext[4], ext[5], ext[6], ext[7],
                ]);
                if raw > MAX_WS_FRAME_BYTES as u64 {
                    return Err(WarkamError::CapabilityFailed(
                        "CDP frame exceeds 16 MiB limit".into(),
                    ));
                }
                len = raw as usize;
            }
            if len > MAX_WS_FRAME_BYTES || assembled.len().saturating_add(len) > MAX_WS_FRAME_BYTES
            {
                return Err(WarkamError::CapabilityFailed(
                    "CDP message exceeds 16 MiB limit".into(),
                ));
            }
            let mask_bytes = if masked {
                Some(self.read_exact_buf(4).await?)
            } else {
                None
            };
            let mut payload = self.read_exact_buf(len).await?;
            if let Some(m) = mask_bytes {
                for (i, b) in payload.iter_mut().enumerate() {
                    *b ^= m[i & 3];
                }
            }
            match opcode {
                0x8 => {
                    return Err(WarkamError::CapabilityFailed(
                        "Browser closed DevTools connection".into(),
                    ));
                }
                0x9 => {
                    let _ = self.send_frame(0xA, &payload).await;
                }
                0xA => {}
                0x1 => {
                    assembled.clear();
                    assembled.extend_from_slice(&payload);
                    if fin {
                        return Ok(String::from_utf8_lossy(&assembled).into_owned());
                    }
                    in_fragment = true;
                }
                0x0 if in_fragment => {
                    assembled.extend_from_slice(&payload);
                    if fin {
                        return Ok(String::from_utf8_lossy(&assembled).into_owned());
                    }
                }
                _ => {}
            }
        }
    }

    async fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let msg = json!({
            "id": id,
            "method": method,
            "params": params,
        });
        let raw = serde_json::to_vec(&msg)?;
        self.send_frame(0x1, &raw).await?;

        let fut = async {
            loop {
                let text = self.recv_text_message().await?;
                let Ok(val) = serde_json::from_str::<Value>(&text) else {
                    continue;
                };
                if val.get("id").and_then(Value::as_u64) == Some(id) {
                    if let Some(err) = val.get("error") {
                        let emsg = err
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("unknown CDP error");
                        return Err(WarkamError::CapabilityFailed(format!(
                            "CDP {method} failed: {emsg}"
                        )));
                    }
                    return Ok(val.get("result").cloned().unwrap_or(Value::Null));
                }
            }
        };

        tokio::time::timeout(Duration::from_millis(CDP_TIMEOUT_MS), fut)
            .await
            .map_err(|_| WarkamError::Timeout(format!("CDP {method} timed out")))?
    }
}

struct BrowserSession {
    binary: PathBuf,
    profile_dir: PathBuf,
    child: Child,
    ws: LoopbackWs,
    last_elements: Vec<BrowserElement>,
    cursor_x: f64,
    cursor_y: f64,
    last_action: Option<String>,
    cursor_seq: u64,
}

impl Drop for BrowserSession {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
        let dir = self.profile_dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn global_browser() -> &'static Mutex<Option<BrowserSession>> {
    static CELL: OnceLock<Mutex<Option<BrowserSession>>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new(None))
}

pub fn find_browser_binary() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("WARKAM_BROWSER_BIN") {
        let p = PathBuf::from(custom.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    if cfg!(target_os = "android") {
        return None;
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if cfg!(target_os = "windows") {
        candidates.push(PathBuf::from(
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        ));
        candidates.push(PathBuf::from(
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        ));
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            candidates.push(PathBuf::from(local).join(r"Google\Chrome\Application\chrome.exe"));
        }
        candidates.push(PathBuf::from(
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        ));
        candidates.push(PathBuf::from(
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        ));
    } else if cfg!(target_os = "macos") {
        candidates.push(PathBuf::from(
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        ));
        candidates.push(PathBuf::from(
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        ));
        candidates.push(PathBuf::from(
            "/Applications/Chromium.app/Contents/MacOS/Chromium",
        ));
    } else {
        for p in [
            "/usr/bin/google-chrome",
            "/usr/bin/chromium",
            "/usr/bin/chromium-browser",
            "/usr/bin/microsoft-edge",
        ] {
            candidates.push(PathBuf::from(p));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn is_blocked_ipv4(v4: std::net::Ipv4Addr) -> bool {
    v4.is_loopback()
        || v4.is_private()
        || v4.is_link_local()
        || v4.is_unspecified()
        || v4.is_multicast()
}

fn is_blocked_host(host: &str) -> bool {
    let lower = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if lower.is_empty()
        || lower == "localhost"
        || lower.ends_with(".localhost")
        || lower.ends_with(".local")
        || lower == "metadata.google.internal"
    {
        return true;
    }
    if let Ok(ip) = lower.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => is_blocked_ipv4(v4),
            IpAddr::V6(v6) => {
                if let Some(mapped) = v6.to_ipv4_mapped() {
                    return is_blocked_ipv4(mapped);
                }
                let s0 = v6.segments()[0];
                v6.is_loopback()
                    || v6.is_unspecified()
                    || v6.is_multicast()
                    || (s0 & 0xfe00) == 0xfc00 // fc00::/7 unique local (MSRV 1.82 compatible)
                    || (s0 & 0xffc0) == 0xfe80 // fe80::/10 link-local (MSRV 1.82 compatible)
            }
        };
    }
    false
}

/// Validates external URLs for headless browsing, blocking local/SSRF/file/javascript schemes.
pub fn validate_browse_url(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    let candidate = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else if !trimmed.contains("://")
        && !trimmed.contains(' ')
        && trimmed.contains('.')
        && !trimmed.starts_with('/')
    {
        format!("https://{trimmed}")
    } else {
        return Err(WarkamError::Unauthorized(
            "Only public http:// and https:// URLs are allowed in the headless browser.".into(),
        ));
    };
    let (host, _, _, _) = warkam_inference::http::parse_http_url(&candidate)?;
    if is_blocked_host(&host) {
        return Err(WarkamError::Unauthorized(format!(
            "Blocked internal, loopback, or metadata host '{host}' to prevent SSRF."
        )));
    }
    Ok(candidate)
}

fn detect_captcha(title: &str, text: &str) -> Option<String> {
    let hay = format!("{title}\n{text}").to_ascii_lowercase();
    for (needle, label) in [
        ("verify you are human", "Human verification prompt detected"),
        ("checking your browser", "Browser anti-bot check detected"),
        ("cloudflare turnstile", "Cloudflare Turnstile gate detected"),
        ("g-recaptcha", "reCAPTCHA gate detected"),
        ("hcaptcha", "hCaptcha gate detected"),
        (
            "unusual traffic from your computer",
            "Anti-bot traffic challenge detected",
        ),
        ("enter the characters you see", "CAPTCHA challenge detected"),
    ] {
        if hay.contains(needle) {
            return Some(format!(
                "{label}. Automated browsing paused — WARKAM never solves or bypasses CAPTCHAs."
            ));
        }
    }
    None
}

async fn fetch_cdp_json_list(port: u16) -> Result<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .map_err(|e| WarkamError::CapabilityFailed(format!("CDP HTTP connect failed: {e}")))?;
    let req =
        format!("GET /json/list HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).await?;
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    let mut header_end = None;
    let mut content_len = None;
    loop {
        let n = stream.read(&mut tmp).await?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        if header_end.is_none() {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                header_end = Some(pos + 4);
                let head = String::from_utf8_lossy(&buf[..pos]);
                for line in head.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("content-length") {
                            content_len = v.trim().parse::<usize>().ok();
                        }
                    }
                }
            }
        }
        if let (Some(he), Some(cl)) = (header_end, content_len) {
            if buf.len() >= he + cl {
                return Ok(String::from_utf8_lossy(&buf[he..he + cl]).into_owned());
            }
        }
        if buf.len() > 2 * 1024 * 1024 {
            break;
        }
    }
    let Some(he) = header_end else {
        return Err(WarkamError::CapabilityFailed(
            "Malformed CDP /json/list response".into(),
        ));
    };
    Ok(String::from_utf8_lossy(&buf[he..]).into_owned())
}

async fn launch_session() -> Result<BrowserSession> {
    let Some(binary) = find_browser_binary() else {
        return Err(WarkamError::NotImplemented {
            capability: "headless-browser".into(),
            reason: "No local Chrome, Edge, or Chromium binary found. Set WARKAM_BROWSER_BIN or install Chrome/Edge.".into(),
        });
    };
    let seq = SESSION_COUNTER.fetch_add(1, Ordering::Relaxed);
    let profile_dir =
        std::env::temp_dir().join(format!("warkam_browser_{}_{seq}", std::process::id()));
    std::fs::create_dir_all(&profile_dir)?;

    let mut cmd = Command::new(&binary);
    cmd.args([
        "--headless=new",
        "--disable-gpu",
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-extensions",
        "--disable-sync",
        "--disable-background-networking",
        "--disable-dev-shm-usage",
        "--remote-debugging-address=127.0.0.1",
        "--remote-debugging-port=0",
    ])
    .arg(format!("--window-size={VIEWPORT_W},{VIEWPORT_H}"))
    .arg(format!("--user-data-dir={}", profile_dir.display()))
    .arg("about:blank")
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .kill_on_drop(true);
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000);
    }

    let child = cmd
        .spawn()
        .map_err(|e| WarkamError::CapabilityFailed(format!("Failed to launch browser: {e}")))?;

    let active_port_file = profile_dir.join("DevToolsActivePort");
    let mut port_opt = None;
    for _ in 0..40 {
        if let Ok(content) = std::fs::read_to_string(&active_port_file) {
            if let Some(p) = content
                .lines()
                .next()
                .and_then(|l| l.trim().parse::<u16>().ok())
            {
                port_opt = Some(p);
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let Some(port) = port_opt else {
        let mut c = child;
        let _ = c.kill().await;
        let _ = std::fs::remove_dir_all(&profile_dir);
        return Err(WarkamError::CapabilityFailed(
            "Timed out waiting for headless browser DevToolsActivePort.".into(),
        ));
    };

    let mut page_ws = None;
    for _ in 0..25 {
        if let Ok(Ok(body)) =
            tokio::time::timeout(Duration::from_millis(2_000), fetch_cdp_json_list(port)).await
        {
            if let Ok(Value::Array(targets)) = serde_json::from_str::<Value>(&body) {
                if let Some(ws) = targets.iter().find_map(|t| {
                    if t.get("type").and_then(Value::as_str) == Some("page") {
                        t.get("webSocketDebuggerUrl")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    } else {
                        None
                    }
                }) {
                    page_ws = Some(ws);
                    break;
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let Some(ws_url) = page_ws else {
        let mut c = child;
        let _ = c.kill().await;
        let _ = std::fs::remove_dir_all(&profile_dir);
        return Err(WarkamError::CapabilityFailed(
            "Could not discover headless browser page target.".into(),
        ));
    };

    let mut ws = LoopbackWs::connect(&ws_url).await?;
    let _ = ws.call("Page.enable", json!({})).await?;
    let _ = ws.call("Runtime.enable", json!({})).await?;
    let _ = ws
        .call(
            "Emulation.setDeviceMetricsOverride",
            json!({
                "width": VIEWPORT_W,
                "height": VIEWPORT_H,
                "deviceScaleFactor": 1,
                "mobile": false
            }),
        )
        .await;

    Ok(BrowserSession {
        binary,
        profile_dir,
        child,
        ws,
        last_elements: Vec::new(),
        cursor_x: (VIEWPORT_W / 2) as f64,
        cursor_y: (VIEWPORT_H / 2) as f64,
        last_action: None,
        cursor_seq: 0,
    })
}

const INSPECT_DOM_JS: &str = r#"(() => {
  const txt = (document.body && document.body.innerText || "").replace(/\s+\n/g, "\n").slice(0, 3500);
  const vw = window.innerWidth || 1280;
  const vh = window.innerHeight || 720;
  const nodes = Array.from(document.querySelectorAll('a[href], button, input, textarea, select, [role="button"], [role="link"]'));
  const els = [];
  for (const el of nodes) {
    if (els.length >= 35) break;
    const r = el.getBoundingClientRect();
    if (r.width < 8 || r.height < 8) continue;
    if (r.bottom < 0 || r.top > vh || r.right < 0 || r.left > vw) continue;
    const st = getComputedStyle(el);
    if (st.visibility === 'hidden' || st.display === 'none' || Number(st.opacity) === 0) continue;
    const rawLabel = el.innerText || el.value || el.getAttribute('aria-label') || el.getAttribute('placeholder') || el.getAttribute('title') || '';
    const label = rawLabel.replace(/\s+/g, ' ').trim().slice(0, 80);
    const href = el.tagName === 'A' ? (el.href || el.getAttribute('href') || null) : null;
    if (!label && !href && el.tagName !== 'INPUT' && el.tagName !== 'TEXTAREA') continue;
    els.push({
      ref: els.length + 1,
      tag: el.tagName.toLowerCase(),
      role: (el.getAttribute('role') || '').toLowerCase(),
      text: label,
      href: href && /^https?:\/\//i.test(href) ? href.slice(0, 200) : null,
      input_type: el.tagName === 'INPUT' ? (el.type || 'text').toLowerCase() : null,
      placeholder: el.getAttribute('placeholder') ? el.getAttribute('placeholder').slice(0, 60) : null,
      x: Math.round(r.left + r.width / 2),
      y: Math.round(r.top + r.height / 2),
      w: Math.round(r.width),
      h: Math.round(r.height),
    });
  }
  return JSON.stringify({
    url: location.href,
    title: document.title || "",
    scroll_x: Math.round(window.scrollX || 0),
    scroll_y: Math.round(window.scrollY || 0),
    scroll_height: Math.round((document.documentElement && document.documentElement.scrollHeight) || 0),
    inner_height: Math.round(vh),
    text_excerpt: txt,
    elements: els,
  });
})()"#;

async fn capture_snapshot(
    session: &mut BrowserSession,
    include_shot: bool,
) -> Result<BrowserSnapshot> {
    let eval = session
        .ws
        .call(
            "Runtime.evaluate",
            json!({ "expression": INSPECT_DOM_JS, "returnByValue": true }),
        )
        .await?;
    let json_str = eval
        .pointer("/result/value")
        .and_then(Value::as_str)
        .unwrap_or("{}");
    let dom: Value = serde_json::from_str(json_str).unwrap_or_else(|_| json!({}));

    let url = dom
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or("about:blank")
        .to_string();
    let title = dom
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let text_excerpt = dom
        .get("text_excerpt")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let elements: Vec<BrowserElement> = dom
        .get("elements")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    session.last_elements = elements.clone();

    let screenshot_png_base64 = if include_shot {
        session
            .ws
            .call(
                "Page.captureScreenshot",
                json!({ "format": "png", "captureBeyondViewport": false }),
            )
            .await
            .ok()
            .and_then(|v| v.get("data").and_then(Value::as_str).map(str::to_string))
    } else {
        None
    };

    let captcha_reason = detect_captcha(&title, &text_excerpt);

    Ok(BrowserSnapshot {
        running: true,
        browser_binary: Some(session.binary.display().to_string()),
        url,
        title,
        scroll_x: dom.get("scroll_x").and_then(Value::as_f64).unwrap_or(0.0),
        scroll_y: dom.get("scroll_y").and_then(Value::as_f64).unwrap_or(0.0),
        scroll_height: dom
            .get("scroll_height")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        inner_height: dom
            .get("inner_height")
            .and_then(Value::as_f64)
            .unwrap_or(VIEWPORT_H as f64),
        viewport_width: VIEWPORT_W,
        viewport_height: VIEWPORT_H,
        cursor_x: session.cursor_x,
        cursor_y: session.cursor_y,
        last_action: session.last_action.clone(),
        cursor_seq: session.cursor_seq,
        text_excerpt,
        elements,
        screenshot_png_base64,
        captcha_detected: captcha_reason.is_some(),
        captcha_reason,
    })
}

async fn wait_for_load(session: &mut BrowserSession) {
    for _ in 0..35 {
        let ready = session
            .ws
            .call(
                "Runtime.evaluate",
                json!({ "expression": "document.readyState", "returnByValue": true }),
            )
            .await
            .ok()
            .and_then(|v| {
                v.pointer("/result/value")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            });
        if ready.as_deref() == Some("complete") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    tokio::time::sleep(Duration::from_millis(350)).await;
}

async fn navigate_checked(session: &mut BrowserSession, raw_url: &str) -> Result<String> {
    let url = validate_browse_url(raw_url)?;
    let _ = session
        .ws
        .call("Page.navigate", json!({ "url": url }))
        .await?;
    wait_for_load(session).await;
    let final_url = session
        .ws
        .call(
            "Runtime.evaluate",
            json!({ "expression": "location.href", "returnByValue": true }),
        )
        .await
        .ok()
        .and_then(|v| {
            v.pointer("/result/value")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_default();
    if final_url != "about:blank"
        && !final_url.is_empty()
        && validate_browse_url(&final_url).is_err()
    {
        let _ = session
            .ws
            .call("Page.navigate", json!({ "url": "about:blank" }))
            .await;
        return Err(WarkamError::Unauthorized(format!(
            "Redirect to blocked internal or unsupported URL '{final_url}' was stopped."
        )));
    }
    Ok(if final_url.is_empty() { url } else { final_url })
}

fn clamp_point(x: f64, y: f64) -> (f64, f64) {
    let cx = if x.is_finite() {
        x.clamp(0.0, (VIEWPORT_W - 1) as f64)
    } else {
        (VIEWPORT_W / 2) as f64
    };
    let cy = if y.is_finite() {
        y.clamp(0.0, (VIEWPORT_H - 1) as f64)
    } else {
        (VIEWPORT_H / 2) as f64
    };
    (cx.round(), cy.round())
}

fn record_cursor(session: &mut BrowserSession, x: f64, y: f64, action: &str) {
    session.cursor_x = x;
    session.cursor_y = y;
    session.last_action = Some(action.to_string());
    session.cursor_seq = session.cursor_seq.saturating_add(1);
}

async fn dispatch_move(session: &mut BrowserSession, x: f64, y: f64) -> Result<(f64, f64)> {
    let (cx, cy) = clamp_point(x, y);
    let _ = session
        .ws
        .call(
            "Input.dispatchMouseEvent",
            json!({ "type": "mouseMoved", "x": cx, "y": cy }),
        )
        .await?;
    record_cursor(session, cx, cy, "hover");
    tokio::time::sleep(Duration::from_millis(120)).await;
    Ok((cx, cy))
}

async fn dispatch_click(
    session: &mut BrowserSession,
    x: f64,
    y: f64,
    button: &str,
    click_count: u32,
) -> Result<(f64, f64)> {
    let (cx, cy) = clamp_point(x, y);
    let _ = session
        .ws
        .call(
            "Input.dispatchMouseEvent",
            json!({ "type": "mouseMoved", "x": cx, "y": cy }),
        )
        .await?;
    let _ = session
        .ws
        .call(
            "Input.dispatchMouseEvent",
            json!({ "type": "mousePressed", "x": cx, "y": cy, "button": button, "clickCount": click_count }),
        )
        .await?;
    let _ = session
        .ws
        .call(
            "Input.dispatchMouseEvent",
            json!({ "type": "mouseReleased", "x": cx, "y": cy, "button": button, "clickCount": click_count }),
        )
        .await?;
    let label = if button == "right" {
        "right_click"
    } else if click_count >= 2 {
        "double_click"
    } else {
        "click"
    };
    record_cursor(session, cx, cy, label);
    tokio::time::sleep(Duration::from_millis(450)).await;
    Ok((cx, cy))
}

async fn dispatch_drag(
    session: &mut BrowserSession,
    from_x: f64,
    from_y: f64,
    to_x: f64,
    to_y: f64,
) -> Result<((f64, f64), (f64, f64))> {
    let (sx, sy) = clamp_point(from_x, from_y);
    let (ex, ey) = clamp_point(to_x, to_y);
    let _ = session
        .ws
        .call(
            "Input.dispatchMouseEvent",
            json!({ "type": "mouseMoved", "x": sx, "y": sy }),
        )
        .await?;
    let _ = session
        .ws
        .call(
            "Input.dispatchMouseEvent",
            json!({ "type": "mousePressed", "x": sx, "y": sy, "button": "left", "clickCount": 1 }),
        )
        .await?;
    let steps = 6u32;
    for i in 1..=steps {
        let t = f64::from(i) / f64::from(steps);
        let mx = (sx + (ex - sx) * t).round();
        let my = (sy + (ey - sy) * t).round();
        let _ = session
            .ws
            .call(
                "Input.dispatchMouseEvent",
                json!({ "type": "mouseMoved", "x": mx, "y": my, "button": "left", "buttons": 1 }),
            )
            .await?;
        tokio::time::sleep(Duration::from_millis(24)).await;
    }
    let _ = session
        .ws
        .call(
            "Input.dispatchMouseEvent",
            json!({ "type": "mouseReleased", "x": ex, "y": ey, "button": "left", "clickCount": 1 }),
        )
        .await?;
    record_cursor(session, ex, ey, "drag");
    tokio::time::sleep(Duration::from_millis(250)).await;
    Ok(((sx, sy), (ex, ey)))
}

async fn dispatch_wheel(
    session: &mut BrowserSession,
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
) -> Result<(f64, f64)> {
    let (cx, cy) = clamp_point(x, y);
    let cdx = if dx.is_finite() {
        dx.clamp(-2400.0, 2400.0)
    } else {
        0.0
    };
    let cdy = if dy.is_finite() {
        dy.clamp(-2400.0, 2400.0)
    } else {
        0.0
    };
    let _ = session
        .ws
        .call(
            "Input.dispatchMouseEvent",
            json!({ "type": "mouseWheel", "x": cx, "y": cy, "deltaX": cdx, "deltaY": cdy }),
        )
        .await?;
    record_cursor(session, cx, cy, "scroll");
    tokio::time::sleep(Duration::from_millis(220)).await;
    Ok((cx, cy))
}

fn resolve_named_key(name: &str) -> Result<(&'static str, &'static str, u32)> {
    let entry = match name.trim() {
        "Enter" => ("Enter", "Enter", 13),
        "Escape" => ("Escape", "Escape", 27),
        "Tab" => ("Tab", "Tab", 9),
        "Backspace" => ("Backspace", "Backspace", 8),
        "ArrowDown" => ("ArrowDown", "ArrowDown", 40),
        "ArrowUp" => ("ArrowUp", "ArrowUp", 38),
        "PageDown" => ("PageDown", "PageDown", 34),
        "PageUp" => ("PageUp", "PageUp", 33),
        "Space" | " " => (" ", "Space", 32),
        "f" | "F" => ("f", "KeyF", 70),
        "k" | "K" => ("k", "KeyK", 75),
        "m" | "M" => ("m", "KeyM", 77),
        "j" | "J" => ("j", "KeyJ", 74),
        "l" | "L" => ("l", "KeyL", 76),
        other => {
            return Err(WarkamError::Validation(format!(
                "Unsupported key '{other}'. Use Enter, Escape, Tab, Backspace, ArrowDown, ArrowUp, PageDown, PageUp, Space, f, k, m, j, or l."
            )));
        }
    };
    Ok(entry)
}

async fn dispatch_named_key(session: &mut BrowserSession, name: &str) -> Result<()> {
    let (key, code, vk) = resolve_named_key(name)?;
    let _ = session
        .ws
        .call(
            "Input.dispatchKeyEvent",
            json!({ "type": "keyDown", "key": key, "code": code, "windowsVirtualKeyCode": vk }),
        )
        .await?;
    let _ = session
        .ws
        .call(
            "Input.dispatchKeyEvent",
            json!({ "type": "keyUp", "key": key, "code": code, "windowsVirtualKeyCode": vk }),
        )
        .await?;
    tokio::time::sleep(Duration::from_millis(300)).await;
    Ok(())
}

async fn ensure_allowed(
    k: &SharedKernel,
    action_name: &str,
) -> std::result::Result<(), (StatusCode, Json<Value>)> {
    let kernel = k.lock().await;
    kernel
        .emergency_stop
        .check(action_name)
        .map_err(err_response)?;
    if kernel.config.privacy_strict {
        return Err(err_response(WarkamError::Unauthorized(
            "Headless browser egress is blocked when privacy_strict is enabled.".into(),
        )));
    }
    Ok(())
}

pub async fn status_or_start_info(Extension(k): Extension<SharedKernel>) -> ApiResult {
    let privacy_strict = {
        let kernel = k.lock().await;
        kernel.config.privacy_strict
    };
    let mut guard = global_browser().lock().await;
    if let Some(session) = guard.as_mut() {
        let snap = capture_snapshot(session, true)
            .await
            .map_err(err_response)?;
        return Ok((
            StatusCode::OK,
            Json(json!({
                "available": true,
                "privacy_strict": privacy_strict,
                "state": snap,
            })),
        ));
    }
    let bin = find_browser_binary().map(|p| p.display().to_string());
    Ok((
        StatusCode::OK,
        Json(json!({
            "available": bin.is_some(),
            "privacy_strict": privacy_strict,
            "state": {
                "running": false,
                "browser_binary": bin,
                "url": "about:blank",
                "title": "",
                "scroll_x": 0,
                "scroll_y": 0,
                "scroll_height": 0,
                "inner_height": VIEWPORT_H,
                "viewport_width": VIEWPORT_W,
                "viewport_height": VIEWPORT_H,
                "cursor_x": (VIEWPORT_W / 2),
                "cursor_y": (VIEWPORT_H / 2),
                "last_action": null,
                "cursor_seq": 0,
                "text_excerpt": "",
                "elements": [],
                "screenshot_png_base64": null,
                "captcha_detected": false,
                "captcha_reason": null,
            }
        })),
    ))
}

pub async fn start(Extension(k): Extension<SharedKernel>) -> ApiResult {
    ensure_allowed(&k, "browser start").await?;
    let mut guard = global_browser().lock().await;
    if guard.is_none() {
        let session = launch_session().await.map_err(err_response)?;
        *guard = Some(session);
        let kernel = k.lock().await;
        let _ = kernel.audit.record(
            None,
            "api-browser",
            "browser.start",
            "ok",
            json!({ "viewport": format!("{VIEWPORT_W}x{VIEWPORT_H}") }),
        );
    }
    let session = match guard.as_mut() {
        Some(s) => s,
        None => {
            return Err(err_response(WarkamError::CapabilityFailed(
                "browser session unavailable".into(),
            )))
        }
    };
    let snap = capture_snapshot(session, true)
        .await
        .map_err(err_response)?;
    Ok((
        StatusCode::OK,
        Json(serde_json::to_value(snap).unwrap_or_default()),
    ))
}

pub async fn stop(Extension(k): Extension<SharedKernel>) -> ApiResult {
    let mut guard = global_browser().lock().await;
    if let Some(mut session) = guard.take() {
        let _ = tokio::time::timeout(
            Duration::from_millis(1_500),
            session.ws.call("Browser.close", json!({})),
        )
        .await;
        let _ = tokio::time::timeout(Duration::from_millis(1_500), session.child.wait()).await;
        let _ = session.child.kill().await;
        let dir = session.profile_dir.clone();
        tokio::time::sleep(Duration::from_millis(150)).await;
        let _ = std::fs::remove_dir_all(dir);
        let kernel = k.lock().await;
        let _ = kernel
            .audit
            .record(None, "api-browser", "browser.stop", "ok", json!({}));
    }
    Ok((StatusCode::OK, Json(json!({ "running": false }))))
}

#[derive(Debug, Deserialize)]
pub struct NavigatePayload {
    url: String,
}

/// Read-only headless browser helper for permission-gated chat tool calls.
/// Does NOT lock `SharedKernel` so it cannot deadlock when invoked from inside `execute_prepared`.
pub async fn browse_for_chat(url: String, scroll: Option<String>) -> Result<Value> {
    let validated_url = validate_browse_url(&url)?;
    let mut guard = global_browser().lock().await;
    if guard.is_none() {
        *guard = Some(launch_session().await?);
    }
    let session = guard
        .as_mut()
        .ok_or_else(|| WarkamError::CapabilityFailed("browser session unavailable".into()))?;
    let final_url = navigate_checked(session, &validated_url).await?;
    if let Some(dir) = scroll.as_deref() {
        let payload = ActionPayload {
            action: "scroll".into(),
            direction: Some(dir.to_string()),
            amount: Some(640),
            ref_id: None,
            x: None,
            y: None,
            to_x: None,
            to_y: None,
            delta_x: None,
            delta_y: None,
            text: None,
            submit: false,
            key: None,
            url: None,
        };
        let _ = apply_action(session, &payload).await?;
    }
    let snap = capture_snapshot(session, false).await?;
    Ok(json!({
        "url": final_url,
        "title": snap.title,
        "scroll_y": snap.scroll_y,
        "scroll_height": snap.scroll_height,
        "captcha_detected": snap.captcha_detected,
        "captcha_reason": snap.captcha_reason,
        "text_excerpt": snap.text_excerpt.chars().take(1800).collect::<String>(),
        "links": snap.elements.iter().take(12).map(|e| json!({
            "ref": e.ref_id,
            "tag": e.tag,
            "text": e.text.chars().take(80).collect::<String>(),
            "href": e.href,
        })).collect::<Vec<_>>(),
    }))
}

pub async fn navigate(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<NavigatePayload>,
) -> ApiResult {
    ensure_allowed(&k, "browser navigate").await?;
    let validated_url = validate_browse_url(&payload.url).map_err(err_response)?;
    let mut guard = global_browser().lock().await;
    if guard.is_none() {
        *guard = Some(launch_session().await.map_err(err_response)?);
    }
    let session = match guard.as_mut() {
        Some(s) => s,
        None => {
            return Err(err_response(WarkamError::CapabilityFailed(
                "browser session unavailable".into(),
            )))
        }
    };
    let final_url = navigate_checked(session, &validated_url)
        .await
        .map_err(err_response)?;
    let snap = capture_snapshot(session, true)
        .await
        .map_err(err_response)?;
    let kernel = k.lock().await;
    let _ = kernel.audit.record(
        None,
        "api-browser",
        "browser.navigate",
        "ok",
        json!({ "url": final_url, "title": snap.title }),
    );
    Ok((
        StatusCode::OK,
        Json(serde_json::to_value(snap).unwrap_or_default()),
    ))
}

#[derive(Debug, Deserialize)]
pub struct ActionPayload {
    action: String,
    #[serde(default)]
    direction: Option<String>,
    #[serde(default)]
    amount: Option<i32>,
    #[serde(default, rename = "ref")]
    ref_id: Option<usize>,
    #[serde(default)]
    x: Option<f64>,
    #[serde(default)]
    y: Option<f64>,
    #[serde(default)]
    to_x: Option<f64>,
    #[serde(default)]
    to_y: Option<f64>,
    #[serde(default)]
    delta_x: Option<f64>,
    #[serde(default)]
    delta_y: Option<f64>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    submit: bool,
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    url: Option<String>,
}

async fn apply_action(session: &mut BrowserSession, payload: &ActionPayload) -> Result<String> {
    match payload.action.trim().to_ascii_lowercase().as_str() {
        "navigate" => {
            let u = payload
                .url
                .as_deref()
                .ok_or_else(|| WarkamError::Validation("navigate requires 'url'".into()))?;
            let final_url = navigate_checked(session, u).await?;
            Ok(format!("navigated to {final_url}"))
        }
        "scroll" => {
            if payload.delta_x.is_some() || payload.delta_y.is_some() {
                let wx = payload.x.unwrap_or(session.cursor_x);
                let wy = payload.y.unwrap_or(session.cursor_y);
                let dx = payload.delta_x.unwrap_or(0.0);
                let dy = payload.delta_y.unwrap_or(0.0);
                let (cx, cy) = dispatch_wheel(session, wx, wy, dx, dy).await?;
                return Ok(format!("wheel ({dx:.0}, {dy:.0}) at ({cx:.0}, {cy:.0})"));
            }
            let amount = payload.amount.unwrap_or(520).clamp(50, 2000);
            let dir = payload
                .direction
                .as_deref()
                .unwrap_or("down")
                .to_ascii_lowercase();
            let expr = match dir.as_str() {
                "up" => format!("window.scrollBy(0, -{amount})"),
                "left" => format!("window.scrollBy(-{amount}, 0)"),
                "right" => format!("window.scrollBy({amount}, 0)"),
                "top" => "window.scrollTo(0, 0)".to_string(),
                "bottom" => "window.scrollTo(0, document.documentElement.scrollHeight)".to_string(),
                _ => format!("window.scrollBy(0, {amount})"),
            };
            let _ = session
                .ws
                .call("Runtime.evaluate", json!({ "expression": expr }))
                .await?;
            record_cursor(session, session.cursor_x, session.cursor_y, "scroll");
            tokio::time::sleep(Duration::from_millis(250)).await;
            Ok(format!("scrolled {dir}"))
        }
        "move" | "hover" => {
            let (x, y, desc) = if let Some(rid) = payload.ref_id {
                let el = session
                    .last_elements
                    .iter()
                    .find(|e| e.ref_id == rid)
                    .ok_or_else(|| {
                        WarkamError::Validation(format!(
                            "Element ref [{rid}] is not in current view."
                        ))
                    })?;
                (el.x, el.y, format!("hovered [{rid}] {}", el.text))
            } else if let (Some(x), Some(y)) = (payload.x, payload.y) {
                (x, y, format!("moved cursor to ({x:.0}, {y:.0})"))
            } else {
                return Err(WarkamError::Validation(
                    "move/hover requires either 'ref' or ('x', 'y') coordinates.".into(),
                ));
            };
            dispatch_move(session, x, y).await?;
            Ok(desc)
        }
        "drag" => {
            let (Some(sx), Some(sy), Some(ex), Some(ey)) =
                (payload.x, payload.y, payload.to_x, payload.to_y)
            else {
                return Err(WarkamError::Validation(
                    "drag requires ('x', 'y', 'to_x', 'to_y') coordinates.".into(),
                ));
            };
            let ((csx, csy), (cex, cey)) = dispatch_drag(session, sx, sy, ex, ey).await?;
            Ok(format!(
                "dragged ({csx:.0}, {csy:.0}) → ({cex:.0}, {cey:.0})"
            ))
        }
        "click" | "double_click" | "right_click" => {
            let act_name = payload.action.trim().to_ascii_lowercase();
            let (button, click_count, verb) = match act_name.as_str() {
                "right_click" => ("right", 1, "right-clicked"),
                "double_click" => ("left", 2, "double-clicked"),
                _ => ("left", 1, "clicked"),
            };
            let (x, y, desc) = if let Some(rid) = payload.ref_id {
                let el = session
                    .last_elements
                    .iter()
                    .find(|e| e.ref_id == rid)
                    .ok_or_else(|| {
                        WarkamError::Validation(format!(
                            "Element ref [{rid}] is not in current view."
                        ))
                    })?;
                (el.x, el.y, format!("{verb} [{rid}] {}", el.text))
            } else if let (Some(x), Some(y)) = (payload.x, payload.y) {
                (x, y, format!("{verb} ({x:.0}, {y:.0})"))
            } else {
                return Err(WarkamError::Validation(format!(
                    "{act_name} requires either 'ref' or ('x', 'y') coordinates."
                )));
            };
            dispatch_click(session, x, y, button, click_count).await?;
            wait_for_load(session).await;
            let cur_url = session
                .ws
                .call(
                    "Runtime.evaluate",
                    json!({ "expression": "location.href", "returnByValue": true }),
                )
                .await
                .ok()
                .and_then(|v| {
                    v.pointer("/result/value")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .unwrap_or_default();
            if cur_url != "about:blank"
                && !cur_url.is_empty()
                && validate_browse_url(&cur_url).is_err()
            {
                let _ = session
                    .ws
                    .call("Page.navigate", json!({ "url": "about:blank" }))
                    .await;
                return Err(WarkamError::Unauthorized(format!(
                    "Click navigated to blocked URL '{cur_url}' and was reset."
                )));
            }
            Ok(desc)
        }
        "type" => {
            let text = payload
                .text
                .as_deref()
                .ok_or_else(|| WarkamError::Validation("type requires 'text'".into()))?;
            if text.len() > 2000 {
                return Err(WarkamError::Validation(
                    "Typed text must be <= 2000 chars.".into(),
                ));
            }
            if let Some(rid) = payload.ref_id {
                let el = session
                    .last_elements
                    .iter()
                    .find(|e| e.ref_id == rid)
                    .ok_or_else(|| {
                        WarkamError::Validation(format!(
                            "Element ref [{rid}] is not in current view."
                        ))
                    })?;
                dispatch_click(session, el.x, el.y, "left", 1).await?;
            }
            let _ = session
                .ws
                .call("Input.insertText", json!({ "text": text }))
                .await?;
            record_cursor(session, session.cursor_x, session.cursor_y, "type");
            if payload.submit {
                dispatch_named_key(session, "Enter").await?;
                wait_for_load(session).await;
            }
            Ok(format!(
                "typed {} chars{}",
                text.len(),
                if payload.submit { " + Enter" } else { "" }
            ))
        }
        "key" => {
            let k = payload
                .key
                .as_deref()
                .ok_or_else(|| WarkamError::Validation("key requires 'key'".into()))?;
            dispatch_named_key(session, k).await?;
            record_cursor(session, session.cursor_x, session.cursor_y, "key");
            Ok(format!("pressed {k}"))
        }
        "back" | "forward" => {
            let hist = session
                .ws
                .call("Page.getNavigationHistory", json!({}))
                .await?;
            let cur = hist
                .get("currentIndex")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let target_idx = if payload.action.eq_ignore_ascii_case("back") {
                cur - 1
            } else {
                cur + 1
            };
            if let Some(entry_id) = hist
                .get("entries")
                .and_then(Value::as_array)
                .and_then(|arr| usize::try_from(target_idx).ok().and_then(|i| arr.get(i)))
                .and_then(|e| e.get("id").and_then(Value::as_i64))
            {
                let _ = session
                    .ws
                    .call(
                        "Page.navigateToHistoryEntry",
                        json!({ "entryId": entry_id }),
                    )
                    .await?;
                wait_for_load(session).await;
            }
            Ok(format!("history {}", payload.action))
        }
        "reload" => {
            let _ = session.ws.call("Page.reload", json!({})).await?;
            wait_for_load(session).await;
            Ok("reloaded page".into())
        }
        "screenshot" => Ok("captured screenshot".into()),
        other => Err(WarkamError::Validation(format!(
            "Unsupported browser action '{other}'."
        ))),
    }
}

pub async fn action(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<ActionPayload>,
) -> ApiResult {
    ensure_allowed(&k, "browser action").await?;
    let mut guard = global_browser().lock().await;
    let Some(session) = guard.as_mut() else {
        return Err(err_response(WarkamError::Validation(
            "Headless browser is not running. Click Start Browser first.".into(),
        )));
    };
    let summary = apply_action(session, &payload)
        .await
        .map_err(err_response)?;
    let snap = capture_snapshot(session, true)
        .await
        .map_err(err_response)?;
    let kernel = k.lock().await;
    let _ = kernel.audit.record(
        None,
        "api-browser",
        "browser.action",
        "ok",
        json!({ "action": payload.action, "summary": summary, "url": snap.url }),
    );
    Ok((
        StatusCode::OK,
        Json(json!({ "summary": summary, "state": snap })),
    ))
}

#[derive(Debug, Deserialize)]
pub struct AgentStepPayload {
    goal: String,
    #[serde(default)]
    provider: Option<String>,
}

fn extract_json_object(raw: &str) -> Option<Value> {
    let trimmed = raw.trim();
    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
        if v.is_object() {
            return Some(v);
        }
    }
    let start = trimmed.find('{')?;
    let end = trimmed.rfind('}')?;
    if end > start {
        serde_json::from_str::<Value>(&trimmed[start..=end]).ok()
    } else {
        None
    }
}

pub async fn agent_step(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<AgentStepPayload>,
) -> ApiResult {
    ensure_allowed(&k, "browser agent-step").await?;
    let goal = payload.goal.trim().to_string();
    if goal.is_empty() {
        return Err(err_response(WarkamError::Validation(
            "Provide a browser goal before running an agent step.".into(),
        )));
    }
    let mut guard = global_browser().lock().await;
    if guard.is_none() {
        *guard = Some(launch_session().await.map_err(err_response)?);
    }
    let session = match guard.as_mut() {
        Some(s) => s,
        None => {
            return Err(err_response(WarkamError::CapabilityFailed(
                "browser session unavailable".into(),
            )))
        }
    };
    let snap = capture_snapshot(session, true)
        .await
        .map_err(err_response)?;
    if snap.captcha_detected {
        return Ok((
            StatusCode::OK,
            Json(json!({
                "done": true,
                "paused_for_captcha": true,
                "action_taken": "paused",
                "reason": snap.captcha_reason.clone().unwrap_or_else(|| "CAPTCHA detected; paused.".into()),
                "state": snap,
            })),
        ));
    }

    let elems_text: String = snap
        .elements
        .iter()
        .take(25)
        .map(|e| {
            let extra = e
                .href
                .as_deref()
                .map(|h| format!(" href={h}"))
                .or_else(|| {
                    e.placeholder
                        .as_deref()
                        .map(|p| format!(" placeholder={p}"))
                })
                .unwrap_or_default();
            format!("[{}] <{}> \"{}\"{extra}", e.ref_id, e.tag, e.text)
        })
        .collect::<Vec<_>>()
        .join("\n");
    let page_raw = format!(
        "URL: {}\nTitle: {}\nScroll: {}/{}px (view {}px)\nVisible text:\n{}\nInteractive elements:\n{}",
        snap.url,
        snap.title,
        snap.scroll_y,
        snap.scroll_height,
        snap.inner_height,
        snap.text_excerpt.chars().take(1600).collect::<String>(),
        elems_text
    );
    let guarded_page = PromptBoundaryGuard::wrap_untrusted(
        "browser-page",
        &page_raw,
        DataTrustLevel::ExternalUntrusted,
    );
    let prompt = format!(
        "Goal: {goal}\n\n{}\n\nReply ONLY with one valid JSON object choosing the single next action:\n{{\"action\":\"navigate|click|type|scroll|back|done\",\"url\":\"https://...\",\"ref\":1,\"text\":\"...\",\"submit\":true,\"direction\":\"down\",\"reason\":\"short reason\"}}",
        guarded_page.bounded_content
    );

    let (provider_id, resp) = {
        let kernel = k.lock().await;
        let preferred = payload
            .provider
            .clone()
            .filter(|s| !s.trim().is_empty() && s != "auto")
            .or_else(|| kernel.config.preferred_provider.clone());
        // Page snapshots can contain personal information. Keep control local.
        let ctx = RoutingContext {
            require_local_only: true,
            require_privacy: true,
            cost_limit_usd: 0.0,
            preferred_provider: preferred,
            required_capability: ModelCapabilityKind::Language,
            ..RoutingContext::default()
        };
        let req = InferenceRequest {
            objective: goal.clone(),
            prompt,
            system_prefix: Some(
                "You are WARKAM's bounded browser controller. Choose one safe JSON action from the listed refs or a public https:// URL. Never bypass CAPTCHAs or visit internal IPs. Return only JSON.".into(),
            ),
            max_tokens: 180,
            temperature: 0.0,
            ..InferenceRequest::default()
        };
        let (decision, out) = kernel
            .gateway
            .infer_routed(&ctx, &req)
            .await
            .map_err(err_response)?;
        (decision.selected_provider_id, out)
    };

    let Some(cmd_json) = extract_json_object(&resp.output_text) else {
        return Ok((
            StatusCode::OK,
            Json(json!({
                "done": true,
                "action_taken": "none",
                "provider": provider_id,
                "reason": format!("Model did not return a JSON action: {}", resp.output_text.chars().take(180).collect::<String>()),
                "state": snap,
            })),
        ));
    };
    let act = cmd_json
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("done")
        .to_ascii_lowercase();
    let reason = cmd_json
        .get("reason")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if act == "done" {
        return Ok((
            StatusCode::OK,
            Json(json!({
                "done": true,
                "action_taken": "done",
                "provider": provider_id,
                "reason": reason,
                "state": snap,
            })),
        ));
    }
    let ap = ActionPayload {
        action: act.clone(),
        direction: cmd_json
            .get("direction")
            .and_then(Value::as_str)
            .map(str::to_string),
        amount: None,
        ref_id: cmd_json
            .get("ref")
            .and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok()),
        x: cmd_json.get("x").and_then(Value::as_f64),
        y: cmd_json.get("y").and_then(Value::as_f64),
        to_x: cmd_json.get("to_x").and_then(Value::as_f64),
        to_y: cmd_json.get("to_y").and_then(Value::as_f64),
        delta_x: cmd_json.get("delta_x").and_then(Value::as_f64),
        delta_y: cmd_json.get("delta_y").and_then(Value::as_f64),
        text: cmd_json
            .get("text")
            .and_then(Value::as_str)
            .map(str::to_string),
        submit: cmd_json
            .get("submit")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        key: cmd_json
            .get("key")
            .and_then(Value::as_str)
            .map(str::to_string),
        url: cmd_json
            .get("url")
            .and_then(Value::as_str)
            .map(str::to_string),
    };
    let session = match guard.as_mut() {
        Some(s) => s,
        None => {
            return Err(err_response(WarkamError::CapabilityFailed(
                "browser session unavailable".into(),
            )))
        }
    };
    let summary = apply_action(session, &ap).await.map_err(err_response)?;
    let next_snap = capture_snapshot(session, true)
        .await
        .map_err(err_response)?;
    let kernel = k.lock().await;
    let _ = kernel.audit.record(
        None,
        "api-browser",
        "browser.agent_step",
        "ok",
        json!({ "goal": goal, "provider": provider_id, "action": act, "summary": summary, "url": next_snap.url }),
    );
    Ok((
        StatusCode::OK,
        Json(json!({
            "done": false,
            "action_taken": summary,
            "provider": provider_id,
            "reason": reason,
            "state": next_snap,
        })),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_public_urls_and_blocks_ssrf_and_schemes() {
        assert_eq!(
            validate_browse_url("example.com").ok().as_deref(),
            Some("https://example.com")
        );
        assert!(validate_browse_url("https://en.wikipedia.org/wiki/Rust").is_ok());
        assert!(validate_browse_url("http://127.0.0.1:8793/api/status").is_err());
        assert!(validate_browse_url("http://localhost:11434").is_err());
        assert!(validate_browse_url("http://169.254.169.254/latest/meta-data/").is_err());
        assert!(validate_browse_url("http://192.168.1.1").is_err());
        assert!(validate_browse_url("http://10.0.0.1").is_err());
        assert!(validate_browse_url("file:///C:/Windows/win.ini").is_err());
        assert!(validate_browse_url("javascript:alert(1)").is_err());
        assert!(validate_browse_url("chrome://settings").is_err());
        assert!(detect_captcha("Security Check", "Please verify you are human").is_some());
        assert!(detect_captcha(
            "Example Domain",
            "This domain is for use in illustrative examples."
        )
        .is_none());
    }

    #[test]
    fn clamps_cursor_coordinates_and_deserializes_pointer_actions() {
        assert_eq!(clamp_point(-20.0, 9999.0), (0.0, (VIEWPORT_H - 1) as f64));
        assert_eq!(
            clamp_point(f64::NAN, f64::INFINITY),
            ((VIEWPORT_W / 2) as f64, (VIEWPORT_H / 2) as f64)
        );
        let drag: ActionPayload = serde_json::from_value(
            json!({ "action": "drag", "x": 10, "y": 20, "to_x": 300, "to_y": 400 }),
        )
        .expect("drag payload");
        assert_eq!(drag.to_x, Some(300.0));
        assert_eq!(drag.to_y, Some(400.0));
        let wheel: ActionPayload = serde_json::from_value(
            json!({ "action": "scroll", "x": 100, "y": 200, "delta_x": -120, "delta_y": 360 }),
        )
        .expect("wheel payload");
        assert_eq!(wheel.delta_x, Some(-120.0));
        assert_eq!(wheel.delta_y, Some(360.0));

        assert_eq!(resolve_named_key("f").ok(), Some(("f", "KeyF", 70)));
        assert_eq!(resolve_named_key("M").ok(), Some(("m", "KeyM", 77)));
        assert_eq!(resolve_named_key("k").ok(), Some(("k", "KeyK", 75)));
        assert!(resolve_named_key("Ctrl+Alt+Del").is_err());
    }
}
