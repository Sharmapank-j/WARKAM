//! HTTP endpoints for the pure-Rust WASM sandbox (`wasmi`), multimodal ingestion (`lopdf` + headers),
//! and honest raster image generation adapter (local `sd-server`/LocalAI or opt-in cloud).

use crate::api::{err_response, ApiResult, SharedKernel};
use axum::{http::StatusCode, Extension, Json};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path as FsPath, PathBuf};
use std::sync::{Mutex, OnceLock};
use warkam_capabilities::{WasmSandboxRunner, DEFAULT_WASM_FUEL};
use warkam_cognition::{ingest_bytes, MAX_INGEST_BYTES};
use warkam_core::{atomic_write_json, WarkamError};
use warkam_inference::{
    default_image_presets, http::parse_http_url, ImageBackendRecord, ImageGenerationAdapter,
    ALLOWED_IMAGE_SIZES,
};
use warkam_kernel::WarkamKernel;

const IMAGE_STORE_FILENAME: &str = "image_providers.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ImageStoreFile {
    backend: Option<ImageBackendRecord>,
}

// Hold a permit in the blocking closure, even after the HTTP client disconnects.
static HEAVY_WORK: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

fn heavy_slot(
) -> std::result::Result<tokio::sync::SemaphorePermit<'static>, (StatusCode, Json<Value>)> {
    HEAVY_WORK.try_acquire().map_err(|_| {
        (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({"error": "Media and sandbox workers are busy. Retry shortly."})),
        )
    })
}

fn image_key_vault() -> &'static Mutex<HashMap<PathBuf, String>> {
    static VAULT: OnceLock<Mutex<HashMap<PathBuf, String>>> = OnceLock::new();
    VAULT.get_or_init(|| Mutex::new(HashMap::new()))
}

fn image_store_path(data_dir: &FsPath) -> PathBuf {
    data_dir.join(IMAGE_STORE_FILENAME)
}

fn read_image_store(data_dir: &FsPath) -> ImageStoreFile {
    let p = image_store_path(data_dir);
    if !p.is_file() {
        return ImageStoreFile::default();
    }
    fs::read(&p)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn get_image_key(data_dir: &FsPath) -> Option<String> {
    image_key_vault()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(data_dir)
        .cloned()
}

fn set_image_key(data_dir: &FsPath, key: Option<String>) {
    let mut map = image_key_vault().lock().unwrap_or_else(|e| e.into_inner());
    match key.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        Some(secret) => {
            map.insert(data_dir.to_path_buf(), secret);
        }
        None => {
            map.remove(data_dir);
        }
    }
}

fn image_state_json(kernel: &WarkamKernel) -> Value {
    let store = read_image_store(&kernel.config.data_dir);
    let allow_cloud = crate::cloud::remote_allowed(kernel);
    let configured = store.backend.map(|rec| {
        let adapter = ImageGenerationAdapter::new(
            rec.clone(),
            get_image_key(&kernel.config.data_dir),
            allow_cloud,
        );
        let is_local = adapter.is_local();
        let (key, source) = adapter.resolve_api_key();
        json!({
            "preset": rec.preset,
            "display_name": rec.display_name,
            "endpoint": rec.endpoint,
            "model": rec.model,
            "api_key_env": rec.api_key_env,
            "is_local": is_local,
            "key_configured": key.is_some(),
            "key_source": source,
            "available": is_local || allow_cloud,
        })
    });
    json!({
        "allow_cloud": allow_cloud,
        "backend": configured,
        "presets": default_image_presets(),
        "allowed_sizes": ALLOWED_IMAGE_SIZES,
    })
}

#[derive(Debug, Deserialize)]
pub struct WasmPayload {
    #[serde(default)]
    module_base64: Option<String>,
    #[serde(default)]
    wat: Option<String>,
    #[serde(default = "default_export")]
    export: String,
    #[serde(default)]
    args: Vec<Value>,
    #[serde(default)]
    fuel_limit: u64,
}

fn default_export() -> String {
    "main".to_string()
}

#[derive(Deserialize)]
pub struct InspectWat {
    wat: String,
}

