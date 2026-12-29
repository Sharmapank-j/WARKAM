//! Cloud & remote API model configuration manager (opt-in, keys stay strictly in RAM or env vars).

use crate::api::{err_response, ApiResult, SharedKernel};
use axum::{extract::Path, http::StatusCode, Extension, Json};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path as FsPath, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use warkam_core::{atomic_write_json, Result, WarkamError};
use warkam_inference::{
    default_cloud_presets, http::parse_http_url, CloudProtocol, CloudProviderAdapter,
    CloudProviderRecord, InferenceRequest, ModelCapabilityKind,
};
use warkam_kernel::WarkamKernel;

const STORE_FILENAME: &str = "cloud_providers.json";

/// Non-secret disk schema — API keys are intentionally excluded so secrets never touch disk.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct CloudStoreFile {
    #[serde(default)]
    providers: Vec<CloudProviderRecord>,
}

fn session_vault() -> &'static Mutex<HashMap<(PathBuf, String), String>> {
    static VAULT: OnceLock<Mutex<HashMap<(PathBuf, String), String>>> = OnceLock::new();
    VAULT.get_or_init(|| Mutex::new(HashMap::new()))
}

fn store_path(data_dir: &FsPath) -> PathBuf {
    data_dir.join(STORE_FILENAME)
}

fn read_store(data_dir: &FsPath) -> CloudStoreFile {
    let path = store_path(data_dir);
    if !path.is_file() {
        return CloudStoreFile::default();
    }
    fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<CloudStoreFile>(&bytes).ok())
        .unwrap_or_default()
}

fn write_store(data_dir: &FsPath, data: &CloudStoreFile) -> Result<()> {
    fs::create_dir_all(data_dir)?;
    atomic_write_json(&store_path(data_dir), data)
}

fn get_session_key(data_dir: &FsPath, id: &str) -> Option<String> {
    session_vault()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&(data_dir.to_path_buf(), id.to_string()))
        .cloned()
}

fn set_session_key(data_dir: &FsPath, id: &str, key: Option<String>) {
    let mut map = session_vault().lock().unwrap_or_else(|e| e.into_inner());
    let slot = (data_dir.to_path_buf(), id.to_string());
    match key.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        Some(secret) => {
            map.insert(slot, secret);
        }
        None => {
            map.remove(&slot);
        }
    }
}

fn sanitize_id_slug(raw: &str) -> String {
    let slug: String = raw
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = slug.trim_matches('-');
    let compact: String = trimmed.chars().take(40).collect();
    if compact.is_empty() {
        format!("custom-{}", &uuid::Uuid::new_v4().to_string()[..8])
    } else {
        compact
    }
}

fn build_adapter(
    data_dir: &FsPath,
    record: CloudProviderRecord,
    allow_remote: bool,
) -> CloudProviderAdapter {
    let key = get_session_key(data_dir, &record.id);
    CloudProviderAdapter::new(record, key, allow_remote)
}

/// Synchronizes persisted non-secret cloud profiles and current RAM session keys into a kernel gateway.
pub fn sync_into_kernel(kernel: &mut WarkamKernel) {
    let store = read_store(&kernel.config.data_dir);
    let allow_remote = remote_allowed(kernel);
    let existing: Vec<String> = kernel
        .gateway
        .list_providers()
        .into_iter()
        .filter(|p| p.id.starts_with("cloud:"))
        .map(|p| p.id)
        .collect();
    for id in existing {
        kernel.gateway.unload(&id);
    }
    for rec in store.providers {
        if kernel
            .config
            .disabled_providers
            .iter()
            .any(|d| d == &rec.id)
        {
            continue;
        }
        let adapter = build_adapter(&kernel.config.data_dir, rec, allow_remote);
        kernel.gateway.upsert_adapter(Arc::new(adapter));
    }
}

fn public_provider_json(data_dir: &FsPath, rec: &CloudProviderRecord, allow_remote: bool) -> Value {
    let adapter = build_adapter(data_dir, rec.clone(), allow_remote);
    let (key, source) = adapter.resolve_api_key();
    let is_local = adapter.is_local();
    let configured = !rec.endpoint.trim().is_empty() && !rec.model_name.trim().is_empty();
    let available = rec.enabled && configured && (is_local || allow_remote);
    let host = parse_http_url(&rec.endpoint)
        .map(|(h, _, _, _)| h)
        .unwrap_or_default();
    json!({
        "id": rec.id,
        "preset": rec.preset,
        "protocol": rec.protocol,
        "display_name": rec.display_name,
        "endpoint": rec.endpoint,
        "host": host,
        "model": rec.model_name,
        "api_key_env": rec.api_key_env,
        "key_configured": key.is_some(),
        "key_source": source,
        "enabled": rec.enabled,
        "is_local": is_local,
        "available": available,
    })
}

