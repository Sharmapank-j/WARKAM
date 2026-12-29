//! Opt-in multi-source grounded web search:
//! - Wikipedia (free, zero API key — MediaWiki API)
//! - DuckDuckGo Instant Answer API (free, zero API key — summary/topic API, not HTML scraping)
//! - Google Custom Search JSON API (optional legacy key via `GOOGLE_CSE_API_KEY` + `GOOGLE_CSE_CX`;
//!   closed to new sign-ups Jan 20, 2026 and scheduled to retire Jan 1, 2027)
//!
//! Invoked only when the user explicitly opts in and neither task mode (`Offline`) nor
//! `privacy_strict` forbids outbound requests. HTML scraping and CAPTCHA bypassing are excluded.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use warkam_core::{Result, WarkamError};

use crate::http::http_request_with_headers;

const WIKIPEDIA_API_BASE: &str = "https://en.wikipedia.org/w/api.php";
const DUCKDUCKGO_API_BASE: &str = "https://api.duckduckgo.com/";
const GOOGLE_CSE_API_BASE: &str = "https://www.googleapis.com/customsearch/v1";
const USER_AGENT: &str = "WARKAM/0.1 (local-first research harness)";
const SEARCH_TIMEOUT_MS: u64 = 8_000;
const MAX_WIKI_SOURCES: usize = 2;
const MAX_TOTAL_SOURCES: usize = 3;
const MAX_EXTRACT_CHARS: usize = 1_200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SearchProvider {
    #[default]
    Auto,
    Wikipedia,
    DuckDuckGo,
    GoogleCse,
}

impl SearchProvider {
    pub fn parse_opt(raw: Option<&str>) -> Self {
        match raw.unwrap_or("").trim().to_ascii_lowercase().as_str() {
            "wikipedia" | "wiki" => Self::Wikipedia,
            "duckduckgo" | "ddg" => Self::DuckDuckGo,
            "google" | "google_cse" | "google-cse" => Self::GoogleCse,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchProviderInfo {
    pub id: String,
    pub display_name: String,
    pub available: bool,
    pub requires_key: bool,
    pub free_tier: bool,
    pub notes: String,
}

fn read_google_cse_env() -> Option<(String, String)> {
    let key = std::env::var("GOOGLE_CSE_API_KEY").ok()?;
    let cx = std::env::var("GOOGLE_CSE_CX").ok()?;
    let k = key.trim();
    let c = cx.trim();
    if k.is_empty() || c.is_empty() {
        None
    } else {
        Some((k.to_string(), c.to_string()))
    }
}

pub fn search_provider_infos() -> Vec<SearchProviderInfo> {
    let google_ready = read_google_cse_env().is_some();
    vec![
        SearchProviderInfo {
            id: "auto".into(),
            display_name: "Auto (Wikipedia + DuckDuckGo)".into(),
            available: true,
            requires_key: false,
            free_tier: true,
            notes: "Runs Wikipedia first, includes Google CSE if legacy env keys are set, and augments with DuckDuckGo Instant Answer when fewer than 2 sources match.".into(),
        },
        SearchProviderInfo {
            id: "wikipedia".into(),
            display_name: "Wikipedia".into(),
            available: true,
            requires_key: false,
            free_tier: true,
            notes: "Free, zero API key (MediaWiki extracts API). Best for encyclopedic and institutional facts.".into(),
        },
        SearchProviderInfo {
            id: "duckduckgo".into(),
            display_name: "DuckDuckGo Instant Answer".into(),
            available: true,
            requires_key: false,
            free_tier: true,
            notes: "Free, zero API key (official JSON Instant Answer API; topic summaries, not full SERP scraping).".into(),
        },
        SearchProviderInfo {
            id: "google_cse".into(),
            display_name: "Google Custom Search (Legacy Key)".into(),
            available: google_ready,
            requires_key: true,
            free_tier: true,
            notes: "100 free queries/day for existing keys only (GOOGLE_CSE_API_KEY + GOOGLE_CSE_CX). Closed to new sign-ups Jan 20, 2026 and scheduled for shutdown Jan 1, 2027. Direct Google HTML scraping is intentionally excluded.".into(),
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebSource {
    pub provider: String,
    pub title: String,
    pub url: String,
    pub extract: String,
}

/// RFC 3986 percent-encoding for URL query components.
pub fn encode_query_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_upper(b >> 4));
            out.push(hex_upper(b & 0x0f));
        }
    }
    out
}

fn encode_wiki_title_path(title: &str) -> String {
    let underscored = title.replace(' ', "_");
    let mut out = String::with_capacity(underscored.len() * 2);
    for &b in underscored.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b',' | b'(' | b')')
        {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_upper(b >> 4));
            out.push(hex_upper(b & 0x0f));
        }
    }
    out
}

fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

fn strip_format_suffix(objective: &str) -> &str {
    let trimmed = objective.trim();
    if let Some(idx) = trimmed.rfind(" (requested output format:") {
        if trimmed.ends_with(')') {
            return trimmed[..idx].trim();
        }
    }
    trimmed
}

/// Builds a concise search query, combining a short follow-up turn (e.g. "mbbs", "fees")
/// with the most recent substantive user turn from chat history.
pub fn build_search_query(objective: &str, history: &str) -> String {
    let clean = strip_format_suffix(objective);
    if clean.is_empty() {
        return String::new();
    }
    let word_count = clean.split_whitespace().count();
    let lower_clean = clean.to_ascii_lowercase();
    let is_referential_followup = word_count == 1
        || [
            "its ",
            "their ",
            "this ",
            "that ",
            "it ",
            "fees",
            "cost",
            "price",
            "courses",
            "admission",
            "programs",
            "location",
            "address",
            "campus",
            "details",
            "more",
            "timeline",
            "why",
            "how",
            "compare",
        ]
        .iter()
        .any(|m| lower_clean.starts_with(m) || lower_clean == m.trim());
    if word_count <= 4 && is_referential_followup && !history.trim().is_empty() {
        let user_turns: Vec<&str> = history
            .lines()
            .filter_map(|line| {
                let t = line.trim();
                t.strip_prefix("user ")
                    .or_else(|| t.strip_prefix("User "))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            })
            .collect();
        let is_device_or_app_turn = |s: &str| {
            let ls = s.to_ascii_lowercase();
            [
                "battery",
                "free ram",
                "ram right now",
                "hardware status",
                "my other chat",
                "my profile",
                "my memory",
                "remember that",
                "set my tone",
                "connected android",
            ]
            .iter()
            .any(|k| ls.contains(k))
        };
        let prev_subject = user_turns
            .iter()
            .rev()
            .copied()
            .filter(|s| !is_device_or_app_turn(s))
            .find(|s| s.split_whitespace().count() >= 2)
            .or_else(|| {
                user_turns
                    .iter()
                    .rev()
                    .copied()
                    .find(|s| !is_device_or_app_turn(s))
            });
        if let Some(prev) = prev_subject {
            let prev_clean: String = prev
                .split_whitespace()
                .take(10)
                .collect::<Vec<_>>()
                .join(" ");
            if !prev_clean.eq_ignore_ascii_case(clean)
                && !clean.to_lowercase().contains(&prev_clean.to_lowercase())
            {
                return format!("{prev_clean} {clean}");
            }
        }
    }
    if word_count > 4 {
        const FILLER: &[&str] = &[
            "a",
            "an",
            "the",
            "of",
            "in",
            "on",
            "to",
            "for",
            "with",
            "and",
            "or",
            "by",
            "from",
            "about",
            "into",
            "give",
            "me",
            "please",
            "tell",
            "explain",
            "describe",
            "show",
            "write",
            "provide",
            "detailed",
            "detail",
            "in-depth",
            "depth",
            "deep",
            "complete",
            "comprehensive",
            "full",
            "chronological",
            "order",
            "ordered",
            "overview",
            "summary",
            "guided",
            "analysis",
            "guide",
            "breakdown",
            "what",
            "is",
            "are",
            "how",
            "does",
            "why",
        ];
        let keywords: Vec<&str> = clean
            .split_whitespace()
            .map(|w| {
                w.trim_matches(|c: char| {
                    matches!(c, ',' | '.' | ';' | ':' | '?' | '!' | '"' | '\'')
                })
            })
            .filter(|w| !w.is_empty() && !FILLER.contains(&w.to_ascii_lowercase().as_str()))
            .take(12)
            .collect();
        if !keywords.is_empty() {
            return keywords.join(" ");
        }
    }
    clean
        .split_whitespace()
        .take(16)
        .collect::<Vec<_>>()
        .join(" ")
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut iter = text.char_indices();
    if let Some((idx, _)) = iter.nth(max_chars) {
        let cut = &text[..idx];
        let trimmed = cut.trim_end();
        format!("{trimmed}…")
    } else {
        text.trim().to_string()
    }
}