pub async fn inspect_wat(
    Extension(k): Extension<SharedKernel>,
    Json(input): Json<InspectWat>,
) -> ApiResult {
    let stop = k.lock().await.emergency_stop.clone();
    stop.check("inspect WASM").map_err(err_response)?;
    let slot = heavy_slot()?;
    let exports = tokio::task::spawn_blocking(move || {
        let _slot = slot;
        WasmSandboxRunner::inspect_module(input.wat.as_bytes())
    })
    .await
    .map_err(|e| err_response(WarkamError::CapabilityFailed(e.to_string())))?
    .map_err(err_response)?;
    Ok((StatusCode::OK, Json(json!({ "exports": exports }))))
}

pub async fn run_wasm(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<WasmPayload>,
) -> ApiResult {
    let audit = {
        let kernel = k.lock().await;
        kernel
            .emergency_stop
            .check("wasm sandbox")
            .map_err(err_response)?;
        kernel.audit.clone()
    };
    let slot = heavy_slot()?;
    if payload.module_base64.is_some() == payload.wat.is_some() {
        return Err(err_response(WarkamError::Validation(
            "Provide exactly one module source.".into(),
        )));
    }
    let runner = WasmSandboxRunner::new();
    let fuel_limit = if payload.fuel_limit == 0 {
        DEFAULT_WASM_FUEL
    } else {
        payload.fuel_limit
    };
    let result = tokio::task::spawn_blocking(move || {
        let _slot = slot;
        if let Some(b64) = payload
            .module_base64
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            runner.execute_base64(b64, &payload.export, &payload.args, fuel_limit)
        } else if let Some(wat) = payload.wat.as_deref().filter(|s| !s.trim().is_empty()) {
            runner.execute_module(wat.as_bytes(), &payload.export, &payload.args, fuel_limit)
        } else {
            Err(WarkamError::Validation(
                "Provide either 'module_base64' (.wasm) or 'wat' text module.".into(),
            ))
        }
    })
    .await
    .map_err(|e| {
        err_response(WarkamError::CapabilityFailed(format!(
            "wasm task join: {e}"
        )))
    })?;

    match result {
        Ok(res) => {
            let _ = audit.record(
                None,
                "api-sandbox",
                "wasm.exec",
                "ok",
                json!({
                    "module_sha256": res.module_sha256,
                    "export": res.export,
                    "fuel_limit": res.fuel_limit,
                    "fuel_consumed": res.fuel_consumed,
                }),
            );
            Ok((
                StatusCode::OK,
                Json(serde_json::to_value(res).unwrap_or_default()),
            ))
        }
        Err(err) => {
            let _ = audit.record(
                None,
                "api-sandbox",
                "wasm.exec",
                "rejected-or-trapped",
                json!({ "reason": err.to_string() }),
            );
            Err(err_response(err))
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct IngestPayload {
    filename: String,
    #[serde(default)]
    mime_type: Option<String>,
    data_base64: String,
}

pub async fn ingest_multimodal(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<IngestPayload>,
) -> ApiResult {
    let audit = {
        let kernel = k.lock().await;
        kernel
            .emergency_stop
            .check("multimodal ingest")
            .map_err(err_response)?;
        kernel.audit.clone()
    };
    if payload.data_base64.len() > MAX_INGEST_BYTES.saturating_mul(4) / 3 + 64 {
        return Err(err_response(WarkamError::Validation(
            "Encoded attachment exceeds 10 MiB limit.".into(),
        )));
    }
    let slot = heavy_slot()?;
    let bytes = STANDARD
        .decode(payload.data_base64.trim())
        .map_err(|_| err_response(WarkamError::Validation("Invalid base64 payload.".into())))?;
    let filename = payload.filename.trim().to_string();
    let mime = payload.mime_type.clone();
    let res = tokio::task::spawn_blocking(move || {
        let _slot = slot;
        ingest_bytes(&bytes, &filename, mime.as_deref())
    })
    .await
    .map_err(|e| err_response(WarkamError::CapabilityFailed(format!("ingest join: {e}"))))?
    .map_err(err_response)?;

    let _ = audit.record(
        None,
        "api-multimodal",
        "multimodal.ingest",
        "parsed",
        json!({
            "modality": res.artifact.modality,
            "mime_type": res.artifact.mime_type,
            "byte_len": res.artifact.byte_len,
            "sha256_digest": res.artifact.sha256_digest,
        }),
    );
    Ok((
        StatusCode::OK,
        Json(serde_json::to_value(res).unwrap_or_default()),
    ))
}

pub async fn image_config_get(Extension(k): Extension<SharedKernel>) -> ApiResult {
    let kernel = k.lock().await;
    Ok((StatusCode::OK, Json(image_state_json(&kernel))))
}

#[derive(Debug, Deserialize)]
pub struct ImageConfigPayload {
    #[serde(default = "default_img_preset")]
    preset: String,
    display_name: String,
    endpoint: String,
    model: String,
    #[serde(default)]
    api_key_env: Option<String>,
    #[serde(default)]
    api_key: Option<String>,
}

fn default_img_preset() -> String {
    "custom".to_string()
}

pub async fn image_config_set(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<ImageConfigPayload>,
) -> ApiResult {
    let kernel = k.lock().await;
    kernel
        .emergency_stop
        .check("configure image backend")
        .map_err(err_response)?;
    let display_name = payload.display_name.trim().to_string();
    let model = payload.model.trim().to_string();
    let (endpoint, _) = crate::cloud::validate_endpoint(&payload.endpoint).map_err(err_response)?;
    if display_name.is_empty() || model.is_empty() {
        return Err(err_response(WarkamError::Validation(
            "Display name and model are required.".into(),
        )));
    }
    let (host, _, _, is_local) = parse_http_url(&endpoint).map_err(err_response)?;
    let api_key_env = payload
        .api_key_env
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let changed = read_image_store(&kernel.config.data_dir)
        .backend
        .is_none_or(|old| old.endpoint != endpoint);
    let key = payload.api_key.filter(|v| !v.trim().is_empty());
    let store = ImageStoreFile {
        backend: Some(ImageBackendRecord {
            preset: payload.preset,
            display_name,
            endpoint,
            model: model.clone(),
            api_key_env,
        }),
    };
    fs::create_dir_all(&kernel.config.data_dir).map_err(|e| err_response(e.into()))?;
    atomic_write_json(&image_store_path(&kernel.config.data_dir), &store).map_err(err_response)?;
    if changed || key.is_some() {
        set_image_key(&kernel.config.data_dir, key);
    }
    let _ = kernel.audit.record(
        None,
        "api-images",
        "images.configure",
        "configured",
        json!({ "host": host, "model": model, "is_local": is_local }),
    );
    Ok((StatusCode::OK, Json(image_state_json(&kernel))))
}

pub async fn image_config_delete(Extension(k): Extension<SharedKernel>) -> ApiResult {
    let kernel = k.lock().await;
    let p = image_store_path(&kernel.config.data_dir);
    if p.exists() {
        fs::remove_file(p).map_err(|e| err_response(e.into()))?;
    }
    set_image_key(&kernel.config.data_dir, None);
    let _ = kernel
        .audit
        .record(None, "api-images", "images.remove", "removed", json!({}));
    Ok((StatusCode::OK, Json(image_state_json(&kernel))))
}

pub async fn image_clear_key(Extension(k): Extension<SharedKernel>) -> ApiResult {
    let kernel = k.lock().await;
    set_image_key(&kernel.config.data_dir, None);
    let _ = kernel
        .audit
        .record(None, "api-images", "images.clear_key", "cleared", json!({}));
    Ok((StatusCode::OK, Json(image_state_json(&kernel))))
}

#[derive(Debug, Deserialize)]
pub struct ImageGeneratePayload {
    prompt: String,
    #[serde(default)]
    confirmed_endpoint: Option<String>,
    #[serde(default)]
    estimated_usd: Option<f64>,
    #[serde(default = "default_img_size")]
    size: String,
}

fn default_img_size() -> String {
    "512x512".to_string()
}

pub async fn image_generate(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<ImageGeneratePayload>,
) -> ApiResult {
    let (adapter, audit) = {
        let kernel = k.lock().await;
        kernel
            .emergency_stop
            .check("generate image")
            .map_err(err_response)?;
        let Some(rec) = read_image_store(&kernel.config.data_dir).backend else {
            return Err((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({
                    "error": "No raster image-generation backend is configured. Set up a local sd-server/LocalAI endpoint or opt-in cloud API under Models -> Image Generation."
                })),
            ));
        };
        let allow_cloud = crate::cloud::remote_allowed(&kernel);
        let adapter =
            ImageGenerationAdapter::new(rec, get_image_key(&kernel.config.data_dir), allow_cloud);
        if !adapter.is_local() {
            let estimate = payload.estimated_usd.unwrap_or_default();
            if !allow_cloud
                || !estimate.is_finite()
                || estimate <= 0.0
                || estimate > kernel.config.default_cost_limit_usd
                || payload.confirmed_endpoint.as_deref() != Some(adapter.record.endpoint.as_str())
            {
                return Err(err_response(WarkamError::Unauthorized(
                    "Confirm the remote endpoint and image cost within the task budget.".into(),
                )));
            }
            kernel
                .audit
                .record(
                    None,
                    "api-images",
                    "images.generate",
                    "authorized",
                    json!({ "estimated_usd": estimate }),
                )
                .map_err(err_response)?;
        }
        (adapter, kernel.audit.clone())
    };
    let _slot = heavy_slot()?;
    let out = adapter
        .generate(&payload.prompt, &payload.size)
        .await
        .map_err(err_response)?;
    let _ = audit.record(
        None,
        "api-images",
        "images.generate",
        "ok",
        json!({
            "provider": out.provider,
            "model": out.model,
            "mime_type": out.mime_type,
            "latency_ms": out.latency_ms,
        }),
    );
    Ok((
        StatusCode::OK,
        Json(serde_json::to_value(out).unwrap_or_default()),
    ))
}

#[derive(Debug, Deserialize)]
pub struct CodeCheckPayload {
    code: String,
    #[serde(default = "default_code_lang")]
    language: String,
    #[serde(default)]
    python_ast: bool,
}

fn default_code_lang() -> String {
    "text".to_string()
}

pub async fn check_code(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<CodeCheckPayload>,
) -> ApiResult {
    const MAX_CODE_CHECK_BYTES: usize = 256 * 1024;
    if payload.code.len() > MAX_CODE_CHECK_BYTES {
        return Err(err_response(WarkamError::Validation(format!(
            "Code exceeds {MAX_CODE_CHECK_BYTES} byte check limit."
        ))));
    }
    {
        let kernel = k.lock().await;
        kernel
            .emergency_stop
            .check("code check")
            .map_err(err_response)?;
    }
    let lang = payload
        .language
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect::<String>()
        .to_ascii_lowercase();
    let norm_lang = if lang.is_empty() {
        "text".to_string()
    } else if lang == "xml" && payload.code.to_ascii_lowercase().contains("<svg") {
        "svg".to_string()
    } else {
        lang
    };
    let should_ast = (norm_lang == "python" || norm_lang == "py") && payload.python_ast;
    let fenced = format!("```{norm_lang}\n{}\n```", payload.code.trim_end());
    let mut report = warkam_observer::inspect_generated_output(&fenced, true);
    if should_ast {
        let slot = heavy_slot()?;
        let fenced_for_ast = fenced.clone();
        let ast_warns = tokio::task::spawn_blocking(move || {
            let _slot = slot;
            warkam_observer::inspect_python_blocks_ast(&fenced_for_ast)
        })
        .await
        .map_err(|e| err_response(WarkamError::CapabilityFailed(format!("ast task join: {e}"))))?;
        if !ast_warns.is_empty() {
            report.warnings.extend(ast_warns);
            report.ok = false;
        }
    }
    Ok((
        StatusCode::OK,
        Json(json!({
            "ok": report.ok,
            "language": norm_lang,
            "repetition_detected": report.repetition_detected,
            "unclosed_fence": report.unclosed_fence,
            "ast_checked": should_ast,
            "warnings": report.warnings,
        })),
    ))
}
