//! Permission-governed in-app & on-device tool router for WARKAM Chat.
//!
//! Combines:
//! 1. Deterministic intent routing (reliable even on small 1.5B local models & deterministic mode)
//! 2. Optional bounded `<tool_call>{"tool":"...","args":{...}}</tool_call>` parsing for agentic LLMs
//!
//! Every tool call stays inside `PermissionEngine`, `PathGuard`, `EmergencyStop`, and `AuditLedger`.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use warkam_core::{EpistemicStatus, MemoryId, PermissionScope, Result, WarkamError};
use warkam_environment::{probe_android_device_details, EnvironmentDiscovery};
use warkam_knowledge::MemoryKind;
use warkam_resources::HardwareTelemetryCollector;

use crate::kernel::{TaskRequest, WarkamKernel};

/// Optional async callback injected by `warkam-cli` for read-only headless CDP browsing.
/// Must NOT lock `WarkamKernel` internally (avoids deadlocks during `execute_prepared`).
pub type BrowseCallback = Arc<
    dyn Fn(String, Option<String>) -> Pin<Box<dyn Future<Output = Result<Value>> + Send>>
        + Send
        + Sync,
>;

/// Lightweight snapshot of another conversation supplied by the UI (`localStorage` sessions).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CrossChatEntry {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub snippet: String,
    #[serde(default)]
    pub messages_preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatToolCall {
    pub tool: String,
    #[serde(default)]
    pub args: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatToolResult {
    pub tool: String,
    pub ok: bool,
    pub summary: String,
    pub data: Value,
}

pub fn chat_tools_system_prompt(web_allowed: bool) -> String {
    let mut lines = vec![
        "You have real permission-governed in-app and on-device tools.",
        "Available tools (invoke ONLY if needed by emitting `<tool_call>{\"tool\":\"NAME\",\"args\":{...}}</tool_call>`):",
        "- chats.list {} — list recent conversations across backend tasks & UI sessions",
        "- chats.search {\"query\":\"...\"} — search other chats for context",
        "- chats.read {\"id_or_title\":\"...\"} — read full excerpt of another chat",
        "- projects.list {} — list available projects",
        "- profile.get {} — read user profile, preferences, interests, tone, and instructions",
        "- profile.update {\"category\":\"name|role|language|tone|response_style|custom_instructions|interest|project|goal|expertise|preference|knowledge_gap|research\",\"key\":\"...\",\"value\":\"...\",\"epistemic_status\":\"user_preference|user_belief|verified_fact|hypothesis|assumption\"}",
        "- memory.search {\"query\":\"...\"} — search persistent hierarchical memories",
        "- memory.save {\"title\":\"...\",\"content\":\"...\",\"kind\":\"semantic|episodic|procedural|project|research|device\",\"pinned\":false,\"epistemic_status\":\"user_preference|user_belief|verified_fact\"}",
        "- memory.delete {\"id_or_title\":\"...\"} — remove a memory entry",
        "- automation.list {} — list saved personal objectives and schedules",
        "- automation.add_objective {\"title\":\"...\"}",
        "- automation.add_schedule {\"trigger\":\"...\",\"objective\":\"...\"}",
        "- hardware.telemetry {} — real CPU, RAM, GPU, VRAM, disk, battery, thermal status",
        "- device.discover {} — OS, WSL2, Ollama, connected ADB Android devices & read-only phone info",
        "- fs.list {\"path\":\".\"} / fs.read {\"path\":\"...\"} — workspace-sandboxed file access",
    ];
    if web_allowed {
        lines.push("- web.search {\"query\":\"...\"} — grounded web search (Wikipedia/DuckDuckGo)");
        lines.push("- browser.browse {\"url\":\"https://...\",\"scroll\":\"down|up|top|bottom\"} — headless Chrome/Edge read-only surf & scroll");
    }
    lines.push("When tool results are supplied, answer strictly from those verified values and never invent readings or chat history.");
    lines.join("\n")
}

/// Parses one or more `<tool_call>{...}</tool_call>` blocks emitted by an LLM (max 3 per turn).
pub fn parse_tool_calls(text: &str) -> Vec<ChatToolCall> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("<tool_call>") {
        let after_open = &rest[start + "<tool_call>".len()..];
        let Some(end) = after_open.find("</tool_call>") else {
            break;
        };
        let raw = after_open[..end].trim();
        let cleaned = raw
            .strip_prefix("```json")
            .or_else(|| raw.strip_prefix("```"))
            .and_then(|s| s.strip_suffix("```"))
            .unwrap_or(raw)
            .trim();
        if let Ok(call) = serde_json::from_str::<ChatToolCall>(cleaned) {
            if !call.tool.trim().is_empty() {
                out.push(call);
                if out.len() >= 3 {
                    break;
                }
            }
        }
        rest = &after_open[end + "</tool_call>".len()..];
    }
    out
}

