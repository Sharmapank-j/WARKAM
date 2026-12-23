//! Backend HTTP API layer (Axum) clearly separated from the CLI entrypoint and `frontend/` assets.

use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse},
    routing::{delete, get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::Mutex;
use warkam_core::{
    canonical_subsystems, EpistemicStatus, MemoryId, OperatingMode, Result, RiskLevel, TaskId,
    WarkamError, CURRENT_VERSION, GENERATION, PRODUCT_NAME,
};
use warkam_environment::{
    default_android_evaluation, default_ecosystem_apps, EnvironmentDiscovery,
};
use warkam_inference::pocketnpu_audit_report;
use warkam_kernel::{TaskRequest, WarkamKernel};
use warkam_knowledge::{MemoryKind, ResourceAdaptiveKnowledgeEngine};
use warkam_resources::{ElasticIntelligenceEngine, HardwareTelemetryCollector};

const FRONTEND_INDEX_HTML: &str = include_str!("../../../frontend/index.html");
const FRONTEND_STYLES_CSS: &str = include_str!("../../../frontend/styles.css");
const FRONTEND_APP_JS: &str = include_str!("../../../frontend/app.js");
const BRAND_LOGO_SVG: &str = include_str!("../../../assets/warkam-logo.svg");

pub type SharedKernel = Arc<Mutex<WarkamKernel>>;
type ApiResult = std::result::Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)>;

fn err_response(err: WarkamError) -> (StatusCode, Json<Value>) {
    let status = match &err {
        WarkamError::Validation(_) => StatusCode::BAD_REQUEST,
        WarkamError::NotFound(_) => StatusCode::NOT_FOUND,
        WarkamError::Unauthorized(_)
        | WarkamError::PolicyViolation(_)
        | WarkamError::ProtectedBoundary(_) => StatusCode::FORBIDDEN,
        WarkamError::EmergencyStop(_) => StatusCode::LOCKED,
        WarkamError::AwaitingAuthorization(_) => StatusCode::ACCEPTED,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (status, Json(json!({ "error": err.to_string() })))
}

#[derive(Debug, Deserialize, Serialize)]
struct RunTaskPayload {
    objective: String,
    mode: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AddMemoryPayload {
    title: String,
    content: String,
    kind: Option<String>,
    pinned: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct EmergencyStopPayload {
    active: bool,
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    q: Option<String>,
}

pub fn build_router(shared: SharedKernel) -> Router {
    Router::new()
        // Frontend static assets (separated under `frontend/`).
        .route("/", get(|| async { Html(FRONTEND_INDEX_HTML) }))
        .route(
            "/styles.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    FRONTEND_STYLES_CSS,
                )
                    .into_response()
            }),
        )
        .route(
            "/app.js",
            get(|| async {
                (
                    [(
                        header::CONTENT_TYPE,
                        "application/javascript; charset=utf-8",
                    )],
                    FRONTEND_APP_JS,
                )
                    .into_response()
            }),
        )
        .route(
            "/logo.svg",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "image/svg+xml; charset=utf-8")],
                    BRAND_LOGO_SVG,
                )
                    .into_response()
            }),
        )
        // Backend JSON REST API.
        .route("/api/status", get(api_status))
        .route("/api/hardware", get(api_hardware))
        .route("/api/capabilities", get(api_capabilities))
        .route("/api/audit", get(api_audit))
        .route("/api/events", get(api_events))
        .route(
            "/api/subsystems",
            get(|| async { Json(canonical_subsystems()) }),
        )
        .route("/api/architecture", get(api_architecture))
        .route("/api/env", get(api_env))
        .route("/api/tasks", get(api_list_tasks).post(api_run_task))
        .route("/api/tasks/{id}", get(api_get_task))
        .route("/api/tasks/{id}/rollback", post(api_rollback_task))
        .route("/api/tasks/{id}/cancel", post(api_cancel_task))
        .route("/api/memory", get(api_list_memory).post(api_add_memory))
        .route("/api/memory/{id}", delete(api_delete_memory))
        .route("/api/knowledge", get(api_knowledge))
        .route("/api/demo", post(api_run_demo))
        .route(
            "/api/security/emergency-stop",
            get(api_get_emergency_stop).post(api_set_emergency_stop),
        )
        .with_state(shared)
}

pub async fn serve_http(kernel: WarkamKernel, bind: &str) -> Result<()> {
    let shared = Arc::new(Mutex::new(kernel));
    let app = build_router(shared);
    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .map_err(|e| WarkamError::StorageError(format!("failed to bind {bind}: {e}")))?;
    println!("WARKAM backend API + frontend workspace listening on http://{bind}");
    axum::serve(listener, app)
        .await
        .map_err(|e| WarkamError::StorageError(format!("server error: {e}")))
}