fn redact_secret(msg: &str, secret: &str) -> String {
    if secret.is_empty() {
        msg.to_string()
    } else {
        msg.replace(secret, "[REDACTED]")
    }
}

async fn wikipedia_search_titles(query: &str) -> Result<Vec<String>> {
    let url = format!(
        "{WIKIPEDIA_API_BASE}?action=query&list=search&srsearch={}&utf8=&format=json&srlimit=3",
        encode_query_component(query)
    );
    let headers = vec![("User-Agent".to_string(), USER_AGENT.to_string())];
    let (status, body) =
        http_request_with_headers("GET", &url, None, &headers, false, SEARCH_TIMEOUT_MS).await?;
    if status != 200 {
        return Err(WarkamError::InferenceError {
            provider: "wikipedia-search".into(),
            message: format!("HTTP {status} from Wikipedia search API"),
        });
    }
    let parsed: Value = serde_json::from_str(&body).map_err(|e| WarkamError::InferenceError {
        provider: "wikipedia-search".into(),
        message: format!("invalid JSON from Wikipedia search API: {e}"),
    })?;
    let mut titles = Vec::new();
    if let Some(arr) = parsed.pointer("/query/search").and_then(Value::as_array) {
        for item in arr {
            if let Some(title) = item.get("title").and_then(Value::as_str) {
                let clean = title.trim();
                if !clean.is_empty() && !titles.iter().any(|t: &String| t == clean) {
                    titles.push(clean.to_string());
                }
                if titles.len() >= MAX_WIKI_SOURCES {
                    break;
                }
            }
        }
    }
    Ok(titles)
}

