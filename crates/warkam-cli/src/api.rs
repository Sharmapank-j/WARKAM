//! Backend HTTP API layer (Axum) clearly separated from the CLI entrypoint and `frontend/` assets.

use axum::{
    extract::State,
    http::header,
    response::{Html, IntoResponse},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::Mutex;
use warkam_core::{
    canonical_subsystems, OperatingMode, Result, RiskLevel, WarkamError, CURRENT_VERSION,
    GENERATION, PRODUCT_NAME,
};
use warkam_inference::pocketnpu_audit_report;
use warkam_kernel::{TaskRequest, WarkamKernel};
use warkam_resources::{ElasticIntelligenceEngine, HardwareTelemetryCollector};

const FRONTEND_INDEX_HTML: &str = include_str!("../../../frontend/index.html");
const FRONTEND_STYLES_CSS: &str = include_str!("../../../frontend/styles.css");
const FRONTEND_APP_JS: &str = include_str!("../../../frontend/app.js");

pub type SharedKernel = Arc<Mutex<WarkamKernel>>;

#[derive(Debug, Deserialize, Serialize)]
struct RunTaskPayload {
    objective: String,
    mode: Option<String>,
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
        // Backend JSON REST API.
        .route("/api/status", get(api_status))
        .route("/api/hardware", get(api_hardware))
        .route("/api/capabilities", get(api_capabilities))
        .route("/api/audit", get(api_audit))
        .route(
            "/api/subsystems",
            get(|| async { Json(canonical_subsystems()) }),
        )
        .route("/api/architecture", get(api_architecture))
        .route("/api/tasks", post(api_run_task))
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
    Json(json!({
        "product": PRODUCT_NAME,
        "generation": GENERATION,
        "version": CURRENT_VERSION,
        "backend": "rust-axum-modular-monolith",
        "frontend": "static-html-css-js (frontend/)",
        "audit_chain_entries": audit_len,
        "capabilities_count": kernel.capabilities.list().len(),
        "memory_count": kernel.memory.list(None).len(),
        "experience_count": kernel.experiences.records.len(),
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
    let tail: Vec<_> = entries.iter().rev().take(25).cloned().collect();
    Json(json!({"chain_verified": verified, "total_entries": entries.len(), "recent": tail}))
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
                "GET /api/subsystems",
                "GET /api/architecture",
                "POST /api/tasks"
            ]
        },
        "frontend": {
            "location": "frontend/",
            "files": ["frontend/index.html", "frontend/styles.css", "frontend/app.js", "frontend/README.md"],
            "branding": "assets/warkam-logo.svg",
            "build_step": "none (zero-bundler static assets embedded via include_str!)",
            "themes": ["light", "dark"]
        }
    }))
}

async fn api_run_task(
    State(k): State<SharedKernel>,
    Json(payload): Json<RunTaskPayload>,
) -> Json<Value> {
    let mut kernel = k.lock().await;
    let mut req = TaskRequest::simple(payload.objective, kernel.config.workspace_root.clone());
    if let Some(m) = payload.mode {
        req.mode = crate::parse_mode(&m);
    }
    match kernel.execute_objective(req).await {
        Ok(outcome) => {
            Json(serde_json::to_value(outcome).unwrap_or_else(|_| json!({"error": "serialize"})))
        }
        Err(e) => Json(json!({"error": e.to_string()})),
    }
}
