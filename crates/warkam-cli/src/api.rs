//! Backend HTTP API layer (Axum) clearly separated from the CLI entrypoint,
//! serving the React/TS/Vite SPA from `web/dist/` when built (with embedded `frontend/` fallback).

use crate::live::Live;
use axum::{
    extract::{Path, Query, Request},
    http::{header, HeaderValue, StatusCode, Uri},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, patch, post},
    Extension, Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Component, Path as StdPath, PathBuf};
use std::sync::{Arc, OnceLock};
use tokio::sync::Mutex;
use warkam_cognition::{CreativeIntelligenceEngine, ScientificResearchEngine};
use warkam_core::{
    canonical_subsystems, EpistemicStatus, MemoryId, OperatingMode, Result, RiskLevel, TaskId,
    WarkamError, CURRENT_VERSION, GENERATION, PRODUCT_NAME,
};
use warkam_environment::{
    default_android_evaluation, default_ecosystem_apps, EnvironmentDiscovery,
};
use warkam_inference::pocketnpu_audit_report;
use warkam_kernel::{TaskRequest, WarkamKernel};
use warkam_knowledge::{GraphKind, MemoryKind, ResourceAdaptiveKnowledgeEngine};
use warkam_resources::{ElasticIntelligenceEngine, HardwareTelemetryCollector};

const FRONTEND_INDEX_HTML: &str = include_str!("../../../frontend/index.html");
const FRONTEND_STYLES_CSS: &str = include_str!("../../../frontend/styles.css");
const FRONTEND_APP_JS: &str = include_str!("../../../frontend/app.js");
const BRAND_LOGO_SVG: &str = include_str!("../../../assets/warkam-logo.svg");

pub type SharedKernel = Arc<Mutex<WarkamKernel>>;
pub(crate) type ApiResult =
    std::result::Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)>;

pub(crate) fn err_response(err: WarkamError) -> (StatusCode, Json<Value>) {
    let status = match &err {
        WarkamError::Validation(_) => StatusCode::BAD_REQUEST,
        WarkamError::NotFound(_) => StatusCode::NOT_FOUND,
        WarkamError::BudgetExhausted(_) => StatusCode::UNPROCESSABLE_ENTITY,
        WarkamError::Unauthorized(_)
        | WarkamError::PolicyViolation(_)
        | WarkamError::ProtectedBoundary(_) => StatusCode::FORBIDDEN,
        WarkamError::EmergencyStop(_) => StatusCode::LOCKED,
        WarkamError::AwaitingAuthorization(_) => StatusCode::ACCEPTED,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (status, Json(json!({ "error": err.to_string() })))
}

static WEB_DIR_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

fn find_web_dist_dir() -> Option<PathBuf> {
    if let Some(dir) = WEB_DIR_OVERRIDE.get() {
        if dir.join("index.html").is_file() {
            return dir.canonicalize().ok();
        }
    }
    if let Ok(env_dir) = std::env::var("WARKAM_WEB_DIR") {
        let p = PathBuf::from(env_dir.trim());
        if p.join("index.html").is_file() {
            return p.canonicalize().ok();
        }
    }
    let candidates = [
        PathBuf::from("web/dist"),
        PathBuf::from("../web/dist"),
        PathBuf::from("../../web/dist"),
    ];
    for c in candidates {
        if c.join("index.html").is_file() {
            return c.canonicalize().ok();
        }
    }
    None
}

fn content_type_for_path(path: &StdPath) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

fn is_safe_relative(path: &str) -> bool {
    let trimmed = path.trim_start_matches('/');
    !trimmed.contains('\0')
        && StdPath::new(trimmed)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

async fn serve_spa_or_fallback(uri: Uri) -> Response {
    let req_path = uri.path();

    // Explicit legacy assets remain available even when web/dist is absent.
    if req_path == "/logo.svg" {
        return (
            [(header::CONTENT_TYPE, "image/svg+xml; charset=utf-8")],
            BRAND_LOGO_SVG,
        )
            .into_response();
    }

    if let Some(dist_root) = find_web_dist_dir() {
        let rel = req_path.trim_start_matches('/');
        if !rel.is_empty() && is_safe_relative(rel) {
            let candidate = dist_root.join(rel);
            if let Ok(canon) = candidate.canonicalize() {
                if canon.starts_with(&dist_root) && canon.is_file() {
                    if let Ok(bytes) = tokio::fs::read(&canon).await {
                        let ctype = content_type_for_path(&canon);
                        return ([(header::CONTENT_TYPE, ctype)], bytes).into_response();
                    }
                }
            }
        }
        // SPA client-side route fallback -> web/dist/index.html
        if !req_path.starts_with("/api/") {
            let index = dist_root.join("index.html");
            if let Ok(html) = tokio::fs::read_to_string(&index).await {
                return Html(html).into_response();
            }
        }
    }

    // Legacy zero-bundler fallback when `web/dist/` has not been built yet.
    match req_path {
        "/styles.css" => (
            [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
            FRONTEND_STYLES_CSS,
        )
            .into_response(),
        "/app.js" => (
            [(
                header::CONTENT_TYPE,
                "application/javascript; charset=utf-8",
            )],
            FRONTEND_APP_JS,
        )
            .into_response(),
        _ if req_path.starts_with("/api/") => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("unknown API route '{req_path}'") })),
        )
            .into_response(),
        _ => Html(FRONTEND_INDEX_HTML).into_response(),
    }
}