async fn wikipedia_fetch_extracts(titles: &[String]) -> Result<Vec<WebSource>> {
    if titles.is_empty() {
        return Ok(Vec::new());
    }
    let joined = titles.join("|");
    let url = format!(
        "{WIKIPEDIA_API_BASE}?action=query&prop=extracts&exintro=1&explaintext=1&exchars=1200&exlimit={MAX_WIKI_SOURCES}&titles={}&redirects=1&format=json",
        encode_query_component(&joined)
    );
    let headers = vec![("User-Agent".to_string(), USER_AGENT.to_string())];
    let (status, body) =
        http_request_with_headers("GET", &url, None, &headers, false, SEARCH_TIMEOUT_MS).await?;
    if status != 200 {
        return Err(WarkamError::InferenceError {
            provider: "wikipedia-search".into(),
            message: format!("HTTP {status} from Wikipedia extracts API"),
        });
    }
    let parsed: Value = serde_json::from_str(&body).map_err(|e| WarkamError::InferenceError {
        provider: "wikipedia-search".into(),
        message: format!("invalid JSON from Wikipedia extracts API: {e}"),
    })?;
    let mut by_title = Vec::new();
    if let Some(pages) = parsed.pointer("/query/pages").and_then(Value::as_object) {
        for page in pages.values() {
            if page.get("missing").is_some() {
                continue;
            }
            let Some(title) = page.get("title").and_then(Value::as_str) else {
                continue;
            };
            let Some(extract) = page.get("extract").and_then(Value::as_str) else {
                continue;
            };
            let clean_extract = truncate_chars(extract, MAX_EXTRACT_CHARS);
            if clean_extract.is_empty() {
                continue;
            }
            by_title.push(WebSource {
                provider: "Wikipedia".to_string(),
                title: title.to_string(),
                url: format!(
                    "https://en.wikipedia.org/wiki/{}",
                    encode_wiki_title_path(title)
                ),
                extract: clean_extract,
            });
        }
    }
    // Preserve search relevance ordering instead of arbitrary JSON map key ordering.
    let mut ordered = Vec::new();
    for wanted in titles {
        if let Some(pos) = by_title
            .iter()
            .position(|src| src.title.eq_ignore_ascii_case(wanted))
        {
            ordered.push(by_title.remove(pos));
        }
    }
    ordered.extend(by_title);
    ordered.truncate(MAX_WIKI_SOURCES);
    Ok(ordered)
}

/// Runs a 2-step Wikipedia search (`list=search` -> `prop=extracts`), optionally falling back
/// to `fallback_query` if a combined follow-up query yields no articles.
pub async fn search_wikipedia(
    primary_query: &str,
    fallback_query: Option<&str>,
) -> Result<Vec<WebSource>> {
    let q = primary_query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let mut titles = wikipedia_search_titles(q).await?;
    if titles.is_empty() {
        if let Some(fb) = fallback_query
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case(q))
        {
            titles = wikipedia_search_titles(fb).await?;
        }
    }
    wikipedia_fetch_extracts(&titles).await
}

fn parse_duckduckgo_json(body: &str) -> Result<Vec<WebSource>> {
    let parsed: Value = serde_json::from_str(body).map_err(|e| WarkamError::InferenceError {
        provider: "duckduckgo-search".into(),
        message: format!("invalid JSON from DuckDuckGo Instant Answer API: {e}"),
    })?;
    let mut out = Vec::new();
    let abstract_text = parsed
        .get("AbstractText")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let abstract_url = parsed
        .get("AbstractURL")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let heading = parsed
        .get("Heading")
        .and_then(Value::as_str)
        .unwrap_or("DuckDuckGo Summary")
        .trim();
    if !abstract_text.is_empty() && abstract_url.starts_with("https://") {
        out.push(WebSource {
            provider: "DuckDuckGo".to_string(),
            title: if heading.is_empty() {
                "DuckDuckGo Summary".to_string()
            } else {
                heading.to_string()
            },
            url: abstract_url.to_string(),
            extract: truncate_chars(abstract_text, MAX_EXTRACT_CHARS),
        });
    }
    if out.len() < 2 {
        if let Some(topics) = parsed.get("RelatedTopics").and_then(Value::as_array) {
            for item in topics {
                if out.len() >= 2 {
                    break;
                }
                let text = item
                    .get("Text")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                let url = item
                    .get("FirstURL")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                if !text.is_empty() && url.starts_with("https://") {
                    let title = text
                        .split(" - ")
                        .next()
                        .map(|t| truncate_chars(t, 64))
                        .unwrap_or_else(|| "Related Topic".to_string());
                    out.push(WebSource {
                        provider: "DuckDuckGo".to_string(),
                        title,
                        url: url.to_string(),
                        extract: truncate_chars(text, MAX_EXTRACT_CHARS),
                    });
                }
            }
        }
    }
    Ok(out)
}