pub(crate) fn remote_allowed(kernel: &WarkamKernel) -> bool {
    let cfg = &kernel.config;
    cfg.allow_cloud_inference
        && !cfg.offline_only
        && !cfg.privacy_strict
        && cfg.default_cost_limit_usd.is_finite()
        && cfg.default_cost_limit_usd > 0.0
}

fn state_json(kernel: &WarkamKernel) -> Value {
    let store = read_store(&kernel.config.data_dir);
    let allow_remote = remote_allowed(kernel);
    let providers: Vec<Value> = store
        .providers
        .iter()
        .map(|rec| public_provider_json(&kernel.config.data_dir, rec, allow_remote))
        .collect();
    json!({
        "allow_cloud": allow_remote,
        "cost_limit_usd": kernel.config.default_cost_limit_usd,
        "offline_only": kernel.config.offline_only,
        "privacy_strict": kernel.config.privacy_strict,
        "providers": providers,
        "presets": default_cloud_presets(),
        "key_storage_notice": "API keys are never written to disk, Git, or logs. Keys entered here stay only in server RAM until cleared or restarted. Environment keys work only with the matching built-in provider URL.",
    })
}

pub async fn list(Extension(k): Extension<SharedKernel>) -> ApiResult {
    let kernel = k.lock().await;
    Ok((StatusCode::OK, Json(state_json(&kernel))))
}

#[derive(Debug, Deserialize)]
pub struct PolicyPayload {
    allow_cloud: bool,
    #[serde(default)]
    cost_limit_usd: f64,
}

pub async fn set_policy(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<PolicyPayload>,
) -> ApiResult {
    let mut kernel = k.lock().await;
    kernel
        .emergency_stop
        .check("update cloud policy")
        .map_err(err_response)?;
    let limit = payload.cost_limit_usd;
    if payload.allow_cloud && (kernel.config.privacy_strict || !limit.is_finite() || limit <= 0.0) {
        return Err(err_response(WarkamError::Validation(
            "Cloud access requires a positive task budget and standard privacy mode.".into(),
        )));
    }
    kernel
        .audit
        .record(
            None,
            "api-models",
            "cloud.policy",
            "requested",
            json!({ "allow_cloud": payload.allow_cloud, "cost_limit_usd": limit }),
        )
        .map_err(err_response)?;
    // Session only. A previous opt-in must not override a new offline launch.
    kernel.config.allow_cloud_inference = payload.allow_cloud;
    kernel.config.offline_only = !payload.allow_cloud;
    kernel.config.default_cost_limit_usd = if payload.allow_cloud { limit } else { 0.0 };
    sync_into_kernel(&mut kernel);
    Ok((StatusCode::OK, Json(state_json(&kernel))))
}

#[derive(Debug, Deserialize)]
pub struct UpsertCloudPayload {
    #[serde(default)]
    id: Option<String>,
    #[serde(default = "default_preset")]
    preset: String,
    #[serde(default)]
    protocol: CloudProtocol,
    display_name: String,
    endpoint: String,
    model: String,
    #[serde(default)]
    api_key_env: Option<String>,
    #[serde(default)]
    api_key: Option<String>,
    #[serde(default = "default_true")]
    enabled: bool,
}

fn default_preset() -> String {
    "custom".to_string()
}

fn default_true() -> bool {
    true
}

pub(crate) fn validate_endpoint(endpoint: &str) -> Result<(String, bool)> {
    let trimmed = endpoint.trim().trim_end_matches('/').to_string();
    let (_, _, _, is_local) = parse_http_url(&trimmed)?;
    if (!is_local && !trimmed.starts_with("https://")) || trimmed.contains(['?', '#', '\\']) {
        return Err(WarkamError::Validation(
            "Use HTTPS for remote providers. Omit queries, fragments and backslashes.".into(),
        ));
    }
    Ok((trimmed, is_local))
}