#[derive(Debug, Deserialize, Serialize)]
struct RunTaskPayload {
    skills: Option<Vec<String>>,
    #[serde(default)]
    async_run: bool,
    #[serde(default)]
    preview: bool,
    #[serde(default)]
    images: Vec<String>,
    max_inference_calls: Option<u32>,
    history: Option<String>,
    #[serde(default)]
    messages: Vec<warkam_inference::ChatMessage>,
    #[serde(default)]
    project_context: Option<String>,
    #[serde(default)]
    cross_chats: Vec<warkam_kernel::CrossChatEntry>,
    session: Option<String>,
    objective: String,
    mode: Option<String>,
    #[serde(default)]
    preferred_provider: Option<String>,
    #[serde(default)]
    intelligence_depth: Option<String>,
    #[serde(default)]
    output_format: Option<String>,
    #[serde(default)]
    syntax_check: Option<bool>,
    peer_feedback: Option<bool>,
    #[serde(default)]
    web_research: bool,
    #[serde(default)]
    search_provider: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AddMemoryPayload {
    title: String,
    content: String,
    kind: Option<String>,
    pinned: Option<bool>,
    epistemic_status: Option<String>,
}

#[derive(Debug, Deserialize)]
struct UpdateMemoryPayload {
    title: Option<String>,
    content: Option<String>,
    kind: Option<String>,
    pinned: Option<bool>,
    epistemic_status: Option<String>,
    retention_days: Option<Option<u32>>,
}

#[derive(Debug, Deserialize)]
struct AddKnowledgePayload {
    subject: String,
    predicate: String,
    content: String,
    source: Option<String>,
    epistemic_status: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ProposeEvolutionPayload {
    target_component: String,
    description: String,
    rationale: String,
}

#[derive(Debug, Deserialize)]
struct AddPersonalObjectivePayload {
    title: String,
}

#[derive(Debug, Deserialize)]
struct AddSchedulePayload {
    trigger: String,
    objective: String,
}

#[derive(Debug, Deserialize)]
struct ResearchDraftPayload {
    question: String,
    #[serde(default)]
    concepts: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct UpsertUserProfilePayload {
    category: String,
    key: String,
    value: String,
    epistemic_status: Option<String>,
}

#[derive(Debug, Deserialize)]
struct EmergencyStopPayload {
    active: bool,
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    q: Option<String>,
}

fn parse_epistemic(raw: Option<&str>, default: EpistemicStatus) -> EpistemicStatus {
    match raw.unwrap_or("") {
        "verified_fact" => EpistemicStatus::VerifiedFact,
        "provisional_finding" => EpistemicStatus::ProvisionalFinding,
        "hypothesis" => EpistemicStatus::Hypothesis,
        "assumption" => EpistemicStatus::Assumption,
        "user_belief" => EpistemicStatus::UserBelief,
        "user_preference" => EpistemicStatus::UserPreference,
        "synthetic_output" => EpistemicStatus::SyntheticOutput,
        "rejected_finding" | "rejected" => EpistemicStatus::Rejected,
        _ => default,
    }
}

pub fn build_router(projects: crate::projects::Projects) -> Router {
    Router::new()
        // Backend JSON REST API (versioned contracts).
        .route("/api/health", get(api_health))
        .route("/api/status", get(api_status))
        .route(
            "/api/projects",
            get(crate::projects::list).post(crate::projects::create),
        )
        .route("/api/conversations", get(crate::records::history))
        .route(
            "/api/tasks/{id}/reviews",
            get(crate::records::reviews).post(crate::records::review),
        )
        .route(
            "/api/models/gguf",
            get(crate::models::gguf).post(crate::models::load),
        )
        .route(
            "/api/resources/{kind}",
            post(crate::resources::upload).delete(crate::resources::remove),
        )
        .route("/api/models/download/{name}", get(crate::models::download))
        .route("/api/models/vision", get(vision_status))
        .route("/api/models/specialists", post(crate::models::specialists))
        .route(
            "/api/models/local",
            get(local_models).post(load_local_model),
        )
        .route(
            "/api/models/cloud",
            get(crate::cloud::list).post(crate::cloud::upsert),
        )
        .route("/api/models/cloud/policy", post(crate::cloud::set_policy))
        .route(
            "/api/models/cloud/test",
            post(crate::cloud::test_connection),
        )
        .route(
            "/api/models/cloud/list-models",
            post(crate::cloud::list_remote_models),
        )
        .route("/api/models/cloud/{id}", delete(crate::cloud::remove))
        .route(
            "/api/models/cloud/{id}/clear-key",
            post(crate::cloud::clear_key),
        )
        .route(
            "/api/sandbox/wasm/inspect",
            post(crate::extensions::inspect_wat)
                .layer(axum::extract::DefaultBodyLimit::max(2 * 1024 * 1024)),
        )
        .route(
            "/api/sandbox/wasm",
            post(crate::extensions::run_wasm)
                .layer(axum::extract::DefaultBodyLimit::max(2 * 1024 * 1024)),
        )
        .route(
            "/api/code/check",
            post(crate::extensions::check_code)
                .layer(axum::extract::DefaultBodyLimit::max(512 * 1024)),
        )
        .route(
            "/api/multimodal/ingest",
            post(crate::extensions::ingest_multimodal)
                .layer(axum::extract::DefaultBodyLimit::max(15 * 1024 * 1024)),
        )
        .route(
            "/api/images/config",
            get(crate::extensions::image_config_get)
                .post(crate::extensions::image_config_set)
                .delete(crate::extensions::image_config_delete),
        )
        .route(
            "/api/images/config/clear-key",
            post(crate::extensions::image_clear_key),
        )
        .route(
            "/api/images/generate",
            post(crate::extensions::image_generate),
        )
        .route(
            "/api/search/providers",
            get(|| async {
                Json(json!({ "providers": warkam_inference::search_provider_infos() }))
            }),
        )
        .route(
            "/api/browser/state",
            get(crate::browser::status_or_start_info),
        )
        .route("/api/browser/start", post(crate::browser::start))
        .route("/api/browser/stop", post(crate::browser::stop))
        .route("/api/browser/navigate", post(crate::browser::navigate))
        .route("/api/browser/action", post(crate::browser::action))
        .route("/api/browser/agent-step", post(crate::browser::agent_step))
        .route("/api/hardware", get(api_hardware))
        .route("/api/skills", get(api_skills))
        .route("/api/capabilities", get(api_capabilities))
        .route("/api/audit", get(api_audit))
        .route("/api/events", get(api_events))
        .route(
            "/api/subsystems",
            get(|| async { Json(canonical_subsystems()) }),
        )
        .route("/api/architecture", get(api_architecture))
        .route("/api/env", get(api_env))
        .route(
            "/api/tasks",
            get(api_list_tasks)
                .post(api_run_task)
                .layer(axum::extract::DefaultBodyLimit::max(7 * 1024 * 1024)),
        )
        .route("/api/tasks/{id}", get(api_get_task))
        .route("/api/tasks/{id}/trace", get(api_task_trace))
        .route("/api/tasks/{id}/rollback", post(api_rollback_task))
        .route("/api/tasks/{id}/cancel", post(crate::live::cancel))
        .route("/api/tasks/{id}/stream", get(crate::live::stream))
        .route(
            "/api/tasks/{id}/directives",
            post(crate::live::inject_directive),
        )
        .route("/api/tasks/{id}/blackboard", get(crate::live::blackboard))
        .route("/api/memory", get(api_list_memory).post(api_add_memory))
        .route("/api/memory/export", get(api_export_memory))
        .route(
            "/api/memory/{id}",
            patch(api_update_memory).delete(api_delete_memory),
        )
        .route("/api/knowledge", get(api_knowledge).post(api_add_knowledge))
        .route("/api/knowledge/{id}", delete(api_delete_knowledge))
        .route("/api/context/preview", get(api_context_preview))
        .route(
            "/api/user-profile",
            get(api_get_user_profile).post(api_upsert_user_profile),
        )
        .route("/api/user-profile/export", get(api_export_user_profile))
        .route(
            "/api/user-profile/{category}/{key}",
            delete(api_delete_user_profile),
        )
        .route("/api/evolution", get(api_evolution))
        .route("/api/evolution/proposals", post(api_propose_evolution))
        .route("/api/automation", get(api_automation))
        .route("/api/automation/objectives", post(api_add_objective))
        .route("/api/automation/schedules", post(api_add_schedule))
        .route("/api/research/draft", post(api_research_draft))
        .route("/api/demo", post(api_run_demo))
        .route(
            "/api/security/emergency-stop",
            get(api_get_emergency_stop).post(api_set_emergency_stop),
        )
        // Frontend SPA (`web/dist/` when built, embedded `frontend/` fallback otherwise).
        .fallback(serve_spa_or_fallback)
        .layer(axum::middleware::from_fn_with_state(
            projects.clone(),
            crate::projects::scope,
        ))
        .layer(Extension(projects))
        .layer(middleware::from_fn(security_headers_middleware))
}

fn same_origin(req: &Request) -> bool {
    let headers = req.headers();
    let Some(host) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let Ok(authority) = host.parse::<axum::http::uri::Authority>() else {
        return false;
    };
    if host.contains('@') || !matches!(authority.host(), "localhost" | "127.0.0.1" | "[::1]") {
        return false;
    }
    if let Some(origin) = headers.get(header::ORIGIN) {
        if origin.as_bytes() != format!("http://{host}").as_bytes() {
            return false;
        }
    }
    headers
        .get("sec-fetch-site")
        .is_none_or(|v| v == "same-origin" || v == "none")
}

fn authenticated(req: &Request, token: &str) -> bool {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let Some(value) = req.headers().get(header::AUTHORIZATION) else {
        return false;
    };
    let Ok(value) = value.to_str() else {
        return false;
    };
    if let Some(raw) = value.strip_prefix("Bearer ") {
        return raw == token;
    }
    if let Some(raw) = value.strip_prefix("Basic ") {
        return STANDARD
            .decode(raw)
            .is_ok_and(|bytes| bytes == format!("warkam:{token}").as_bytes());
    }
    false
}

async fn security_headers_middleware(req: Request, next: Next) -> Response {
    let api = req.uri().path().starts_with("/api/");
    if api && !same_origin(&req) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if let Ok(token) = std::env::var("WARKAM_API_TOKEN") {
        if token.trim().is_empty() || !authenticated(&req, &token) {
            return (
                StatusCode::UNAUTHORIZED,
                [(header::WWW_AUTHENTICATE, "Basic realm=\"WARKAM\"")],
            )
                .into_response();
        }
    }
    let mut resp = next.run(req).await;
    if api {
        resp.headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    let headers = resp.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::X_FRAME_OPTIONS,
        HeaderValue::from_static("SAMEORIGIN"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    resp
}

pub async fn serve_http(kernel: WarkamKernel, bind: &str, web_dir: Option<PathBuf>) -> Result<()> {
    if let Some(dir) = web_dir {
        let _ = WEB_DIR_OVERRIDE.set(dir);
    }
    let addr = bind
        .parse::<std::net::SocketAddr>()
        .map_err(|_| WarkamError::Validation("Use a loopback IP and port".into()))?;
    if !addr.ip().is_loopback() {
        return Err(WarkamError::Unauthorized("Local connections only".into()));
    }
    let stop = kernel.emergency_stop.clone();
    let mut kernel = kernel;
    kernel.config.workspace_root = kernel.config.data_dir.join("workspace");
    std::fs::create_dir_all(&kernel.config.workspace_root)?;
    kernel.browse_callback = Some(Arc::new(|url, scroll| {
        Box::pin(crate::browser::browse_for_chat(url, scroll))
    }));
    crate::cloud::sync_into_kernel(&mut kernel);
    let config = kernel.config.clone();
    let live = Live::new(&kernel);
    let shared = (Arc::new(Mutex::new(kernel)), live);
    let projects = crate::projects::Projects::new(shared, config, stop.clone());
    let app = build_router(projects).layer(axum::Extension(stop));
    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .map_err(|e| WarkamError::StorageError(format!("failed to bind {bind}: {e}")))?;
    let ui_mode = if find_web_dist_dir().is_some() {
        "React/TS SPA (web/dist/)"
    } else {
        "legacy embedded UI (frontend/)"
    };
    println!("WARKAM backend API + {ui_mode} listening on http://{bind}");
    axum::serve(listener, app)
        .await
        .map_err(|e| WarkamError::StorageError(format!("server error: {e}")))
}

async fn api_health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "product": PRODUCT_NAME,
        "generation": GENERATION,
        "version": CURRENT_VERSION,
        "ui_bundle": if find_web_dist_dir().is_some() { "react-vite-dist" } else { "legacy-static" },
    }))
}

async fn api_status(
    Extension(k): Extension<SharedKernel>,
    Extension(live): Extension<Live>,
    Extension(stop): Extension<warkam_security::EmergencyStop>,
) -> Json<Value> {
    let mut saved = live.status.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(kernel) = k.try_lock() {
        *saved = snapshot(&kernel);
    }
    let mut v = saved.clone();
    v["active_task"] = json!(live.current());
    v["emergency_stop_active"] = json!(stop.is_active());
    v["tasks_count"] = json!(live.count.load(std::sync::atomic::Ordering::Relaxed));
    v["audit_chain_entries"] = json!(live.audit.entry_count());
    Json(v)
}

pub fn snapshot(kernel: &WarkamKernel) -> Value {
    let ui_name = if find_web_dist_dir().is_some() {
        "react-ts-vite-tailwind (web/dist/)"
    } else {
        "static-html-css-js (frontend/)"
    };
    json!({
        "product": PRODUCT_NAME,
        "generation": GENERATION,
        "version": CURRENT_VERSION,
        "contract_version": "v1",
        "backend": "rust-axum-modular-monolith",
        "frontend": ui_name,
        "active_profile": kernel.config.active_profile,
        "preferred_provider": kernel.config.preferred_provider,
        "applied_patch": kernel.config.applied_patch,
        "enabled_hooks": kernel.hooks.hook_ids(),
        "disabled_capabilities": kernel.config.disabled_capabilities,
        "disabled_providers": kernel.config.disabled_providers,
        "offline_only": kernel.config.offline_only,
        "allow_cloud_inference": kernel.config.allow_cloud_inference,
        "privacy_strict": kernel.config.privacy_strict,
        "emergency_stop_active": kernel.emergency_stop.is_active(),

        "capabilities_count": kernel.capabilities.list().len(),
        "memory_count": kernel.memory.list(None).len(),
        "knowledge_nodes": kernel.knowledge.nodes.len(),
        "experience_count": kernel.experiences.records.len(),
        "skills_count": kernel.skills.skills.len(),
        "builtin_skills_count": warkam_kernel::skills::CATALOG.len(),
        "proposals_count": kernel.evolution.proposals.len(),
        "objectives_count": kernel.personal.list_objectives().len(),
        "schedules_count": kernel.personal.list_schedules().len(),

        "providers": kernel.gateway.list_providers(),
        "pocketnpu_audit": pocketnpu_audit_report(),
    })
}

async fn api_hardware() -> Json<Value> {
    let collector = HardwareTelemetryCollector::new();
    let snap = collector.collect(std::path::Path::new("."));
    let plan =
        ElasticIntelligenceEngine::plan(&snap, OperatingMode::AutoAdaptive, RiskLevel::Medium, 2);
    Json(json!({"snapshot": snap, "elastic_plan": plan}))
}

async fn api_skills() -> Json<Value> {
    Json(json!({
        "skills": warkam_kernel::skills::CATALOG,
        "limit": warkam_kernel::skills::MAX_SKILLS,
    }))
}

async fn api_capabilities(Extension(k): Extension<SharedKernel>) -> Json<Value> {
    let kernel = k.lock().await;
    Json(json!(kernel.capabilities.list()))
}

async fn api_audit(Extension(kernel): Extension<Live>) -> Json<Value> {
    let verified = kernel.audit.verify_chain().is_ok();
    let entries = kernel.audit.read_all().unwrap_or_default();
    let tail: Vec<_> = entries.iter().rev().take(60).cloned().collect();
    Json(json!({"chain_verified": verified, "total_entries": entries.len(), "recent": tail}))
}

async fn api_events(Extension(kernel): Extension<Live>) -> Json<Value> {
    let events = kernel.events.read_all().unwrap_or_default();
    let tail: Vec<_> = events.iter().rev().take(80).cloned().collect();
    Json(json!({"total": events.len(), "recent": tail}))
}

async fn api_env() -> Json<Value> {
    Json(json!({
        "environment": EnvironmentDiscovery::discover(),
        "android_evaluation": default_android_evaluation(),
        "ecosystem_contracts": default_ecosystem_apps(),
    }))
}

async fn api_architecture() -> Json<Value> {
    Json(json!({
        "backend": {
            "location": "crates/",
            "http_api_module": "crates/warkam-cli/src/api.rs",
            "mcp_stdio": "warkam mcp-serve (crates/warkam-capabilities/src/mcp.rs)",
            "runtime": "13-crate acyclic Rust modular monolith",
            "unsafe_code": "forbid",
            "contract_version": "v1",
            "endpoints": [
                "GET /api/health",
                "GET /api/status",
                "GET /api/hardware",
                "GET /api/skills",
                "GET /api/capabilities",
                "GET /api/audit",
                "GET /api/events",
                "GET /api/subsystems",
                "GET /api/architecture",
                "GET /api/env",
                "GET/POST /api/tasks",
                "GET /api/tasks/{id}",
                "GET /api/tasks/{id}/trace",
                "POST /api/tasks/{id}/rollback",
                "POST /api/tasks/{id}/cancel",
                "GET/POST /api/memory",
                "DELETE /api/memory/{id}",
                "GET/POST /api/knowledge",
                "GET /api/evolution",
                "POST /api/evolution/proposals",
                "GET /api/automation",
                "POST /api/automation/objectives",
                "POST /api/automation/schedules",
                "POST /api/research/draft",
                "POST /api/demo",
                "GET/POST /api/security/emergency-stop"
            ]
        },
        "frontend": {
            "primary_location": "web/",
            "primary_stack": "React 18 + TypeScript + Vite + Tailwind CSS + Radix/shadcn + Zustand + TanStack Query + Lucide + Monaco + xterm.js",
            "desktop_shell": "desktop/src-tauri/ (Tauri 2 config)",
            "legacy_fallback": "frontend/ (embedded static HTML/CSS/JS)",
            "branding": "assets/warkam-logo.svg (/logo.svg)",
            "themes": ["light", "dark", "amoled", "system"]
        }
    }))
}

async fn api_list_tasks(Extension(kernel): Extension<Live>) -> ApiResult {
    let tasks = kernel.state_store.list_tasks().map_err(err_response)?;
    let summaries: Vec<Value> = tasks
        .iter()
        .take(50)
        .map(|t| {
            let latest_score = t.grading_reports.last().map(|r| r.aggregate_score);
            json!({
                "id": t.id,
                "objective": t.objective,
                "state": t.current_state,
                "risk": t.risk_classification,
                "domain_policy": t.domain_policy,
                "disciplines": t.relevant_disciplines,
                "provider": t.inference_config.selected_provider,
                "model": t.inference_config.selected_model,
                "mode": t.inference_config.mode,
                "score": latest_score,
                "agents_count": t.agents.len(),
                "evidence_count": t.evidence_references.len(),
                "checkpoints": t.checkpoints.len(),
                "compiler_revision": t.compiler_revision,
                "missing_capabilities": t.missing_capabilities,
                "blockers": t.blockers,
                "output_summary": t.output_summary,
                "created_at": t.created_at,
                "updated_at": t.updated_at,
            })
        })
        .collect();
    Ok((
        StatusCode::OK,
        Json(json!({ "total": tasks.len(), "tasks": summaries })),
    ))
}

async fn api_task_trace(Extension(kernel): Extension<Live>, Path(id): Path<String>) -> ApiResult {
    let id = TaskId::from_raw(id);
    let task = kernel.state_store.load_task(&id).map_err(err_response)?;
    let total = kernel.events.count(&id).map_err(err_response)?;
    let offset = total.saturating_sub(100);
    let events = kernel
        .events
        .for_task_since(&id, offset as u64, total - offset)
        .map_err(err_response)?;
    let plan = events
        .iter()
        .rev()
        .find_map(|e| e.payload.get("review_plan"));
    let blood = events.iter().rev().find_map(|e| e.payload.get("blood"));
    let skills = events
        .iter()
        .rev()
        .find_map(|e| e.payload.get("skill_plan"));
    let steps: Vec<_> = events
        .iter()
        .enumerate()
        .rev()
        .take(100)
        .map(|(index, e)| crate::live::step((offset + index + 1) as u64, e))
        .collect();
    Ok((
        StatusCode::OK,
        Json(json!({
            "schema_version": 1,
            "running": kernel.current().as_ref() == Some(&id),
            "team_active": kernel.active_team.borrow().as_ref() == Some(&id),
            "task_id": task.id,
            "state": task.current_state,
            "calls": task.budget.inference_calls_used,
            "limit": task.budget.max_inference_calls,
            "plan": plan,
            "skills": skills,
            "blood": blood,
            "total": total,
            "steps": steps,
        })),
    ))
}

async fn api_get_task(Extension(kernel): Extension<Live>, Path(id): Path<String>) -> ApiResult {
    let task = kernel
        .state_store
        .load_task(&TaskId::from_raw(id))
        .map_err(err_response)?;
    Ok((
        StatusCode::OK,
        Json(serde_json::to_value(task).unwrap_or_else(|_| json!({}))),
    ))
}

async fn api_rollback_task(
    Extension(k): Extension<SharedKernel>,
    Path(id): Path<String>,
) -> ApiResult {
    let kernel = k.lock().await;
    let restored = kernel
        .rollback_task(&TaskId::from_raw(id))
        .map_err(err_response)?;
    Ok((
        StatusCode::OK,
        Json(serde_json::to_value(restored).unwrap_or_else(|_| json!({}))),
    ))
}

async fn api_run_task(
    Extension(live): Extension<Live>,
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<RunTaskPayload>,
) -> ApiResult {
    if payload.objective.trim().is_empty() {
        return Err(err_response(WarkamError::Validation(
            "objective must not be empty".to_string(),
        )));
    }
    let mut kernel = if payload.async_run {
        k.try_lock_owned().map_err(|_| (StatusCode::CONFLICT,Json(json!({"error":"This project is busy. Finish the active task or stop it first."}))))?
    } else {
        k.lock_owned().await
    };
    let output_format = payload
        .output_format
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "auto")
        .map(str::to_string);
    let objective = match output_format.as_deref() {
        Some(fmt) => format!(
            "{} (requested output format: {fmt})",
            payload.objective.trim()
        ),
        None => payload.objective,
    };
    let mut req = TaskRequest::simple(objective, kernel.config.workspace_root.clone());
    req.output_format = output_format;
    req.syntax_check = payload.syntax_check;
    req.peer_feedback = payload.peer_feedback.unwrap_or(true);
    req.skills = payload.skills;
    req.web_research = payload.web_research;
    req.search_provider = payload.search_provider;
    if let Some(session) = payload.session {
        let tasks = kernel.state_store.list_tasks().map_err(err_response)?;
        let previous = tasks
            .iter()
            .find(|t| t.session_id.as_str() == session)
            .ok_or_else(|| err_response(WarkamError::Validation("Unknown conversation".into())))?;
        req.session_id = previous.session_id.clone();
    }
    if let Some(limit) = payload.max_inference_calls {
        if limit == 0 || limit > req.budget.max_inference_calls {
            return Err(err_response(WarkamError::Validation(
                "Call limit must be positive and within the runtime budget".into(),
            )));
        }
        req.budget.max_inference_calls = limit;
    }
    req.history = payload.history.unwrap_or_default();
    req.messages = payload.messages;
    req.project_context = payload.project_context;
    req.cross_chats = payload.cross_chats;
    req.mode = kernel.config.mode;
    req.budget.max_retries = kernel.config.max_retries;
    req.budget.max_context_bytes = kernel.config.default_context_budget_bytes;
    req.budget.max_cost_usd = kernel.config.default_cost_limit_usd;
    if let Some(m) = payload.mode {
        req.mode = crate::parse_mode(&m);
    } else if let Some(depth) = payload.intelligence_depth.as_deref() {
        req.mode = match depth {
            "instant" => OperatingMode::Quick,
            "quick" => OperatingMode::Quick,
            "adaptive" => OperatingMode::AutoAdaptive,
            "deep" => OperatingMode::DeepIntelligence,
            "maximum" => OperatingMode::MaximumQuality,
            _ => OperatingMode::AutoAdaptive,
        };
    }
    if let Some(provider) = payload.preferred_provider.as_deref().map(str::trim) {
        if !provider.is_empty() && provider != "auto" {
            req.preferred_provider = Some(provider.to_string());
        }
    }
    let preview = (payload.async_run && payload.preview).then(warkam_inference::Preview::default);
    req.generation =
        warkam_inference::Generation::new(payload.images, preview.clone()).map_err(err_response)?;
    if !req.generation.images().is_empty() {
        let unsupported = || {
            err_response(WarkamError::Validation(
                "Images require a local Ollama vision model or llama.cpp with llama-mtmd-cli and a matching mmproj GGUF. Configure one in Models and try again."
                    .into(),
            ))
        };
        let requested = req.preferred_provider.as_deref();
        if requested.is_some_and(|id| !matches!(id, "ollama-local" | "llama-cpp")) {
            return Err(unsupported());
        }
        let providers = kernel.gateway.list_providers();
        let llama_vision = providers.iter().find(|p| {
            p.id == "llama-cpp"
                && p.available
                && p.local
                && p.supported_capabilities
                    .contains(&warkam_inference::ModelCapabilityKind::Vision)
        });
        let ollama_candidate = providers
            .iter()
            .find(|p| p.id == "ollama-local" && p.available && p.local);
        let chosen = match requested {
            Some("llama-cpp") => llama_vision.map(|_| "llama-cpp"),
            Some("ollama-local") => {
                if let Some(provider) = ollama_candidate {
                    let mut adapter = local_adapter(&kernel).map_err(err_response)?;
                    adapter.model_name = provider.model_name.clone();
                    adapter.supports_vision().await.then_some("ollama-local")
                } else {
                    None
                }
            }
            _ => {
                let mut ollama_ok = false;
                if let Some(provider) = ollama_candidate {
                    if let Ok(mut adapter) = local_adapter(&kernel) {
                        adapter.model_name = provider.model_name.clone();
                        ollama_ok = adapter.supports_vision().await;
                    }
                }
                if ollama_ok {
                    Some("ollama-local")
                } else {
                    llama_vision.map(|_| "llama-cpp")
                }
            }
        };
        let Some(selected_provider) = chosen else {
            return Err(unsupported());
        };
        req.preferred_provider = Some(selected_provider.into());
    }
    let task = kernel.prepare_task(&req).map_err(err_response)?;
    let id = task.id.clone();
    let accepted = json!({"task_id":id,"session":task.session_id,"state":task.current_state});
    let control = warkam_kernel::RunControl::default();
    *live.status.lock().unwrap_or_else(|e| e.into_inner()) = snapshot(&kernel);
    live.begin(id.clone(), control.clone(), preview);
    let worker = tokio::spawn(async move {
        let result = kernel.execute_prepared(req, task, control.clone()).await;
        let persist = if let Err(err) = &result {
            crate::live::interrupted(&kernel, &id, &control, err)
        } else {
            Ok(())
        };
        live.active.send_replace(None);
        persist?;
        result
    });
    if payload.async_run {
        return Ok((StatusCode::ACCEPTED, Json(accepted)));
    }
    let outcome = worker
        .await
        .map_err(|_| err_response(WarkamError::StorageError("Worker interrupted".into())))?
        .map_err(err_response)?;
    Ok((
        StatusCode::OK,
        Json(serde_json::to_value(outcome).unwrap_or_else(|_| json!({}))),
    ))
}