pub async fn search_duckduckgo(query: &str) -> Result<Vec<WebSource>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let url = format!(
        "{DUCKDUCKGO_API_BASE}?q={}&format=json&no_html=1&skip_disambig=1",
        encode_query_component(q)
    );
    let headers = vec![("User-Agent".to_string(), USER_AGENT.to_string())];
    let (status, body) =
        http_request_with_headers("GET", &url, None, &headers, false, SEARCH_TIMEOUT_MS).await?;
    if !matches!(status, 200 | 202) {
        return Err(WarkamError::InferenceError {
            provider: "duckduckgo-search".into(),
            message: format!("HTTP {status} from DuckDuckGo Instant Answer API"),
        });
    }
    parse_duckduckgo_json(&body)
}

fn parse_google_cse_json(body: &str) -> Result<Vec<WebSource>> {
    let parsed: Value = serde_json::from_str(body).map_err(|e| WarkamError::InferenceError {
        provider: "google-cse".into(),
        message: format!("invalid JSON from Google Custom Search API: {e}"),
    })?;
    let mut out = Vec::new();
    if let Some(items) = parsed.get("items").and_then(Value::as_array) {
        for item in items.iter().take(3) {
            let link = item
                .get("link")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if !link.starts_with("https://") && !link.starts_with("http://") {
                continue;
            }
            let title = item
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or(link)
                .trim();
            let snippet = item
                .get("snippet")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if snippet.is_empty() {
                continue;
            }
            out.push(WebSource {
                provider: "Google".to_string(),
                title: truncate_chars(title, 90),
                url: link.to_string(),
                extract: truncate_chars(snippet, MAX_EXTRACT_CHARS),
            });
        }
    }
    Ok(out)
}

pub async fn search_google_cse(query: &str) -> Result<Vec<WebSource>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let Some((api_key, cx)) = read_google_cse_env() else {
        return Err(WarkamError::Validation(
            "Google Custom Search requires legacy GOOGLE_CSE_API_KEY and GOOGLE_CSE_CX environment variables (closed to new sign-ups Jan 20, 2026; retiring Jan 1, 2027). Use Auto, Wikipedia, or DuckDuckGo for free zero-key search.".into(),
        ));
    };
    let url = format!(
        "{GOOGLE_CSE_API_BASE}?key={}&cx={}&q={}&num=3",
        encode_query_component(&api_key),
        encode_query_component(&cx),
        encode_query_component(q)
    );
    let headers = vec![("User-Agent".to_string(), USER_AGENT.to_string())];
    let resp = http_request_with_headers("GET", &url, None, &headers, false, SEARCH_TIMEOUT_MS)
        .await
        .map_err(|e| WarkamError::InferenceError {
            provider: "google-cse".into(),
            message: redact_secret(&e.to_string(), &api_key),
        })?;
    let (status, body) = resp;
    if status != 200 {
        let preview = truncate_chars(&redact_secret(&body, &api_key), 200);
        return Err(WarkamError::InferenceError {
            provider: "google-cse".into(),
            message: format!("HTTP {status} from Google Custom Search API: {preview}"),
        });
    }
    parse_google_cse_json(&body)
}

fn push_dedup(target: &mut Vec<WebSource>, seen: &mut HashSet<String>, sources: Vec<WebSource>) {
    for src in sources {
        if target.len() >= MAX_TOTAL_SOURCES {
            break;
        }
        let key = src.url.trim_end_matches('/').to_ascii_lowercase();
        if seen.insert(key) {
            target.push(src);
        }
    }
}

