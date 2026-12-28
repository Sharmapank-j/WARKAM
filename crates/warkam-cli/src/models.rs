use crate::api::{err_response, local_adapter, ApiResult, SharedKernel};
use axum::{http::StatusCode, Extension, Json};
use serde::Deserialize;
use serde_json::json;
use std::{fs, path::PathBuf, sync::Arc};
use warkam_core::{Result, WarkamError};
use warkam_inference::{InferenceAdapter, InferenceRequest, ModelCapabilityKind, PocketNpuAdapter};
use warkam_kernel::WarkamKernel;

fn candidates(kernel: &WarkamKernel) -> Result<Vec<(String, PathBuf)>> {
    let root = kernel.config.data_dir.join("models");
    if root.is_symlink() {
        return Err(WarkamError::Validation("Invalid models directory".into()));
    }
    fs::create_dir_all(&root)?;
    let mut found = Vec::new();
    for file in fs::read_dir(root)?.flatten() {
        let path = file.path();
        if path.is_symlink() || !path.is_file() {
            continue;
        }
        if let Some(name) = file.file_name().to_str() {
            if name.to_ascii_lowercase().ends_with(".gguf") {
                found.push((name.to_owned(), path));
            }
        }
    }
    found.sort();
    Ok(found)
}

pub async fn gguf(Extension(k): Extension<SharedKernel>) -> ApiResult {
    let kernel = k.lock().await;
    let cfg = &kernel.config;
    let entries = candidates(&kernel).map_err(err_response)?;
    let sizes: std::collections::HashMap<_, _> = entries
        .iter()
        .map(|(name, p)| (name, fs::metadata(p).map_or(0, |m| m.len())))
        .collect();
    let models: Vec<_> = entries.iter().map(|p| &p.0).collect();
    let ready = cfg.pocketnpu_binary.as_ref().is_some_and(|p| p.is_file())
        && !cfg.disabled_providers.iter().any(|id| id == "pocketnpu");
    Ok((
        StatusCode::OK,
        Json(
            json!({"models": models, "sizes":sizes,"ready": ready,"engines":crate::resources::engines(&kernel),"platform":format!("{} · {}",std::env::consts::OS,std::env::consts::ARCH)}),
        ),
    ))
}

/// Stream a copy of an existing project file without retaining the kernel
/// lock for the transfer or reading the entire weight file into memory.
pub async fn download(
    Extension(k): Extension<SharedKernel>,
    axum::extract::Path(name): axum::extract::Path<String>,
    headers: axum::http::HeaderMap,
) -> std::result::Result<impl axum::response::IntoResponse, StatusCode> {
    use axum::http::header;
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.parse::<axum::http::uri::Authority>().ok());
    if !host.is_some_and(|host| matches!(host.host(), "localhost" | "127.0.0.1" | "[::1]"))
        || headers
            .get("sec-fetch-site")
            .is_some_and(|site| site != "same-origin" && site != "none")
    {
        return Err(StatusCode::FORBIDDEN);
    }
    if !crate::resources::valid_name(&name) {
        return Err(StatusCode::NOT_FOUND);
    }
    let file = {
        let kernel = k.lock().await;
        let (_, path) = candidates(&kernel)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .into_iter()
            .find(|(candidate, _)| candidate == &name)
            .ok_or(StatusCode::NOT_FOUND)?;
        crate::resources::valid_header(&path).map_err(|_| StatusCode::BAD_REQUEST)?;
        tokio::fs::File::open(path)
            .await
            .map_err(|_| StatusCode::NOT_FOUND)?
    };
    let len = file
        .metadata()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .len();
    let stream = tokio_util::io::ReaderStream::with_capacity(file, 128 * 1024);
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream".to_string()),
            (header::CONTENT_DISPOSITION, "attachment".to_string()),
            (header::CONTENT_LENGTH, len.to_string()),
            (header::CACHE_CONTROL, "private, no-store".to_string()),
        ],
        axum::body::Body::from_stream(stream),
    ))
}