async fn api_status(State(k): State<SharedKernel>) -> Json<Value> {
    let kernel = k.lock().await;
    let audit_len = kernel.audit.verify_chain().unwrap_or(0);
    let tasks_count = kernel
        .state_store
        .list_tasks()
        .map(|t| t.len())
        .unwrap_or(0);
    Json(json!({
        "product": PRODUCT_NAME,
        "generation": GENERATION,
        "version": CURRENT_VERSION,
        "backend": "rust-axum-modular-monolith",
        "frontend": "static-html-css-js (frontend/)",
        "emergency_stop_active": kernel.emergency_stop.is_active(),
        "audit_chain_entries": audit_len,
        "capabilities_count": kernel.capabilities.list().len(),
        "memory_count": kernel.memory.list(None).len(),
        "knowledge_nodes": kernel.knowledge.nodes.len(),
        "experience_count": kernel.experiences.records.len(),
        "skills_count": kernel.skills.skills.len(),
        "tasks_count": tasks_count,
        "providers": kernel.gateway.list_providers(),
        "pocketnpu_audit": pocketnpu_audit_report(),
    }))
}

async fn api_hardware() -> Json<Value> {
    let collector = HardwareTelemetryCollector::new();
    let snap = collector.collect(std::path::Path::new("."));
    let plan =
        ElasticIntelligenceEngine::plan(&snap, OperatingMode::AutoAdaptive, RiskLevel::Medium, 2);
    Json(json!({"snapshot": snap, "elastic_plan": plan}))
}

async fn api_capabilities(State(k): State<SharedKernel>) -> Json<Value> {
    let kernel = k.lock().await;
    Json(json!(kernel.capabilities.list()))
}

async fn api_audit(State(k): State<SharedKernel>) -> Json<Value> {
    let kernel = k.lock().await;
    let verified = kernel.audit.verify_chain().is_ok();
    let entries = kernel.audit.read_all().unwrap_or_default();
    let tail: Vec<_> = entries.iter().rev().take(30).cloned().collect();
    Json(json!({"chain_verified": verified, "total_entries": entries.len(), "recent": tail}))
}

async fn api_events(State(k): State<SharedKernel>) -> Json<Value> {
    let kernel = k.lock().await;
    let events = kernel.events.read_all().unwrap_or_default();
    let tail: Vec<_> = events.iter().rev().take(40).cloned().collect();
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
            "endpoints": [
                "GET /api/status",
                "GET /api/hardware",
                "GET /api/capabilities",
                "GET /api/audit",
                "GET /api/events",
                "GET /api/subsystems",
                "GET /api/architecture",
                "GET /api/env",
                "GET/POST /api/tasks",
                "GET /api/tasks/{id}",
                "POST /api/tasks/{id}/rollback",
                "POST /api/tasks/{id}/cancel",
                "GET/POST /api/memory",
                "DELETE /api/memory/{id}",
                "GET /api/knowledge",
                "POST /api/demo",
                "GET/POST /api/security/emergency-stop"
            ]
        },
        "frontend": {
            "location": "frontend/",
            "files": ["frontend/index.html", "frontend/styles.css", "frontend/app.js", "frontend/README.md"],
            "branding": "assets/warkam-logo.svg (/logo.svg)",
            "build_step": "none (zero-bundler static assets embedded via include_str!)",
            "themes": ["light", "dark"]
        }
    }))
}

async fn api_list_tasks(State(k): State<SharedKernel>) -> ApiResult {
    let kernel = k.lock().await;
    let tasks = kernel.state_store.list_tasks().map_err(err_response)?;
    let summaries: Vec<Value> = tasks
        .iter()
        .take(30)
        .map(|t| {
            json!({
                "id": t.id,
                "objective": t.objective,
                "state": t.current_state,
                "risk": t.risk_classification,
                "disciplines": t.relevant_disciplines,
                "provider": t.inference_config.selected_provider,
                "model": t.inference_config.selected_model,
                "checkpoints": t.checkpoints.len(),
                "updated_at": t.updated_at,
            })
        })
        .collect();
    Ok((
        StatusCode::OK,
        Json(json!({ "total": tasks.len(), "tasks": summaries })),
    ))
}