/// Strips `<tool_call>...</tool_call>` markup from visible assistant prose.
pub fn strip_tool_call_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("<tool_call>") {
        out.push_str(&rest[..start]);
        let after = &rest[start + "<tool_call>".len()..];
        if let Some(end) = after.find("</tool_call>") {
            rest = &after[end + "</tool_call>".len()..];
        } else {
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out.trim().to_string()
}

fn extract_quoted_or_after(text: &str, markers: &[&str]) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    for m in markers {
        if let Some(idx) = lower.find(m) {
            let tail = text[idx + m.len()..]
                .trim()
                .trim_matches(|c: char| matches!(c, ':' | '-' | '"' | '\'' | '?' | '.'));
            if !tail.is_empty() {
                return Some(tail.chars().take(180).collect());
            }
        }
    }
    None
}

fn extract_first_https_url(text: &str) -> Option<String> {
    text.split_whitespace().find_map(|tok| {
        let cleaned =
            tok.trim_matches(|c: char| matches!(c, '(' | ')' | '<' | '>' | ',' | '"' | '\'' | ';'));
        if cleaned.starts_with("https://") || cleaned.starts_with("http://") {
            Some(cleaned.trim_end_matches('.').to_string())
        } else {
            None
        }
    })
}

fn slug_key(val: &str) -> String {
    let s: String = val
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let trimmed = s.trim_matches('_').to_string();
    let collapsed = trimmed
        .split('_')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    let out: String = collapsed.chars().take(40).collect();
    if out.is_empty() {
        "entry".into()
    } else {
        out
    }
}