fn validate_env_name(raw: Option<String>) -> Result<Option<String>> {
    let Some(name) = raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if name.len() > 80
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        || name.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        return Err(WarkamError::Validation(
            "Environment variable name must use A-Z, 0-9, and underscores.".into(),
        ));
    }
    Ok(Some(name))
}

pub async fn upsert(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<UpsertCloudPayload>,
) -> ApiResult {
    let mut kernel = k.lock().await;
    kernel
        .emergency_stop
        .check("configure cloud model")
        .map_err(err_response)?;
    let display_name = payload.display_name.trim().to_string();
    let model_name = payload.model.trim().to_string();
    if display_name.is_empty() || model_name.is_empty() {
        return Err(err_response(WarkamError::Validation(
            "Display name and model name are required.".into(),
        )));
    }
    let (endpoint, is_local) = validate_endpoint(&payload.endpoint).map_err(err_response)?;
    let api_key_env = validate_env_name(payload.api_key_env).map_err(err_response)?;
    let (host, _, _, _) = parse_http_url(&endpoint).map_err(err_response)?;

    let id = match payload
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(existing) if existing.starts_with("cloud:") => {
            format!("cloud:{}", sanitize_id_slug(&existing[6..]))
        }
        Some(existing) => format!("cloud:{}", sanitize_id_slug(existing)),
        None => {
            let base = format!("{}-{}", payload.preset, model_name);
            format!("cloud:{}", sanitize_id_slug(&base))
        }
    };

    let rec = CloudProviderRecord {
        id: id.clone(),
        preset: sanitize_id_slug(&payload.preset),
        protocol: payload.protocol,
        display_name,
        endpoint,
        model_name: model_name.clone(),
        api_key_env,
        enabled: payload.enabled,
    };

    let mut store = read_store(&kernel.config.data_dir);
    let changed = store
        .providers
        .iter()
        .any(|p| p.id == id && (p.endpoint != rec.endpoint || p.protocol != rec.protocol));
    if let Some(slot) = store.providers.iter_mut().find(|p| p.id == id) {
        *slot = rec.clone();
    } else {
        store.providers.push(rec.clone());
    }
    write_store(&kernel.config.data_dir, &store).map_err(err_response)?;
    let key = payload.api_key.filter(|v| !v.trim().is_empty());
    if changed || key.is_some() {
        set_session_key(&kernel.config.data_dir, &id, key);
    }
    sync_into_kernel(&mut kernel);

    let _ = kernel.audit.record(
        None,
        "api-models",
        "cloud.configure",
        if payload.enabled {
            "enabled"
        } else {
            "saved-disabled"
        },
        json!({
            "id": id,
            "host": host,
            "protocol": rec.protocol,
            "model": model_name,
            "is_local": is_local,
        }),
    );

    Ok((
        StatusCode::OK,
        Json(json!({ "id": id, "state": state_json(&kernel) })),
    ))
}

pub async fn remove(
    Extension(k): Extension<SharedKernel>,
    Path(raw_id): Path<String>,
) -> ApiResult {
    let mut kernel = k.lock().await;
    kernel
        .emergency_stop
        .check("remove cloud model")
        .map_err(err_response)?;
    let id = if raw_id.starts_with("cloud:") {
        raw_id
    } else {
        format!("cloud:{raw_id}")
    };
    let mut store = read_store(&kernel.config.data_dir);
    let before = store.providers.len();
    store.providers.retain(|p| p.id != id);
    if store.providers.len() == before {
        return Err(err_response(WarkamError::NotFound(format!(
            "Cloud provider '{id}' not found"
        ))));
    }
    write_store(&kernel.config.data_dir, &store).map_err(err_response)?;
    set_session_key(&kernel.config.data_dir, &id, None);
    sync_into_kernel(&mut kernel);
    let _ = kernel.audit.record(
        None,
        "api-models",
        "cloud.remove",
        "removed",
        json!({ "id": id }),
    );
    Ok((StatusCode::OK, Json(state_json(&kernel))))
}

pub async fn clear_key(
    Extension(k): Extension<SharedKernel>,
    Path(raw_id): Path<String>,
) -> ApiResult {
    let mut kernel = k.lock().await;
    let id = if raw_id.starts_with("cloud:") {
        raw_id
    } else {
        format!("cloud:{raw_id}")
    };
    set_session_key(&kernel.config.data_dir, &id, None);
    sync_into_kernel(&mut kernel);
    let _ = kernel.audit.record(
        None,
        "api-models",
        "cloud.clear_key",
        "cleared",
        json!({ "id": id }),
    );
    Ok((StatusCode::OK, Json(state_json(&kernel))))
}

