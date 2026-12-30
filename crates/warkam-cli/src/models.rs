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

pub(crate) fn is_projector_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".gguf")
        && (lower.starts_with("mmproj-")
            || lower.starts_with("mmproj_")
            || lower.contains("-mmproj-"))
}

fn normalized_model_stem(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let stem = lower.strip_suffix(".gguf").unwrap_or(&lower);
    let stem = stem
        .strip_prefix("mmproj-")
        .or_else(|| stem.strip_prefix("mmproj_"))
        .unwrap_or(stem)
        .replace("-mmproj-", "-");
    let mut parts: Vec<&str> = stem.split('-').collect();
    if let Some(last) = parts.last().copied() {
        let is_quant = matches!(last, "f16" | "f32" | "bf16" | "fp16" | "fp32")
            || last
                .strip_prefix("iq")
                .or_else(|| last.strip_prefix('q'))
                .is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()));
        if is_quant && parts.len() > 1 {
            parts.pop();
        }
    }
    parts.join("-")
}

pub(crate) fn find_matching_projector(
    entries: &[(String, PathBuf)],
    model_name: &str,
) -> Option<(String, PathBuf)> {
    if is_projector_file(model_name) {
        return None;
    }
    let stem = normalized_model_stem(model_name);
    if stem.len() < 4 {
        return None;
    }
    let mut pairs = entries.iter().filter(|(name, path)| {
        is_projector_file(name)
            && !path.is_symlink()
            && path.is_file()
            && normalized_model_stem(name) == stem
    });
    let first = pairs.next()?;
    pairs.next().is_none().then(|| first.clone())
}

