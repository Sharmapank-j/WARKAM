//! Opt-in, zero-API-key grounded web search using the public MediaWiki API (English Wikipedia).
//! Invoked only when the user explicitly opts in and neither task mode nor runtime config is offline.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use warkam_core::{Result, WarkamError};

use crate::http::http_request_with_headers;

const WIKIPEDIA_API_BASE: &str = "https://en.wikipedia.org/w/api.php";
const USER_AGENT: &str = "WARKAM/0.1 (local-first research harness)";
const SEARCH_TIMEOUT_MS: u64 = 8_000;
const MAX_SOURCES: usize = 2;
const MAX_EXTRACT_CHARS: usize = 1_200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebSource {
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
    if word_count <= 4 && !history.trim().is_empty() {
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
        let prev_subject = user_turns
            .iter()
            .rev()
            .copied()
            .find(|s| s.split_whitespace().count() >= 2)
            .or_else(|| user_turns.last().copied());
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
                if titles.len() >= MAX_SOURCES {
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
        "{WIKIPEDIA_API_BASE}?action=query&prop=extracts&exintro=1&explaintext=1&exchars=1200&exlimit={MAX_SOURCES}&titles={}&redirects=1&format=json",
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
    ordered.truncate(MAX_SOURCES);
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
    }
}