/// Deterministic intent detector so in-app & on-device actions work reliably on every model size.
pub fn detect_intent_tools(objective: &str, web_allowed: bool) -> Vec<ChatToolCall> {
    let trimmed = objective.trim();
    let lower = trimmed.to_ascii_lowercase();
    let mut calls = Vec::new();

    // 1. Cross-chat lookup / surfing other conversations
    let asks_other_chats = [
        "other chat",
        "previous chat",
        "another chat",
        "different chat",
        "earlier chat",
        "past chat",
        "all chats",
        "my chats",
        "chat history",
        "other conversation",
        "previous conversation",
        "saved conversations",
        "across chats",
        "from my chats",
        "check context from",
    ]
    .iter()
    .any(|p| lower.contains(p));
    if asks_other_chats {
        let q = extract_quoted_or_after(
            trimmed,
            &[
                "about ",
                "regarding ",
                "mentioning ",
                "for ",
                "on ",
                "named ",
                "called ",
            ],
        );
        if let Some(query) = q.filter(|s| s.len() >= 2 && !s.eq_ignore_ascii_case("context")) {
            calls.push(ChatToolCall {
                tool: "chats.search".into(),
                args: json!({ "query": query }),
            });
        } else {
            calls.push(ChatToolCall {
                tool: "chats.list".into(),
                args: json!({}),
            });
        }
    }

    // 2. Hardware / battery / RAM / CPU / GPU / disk telemetry
    let explicit_hw_phrase = [
        "hardware status",
        "system specs",
        "my specs",
        "pc specs",
        "device status",
        "resource status",
        "free ram",
        "battery level",
        "battery percentage",
        "disk space",
        "storage left",
        "cpu usage",
        "ram usage",
        "gpu usage",
        "memory usage",
    ]
    .iter()
    .any(|p| lower.contains(p));
    let personal_or_live = [
        "my ",
        "this device",
        "this pc",
        "right now",
        "current ",
        "check ",
        "show ",
        "what is",
        "what's",
        "how much",
    ]
    .iter()
    .any(|p| lower.contains(p));
    let hw_noun = [
        "battery",
        "free ram",
        "vram",
        "gpu",
        "cpu",
        "temperature",
        "thermal",
    ]
    .iter()
    .any(|p| lower.contains(p));
    if (explicit_hw_phrase || (personal_or_live && hw_noun))
        && !lower.contains("memory.save")
        && !lower.contains("my memories")
    {
        calls.push(ChatToolCall {
            tool: "hardware.telemetry".into(),
            args: json!({}),
        });
    }

    // 3. Connected devices / Android / ADB / host environment
    let asks_devices = [
        "connected device",
        "connected android",
        "android device",
        "my phone",
        "adb device",
        "devices connected",
        "what device",
        "poco",
        "realme",
        "wsl",
        "on device",
        "device features",
        "on-device",
    ]
    .iter()
    .any(|p| lower.contains(p));
    if asks_devices {
        calls.push(ChatToolCall {
            tool: "device.discover".into(),
            args: json!({}),
        });
    }

    // 4. Profile read / update
    if let Some(name) = extract_quoted_or_after(trimmed, &["call me ", "my name is "]) {
        let short: String = name
            .split(&[',', '.', '!', '\n'][..])
            .next()
            .unwrap_or(&name)
            .trim()
            .chars()
            .take(48)
            .collect();
        if !short.is_empty() && short.split_whitespace().count() <= 4 {
            calls.push(ChatToolCall {
                tool: "profile.update".into(),
                args: json!({
                    "category": "name",
                    "key": "display_name",
                    "value": short,
                    "epistemic_status": "verified_fact",
                }),
            });
        }
    }
    if let Some(tone) = extract_quoted_or_after(
        trimmed,
        &[
            "set my tone to ",
            "change my tone to ",
            "use a tone of ",
            "prefer tone ",
        ],
    ) {
        calls.push(ChatToolCall {
            tool: "profile.update".into(),
            args: json!({
                "category": "tone",
                "key": "default",
                "value": tone,
                "epistemic_status": "user_preference",
            }),
        });
    }
    if let Some(style) = extract_quoted_or_after(
        trimmed,
        &[
            "set my style to ",
            "set my response style to ",
            "customize my response to ",
            "respond style ",
        ],
    ) {
        calls.push(ChatToolCall {
            tool: "profile.update".into(),
            args: json!({
                "category": "response_style",
                "key": "default",
                "value": style,
                "epistemic_status": "user_preference",
            }),
        });
    }
    let asks_profile = [
        "my profile",
        "about me",
        "what do you know about me",
        "my preferences",
        "my interests",
        "my settings",
        "my personalization",
    ]
    .iter()
    .any(|p| lower.contains(p));
    if asks_profile {
        calls.push(ChatToolCall {
            tool: "profile.get".into(),
            args: json!({}),
        });
    }

    // 5. Explicit memory save / read
    if let Some(fact) = extract_quoted_or_after(
        trimmed,
        &[
            "remember that ",
            "remember this:",
            "remember: ",
            "save to memory:",
            "save this to memory:",
            "add to memory:",
            "store in memory:",
        ],
    ) {
        let title: String = fact.chars().take(48).collect();
        calls.push(ChatToolCall {
            tool: "memory.save".into(),
            args: json!({
                "title": title,
                "content": fact,
                "kind": "semantic",
                "pinned": lower.contains("always") || lower.contains("pin"),
                "epistemic_status": "user_preference",
            }),
        });
    } else if [
        "my memory",
        "my memories",
        "search memory",
        "check memory",
        "in memory",
        "what did i ask you to remember",
        "what do you remember",
    ]
    .iter()
    .any(|p| lower.contains(p))
    {
        let q =
            extract_quoted_or_after(trimmed, &["about ", "for ", "matching "]).unwrap_or_default();
        calls.push(ChatToolCall {
            tool: "memory.search".into(),
            args: json!({ "query": q }),
        });
    }

    // 6. Projects & automation/schedules
    if [
        "list my projects",
        "show my projects",
        "what projects",
        "which projects",
    ]
    .iter()
    .any(|p| lower.contains(p))
    {
        calls.push(ChatToolCall {
            tool: "projects.list".into(),
            args: json!({}),
        });
    }
    if [
        "my schedules",
        "my reminders",
        "my objectives",
        "list schedules",
        "list objectives",
        "show schedules",
    ]
    .iter()
    .any(|p| lower.contains(p))
    {
        calls.push(ChatToolCall {
            tool: "automation.list".into(),
            args: json!({}),
        });
    }

    // 7. Workspace files (read-only PathGuard-contained)
    if [
        "list files",
        "show files",
        "workspace files",
        "files in workspace",
        "what files are",
    ]
    .iter()
    .any(|p| lower.contains(p))
    {
        calls.push(ChatToolCall {
            tool: "fs.list".into(),
            args: json!({ "path": "." }),
        });
    }

    // 8. Explicit URL browse / surf via localhost CDP headless browser
    if web_allowed {
        if let Some(url) = extract_first_https_url(trimmed) {
            let wants_browse = [
                "open ",
                "browse ",
                "visit ",
                "surf ",
                "scroll ",
                "read ",
                "check ",
                "inspect ",
                "summarize ",
                "fetch ",
            ]
            .iter()
            .any(|v| lower.contains(v));
            if wants_browse {
                let scroll = if lower.contains("scroll down") {
                    Some("down")
                } else if lower.contains("scroll to bottom") || lower.contains("bottom") {
                    Some("bottom")
                } else {
                    None
                };
                calls.push(ChatToolCall {
                    tool: "browser.browse".into(),
                    args: json!({ "url": url, "scroll": scroll }),
                });
            }
        }
    }

    calls.truncate(4);
    calls
}