pub async fn gguf(Extension(k): Extension<SharedKernel>) -> ApiResult {
    let kernel = k.lock().await;
    let entries = candidates(&kernel).map_err(err_response)?;
    let sizes: std::collections::HashMap<_, _> = entries
        .iter()
        .map(|(name, p)| (name, fs::metadata(p).map_or(0, |m| m.len())))
        .collect();
    let models: Vec<_> = entries.iter().map(|p| &p.0).collect();
    let projectors: Vec<_> = entries
        .iter()
        .filter(|(name, _)| is_projector_file(name))
        .map(|(name, _)| name)
        .collect();
    let projector_pairs: std::collections::HashMap<_, _> = entries
        .iter()
        .filter_map(|(name, _)| {
            find_matching_projector(&entries, name).map(|(proj, _)| (name.clone(), proj))
        })
        .collect();
    let mtmd_ready = crate::resources::mtmd_binary(&kernel).is_ok_and(|o| o.is_some());
    let ready = crate::resources::binary(&kernel, "pocketnpu").is_ok_and(|o| o.is_some());
    Ok((
        StatusCode::OK,
        Json(
            json!({"models": models, "projectors": projectors, "projector_pairs": projector_pairs, "mtmd_ready": mtmd_ready, "sizes":sizes,"ready": ready,"engines":crate::resources::engines(&kernel),"platform":format!("{} · {}",std::env::consts::OS,std::env::consts::ARCH)}),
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
    mmproj: Option<String>,
    #[serde(default)]
    text_only: bool,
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
    let entries = candidates(&kernel).map_err(err_response)?;
    let (_, path) = entries
        .iter()
        .find(|(name, _)| name == &input.name)
        .cloned()
        .ok_or_else(|| err_response(WarkamError::NotFound("Select a local GGUF".into())))?;
    if is_projector_file(&input.name) {
        return Err(err_response(WarkamError::Validation(
            "Vision projector (mmproj) files cannot be loaded as standalone text models.".into(),
        )));
    }
    crate::resources::valid_header(&path).map_err(err_response)?;
    let bin = binary.ok_or_else(|| {
        err_response(WarkamError::Validation(
            "Install the selected runtime first".into(),
        ))
    })?;
    let paired_mmproj = if id == "llama-cpp" && !input.text_only {
        match input.mmproj.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(explicit) => {
                if !is_projector_file(explicit) {
                    return Err(err_response(WarkamError::Validation(
                        "Selected projector must be an mmproj GGUF file.".into(),
                    )));
                }
                let matched = entries
                    .iter()
                    .find(|(name, _)| name == explicit)
                    .cloned()
                    .ok_or_else(|| {
                        err_response(WarkamError::NotFound(
                            "Selected vision projector not found.".into(),
                        ))
                    })?;
                crate::resources::valid_header(&matched.1).map_err(err_response)?;
                Some(matched)
            }
            None => find_matching_projector(&entries, &input.name)
                .filter(|(_, p)| crate::resources::valid_header(p).is_ok()),
        }
    } else {
        None
    };
    let mtmd_binary = if id == "llama-cpp" {
        crate::resources::mtmd_binary(&kernel).map_err(err_response)?
    } else {
        None
    };
    let extra_bytes = paired_mmproj
        .as_ref()
        .and_then(|(_, p)| fs::metadata(p).ok().map(|m| m.len()))
        .unwrap_or(0);
    let free = kernel
        .telemetry
        .collect(&kernel.config.data_dir)
        .free_ram_mb;
    let total_bytes = fs::metadata(&path)
        .map_err(|e| err_response(e.into()))?
        .len()
        .saturating_add(extra_bytes);
    if free > 0 && total_bytes > free.saturating_mul(1048576) {
        return Err(err_response(WarkamError::Validation(
            "The model exceeds free RAM. Choose a smaller GGUF.".into(),
        )));
    }
    let has_vision = id == "llama-cpp" && mtmd_binary.is_some() && paired_mmproj.is_some();
    let paired_name = paired_mmproj.as_ref().map(|(name, _)| name.clone());
    let adapter: Arc<dyn InferenceAdapter> = if id == "llama-cpp" {
        Arc::new(warkam_inference::LlamaCppAdapter {
            binary: bin,
            model: path.clone(),
            mtmd_binary,
            mmproj: paired_mmproj.map(|(_, p)| p),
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
    Ok((
        StatusCode::OK,
        Json(json!({"model": input.name, "mmproj": paired_name, "vision": has_vision})),
    ))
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

#[cfg(test)]
mod tests {
    use super::{find_matching_projector, is_projector_file};
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn identifies_mmproj_vision_projectors() {
        assert!(is_projector_file(
            "mmproj-Ministral-3-3B-Instruct-2512-F16.gguf"
        ));
        assert!(is_projector_file("mmproj_model.gguf"));
        assert!(is_projector_file("Qwen2-VL-mmproj-f16.GGUF"));
        assert!(!is_projector_file("Ministral-3-3B-Instruct-2512-Q6_K.gguf"));
        assert!(!is_projector_file("rnj-1-instruct-Q4_K_M.gguf"));
    }

    #[test]
    fn matches_projector_by_model_stem_without_false_pairing() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("warkam_proj_test_{nanos}"));
        if fs::create_dir_all(&dir).is_err() {
            panic!("create temp dir failed");
        }
        let mk = |name: &str| -> (String, PathBuf) {
            let p = dir.join(name);
            let _ = fs::write(&p, b"");
            (name.to_string(), p)
        };
        let entries = vec![
            mk("Ministral-3-3B-Instruct-2512-Q6_K.gguf"),
            mk("mmproj-Ministral-3-3B-Instruct-2512-F16.gguf"),
            mk("rnj-1-instruct-Q4_K_M.gguf"),
        ];
        let matched = find_matching_projector(&entries, "Ministral-3-3B-Instruct-2512-Q6_K.gguf");
        assert_eq!(
            matched.map(|(n, _)| n).as_deref(),
            Some("mmproj-Ministral-3-3B-Instruct-2512-F16.gguf")
        );
        assert!(find_matching_projector(&entries, "rnj-1-instruct-Q4_K_M.gguf").is_none());
        assert!(
            find_matching_projector(&entries, "mmproj-Ministral-3-3B-Instruct-2512-F16.gguf")
                .is_none()
        );
        let variants = vec![
            mk("mmproj-example-7b-F16.gguf"),
            mk("mmproj-example-7b-F32.gguf"),
        ];
        assert!(find_matching_projector(&variants, "example-7b-IQ2_XS.gguf").is_none());
        assert!(find_matching_projector(&variants, "example-Q4_K.gguf").is_none());
        assert!(find_matching_projector(&variants[..1], "example-7b-IQ2_XS.gguf").is_some());
        let _ = fs::remove_dir_all(&dir);
    }
}