async fn api_list_memory(
    Extension(k): Extension<SharedKernel>,
    Query(query): Query<SearchQuery>,
) -> Json<Value> {
    let kernel = k.lock().await;
    let entries = match query.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        Some(q) => kernel.memory.retrieve(q, 50),
        None => kernel.memory.list(None),
    };
    Json(json!({ "count": entries.len(), "entries": entries }))
}

async fn api_add_memory(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<AddMemoryPayload>,
) -> ApiResult {
    if payload.title.trim().is_empty() || payload.content.trim().is_empty() {
        return Err(err_response(WarkamError::Validation(
            "memory title and content must not be empty".to_string(),
        )));
    }
    let kind = match payload.kind.as_deref().unwrap_or("semantic") {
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
    };
    let epistemic = parse_epistemic(
        payload.epistemic_status.as_deref(),
        EpistemicStatus::UserBelief,
    );
    let mut kernel = k.lock().await;
    let entry = kernel
        .memory
        .record(
            kind,
            payload.title,
            payload.content,
            vec!["api-user".into()],
            epistemic,
            "http-api",
            payload.pinned.unwrap_or(false),
        )
        .map_err(err_response)?;
    kernel.reindex_hybrid_stores().await.map_err(err_response)?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(entry).unwrap_or_else(|_| json!({}))),
    ))
}

