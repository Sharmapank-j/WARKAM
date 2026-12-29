//! Local GGUF copies and explicitly installed, release-pinned runner packages.
use crate::api::{err_response, ApiResult, SharedKernel};
use axum::{
    body::Body,
    extract::{Path, Query},
    http::{HeaderMap, StatusCode},
    Extension, Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path as FsPath, PathBuf},
    time::Duration,
};
use tokio::io::AsyncWriteExt;
use tokio_stream::StreamExt;
use warkam_core::{Result, WarkamError};
use warkam_kernel::WarkamKernel;

#[derive(Deserialize, serde::Serialize, Debug)]
pub struct Package {
    id: String,
    os: String,
    arch: String,
    url: String,
    size: u64,
    sha256: String,
}
fn package(id: &str) -> Option<Package> {
    if cfg!(target_os = "android") {
        return None;
    }

    serde_json::from_str::<Vec<Package>>(include_str!("engines.json"))
        .ok()?
        .into_iter()
        .find(|p| p.id == id && p.os == std::env::consts::OS && p.arch == std::env::consts::ARCH)
}
fn invalid(s: &str) -> WarkamError {
    WarkamError::Validation(s.into())
}
fn check_id(id: &str) -> Result<()> {
    if matches!(id, "llama-cpp" | "pocketnpu") {
        Ok(())
    } else {
        Err(invalid("Unknown runtime"))
    }
}
fn folder(k: &WarkamKernel, name: &str) -> Result<PathBuf> {
    let path = k.config.data_dir.join(name);
    if path.is_symlink() {
        return Err(invalid("Invalid resource directory"));
    }
    fs::create_dir_all(&path)?;
    Ok(path)
}
fn executable(dir: &FsPath, id: &str) -> Option<PathBuf> {
    if dir.is_symlink() {
        return None;
    }
    let name = if id == "pocketnpu" {
        "pocketnpu"
    } else {
        "llama-completion"
    };
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let find = |root: &FsPath| {
        let file = root.join(&name);
        (!root.is_symlink() && !file.is_symlink() && file.is_file()).then_some(file)
    };
    find(dir).or_else(|| {
        fs::read_dir(dir)
            .ok()?
            .flatten()
            .find_map(|e| find(&e.path()))
    })
}
fn managed(k: &WarkamKernel, id: &str) -> Result<PathBuf> {
    check_id(id)?;
    let p = folder(k, "runtimes")?.join(id);
    if p.is_symlink() {
        return Err(invalid("Invalid runtime path"));
    }
    Ok(p)
}
pub fn binary(k: &WarkamKernel, id: &str) -> Result<Option<PathBuf>> {
    let p = managed(k, id)?;
    if k.config
        .disabled_providers
        .iter()
        .any(|x| x == id || (id == "llama-cpp" && x == "llama-cpp-native"))
    {
        return Err(WarkamError::PolicyViolation(
            "This runtime is disabled by policy".into(),
        ));
    }
    let configured = if id == "pocketnpu" {
        k.config.pocketnpu_binary.clone()
    } else {
        std::env::var_os("WARKAM_LLAMA_CPP_BIN").map(PathBuf::from)
    };
    Ok(configured
        .filter(|path| path.is_file())
        .or_else(|| executable(&p, id)))
}
pub fn mtmd_binary(k: &WarkamKernel) -> Result<Option<PathBuf>> {
    let Some(base) = binary(k, "llama-cpp")? else {
        return Ok(None);
    };
    let Some(parent) = base.parent() else {
        return Ok(None);
    };
    let candidate = parent.join(format!("llama-mtmd-cli{}", std::env::consts::EXE_SUFFIX));
    Ok((!candidate.is_symlink() && candidate.is_file()).then_some(candidate))
}