fn parse_epistemic_opt(raw: Option<&str>, fallback: EpistemicStatus) -> EpistemicStatus {
    match raw.unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "verified_fact" => EpistemicStatus::VerifiedFact,
        "provisional_finding" => EpistemicStatus::ProvisionalFinding,
        "hypothesis" => EpistemicStatus::Hypothesis,
        "assumption" => EpistemicStatus::Assumption,
        "user_belief" => EpistemicStatus::UserBelief,
        "user_preference" => EpistemicStatus::UserPreference,
        _ => fallback,
    }
}

fn parse_memory_kind_opt(raw: Option<&str>) -> MemoryKind {
    match raw.unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "episodic" => MemoryKind::Episodic,
        "procedural" => MemoryKind::Procedural,
        "project" => MemoryKind::Project,
        "failure" => MemoryKind::Failure,
        "evidence" => MemoryKind::Evidence,
        "creative" => MemoryKind::Creative,
        "research" => MemoryKind::Research,
        "device" => MemoryKind::Device,
        "performance" => MemoryKind::Performance,
        "evolutionary" => MemoryKind::Evolutionary,
        _ => MemoryKind::Semantic,
    }
}

/// Executes a single permission-governed chat tool call against `WarkamKernel`.
pub async fn execute_chat_tool(
    kernel: &mut WarkamKernel,
    request: &TaskRequest,
    call: &ChatToolCall,
    web_allowed: bool,
    browse_cb: Option<&BrowseCallback>,
) -> ChatToolResult {
    let tool = call.tool.trim().to_ascii_lowercase();
    let args = &call.args;

    if let Err(e) = kernel.emergency_stop.check(&tool) {
        return ChatToolResult {
            tool,
            ok: false,
            summary: format!("Blocked by emergency stop: {e}"),
            data: json!({ "error": e.to_string() }),
        };
    }

    let result: Result<(String, Value)> = match tool.as_str() {
        "chats.list" => {
            let mut items: Vec<Value> = Vec::new();
            let mut seen = std::collections::HashSet::new();
            for c in &request.cross_chats {
                if seen.insert(c.id.clone()) {
                    items.push(json!({
                        "source": "session",
                        "id": c.id,
                        "title": c.title,
                        "project_id": c.project_id,
                        "updated_at": c.updated_at,
                        "snippet": c.snippet,
                    }));
                }
            }
            if let Ok(tasks) = kernel.state_store.list_tasks() {
                for t in tasks.iter().rev().take(25) {
                    if t.session_id == request.session_id {
                        continue;
                    }
                    let id = t.session_id.as_str().to_string();
                    if seen.insert(id.clone()) {
                        items.push(json!({
                            "source": "backend_task",
                            "id": id,
                            "title": t.objective.chars().take(64).collect::<String>(),
                            "updated_at": t.created_at,
                            "snippet": t.output_summary.as_deref().unwrap_or("").chars().take(180).collect::<String>(),
                        }));
                    }
                }
            }
            items.truncate(15);
            Ok((
                format!("Found {} other chat(s).", items.len()),
                json!({ "count": items.len(), "chats": items }),
            ))
        }
        "chats.search" => {
            let q = args
                .get("query")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_lowercase();
            let terms: Vec<&str> = q
                .split(|c: char| !c.is_alphanumeric())
                .filter(|t| t.len() >= 2)
                .collect();
            let mut hits: Vec<(usize, Value)> = Vec::new();
            for c in &request.cross_chats {
                let hay = format!(
                    "{} {} {} {}",
                    c.title,
                    c.project_id.as_deref().unwrap_or(""),
                    c.snippet,
                    c.messages_preview
                )
                .to_lowercase();
                let score = if terms.is_empty() {
                    1
                } else {
                    terms.iter().filter(|t| hay.contains(*t)).count()
                };
                if score > 0 {
                    hits.push((
                        score,
                        json!({
                            "source": "session",
                            "id": c.id,
                            "title": c.title,
                            "project_id": c.project_id,
                            "updated_at": c.updated_at,
                            "excerpt": if !c.messages_preview.is_empty() {
                                c.messages_preview.chars().take(480).collect::<String>()
                            } else {
                                c.snippet.chars().take(280).collect::<String>()
                            },
                        }),
                    ));
                }
            }
            if let Ok(tasks) = kernel.state_store.list_tasks() {
                for t in tasks.iter().rev().take(80) {
                    if t.session_id == request.session_id {
                        continue;
                    }
                    let summary = t.output_summary.as_deref().unwrap_or("");
                    let hay = format!("{} {}", t.objective, summary).to_lowercase();
                    let score = if terms.is_empty() {
                        0
                    } else {
                        terms.iter().filter(|tok| hay.contains(*tok)).count()
                    };
                    if score > 0 {
                        hits.push((
                            score,
                            json!({
                                "source": "backend_task",
                                "id": t.id,
                                "session": t.session_id,
                                "title": t.objective.chars().take(72).collect::<String>(),
                                "updated_at": t.created_at,
                                "excerpt": summary.chars().take(360).collect::<String>(),
                            }),
                        ));
                    }
                }
            }
            hits.sort_by_key(|a| std::cmp::Reverse(a.0));
            let matched: Vec<Value> = hits.into_iter().take(6).map(|(_, v)| v).collect();
            Ok((
                format!("{} matching chat(s) for '{}'.", matched.len(), q),
                json!({ "query": q, "count": matched.len(), "matches": matched }),
            ))
        }
        "chats.read" => {
            let needle = args
                .get("id_or_title")
                .or_else(|| args.get("id"))
                .or_else(|| args.get("title"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_lowercase();
            let found = request.cross_chats.iter().find(|c| {
                c.id.to_lowercase() == needle || (!needle.is_empty() && c.title.to_lowercase().contains(&needle))
            });
            if let Some(c) = found {
                Ok((
                    format!("Loaded chat '{}'.", c.title),
                    json!({
                        "id": c.id,
                        "title": c.title,
                        "project_id": c.project_id,
                        "updated_at": c.updated_at,
                        "messages_preview": c.messages_preview,
                    }),
                ))
            } else {
                Err(WarkamError::NotFound(format!("chat '{needle}' not found")))
            }
        }
        "projects.list" => {
            let mut names = std::collections::BTreeSet::new();
            names.insert("default".to_string());
            for c in &request.cross_chats {
                if let Some(pid) = &c.project_id {
                    if !pid.trim().is_empty() {
                        names.insert(pid.clone());
                    }
                }
            }
            let list: Vec<String> = names.into_iter().collect();
            Ok((
                format!("Found {} project(s).", list.len()),
                json!({ "projects": list }),
            ))
        }
        "profile.get" => {
            let (dir, bg) = kernel.user_profile.format_for_prompt();
            Ok((
                format!("Loaded {} profile item(s).", kernel.user_profile.items.len()),
                json!({
                    "count": kernel.user_profile.items.len(),
                    "directive": dir,
                    "background": bg,
                    "items": kernel.user_profile.items,
                }),
            ))
        }
        "profile.update" => {
            kernel
                .permission_engine
                .enforce(&request.granted_permissions, &PermissionScope::MemoryWrite)
                .and_then(|_| {
                    let category = args
                        .get("category")
                        .and_then(Value::as_str)
                        .unwrap_or("preference")
                        .trim()
                        .to_lowercase();
                    let value = args
                        .get("value")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if value.is_empty() {
                        return Err(WarkamError::Validation("profile.update requires 'value'".into()));
                    }
                    let key = args
                        .get("key")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| slug_key(&value));
                    let epistemic = parse_epistemic_opt(
                        args.get("epistemic_status").and_then(Value::as_str),
                        if category == "expertise" {
                            EpistemicStatus::UserBelief
                        } else {
                            EpistemicStatus::UserPreference
                        },
                    );
                    kernel
                        .user_profile
                        .upsert(category.clone(), key.clone(), value.clone(), epistemic)?;
                    let _ = kernel.audit.record(
                        None,
                        "chat-tool",
                        "profile.update",
                        "ok",
                        json!({ "category": category, "key": key }),
                    );
                    Ok((
                        format!("Updated profile {category}/{key} = '{value}'."),
                        json!({ "updated": true, "category": category, "key": key, "value": value, "epistemic_status": epistemic }),
                    ))
                })
        }
        "memory.list" | "memory.search" => {
            kernel
                .permission_engine
                .enforce(&request.granted_permissions, &PermissionScope::MemoryRead)
                .map(|_| {
                    let q = args
                        .get("query")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim();
                    let entries = if q.is_empty() {
                        kernel.memory.list(None).into_iter().rev().take(12).collect::<Vec<_>>()
                    } else {
                        kernel.memory.retrieve(q, 10)
                    };
                    (
                        format!("Found {} memory entry(ies).", entries.len()),
                        json!({
                            "count": entries.len(),
                            "entries": entries.iter().map(|e| json!({
                                "id": e.id,
                                "kind": e.kind,
                                "title": e.title,
                                "content": e.content,
                                "pinned": e.pinned,
                                "revision": e.revision,
                                "epistemic_status": e.epistemic_status,
                            })).collect::<Vec<_>>(),
                        }),
                    )
                })
        }
        "memory.save" => {
            if let Err(e) = kernel
                .permission_engine
                .enforce(&request.granted_permissions, &PermissionScope::MemoryWrite)
            {
                Err(e)
            } else {
                let content = args
                    .get("content")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let title = args
                    .get("title")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| content.chars().take(48).collect());
                if content.is_empty() {
                    Err(WarkamError::Validation("memory.save requires 'content'".into()))
                } else {
                    let kind = parse_memory_kind_opt(args.get("kind").and_then(Value::as_str));
                    let pinned = args.get("pinned").and_then(Value::as_bool).unwrap_or(false);
                    let epistemic = parse_epistemic_opt(
                        args.get("epistemic_status").and_then(Value::as_str),
                        EpistemicStatus::UserPreference,
                    );
                    match kernel.memory.record(
                        kind,
                        title.clone(),
                        content.clone(),
                        vec!["chat-tool".into()],
                        epistemic,
                        "chat-tool",
                        pinned,
                    ) {
                        Ok(entry) => {
                            let _ = kernel.reindex_hybrid_stores().await;
                            let _ = kernel.audit.record(
                                None,
                                "chat-tool",
                                "memory.save",
                                "ok",
                                json!({ "id": entry.id, "pinned": pinned }),
                            );
                            Ok((
                                format!("Saved memory '{}' (pinned={}).", entry.title, entry.pinned),
                                json!({ "saved": true, "entry": entry }),
                            ))
                        }
                        Err(e) => Err(e),
                    }
                }
            }
        }
        "memory.delete" => {
            let out = kernel
                .permission_engine
                .enforce(&request.granted_permissions, &PermissionScope::MemoryWrite)
                .and_then(|_| {
                    let needle = args
                        .get("id_or_title")
                        .or_else(|| args.get("id"))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim();
                    let target_id = kernel
                        .memory
                        .list(None)
                        .into_iter()
                        .find(|e| {
                            e.id.as_str() == needle || e.title.eq_ignore_ascii_case(needle)
                        })
                        .map(|e| e.id.clone());
                    let id = target_id.unwrap_or_else(|| MemoryId::from_raw(needle));
                    let removed = kernel.memory.delete(&id)?;
                    if !removed {
                        return Err(WarkamError::NotFound(format!("memory '{needle}'")));
                    }
                    let _ = kernel.audit.record(
                        None,
                        "chat-tool",
                        "memory.delete",
                        "ok",
                        json!({ "id": id }),
                    );
                    Ok((
                        format!("Deleted memory '{needle}'."),
                        json!({ "deleted": true, "id": id }),
                    ))
                });
            if out.is_ok() {
                kernel.fulltext_index = warkam_knowledge::InMemoryFullTextStore::new();
                kernel.vector_index = warkam_knowledge::InMemoryVectorStore::new(Some(64));
                let _ = kernel.reindex_hybrid_stores().await;
            }
            out
        }
        "automation.list" => Ok((
            format!(
                "{} objective(s), {} schedule(s).",
                kernel.personal.list_objectives().len(),
                kernel.personal.list_schedules().len()
            ),
            json!({
                "objectives": kernel.personal.list_objectives(),
                "schedules": kernel.personal.list_schedules(),
                "background_daemon_active": false,
            }),
        )),
        "automation.add_objective" => {
            kernel
                .permission_engine
                .enforce(&request.granted_permissions, &PermissionScope::MemoryWrite)
                .and_then(|_| {
                    let title = args
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if title.is_empty() {
                        Err(WarkamError::Validation("title required".into()))
                    } else {
                        kernel.personal.add_objective(title.clone()).map(|obj| {
                            (
                                format!("Added personal objective '{title}'."),
                                json!({ "objective": obj }),
                            )
                        })
                    }
                })
        }
        "automation.add_schedule" => {
            kernel
                .permission_engine
                .enforce(&request.granted_permissions, &PermissionScope::MemoryWrite)
                .and_then(|_| {
                    let trigger = args
                        .get("trigger")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let obj = args
                        .get("objective")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if trigger.is_empty() || obj.is_empty() {
                        Err(WarkamError::Validation("trigger and objective required".into()))
                    } else {
                        kernel.personal.schedule_task(trigger.clone(), obj.clone()).map(|sch| {
                            (
                                format!("Scheduled '{obj}' on '{trigger}' (stored; background daemon pending v0.8)."),
                                json!({ "schedule": sch, "background_daemon_active": false }),
                            )
                        })
                    }
                })
        }
        "hardware.telemetry" => {
            let snap = HardwareTelemetryCollector::new().collect(&request.workspace_root);
            let ram_summary = format!(
                "{:.1}/{:.1} GB RAM free, {} cores, profile={}",
                snap.free_ram_mb as f64 / 1024.0,
                snap.total_ram_mb as f64 / 1024.0,
                snap.cpu_cores_logical,
                snap.profile
            );
            let batt = snap
                .battery_pct
                .map(|b| format!(", battery {b:.0}%"))
                .unwrap_or_default();
            let gpu = snap
                .gpu_name
                .as_deref()
                .map(|g| format!(", GPU {g}"))
                .unwrap_or_default();
            Ok((
                format!("{ram_summary}{gpu}{batt}"),
                serde_json::to_value(snap).unwrap_or_else(|_| json!({})),
            ))
        }
        "device.discover" => kernel
            .permission_engine
            .enforce(
                &request.granted_permissions,
                &PermissionScope::EnvironmentDiscover,
            )
            .map(|_| {
                let env = EnvironmentDiscovery::discover();
                let android = probe_android_device_details();
                (
                    format!(
                        "{}/{} · WSL2={} · Ollama={} · {} Android device(s)",
                        env.os,
                        env.arch,
                        env.wsl2_available,
                        env.ollama_present,
                        env.connected_android_devices.len()
                    ),
                    json!({ "environment": env, "android_devices_detail": android }),
                )
            }),
        "fs.list" | "fs.read" | "compute.sha256" | "compute.eval_math" | "json.inspect"
        | "text.analyze" | "env.probe_os" => kernel
            .tools
            .execute(
                &tool,
                args,
                &request.workspace_root,
                &request.granted_permissions,
            )
            .map(|res| (res.summary, res.output)),
        "web.search" => {
            if !web_allowed {
                Err(WarkamError::Unauthorized(
                    "web.search blocked in Offline mode or strict privacy".into(),
                ))
            } else {
                let q = args
                    .get("query")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                let prov =
                    warkam_inference::SearchProvider::parse_opt(args.get("provider").and_then(Value::as_str));
                warkam_inference::search_web(prov, q, None)
                    .await
                    .map(|sources| {
                        (
                            format!("Found {} web source(s) for '{q}'.", sources.len()),
                            json!({ "query": q, "sources": sources }),
                        )
                    })
            }
        }
        "browser.browse" => {
            if !web_allowed {
                Err(WarkamError::Unauthorized(
                    "browser.browse blocked in Offline mode or strict privacy".into(),
                ))
            } else if let Some(cb) = browse_cb {
                let url = args
                    .get("url")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let scroll = args
                    .get("scroll")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                cb(url.clone(), scroll).await.map(|data| {
                    let title = data
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or(&url);
                    let captcha = data
                        .get("captcha_detected")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let summary = if captcha {
                        format!("Paused on CAPTCHA at '{title}'.")
                    } else {
                        format!("Browsed '{title}' ({url}).")
                    };
                    (summary, data)
                })
            } else {
                Err(WarkamError::CapabilityMissing(
                    "browser.browse bridge is only available through the WARKAM HTTP server".into(),
                ))
            }
        }
        other => Err(WarkamError::CapabilityMissing(format!(
            "tool '{other}' is not allowed or registered for chat"
        ))),
    };

    match result {
        Ok((summary, data)) => ChatToolResult {
            tool,
            ok: true,
            summary,
            data,
        },
        Err(e) => ChatToolResult {
            tool,
            ok: false,
            summary: e.to_string(),
            data: json!({ "error": e.to_string() }),
        },
    }
}