async fn api_update_memory(
    Extension(k): Extension<SharedKernel>,
    Path(id): Path<String>,
    Json(payload): Json<UpdateMemoryPayload>,
) -> ApiResult {
    let kind = payload.kind.as_deref().map(|raw| match raw {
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
    });
    let epistemic = payload
        .epistemic_status
        .as_deref()
        .map(|s| parse_epistemic(Some(s), EpistemicStatus::UserBelief));
    let mut kernel = k.lock().await;
    let entry = kernel
        .memory
        .update(
            &MemoryId::from_raw(id),
            payload.title,
            payload.content,
            kind,
            epistemic,
            payload.pinned,
            payload.retention_days,
        )
        .map_err(err_response)?;
    kernel.reindex_hybrid_stores().await.map_err(err_response)?;
    Ok((
        StatusCode::OK,
        Json(serde_json::to_value(entry).unwrap_or_else(|_| json!({}))),
    ))
}

async fn api_export_memory(Extension(k): Extension<SharedKernel>) -> ApiResult {
    let kernel = k.lock().await;
    let exported = kernel.memory.export_json().map_err(err_response)?;
    let parsed: Value = serde_json::from_str(&exported).unwrap_or_else(|_| json!([]));
    Ok((
        StatusCode::OK,
        Json(json!({ "schema": "warkam-memory-v1", "entries": parsed })),
    ))
}

