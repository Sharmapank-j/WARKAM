use crate::api::{err_response, ApiResult, SharedKernel};
use crate::live::Live;
use axum::{
    extract::{Request, State},
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::Deserialize;
use serde_json::json;
use std::{collections::HashMap, fs, sync::Arc};
use tokio::sync::Mutex;
use warkam_core::{Result, WarkamConfig, WarkamError};
use warkam_kernel::WarkamKernel;
use warkam_security::EmergencyStop;

#[derive(Debug, Clone)]
pub struct Projects {
    base: (SharedKernel, Live),
    config: WarkamConfig,
    stop: EmergencyStop,
    open: Arc<Mutex<HashMap<String, (SharedKernel, Live)>>>,
}

fn valid(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name != "default"
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl Projects {
    pub fn new(base: (SharedKernel, Live), config: WarkamConfig, stop: EmergencyStop) -> Self {
        Self {
            base,
            config,
            stop,
            open: Arc::default(),
        }
    }

    fn root(&self) -> Result<std::path::PathBuf> {
        let path = self.config.data_dir.join("projects");
        fs::create_dir_all(&path)?;
        if path.is_symlink() {
            return Err(WarkamError::Validation("Invalid project storage".into()));
        }
        Ok(path)
    }

    pub async fn select(&self, name: &str) -> Result<(SharedKernel, Live)> {
        if name == "default" {
            return Ok(self.base.clone());
        }
        if !valid(name) {
            return Err(WarkamError::Validation("Invalid project name".into()));
        }
        let mut open = self.open.lock().await;
        if let Some(kernel) = open.get(name) {
            return Ok(kernel.clone());
        }
        let mut cfg = self.config.clone();
        cfg.data_dir = self.root()?.join(format!("p-{name}"));
        if !cfg.data_dir.is_dir() || cfg.data_dir.is_symlink() {
            return Err(WarkamError::NotFound("Project unavailable".into()));
        }
        cfg.workspace_root = cfg.data_dir.join("workspace");
        if cfg.workspace_root.is_symlink() {
            return Err(WarkamError::Validation("Invalid project workspace".into()));
        }
        fs::create_dir_all(&cfg.workspace_root)?;
        cfg.allow_privileged_actions = false;
        cfg.allow_cloud_inference = false;
        cfg.offline_only = true;
        cfg.privacy_strict = true;
        cfg.default_cost_limit_usd = 0.0;
        let mut kernel =
            WarkamKernel::with_stop(cfg, Default::default(), self.stop.clone()).await?;
        crate::cloud::sync_into_kernel(&mut kernel);
        let live = Live::new(&kernel);
        let shared = (Arc::new(Mutex::new(kernel)), live);
        open.insert(name.into(), shared.clone());
        Ok(shared)
    }
}

pub async fn scope(State(projects): State<Projects>, mut req: Request, next: Next) -> Response {
    if req.uri().path().starts_with("/api/tasks/") {
        let id = req.uri().path().split('/').nth(3).unwrap_or_default();
        if !id.starts_with("tsk_") || !id[4..].bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
            return StatusCode::BAD_REQUEST.into_response();
        }
    }
    let header = req
        .headers()
        .get("x-warkam-project")
        .map(|v| v.to_str().unwrap_or(""));
    let mut query_name = None;
    let stream = req.uri().path().ends_with("/stream");
    if stream || req.uri().path().starts_with("/api/models/download/") {
        if let Some(q) = req.uri().query() {
            for field in q.split('&') {
                if field.is_empty() {
                    continue;
                }
                if let Some(value) = field.strip_prefix("project=") {
                    if query_name.replace(value).is_some() || header.is_some_and(|h| h != value) {
                        return StatusCode::BAD_REQUEST.into_response();
                    }
                } else if stream
                    && (field.starts_with("after_sequence=") || field == "preview=true")
                {
                    // Handled by the SSE stream handler.
                } else {
                    return StatusCode::BAD_REQUEST.into_response();
                }
            }
        }
    }
    let name = header.or(query_name).unwrap_or("default");
    // The host browser session is global. Never expose it to a named project.
    if name != "default" && req.uri().path().starts_with("/api/browser/") {
        return StatusCode::FORBIDDEN.into_response();
    }
    match projects.select(name).await {
        Ok((kernel, live)) => {
            req.extensions_mut().insert(live);
            req.extensions_mut().insert(kernel);
            next.run(req).await
        }
        Err(err) => err_response(err).into_response(),
    }
}

pub async fn list(Extension(projects): Extension<Projects>) -> ApiResult {
    let root = projects.root().map_err(err_response)?;
    let mut names = Vec::new();
    for item in fs::read_dir(root)
        .map_err(|e| err_response(e.into()))?
        .flatten()
    {
        if !item.path().is_symlink() && item.path().is_dir() {
            if let Some(name) = item.file_name().to_string_lossy().strip_prefix("p-") {
                if valid(name) {
                    names.push(name.to_owned());
                }
            }
        }
    }
    names.sort();
    names.insert(0, "default".into());
    Ok((StatusCode::OK, Json(json!({"names": names}))))
}

#[derive(Debug, Deserialize)]
pub struct Name {
    name: String,
}

pub async fn create(Extension(projects): Extension<Projects>, Json(body): Json<Name>) -> ApiResult {
    projects
        .stop
        .check("create project")
        .map_err(err_response)?;
    if !valid(&body.name) {
        return Err(err_response(WarkamError::Validation(
            "Use 1–40 lowercase letters, numbers or hyphens".into(),
        )));
    }
    let path = projects
        .root()
        .map_err(err_response)?
        .join(format!("p-{}", body.name));
    fs::create_dir(path).map_err(|_| {
        err_response(WarkamError::Validation(
            "Project exists or storage unavailable".into(),
        ))
    })?;
    Ok((StatusCode::OK, Json(json!({"name": body.name}))))
}