/// Searches the selected opt-in provider(s), deduplicating URLs and capping at `MAX_TOTAL_SOURCES`.
pub async fn search_web(
    provider: SearchProvider,
    primary_query: &str,
    fallback_query: Option<&str>,
) -> Result<Vec<WebSource>> {
    match provider {
        SearchProvider::Wikipedia => search_wikipedia(primary_query, fallback_query).await,
        SearchProvider::DuckDuckGo => search_duckduckgo(primary_query).await,
        SearchProvider::GoogleCse => search_google_cse(primary_query).await,
        SearchProvider::Auto => {
            let mut combined = Vec::new();
            let mut seen = HashSet::new();
            let mut first_err: Option<WarkamError> = None;

            match search_wikipedia(primary_query, fallback_query).await {
                Ok(wiki) => push_dedup(&mut combined, &mut seen, wiki),
                Err(e) => first_err = Some(e),
            }
            if read_google_cse_env().is_some() && combined.len() < MAX_TOTAL_SOURCES {
                if let Ok(google) = search_google_cse(primary_query).await {
                    push_dedup(&mut combined, &mut seen, google);
                }
            }
            if combined.len() < 2 {
                match search_duckduckgo(primary_query).await {
                    Ok(ddg) => push_dedup(&mut combined, &mut seen, ddg),
                    Err(e) => {
                        if first_err.is_none() {
                            first_err = Some(e);
                        }
                    }
                }
            }
            if combined.is_empty() {
                if let Some(err) = first_err {
                    return Err(err);
                }
            }
            Ok(combined)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_query_components_rfc3986() {
        assert_eq!(
            encode_query_component("Manipal-Tata Medical College, Jamshedpur"),
            "Manipal-Tata%20Medical%20College%2C%20Jamshedpur"
        );
        assert_eq!(encode_query_component("a&b=c|d"), "a%26b%3Dc%7Cd");
        assert_eq!(
            encode_wiki_title_path("Manipal-Tata Medical College, Jamshedpur"),
            "Manipal-Tata_Medical_College,_Jamshedpur"
        );
    }

    #[test]
    fn builds_followup_search_query_from_previous_user_turn() {
        let history = "user manipal tata medical college\nassistant Manipal Tata Medical College overview.\nuser fees\nassistant No verified fees available.";
        assert_eq!(
            build_search_query("mbbs", history),
            "manipal tata medical college mbbs"
        );
        assert_eq!(
            build_search_query("mbbs (requested output format: markdown)", history),
            "manipal tata medical college mbbs"
        );
        assert_eq!(
            build_search_query(
                "compare rust tokio async runtime schedulers across linux",
                history
            ),
            "compare rust tokio async runtime schedulers across linux"
        );
        assert_eq!(
            build_search_query(
                "Give a detailed, in-depth chronological overview and guided analysis of the James Webb Space Telescope.",
                ""
            ),
            "James Webb Space Telescope"
        );
    }

    #[test]
    fn parses_duckduckgo_and_google_cse_payloads_and_redacts_keys() {
        let ddg = r#"{"Heading":"Rust","AbstractText":"Rust is a systems language.","AbstractURL":"https://www.rust-lang.org/","RelatedTopics":[{"Text":"Cargo - build tool","FirstURL":"https://doc.rust-lang.org/cargo/"}]}"#;
        let parsed = parse_duckduckgo_json(ddg).expect("ddg json");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].provider, "DuckDuckGo");
        assert_eq!(parsed[0].title, "Rust");

        let g = r#"{"items":[{"title":"WARKAM Docs","link":"https://example.com/docs","snippet":"Verified docs snippet."},{"title":"Bad","link":"javascript:alert(1)","snippet":"ignored"}]}"#;
        let g_parsed = parse_google_cse_json(g).expect("google json");
        assert_eq!(g_parsed.len(), 1);
        assert_eq!(g_parsed[0].provider, "Google");
        assert_eq!(
            redact_secret("failed key=AIzaSecret123", "AIzaSecret123"),
            "failed key=[REDACTED]"
        );
        assert_eq!(
            SearchProvider::parse_opt(Some("ddg")),
            SearchProvider::DuckDuckGo
        );
        assert_eq!(
            SearchProvider::parse_opt(Some("google_cse")),
            SearchProvider::GoogleCse
        );
        assert_eq!(SearchProvider::parse_opt(None), SearchProvider::Auto);
    }
}