pub fn engines(k: &WarkamKernel) -> Vec<Value> {
    let mtmd_ready = mtmd_binary(k).is_ok_and(|o| o.is_some());
    ["llama-cpp","pocketnpu"].iter().map(|id|{
        let result=binary(k,id);
        let installed=managed(k,id).is_ok_and(|d|d.join(".warkam-managed").is_file());
        let active_desc=k.gateway.list_providers().into_iter().find(|p|p.id==*id && p.available);
        let vision=active_desc.as_ref().is_some_and(|p|p.supported_capabilities.contains(&warkam_inference::ModelCapabilityKind::Vision));
        let active=active_desc.map(|p|p.model_name);
        json!({"id":id,"installed":installed,"ready":matches!(&result,Ok(Some(_))),"disabled":result.is_err(),"active":active,"vision":vision,"mtmd_ready":(*id=="llama-cpp" && mtmd_ready),"package":package(id)})
    }).collect()
}

pub fn valid_name(name: &str) -> bool {
    !name.starts_with('.')
        && name.len() <= 180
        && name.to_ascii_lowercase().ends_with(".gguf")
        && !name
            .chars()
            .any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
}
pub fn valid_header(path: &FsPath) -> Result<()> {
    use std::io::Read;
    let mut h = [0; 8];
    if fs::File::open(path)?.read_exact(&mut h).is_err()
        || &h[..4] != b"GGUF"
        || !matches!(&h[4..], [2 | 3, 0, 0, 0])
    {
        return Err(invalid("Select a valid GGUF v2 or v3 file"));
    }
    Ok(())
}
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[derive(Deserialize)]
pub struct Upload {
    name: String,
}
pub async fn upload(
    Extension(k): Extension<SharedKernel>,
    Path(kind): Path<String>,
    Query(input): Query<Upload>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult {
    import(k, kind, input.name, headers, body)
        .await
        .map(|v| (StatusCode::CREATED, Json(v)))
        .map_err(err_response)
}

async fn import(
    k: SharedKernel,
    kind: String,
    name: String,
    headers: HeaderMap,
    body: Body,
) -> Result<Value> {
    if headers.get("content-type").and_then(|h| h.to_str().ok()) != Some("application/octet-stream")
        || !headers.contains_key("x-warkam-project")
    {
        return Err(invalid("Use the project file picker"));
    }
    let length = headers
        .get("content-length")
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok())
        .filter(|n| *n >= 8)
        .ok_or_else(|| invalid("Missing file size"))?;
    let model = kind == "models";
    let pkg = if model {
        if !valid_name(&name) {
            return Err(invalid("Invalid GGUF filename"));
        }
        None
    } else if kind == "runtimes" {
        let pkg = package(&name).ok_or_else(|| invalid("No package for this platform"))?;
        if length != pkg.size {
            return Err(invalid(
                "Wrong runtime package size. Use the linked release.",
            ));
        }
        Some(pkg)
    } else {
        return Err(invalid("Unsupported resource"));
    };
    let (dir, stop) = {
        let kernel = k.lock().await;
        if !model {
            binary(&kernel, &name)?;
        }
        let dir = folder(&kernel, &kind)?;
        if kernel
            .telemetry
            .collect(&dir)
            .disk_free_mb
            .is_some_and(|free| free.saturating_mul(1048576) < length.saturating_add(64 * 1048576))
        {
            return Err(invalid("Insufficient free disk space"));
        }
        (dir, kernel.emergency_stop.clone())
    };
    stop.check("import")?;
    let target = dir.join(&name);
    if target.try_exists()? || target.is_symlink() {
        return Err(invalid("Already in this project. Choose another name."));
    }
    let stage = Temp(dir.join(format!(".import-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&stage.0)?;
    let path = stage.0.join("download");
    let mut file = tokio::fs::File::create(&path).await?;
    let mut stream = body.into_data_stream();
    let mut total = 0u64;
    let mut digest = Sha256::new();
    while let Some(frame) = tokio::time::timeout(Duration::from_secs(60), stream.next())
        .await
        .map_err(|_| invalid("Resource transfer stalled for 60 seconds"))?
    {
        stop.check("import")?;
        let bytes = frame.map_err(|_| invalid("Transfer interrupted"))?;
        total += bytes.len() as u64;
        if total > length {
            return Err(invalid("Incorrect size"));
        }
        digest.update(&bytes);
        file.write_all(&bytes).await?;
    }
    file.flush().await?;
    file.sync_all().await?;
    drop(file);
    if total != length {
        return Err(invalid("Incomplete transfer"));
    }
    let sha256 = hex::encode(digest.finalize());
    let ready = if let Some(pkg) = pkg {
        if sha256 != pkg.sha256 {
            return Err(invalid(
                "Runtime verification failed. Download the pinned release again.",
            ));
        }
        let unpacked = stage.0.join("verified");
        fs::create_dir(&unpacked)?;
        let ok = tokio::time::timeout(
            Duration::from_secs(90),
            tokio::process::Command::new("tar")
                .kill_on_drop(true)
                .arg("-xf")
                .arg(&path)
                .arg("-C")
                .arg(&unpacked)
                .status(),
        )
        .await;
        if !matches!(ok,Ok(Ok(status)) if status.success())
            || executable(&unpacked, &name).is_none()
        {
            return Err(invalid(
                "Cannot extract this runtime. Install the CLI externally and configure its path.",
            ));
        }
        fs::write(unpacked.join(".warkam-managed"), pkg.sha256)?;
        unpacked
    } else {
        valid_header(&path)?;
        path
    };
    let kernel = k.lock().await;
    stop.check("publish resource")?;
    if folder(&kernel, &kind)? != dir || target.try_exists()? || target.is_symlink() {
        return Err(invalid("Resource changed during import"));
    }
    if model {
        // Link without replacing any existing user file, then discard the staging name.
        fs::hard_link(ready, &target)?;
    } else {
        fs::rename(ready, &target)?;
    }
    Ok(json!({"name":name,"bytes":total,"sha256":sha256}))
}

#[derive(Deserialize)]
pub struct Action {
    name: String,
}
pub async fn remove(
    Extension(k): Extension<SharedKernel>,
    Path(kind): Path<String>,
    Json(input): Json<Action>,
) -> ApiResult {
    let mut k = k.lock().await;
    change(&mut k, &kind, &input.name)
        .map(|_| (StatusCode::OK, Json(json!({"removed":input.name}))))
        .map_err(err_response)
}
fn change(k: &mut WarkamKernel, kind: &str, name: &str) -> Result<()> {
    k.emergency_stop.check("manage resources")?;
    let providers = k.gateway.list_providers();
    match kind {
        "models" if valid_name(name) => {
            if crate::models::is_projector_file(name)
                && providers.iter().any(|p| p.available && p.id == "llama-cpp")
            {
                return Err(invalid("Unload llama.cpp before removing a projector"));
            }
            if providers
                .iter()
                .any(|p| p.available && p.model_name == name)
            {
                return Err(invalid("Unload the active model before deleting it"));
            }
            let p = folder(k, "models")?.join(name);
            if !p.is_file() || p.is_symlink() {
                return Err(invalid("Invalid model path"));
            }
            fs::remove_file(p)?;
        }
        "runtimes" => {
            let p = managed(k, name)?;
            if !p.join(".warkam-managed").is_file() {
                return Err(invalid("Only managed packages can be removed"));
            }
            if providers.iter().any(|p| p.id == name && p.available) {
                return Err(invalid("Unload the active model first"));
            }
            fs::remove_dir_all(p)?;
        }
        "active" => {
            check_id(name)?;
            k.gateway.unload(name);
            if name == "pocketnpu" {
                k.config.pocketnpu_model = None;
            }
        }
        _ => return Err(invalid("Invalid resource")),
    }
    Ok(())
}
