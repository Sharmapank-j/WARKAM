use crate::api::{err_response, local_adapter, ApiResult, SharedKernel};
use axum::{http::StatusCode, Extension, Json};
use serde::Deserialize;
use serde_json::json;
use std::{fs, io::Read, path::PathBuf};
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
    let models: Vec<_> = candidates(&kernel)
        .map_err(err_response)?
        .into_iter()
        .map(|p| p.0)
        .collect();
    let ready = cfg.pocketnpu_binary.as_ref().is_some_and(|p| p.is_file())
        && !cfg.disabled_providers.iter().any(|id| id == "pocketnpu");
    Ok((
        StatusCode::OK,
        Json(json!({"models": models, "ready": ready})),
    ))
}

#[derive(Deserialize)]
pub struct Selection {
    name: String,
}

pub async fn load(
    Extension(k): Extension<SharedKernel>,
    Json(input): Json<Selection>,
) -> ApiResult {
    let mut kernel = k.lock().await;
    let stop = kernel.emergency_stop.clone();
    stop.check("load GGUF").map_err(err_response)?;
    let cfg = &kernel.config;
    if cfg.disabled_providers.iter().any(|id| id == "pocketnpu") {
        return Err(err_response(WarkamError::PolicyViolation(
            "PocketNPU disabled".into(),
        )));
    }
    let (_, path) = candidates(&kernel)
        .map_err(err_response)?
        .into_iter()
        .find(|(name, _)| name == &input.name)
        .ok_or_else(|| err_response(WarkamError::NotFound("Select a local GGUF".into())))?;
    let mut header = [0; 8];
    if fs::File::open(&path)
        .and_then(|mut f| f.read_exact(&mut header))
        .is_err()
        || &header[..4] != b"GGUF"
        || !matches!(&header[4..], [2 | 3, 0, 0, 0])
    {
        return Err(err_response(WarkamError::Validation(
            "Invalid GGUF header".into(),
        )));
    }
    let mut adapter =
        PocketNpuAdapter::new(None, cfg.pocketnpu_binary.clone(), Some(path.clone()), true);
    if !adapter.probe().await {
        return Err(err_response(WarkamError::Validation(
            "Configure WARKAM_POCKETNPU_BIN".into(),
        )));
    }
    let request = InferenceRequest {
        objective: "Model test".into(),
        prompt: "Reply with OK".into(),
        disciplines: vec![],
        required_capability: ModelCapabilityKind::Language,
        max_tokens: 8,
        temperature: 0.0,
    };
    let reply = tokio::select! {
        result = adapter.infer(&request) => result.map_err(err_response)?,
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
    kernel.gateway.set_pocket_model(adapter);
    kernel.config.pocketnpu_model = Some(path);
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