async fn api_delete_knowledge(
    Extension(k): Extension<SharedKernel>,
    Path(id): Path<String>,
) -> ApiResult {
    let mut kernel = k.lock().await;
    let removed = kernel
        .knowledge
        .remove_node(&warkam_core::KnowledgeNodeId::from_raw(id.clone()))
        .map_err(err_response)?;
    if !removed {
        return Err(err_response(WarkamError::NotFound(format!(
            "knowledge node {id}"
        ))));
    }
    kernel.reindex_hybrid_stores().await.map_err(err_response)?;
    Ok((StatusCode::OK, Json(json!({ "deleted": true, "id": id }))))
}

async fn api_export_user_profile(Extension(k): Extension<SharedKernel>) -> ApiResult {
    let kernel = k.lock().await;
    let exported = kernel.user_profile.export_json().map_err(err_response)?;
    let parsed: Value = serde_json::from_str(&exported).unwrap_or_else(|_| json!([]));
    Ok((
        StatusCode::OK,
        Json(json!({ "schema": "warkam-user-profile-v1", "items": parsed })),
    ))
}

async fn api_context_preview(Extension(k): Extension<SharedKernel>) -> Json<Value> {
    let kernel = k.lock().await;
    let (core_directive, background) = kernel.user_profile.format_for_prompt();
    let pinned_memories: Vec<_> = kernel
        .memory
        .list(None)
        .into_iter()
        .filter(|m| m.pinned)
        .map(|m| json!({ "id": m.id, "title": m.title, "kind": m.kind, "bytes": m.content.len() }))
        .collect();
    Json(json!({
        "context_budget_bytes": kernel.config.default_context_budget_bytes,
        "offline_only": kernel.config.offline_only,
        "privacy_strict": kernel.config.privacy_strict,
        "profile_directive": core_directive,
        "profile_background": background,
        "profile_items_count": kernel.user_profile.items.len(),
        "pinned_memories": pinned_memories,
        "total_memories": kernel.memory.list(None).len(),
        "knowledge_nodes": kernel.knowledge.nodes.len(),
        "tools_available": [
            "chats.list", "chats.search", "chats.read", "projects.list",
            "profile.get", "profile.update", "memory.search", "memory.save", "memory.delete",
            "automation.list", "automation.add_objective", "automation.add_schedule",
            "hardware.telemetry", "device.discover", "fs.list", "fs.read",
            "compute.eval_math", "compute.sha256", "json.inspect", "text.analyze",
            "env.probe_os", "web.search", "browser.browse",
            "diagram.mindmap", "diagram.flowchart", "diagram.timeline", "actions.extract"
        ],
    }))
}