/// Concise, honest human-readable fallback built strictly from real tool results.
pub fn format_tool_results_digest(results: &[ChatToolResult]) -> String {
    let mut lines = Vec::new();
    for r in results {
        let icon = if r.ok { "✓" } else { "✕" };
        lines.push(format!("- {icon} `{}` — {}", r.tool, r.summary));
    }
    format!(
        "Executed {} tool call(s):\n{}",
        results.len(),
        lines.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_cross_chat_hardware_profile_and_memory_intents() {
        let chats = detect_intent_tools("check my other chat about embedded rust", false);
        assert!(chats.iter().any(|c| c.tool == "chats.search"));

        let hw = detect_intent_tools("what is my battery and free ram right now?", false);
        assert!(hw.iter().any(|c| c.tool == "hardware.telemetry"));

        let dev = detect_intent_tools("show connected android devices", false);
        assert!(dev.iter().any(|c| c.tool == "device.discover"));

        let mem = detect_intent_tools("remember that I prefer Rust over Python", false);
        assert!(mem.iter().any(|c| c.tool == "memory.save"));

        let tone = detect_intent_tools("set my tone to concise and technical", false);
        assert!(tone.iter().any(|c| c.tool == "profile.update"));

        let browse_off = detect_intent_tools("browse https://example.com", false);
        assert!(!browse_off.iter().any(|c| c.tool == "browser.browse"));

        let browse_on = detect_intent_tools("browse https://example.com and scroll down", true);
        assert!(browse_on.iter().any(|c| c.tool == "browser.browse"));

        // Abstract engineering prompts must NOT misfire live hardware telemetry.
        let abstract_eng = detect_intent_tools(
            "Evaluate engineering thermal and memory limits under critical pressure",
            false,
        );
        assert!(!abstract_eng.iter().any(|c| c.tool == "hardware.telemetry"));
    }

    #[test]
    fn parses_and_strips_tool_call_tags() {
        let raw = "Let me check.\n<tool_call>{\"tool\":\"hardware.telemetry\",\"args\":{}}</tool_call>\nDone.";
        let calls = parse_tool_calls(raw);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].tool, "hardware.telemetry");
        assert_eq!(strip_tool_call_tags(raw), "Let me check.\n\nDone.");
    }
}