#[derive(Debug, Deserialize)]
pub struct TestOrListPayload {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    preset: Option<String>,
    #[serde(default)]
    protocol: Option<CloudProtocol>,
    #[serde(default)]
    endpoint: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    api_key_env: Option<String>,
    #[serde(default)]
    api_key: Option<String>,
}

fn resolve_draft_adapter(
    kernel: &WarkamKernel,
    payload: TestOrListPayload,
    require_model: bool,
) -> Result<CloudProviderAdapter> {
    let store = read_store(&kernel.config.data_dir);
    let allow_remote = remote_allowed(kernel);
    if let Some(raw_id) = payload
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let id = if raw_id.starts_with("cloud:") {
            raw_id.to_string()
        } else {
            format!("cloud:{raw_id}")
        };
        let mut rec = store
            .providers
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| WarkamError::NotFound(format!("Cloud provider '{id}' not found")))?;
        if let Some(m) = payload.model.filter(|s| !s.trim().is_empty()) {
            rec.model_name = m.trim().to_string();
        }
        let key = payload
            .api_key
            .filter(|s| !s.trim().is_empty())
            .or_else(|| get_session_key(&kernel.config.data_dir, &id));
        return Ok(CloudProviderAdapter::new(rec, key, allow_remote));
    }
    let endpoint = payload
        .endpoint
        .ok_or_else(|| WarkamError::Validation("Endpoint URL is required.".into()))?;
    let (clean_ep, _) = validate_endpoint(&endpoint)?;
    let model = payload.model.unwrap_or_default().trim().to_string();
    if require_model && model.is_empty() {
        return Err(WarkamError::Validation("Model name is required.".into()));
    }
    let env_name = validate_env_name(payload.api_key_env)?;
    let rec = CloudProviderRecord {
        id: "cloud:draft".into(),
        preset: payload.preset.unwrap_or_else(|| "custom".into()),
        protocol: payload.protocol.unwrap_or(CloudProtocol::OpenAiCompat),
        display_name: "Connection Test".into(),
        endpoint: clean_ep,
        model_name: model,
        api_key_env: env_name,
        enabled: true,
    };
    Ok(CloudProviderAdapter::new(
        rec,
        payload.api_key,
        allow_remote,
    ))
}

pub async fn test_connection(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<TestOrListPayload>,
) -> ApiResult {
    let adapter = {
        let kernel = k.lock().await;
        kernel
            .emergency_stop
            .check("test cloud connection")
            .map_err(err_response)?;
        let adapter = resolve_draft_adapter(&kernel, payload, true).map_err(err_response)?;
        if !adapter.is_local()
            && (!remote_allowed(&kernel) || kernel.config.default_cost_limit_usd < 0.002)
        {
            return Err(err_response(WarkamError::BudgetExhausted(
                "Enable cloud and allow at least $0.002 for the test.".into(),
            )));
        }
        adapter
    };
    let req = InferenceRequest {
        objective: "Connection test".into(),
        prompt: "Reply with exactly OK.".into(),
        disciplines: vec![],
        required_capability: ModelCapabilityKind::Language,
        max_tokens: 16,
        temperature: 0.0,
        ..InferenceRequest::default()
    };
    let resp = adapter
        .infer_with_policy(&req, false)
        .await
        .map_err(err_response)?;
    let preview: String = resp.output_text.trim().chars().take(120).collect();
    Ok((
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "model": resp.model_name,
            "latency_ms": resp.latency_ms,
            "tokens_used": resp.tokens_used,
            "reply": preview,
        })),
    ))
}

pub async fn list_remote_models(
    Extension(k): Extension<SharedKernel>,
    Json(payload): Json<TestOrListPayload>,
) -> ApiResult {
    let adapter = {
        let kernel = k.lock().await;
        kernel
            .emergency_stop
            .check("list cloud models")
            .map_err(err_response)?;
        resolve_draft_adapter(&kernel, payload, false).map_err(err_response)?
    };
    let models = adapter.list_models(false).await.map_err(err_response)?;
    Ok((StatusCode::OK, Json(json!({ "models": models }))))
}