#[derive(Deserialize)]
pub struct Selection {
    engine: Option<String>,
    name: String,
}

pub async fn load(
    Extension(k): Extension<SharedKernel>,
    Json(input): Json<Selection>,
) -> ApiResult {
    let mut kernel = k.lock().await;
    let stop = kernel.emergency_stop.clone();
    stop.check("load GGUF").map_err(err_response)?;
    let id = input.engine.as_deref().unwrap_or("pocketnpu");
    let binary = crate::resources::binary(&kernel, id).map_err(err_response)?;
    let (_, path) = candidates(&kernel)
        .map_err(err_response)?
        .into_iter()
        .find(|(name, _)| name == &input.name)
        .ok_or_else(|| err_response(WarkamError::NotFound("Select a local GGUF".into())))?;
    crate::resources::valid_header(&path).map_err(err_response)?;
    let bin = binary.ok_or_else(|| {
        err_response(WarkamError::Validation(
            "Install the selected runtime first".into(),
        ))
    })?;
    let free = kernel
        .telemetry
        .collect(&kernel.config.data_dir)
        .free_ram_mb;
    if free > 0
        && fs::metadata(&path)
            .map_err(|e| err_response(e.into()))?
            .len()
            > free.saturating_mul(1048576)
    {
        return Err(err_response(WarkamError::Validation(
            "The model exceeds free RAM. Choose a smaller GGUF.".into(),
        )));
    }
    let adapter: Arc<dyn InferenceAdapter> = if id == "llama-cpp" {
        Arc::new(warkam_inference::LlamaCppAdapter {
            binary: bin,
            model: path.clone(),
        })
    } else {
        let mut a = PocketNpuAdapter::new(None, Some(bin), Some(path.clone()), true);
        if !a.probe().await {
            return Err(err_response(WarkamError::Validation(
                "Check PocketNPU executable".into(),
            )));
        }
        Arc::new(a)
    };
    let request = InferenceRequest {
        objective: "Model test".into(),
        prompt: "Reply with OK".into(),
        disciplines: vec![],
        required_capability: ModelCapabilityKind::Language,
        max_tokens: 8,
        temperature: 0.0,
        ..InferenceRequest::default()
    };
    let reply = tokio::select! {
        result = async {let _permit=warkam_kernel::inference_permit().await?; adapter.infer(&request).await} => result.map_err(err_response)?,
        _ = async {
            while !stop.is_active() {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        } => return Err(err_response(WarkamError::EmergencyStop("Stopped".into()))),
    };
    if reply.output_text.trim().is_empty() {
        return Err(err_response(WarkamError::Validation(
            "Empty GGUF response".into(),
        )));
    }
    stop.check("select GGUF").map_err(err_response)?;
    kernel.gateway.select_file_model(adapter);
    if id == "pocketnpu" {
        kernel.config.pocketnpu_model = Some(path);
    }
    Ok((StatusCode::OK, Json(json!({"model": input.name}))))
}

#[derive(Deserialize)]
pub struct Pair {
    models: Vec<String>,
}

pub async fn specialists(
    Extension(k): Extension<SharedKernel>,
    Json(input): Json<Pair>,
) -> ApiResult {
    let mut kernel = k.lock().await;
    kernel
        .emergency_stop
        .check("select specialists")
        .map_err(err_response)?;
    if input.models.is_empty() {
        kernel.specialists = None;
    } else {
        let mut adapter = local_adapter(&kernel).map_err(err_response)?;
        let installed = adapter.probe().await;
        if input.models.len() != 2
            || input.models[0] == input.models[1]
            || !input.models.iter().all(|name| installed.contains(name))
        {
            return Err(err_response(WarkamError::Validation(
                "Select two distinct installed models".into(),
            )));
        }
        let mut other = adapter.clone();
        adapter.model_name = input.models[0].clone();
        other.model_name = input.models[1].clone();
        kernel.specialists = Some([adapter, other]);
    }
    Ok((StatusCode::OK, Json(json!({"models": input.models}))))
}