async fn api_delete_memory(
    Extension(k): Extension<SharedKernel>,
    Path(id): Path<String>,
) -> ApiResult {
    let mut kernel = k.lock().await;
    let removed = kernel
        .memory
        .delete(&MemoryId::from_raw(id.clone()))
        .map_err(err_response)?;
    if !removed {
        return Err(err_response(WarkamError::NotFound(format!("memory {id}"))));
    }
    kernel.fulltext_index = warkam_knowledge::InMemoryFullTextStore::new();
    kernel.vector_index = warkam_knowledge::InMemoryVectorStore::new(Some(64));
    kernel.reindex_hybrid_stores().await.map_err(err_response)?;
    Ok((StatusCode::OK, Json(json!({ "deleted": true, "id": id }))))
}

async fn api_knowledge(
    Extension(k): Extension<SharedKernel>,
    Query(query): Query<SearchQuery>,
) -> ApiResult {
    let kernel = k.lock().await;
    let integrity = ResourceAdaptiveKnowledgeEngine::validate_integrity(&kernel.knowledge);
    let contradictions = kernel.knowledge.detect_contradictions();
    let hybrid_hits = match query.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        Some(q) => kernel.hybrid_search(q, 15).await.map_err(err_response)?,
        None => Vec::new(),
    };
    Ok((
        StatusCode::OK,
        Json(json!({
            "total_nodes": kernel.knowledge.nodes.len(),
            "nodes": kernel.knowledge.nodes,
            "contradictions": contradictions,
            "integrity": integrity,
            "hybrid_hits": hybrid_hits,
        })),
    ))
}

async fn api_add_knowledge(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<AddKnowledgePayload>,
) -> ApiResult {
    if payload.subject.trim().is_empty()
        || payload.predicate.trim().is_empty()
        || payload.content.trim().is_empty()
    {
        return Err(err_response(WarkamError::Validation(
            "subject, predicate, and content are required".to_string(),
        )));
    }
    let epistemic = parse_epistemic(
        payload.epistemic_status.as_deref(),
        EpistemicStatus::VerifiedFact,
    );
    let mut kernel = k.lock().await;
    let node = kernel
        .add_knowledge_node(
            payload.subject,
            payload.predicate,
            payload.content,
            Vec::new(),
            GraphKind::Knowledge,
            vec!["general".into()],
            epistemic,
            payload.source.unwrap_or_else(|| "ui-user".to_string()),
            5,
        )
        .await
        .map_err(err_response)?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(node).unwrap_or_else(|_| json!({}))),
    ))
}