async fn api_get_task(State(k): State<SharedKernel>, Path(id): Path<String>) -> ApiResult {
    let kernel = k.lock().await;
    let task = kernel
        .state_store
        .load_task(&TaskId::from_raw(id))
        .map_err(err_response)?;
    Ok((
        StatusCode::OK,
        Json(serde_json::to_value(task).unwrap_or_else(|_| json!({}))),
    ))
}

async fn api_rollback_task(State(k): State<SharedKernel>, Path(id): Path<String>) -> ApiResult {
    let kernel = k.lock().await;
    let restored = kernel
        .rollback_task(&TaskId::from_raw(id))
        .map_err(err_response)?;
    Ok((
        StatusCode::OK,
        Json(serde_json::to_value(restored).unwrap_or_else(|_| json!({}))),
    ))
}

async fn api_cancel_task(State(k): State<SharedKernel>, Path(id): Path<String>) -> ApiResult {
    let kernel = k.lock().await;
    let cancelled = kernel
        .cancel_task(&TaskId::from_raw(id))
        .map_err(err_response)?;
    Ok((
        StatusCode::OK,
        Json(serde_json::to_value(cancelled).unwrap_or_else(|_| json!({}))),
    ))
}

async fn api_run_task(
    State(k): State<SharedKernel>,
    Json(payload): Json<RunTaskPayload>,
) -> ApiResult {
    if payload.objective.trim().is_empty() {
        return Err(err_response(WarkamError::Validation(
            "objective must not be empty".to_string(),
        )));
    }
    let mut kernel = k.lock().await;
    let mut req = TaskRequest::simple(payload.objective, kernel.config.workspace_root.clone());
    if let Some(m) = payload.mode {
        req.mode = crate::parse_mode(&m);
    }
    let outcome = kernel.execute_objective(req).await.map_err(err_response)?;
    Ok((
        StatusCode::OK,
        Json(serde_json::to_value(outcome).unwrap_or_else(|_| json!({}))),
    ))
}

async fn api_list_memory(
    State(k): State<SharedKernel>,
    Query(query): Query<SearchQuery>,
) -> Json<Value> {
    let kernel = k.lock().await;
    let entries = match query.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        Some(q) => kernel.memory.retrieve(q, 25),
        None => kernel.memory.list(None),
    };
    Json(json!({ "count": entries.len(), "entries": entries }))
}

async fn api_add_memory(
    State(k): State<SharedKernel>,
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
    let mut kernel = k.lock().await;
    let entry = kernel
        .memory
        .record(
            kind,
            payload.title,
            payload.content,
            vec!["api-user".into()],
            EpistemicStatus::UserBelief,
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

async fn api_delete_memory(State(k): State<SharedKernel>, Path(id): Path<String>) -> ApiResult {
    let mut kernel = k.lock().await;
    let removed = kernel
        .memory
        .delete(&MemoryId::from_raw(id.clone()))
        .map_err(err_response)?;
    if !removed {
        return Err(err_response(WarkamError::NotFound(format!("memory {id}"))));
    }
    Ok((StatusCode::OK, Json(json!({ "deleted": true, "id": id }))))
}

async fn api_knowledge(
    State(k): State<SharedKernel>,
    Query(query): Query<SearchQuery>,
) -> ApiResult {
    let kernel = k.lock().await;
    let integrity = ResourceAdaptiveKnowledgeEngine::validate_integrity(&kernel.knowledge);
    let contradictions = kernel.knowledge.detect_contradictions();
    let hybrid_hits = match query.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        Some(q) => kernel.hybrid_search(q, 10).await.map_err(err_response)?,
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

async fn api_run_demo(State(k): State<SharedKernel>) -> ApiResult {
    let mut kernel = k.lock().await;
    let temp = std::env::temp_dir().join(format!("warkam_api_demo_{}", uuid::Uuid::new_v4()));
    let report = kernel
        .run_milestone_suite(&temp)
        .await
        .map_err(err_response)?;
    let _ = std::fs::remove_dir_all(&temp);
    Ok((
        StatusCode::OK,
        Json(serde_json::to_value(report).unwrap_or_else(|_| json!({}))),
    ))
}

async fn api_get_emergency_stop(State(k): State<SharedKernel>) -> Json<Value> {
    let kernel = k.lock().await;
    Json(json!({ "active": kernel.emergency_stop.is_active() }))
}

async fn api_set_emergency_stop(
    State(k): State<SharedKernel>,
    Json(payload): Json<EmergencyStopPayload>,
) -> ApiResult {
    let kernel = k.lock().await;
    if payload.active {
        kernel.emergency_stop.trigger();
    } else {
        kernel.emergency_stop.reset();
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