async fn api_get_user_profile(Extension(k): Extension<SharedKernel>) -> Json<Value> {
    let kernel = k.lock().await;
    Json(json!({
        "count": kernel.user_profile.items.len(),
        "items": kernel.user_profile.items,
    }))
}

async fn api_upsert_user_profile(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<UpsertUserProfilePayload>,
) -> ApiResult {
    let category = payload.category.trim().to_lowercase();
    let key = payload.key.trim().to_string();
    let value = payload.value.trim().to_string();
    if category.is_empty() || key.is_empty() || value.is_empty() {
        return Err(err_response(WarkamError::Validation(
            "category, key, and value must not be empty".to_string(),
        )));
    }
    let epistemic = parse_epistemic(
        payload.epistemic_status.as_deref(),
        EpistemicStatus::UserPreference,
    );
    let mut kernel = k.lock().await;
    kernel
        .user_profile
        .upsert(category, key, value, epistemic)
        .map_err(err_response)?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "count": kernel.user_profile.items.len(),
            "items": kernel.user_profile.items,
        })),
    ))
}

async fn api_delete_user_profile(
    Extension(k): Extension<SharedKernel>,
    Path((category, key)): Path<(String, String)>,
) -> ApiResult {
    let mut kernel = k.lock().await;
    let removed = kernel
        .user_profile
        .remove(&category, &key)
        .map_err(err_response)?;
    if !removed {
        return Err(err_response(WarkamError::NotFound(format!(
            "user profile entry {category}/{key}"
        ))));
    }
    Ok((
        StatusCode::OK,
        Json(json!({
            "deleted": true,
            "count": kernel.user_profile.items.len(),
            "items": kernel.user_profile.items,
        })),
    ))
}

async fn api_evolution(Extension(k): Extension<SharedKernel>) -> Json<Value> {
    let kernel = k.lock().await;
    Json(json!({
        "experiences": kernel.experiences.records,
        "failure_lessons_count": kernel.experiences.failure_lessons().len(),
        "skills": kernel.skills.skills,
        "builtin_skills_count": warkam_kernel::skills::CATALOG.len(),
        "meta_learning": kernel.meta_learning,
        "proposals": kernel.evolution.proposals,
    }))
}

async fn api_propose_evolution(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<ProposeEvolutionPayload>,
) -> ApiResult {
    if payload.target_component.trim().is_empty() || payload.description.trim().is_empty() {
        return Err(err_response(WarkamError::Validation(
            "target_component and description are required".to_string(),
        )));
    }
    let mut kernel = k.lock().await;
    let proposal = kernel
        .evolution
        .propose(
            payload.target_component.clone(),
            payload.description,
            payload.rationale,
        )
        .map_err(|e| {
            let _ = kernel.audit.record(
                None,
                "evolution-api",
                "proposal.create",
                "denied",
                json!({"target": payload.target_component, "reason": e.to_string()}),
            );
            err_response(e)
        })?;
    kernel
        .audit
        .record(
            None,
            "evolution-api",
            "proposal.create",
            "ok",
            json!({"id": proposal.id, "target": proposal.target_component}),
        )
        .map_err(err_response)?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(proposal).unwrap_or_else(|_| json!({}))),
    ))
}

async fn api_automation(Extension(k): Extension<SharedKernel>) -> Json<Value> {
    let kernel = k.lock().await;
    Json(json!({
        "objectives": kernel.personal.list_objectives(),
        "schedules": kernel.personal.list_schedules(),
        "background_daemon_active": false,
        "note": "Schedules are persisted cleanly in PersonalIntelligenceStore; background cron execution daemon is scheduled for v0.8."
    }))
}

async fn api_add_objective(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<AddPersonalObjectivePayload>,
) -> ApiResult {
    if payload.title.trim().is_empty() {
        return Err(err_response(WarkamError::Validation(
            "objective title must not be empty".to_string(),
        )));
    }
    let mut kernel = k.lock().await;
    let obj = kernel
        .personal
        .add_objective(payload.title)
        .map_err(err_response)?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(obj).unwrap_or_else(|_| json!({}))),
    ))
}

async fn api_add_schedule(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<AddSchedulePayload>,
) -> ApiResult {
    if payload.trigger.trim().is_empty() || payload.objective.trim().is_empty() {
        return Err(err_response(WarkamError::Validation(
            "trigger and objective are required".to_string(),
        )));
    }
    let mut kernel = k.lock().await;
    let sch = kernel
        .personal
        .schedule_task(payload.trigger, payload.objective)
        .map_err(err_response)?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(sch).unwrap_or_else(|_| json!({}))),
    ))
}

async fn api_research_draft(Json(payload): Json<ResearchDraftPayload>) -> ApiResult {
    if payload.question.trim().is_empty() {
        return Err(err_response(WarkamError::Validation(
            "question must not be empty".to_string(),
        )));
    }
    let study = ScientificResearchEngine::draft_study(&payload.question);
    let ideas = if payload.concepts.len() >= 2 {
        CreativeIntelligenceEngine::recombine(&payload.concepts)
    } else {
        Vec::new()
    };
    Ok((
        StatusCode::OK,
        Json(json!({
            "study": study,
            "creative_recombinations": ideas,
            "external_literature_connected": false,
            "note": "Drafted by local ScientificResearchEngine & CreativeIntelligenceEngine. Outputs are tagged hypothesis/synthetic_output and are never factual evidence."
        })),
    ))
}

async fn api_run_demo(Extension(k): Extension<SharedKernel>) -> ApiResult {
    let mut config = k.lock().await.config.clone();
    if config.disabled_capabilities.iter().any(|c| c == "fs.write") {
        return Err((
            StatusCode::CONFLICT,
            Json(json!({
                "error": format!(
                    "Active profile '{}' disables 'fs.write', which Scenario 3 of the 7-scenario milestone suite requires.",
                    config.active_profile
                )
            })),
        ));
    }
    let temp = std::env::temp_dir().join(format!("warkam_api_demo_{}", uuid::Uuid::new_v4()));
    config.data_dir = temp.join("state");
    config.workspace_root = temp.clone();
    config.offline_only = true;
    config.preferred_provider = Some("deterministic-local".into());
    let result = async {
        let mut isolated = WarkamKernel::initialize(config).await?;
        isolated.run_milestone_suite(&temp).await
    }
    .await;
    let _ = std::fs::remove_dir_all(&temp);
    let report = result.map_err(err_response)?;
    let status = if report.passed == report.total {
        StatusCode::OK
    } else {
        StatusCode::CONFLICT
    };
    Ok((
        status,
        Json(serde_json::to_value(report).unwrap_or_else(|_| json!({}))),
    ))
}

async fn api_get_emergency_stop(
    axum::Extension(stop): axum::Extension<warkam_security::EmergencyStop>,
) -> Json<Value> {
    Json(json!({ "active": stop.is_active() }))
}

async fn api_set_emergency_stop(
    axum::Extension(stop): axum::Extension<warkam_security::EmergencyStop>,
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<EmergencyStopPayload>,
) -> ApiResult {
    if payload.active {
        stop.trigger();
    }
    let kernel = k.lock().await;
    if !payload.active {
        stop.reset();
    }
    kernel
        .audit
        .record(
            None,
            "api-security",
            "emergency_stop",
            if payload.active { "triggered" } else { "reset" },
            json!({ "active": payload.active }),
        )
        .map_err(err_response)?;
    Ok((
        StatusCode::OK,
        Json(json!({ "active": kernel.emergency_stop.is_active() })),
    ))
}

#[derive(Deserialize)]
struct LocalModel {
    name: String,
}

pub(crate) fn local_adapter(kernel: &WarkamKernel) -> Result<warkam_inference::OllamaAdapter> {
    let cfg = &kernel.config;
    if cfg.disabled_providers.iter().any(|id| id == "ollama-local") {
        return Err(WarkamError::PolicyViolation("Ollama is disabled".into()));
    }
    Ok(warkam_inference::OllamaAdapter::new(
        cfg.ollama_endpoint.clone(),
        String::new(),
        true,
    ))
}

#[derive(Deserialize)]
struct VisionQuery {
    provider: Option<String>,
}

async fn vision_status(
    Extension(k): Extension<SharedKernel>,
    Query(query): Query<VisionQuery>,
) -> ApiResult {
    let kernel = k.lock().await;
    let providers = kernel.gateway.list_providers();
    let requested = query
        .provider
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "auto");
    let llama_vision = providers
        .iter()
        .find(|p| {
            p.id == "llama-cpp"
                && p.available
                && p.local
                && p.supported_capabilities
                    .contains(&warkam_inference::ModelCapabilityKind::Vision)
        })
        .map(|p| p.model_name.clone());
    let ollama_selected = providers
        .iter()
        .find(|p| p.id == "ollama-local" && p.available && p.local)
        .map(|p| p.model_name.clone());
    let maybe_ollama = local_adapter(&kernel).ok();
    drop(kernel);

    if requested == Some("llama-cpp") {
        if let Some(model) = llama_vision {
            return Ok((
                StatusCode::OK,
                Json(json!({"model": model, "provider": "llama-cpp", "vision": true})),
            ));
        }
        return Ok((
            StatusCode::OK,
            Json(json!({"model": "", "provider": "llama-cpp", "vision": false})),
        ));
    }

    if let Some(other) = requested.filter(|id| *id != "ollama-local") {
        let model = providers
            .iter()
            .find(|p| p.id == other && p.available)
            .map(|p| p.model_name.clone())
            .unwrap_or_default();
        return Ok((
            StatusCode::OK,
            Json(json!({"model": model, "provider": other, "vision": false})),
        ));
    }

    if let (Some(mut adapter), Some(model_name)) = (maybe_ollama, ollama_selected) {
        adapter.model_name = model_name;
        let vision = adapter.supports_vision().await;
        if vision || requested == Some("ollama-local") {
            return Ok((
                StatusCode::OK,
                Json(
                    json!({"model": adapter.model_name, "provider": "ollama-local", "vision": vision}),
                ),
            ));
        }
        if let Some(llama_model) = llama_vision {
            return Ok((
                StatusCode::OK,
                Json(json!({"model": llama_model, "provider": "llama-cpp", "vision": true})),
            ));
        }
        return Ok((
            StatusCode::OK,
            Json(json!({"model": adapter.model_name, "provider": "ollama-local", "vision": false})),
        ));
    }

    if requested.is_none() {
        if let Some(llama_model) = llama_vision {
            return Ok((
                StatusCode::OK,
                Json(json!({"model": llama_model, "provider": "llama-cpp", "vision": true})),
            ));
        }
    }

    Ok((
        StatusCode::OK,
        Json(json!({"model": "", "provider": "", "vision": false})),
    ))
}

async fn local_models(Extension(k): Extension<SharedKernel>) -> ApiResult {
    let kernel = k.lock().await;
    let mut adapter = local_adapter(&kernel).map_err(err_response)?;
    drop(kernel);
    let names = adapter.probe().await;
    Ok((StatusCode::OK, Json(json!({ "models": names }))))
}

async fn load_local_model(
    Extension(k): Extension<SharedKernel>,
    Json(input): Json<LocalModel>,
) -> ApiResult {
    use warkam_inference::{InferenceAdapter, InferenceRequest, ModelCapabilityKind};

    let mut kernel = k.lock().await;
    let stop = kernel.emergency_stop.clone();
    stop.check("load model").map_err(err_response)?;
    let mut adapter = local_adapter(&kernel).map_err(err_response)?;
    if !adapter.probe().await.contains(&input.name) {
        return Err(err_response(WarkamError::NotFound(
            "Choose an installed local model".into(),
        )));
    }
    adapter.model_name = input.name.clone();
    let probe = InferenceRequest {
        objective: "Connection test".into(),
        prompt: "Reply with OK".into(),
        disciplines: vec![],
        required_capability: ModelCapabilityKind::Language,
        max_tokens: 8,
        temperature: 0.0,
        ..InferenceRequest::default()
    };
    let reply = tokio::select! {
        result = async {let _permit=warkam_kernel::inference_permit().await?; adapter.infer(&probe).await} => result.map_err(err_response)?,
        _ = async {
            while !stop.is_active() {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        } => return Err(err_response(WarkamError::EmergencyStop("Stopped".into()))),
    };
    if reply.output_text.trim().is_empty() {
        return Err(err_response(WarkamError::Validation(
            "Local model returned no text".into(),
        )));
    }
    stop.check("select model").map_err(err_response)?;
    kernel.gateway.set_local_model(adapter);
    kernel.config.ollama_model = Some(input.name.clone());
    Ok((StatusCode::OK, Json(json!({ "model": input.name }))))
}

#[cfg(test)]
mod auth_tests {
    use super::*;

    #[test]
    fn optional_local_login_accepts_only_matching_credentials() {
        let mut req = Request::new(axum::body::Body::empty());
        assert!(!authenticated(&req, "test"));
        for value in ["Bearer test", "Basic d2Fya2FtOnRlc3Q="] {
            req.headers_mut()
                .insert(header::AUTHORIZATION, HeaderValue::from_static(value));
            assert!(authenticated(&req, "test"));
            assert!(!authenticated(&req, "different"));
        }
    }
}
