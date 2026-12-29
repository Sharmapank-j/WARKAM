//! Universal Environment Engine, Privileged Execution Broker, WorkUnit sandboxes, Android evaluation, and UltraLink contracts.

use async_trait::async_trait;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use warkam_core::{
    run_command_with_timeout, DeviceId, DevicePeerDescriptor, EcosystemAppDescriptor,
    ExecutionEvent, ImplementationStatus, PermissionScope, Result, RiskLevel, SandboxOutcome,
    SandboxRequest, SandboxRunner, TaskId, UltraLinkContract, WarkamError, WorkUnitId,
};
use warkam_security::{AuditLedger, PermissionEngine};

const MAX_SANDBOX_OUTPUT_BYTES: usize = 16 * 1024;

/// Preferred interaction hierarchy (Section 17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InteractionTier {
    NativeApi,
    ProgrammaticExecution,
    SemanticUi,
    VisualInteraction,
    HybridExecution,
    CrossDevice,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvironmentReport {
    pub os: String,
    pub arch: String,
    pub family: String,
    pub preferred_tier: InteractionTier,
    pub wsl2_available: bool,
    pub adb_present: bool,
    pub connected_android_devices: Vec<String>,
    pub python_present: bool,
    pub node_present: bool,
    pub ollama_present: bool,
}

#[derive(Debug, Clone, Default)]
pub struct EnvironmentDiscovery;

impl EnvironmentDiscovery {
    pub fn discover() -> EnvironmentReport {
        let adb_present = cmd_exists("adb");
        let connected_android_devices = if adb_present {
            probe_adb_devices()
        } else {
            Vec::new()
        };
        let wsl2_available = cfg!(target_os = "windows") && cmd_exists("wsl");
        EnvironmentReport {
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            family: std::env::consts::FAMILY.to_string(),
            preferred_tier: InteractionTier::NativeApi,
            wsl2_available,
            adb_present,
            connected_android_devices,
            python_present: cmd_exists("python") || cmd_exists("python3"),
            node_present: cmd_exists("node"),
            ollama_present: cmd_exists("ollama"),
        }
    }
}

fn cmd_exists(bin: &str) -> bool {
    let mut probe = Command::new(bin);
    probe.arg("--version");
    if run_command_with_timeout(&mut probe, Duration::from_secs(3))
        .is_some_and(|o| o.status.success())
    {
        return true;
    }
    let mut locator = Command::new(if cfg!(target_os = "windows") {
        "where"
    } else {
        "which"
    });
    locator.arg(bin);
    run_command_with_timeout(&mut locator, Duration::from_secs(2))
        .is_some_and(|o| o.status.success())
}

fn probe_adb_devices() -> Vec<String> {
    let mut cmd = Command::new("adb");
    cmd.arg("devices");
    let Some(out) = run_command_with_timeout(&mut cmd, Duration::from_secs(4)) else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .skip(1)
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || !trimmed.contains('\t') {
                return None;
            }
            Some(trimmed.to_string())
        })
        .collect()
}

/// Read-only allowlisted Android device info probe via ADB (zero root/su, strict serial validation).
pub fn probe_android_device_details() -> Vec<Value> {
    if !cmd_exists("adb") {
        return Vec::new();
    }
    let devices = probe_adb_devices();
    let mut details = Vec::new();
    for line in devices.into_iter().take(4) {
        let mut parts = line.split('\t');
        let Some(serial) = parts.next() else {
            continue;
        };
        let state = parts.next().unwrap_or("").trim();
        if state != "device"
            || serial.is_empty()
            || !serial
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '_'))
        {
            details.push(json!({ "serial": serial, "state": state }));
            continue;
        }
        let read_prop = |prop: &str| -> Option<String> {
            let mut cmd = Command::new("adb");
            cmd.args(["-s", serial, "shell", "getprop", prop]);
            let out = run_command_with_timeout(&mut cmd, Duration::from_secs(3))?;
            if !out.status.success() {
                return None;
            }
            let val = String::from_utf8_lossy(&out.stdout).trim().to_string();
            (!val.is_empty()).then_some(val)
        };
        let model = read_prop("ro.product.model");
        let brand = read_prop("ro.product.brand");
        let android_version = read_prop("ro.build.version.release");
        let mut batt_cmd = Command::new("adb");
        batt_cmd.args(["-s", serial, "shell", "dumpsys", "battery"]);
        let battery_level = run_command_with_timeout(&mut batt_cmd, Duration::from_secs(3))
            .filter(|o| o.status.success())
            .and_then(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .find_map(|l| l.trim().strip_prefix("level:"))
                    .and_then(|v| v.trim().parse::<u32>().ok())
            });
        details.push(json!({
            "serial": serial,
            "state": state,
            "brand": brand,
            "model": model,
            "android_version": android_version,
            "battery_pct": battery_level,
        }));
    }
    details
}

/// Isolated working directory allocated for a single `WorkUnitId`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkUnitSandbox {
    pub work_unit_id: WorkUnitId,
    pub path: PathBuf,
    pub is_git_worktree: bool,
}

/// Manages per-`WorkUnitId` detached git worktrees with `.warkam/sandboxes/` fallback.
#[derive(Debug, Clone)]
pub struct WorkUnitSandboxManager {
    workspace_root: PathBuf,
}

impl WorkUnitSandboxManager {
    pub fn new(workspace_root: impl AsRef<Path>) -> Self {
        Self {
            workspace_root: workspace_root.as_ref().to_path_buf(),
        }
    }

    pub fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }

    pub fn prepare(&self, work_unit_id: &WorkUnitId) -> Result<WorkUnitSandbox> {
        let sandbox_base = self.workspace_root.join(".warkam").join("sandboxes");
        fs::create_dir_all(&sandbox_base)?;
        let safe_id: String = work_unit_id
            .as_str()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        let target_dir = sandbox_base.join(if safe_id.is_empty() {
            "work_unit".to_string()
        } else {
            safe_id
        });

        // Attempt detached git worktree when workspace is a git repository with a valid HEAD.
        let is_git_repo = self.workspace_root.join(".git").exists();
        if is_git_repo && !target_dir.exists() {
            let mut cmd = Command::new("git");
            cmd.current_dir(&self.workspace_root)
                .args(["worktree", "add", "--detach"])
                .arg(&target_dir)
                .arg("HEAD");
            if let Some(output) = run_command_with_timeout(&mut cmd, Duration::from_secs(10)) {
                if output.status.success() && target_dir.exists() {
                    return Ok(WorkUnitSandbox {
                        work_unit_id: work_unit_id.clone(),
                        path: target_dir,
                        is_git_worktree: true,
                    });
                }
            }
        }

        fs::create_dir_all(&target_dir)?;
        Ok(WorkUnitSandbox {
            work_unit_id: work_unit_id.clone(),
            path: target_dir,
            is_git_worktree: false,
        })
    }

    pub fn cleanup(&self, sandbox: &WorkUnitSandbox) -> Result<()> {
        if sandbox.is_git_worktree {
            let mut cmd = Command::new("git");
            cmd.current_dir(&self.workspace_root)
                .args(["worktree", "remove", "--force"])
                .arg(&sandbox.path);
            let _ = run_command_with_timeout(&mut cmd, Duration::from_secs(10));
        }
        if sandbox.path.exists() {
            fs::remove_dir_all(&sandbox.path)?;
        }
        Ok(())
    }
}

/// Workspace-scoped sandbox runner with path-traversal guard and 16 KiB output truncation.
#[derive(Debug, Clone)]
pub struct LocalScopedSandboxRunner {
    workspace_root: PathBuf,
}

impl LocalScopedSandboxRunner {
    pub fn new(workspace_root: impl AsRef<Path>) -> Self {
        Self {
            workspace_root: workspace_root.as_ref().to_path_buf(),
        }
    }

    fn resolve_scoped_dir(&self, working_dir: Option<&str>) -> Result<PathBuf> {
        let root =
            fs::canonicalize(&self.workspace_root).unwrap_or_else(|_| self.workspace_root.clone());
        let Some(raw) = working_dir else {
            return Ok(root);
        };
        let candidate_raw = Path::new(raw);
        for component in candidate_raw.components() {
            if matches!(component, Component::ParentDir) {
                return Err(WarkamError::PolicyViolation(format!(
                    "sandbox working_dir '{raw}' attempts parent traversal outside workspace root"
                )));
            }
        }
        let candidate = if candidate_raw.is_absolute() {
            candidate_raw.to_path_buf()
        } else {
            root.join(candidate_raw)
        };
        let resolved = fs::canonicalize(&candidate).unwrap_or(candidate);
        if !resolved.starts_with(&root) {
            return Err(WarkamError::PolicyViolation(format!(
                "sandbox working_dir '{}' escapes workspace root '{}'",
                resolved.display(),
                root.display()
            )));
        }
        Ok(resolved)
    }
}

fn truncate_utf8_bytes(input: &str, max_bytes: usize) -> (String, bool) {
    if input.len() <= max_bytes {
        return (input.to_string(), false);
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = input[..end].to_string();
    out.push_str("\n...[truncated at 16 KiB]");
    (out, true)
}

impl SandboxRunner for LocalScopedSandboxRunner {
    fn runner_id(&self) -> &str {
        "local-scoped-sandbox"
    }

    fn status(&self) -> ImplementationStatus {
        ImplementationStatus::Tested
    }

    fn execute_sandboxed(&self, req: &SandboxRequest) -> Result<SandboxOutcome> {
        let start = Instant::now();
        let scoped_dir = self.resolve_scoped_dir(req.working_dir.as_deref())?;

        // Validate optional path argument inside req.args against workspace traversal.
        if let Some(path_arg) = req.args.get("path").and_then(Value::as_str) {
            let _ = self.resolve_scoped_dir(Some(path_arg))?;
        }

        let raw_payload = serde_json::to_string(&req.args)?;
        let (bounded_preview, truncated) =
            truncate_utf8_bytes(&raw_payload, MAX_SANDBOX_OUTPUT_BYTES);

        Ok(SandboxOutcome {
            runner_id: self.runner_id().to_string(),
            succeeded: true,
            output: json!({
                "command_label": req.command_label,
                "capability_id": req.capability_id,
                "working_dir": scoped_dir.display().to_string(),
                "squad_id": req.squad_id,
                "work_unit_id": req.work_unit_id,
                "network_allowed": req.network_allowed,
                "truncated": truncated,
                "preview": bounded_preview,
            }),
            duration_ms: start.elapsed().as_millis() as u64,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivilegedActionRequest {
    pub action: String,
    pub target_device: String,
    pub rationale: String,
    pub human_approved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivilegedActionReceipt {
    pub action: String,
    pub approved: bool,
    pub executed: bool,
    pub risk: RiskLevel,
    pub message: String,
    pub verified_at: String,
}

/// Restricted Privileged Execution Broker (Section 18): agents NEVER receive unrestricted root.
#[derive(Debug, Clone)]
pub struct PrivilegedExecutionBroker {
    pub permission_engine: PermissionEngine,
    allowlist: Vec<String>,
}

impl PrivilegedExecutionBroker {
    pub fn new(permission_engine: PermissionEngine) -> Self {
        Self {
            permission_engine,
            allowlist: vec![
                "android.getprop.model".to_string(),
                "android.dumpsys.battery".to_string(),
                "android.telemetry.thermal".to_string(),
            ],
        }
    }

    pub fn request(
        &self,
        req: &PrivilegedActionRequest,
        granted: &[PermissionScope],
        audit: &AuditLedger,
    ) -> Result<PrivilegedActionReceipt> {
        let lower = req.action.to_lowercase();
        if lower == "root"
            || lower == "su"
            || lower.contains("unrestricted")
            || lower.contains("disable_selinux")
        {
            let _ = audit.record(
                None,
                "privileged-broker",
                &req.action,
                "denied-unrestricted-root",
                json!({"target": req.target_device, "rationale": req.rationale}),
            );
            return Err(WarkamError::PolicyViolation(format!(
                "unrestricted privileged action '{}' is permanently prohibited",
                req.action
            )));
        }

        if !self.allowlist.iter().any(|a| a == &req.action) {
            let _ = audit.record(
                None,
                "privileged-broker",
                &req.action,
                "denied-not-allowlisted",
                json!({"target": req.target_device}),
            );
            return Err(WarkamError::Unauthorized(format!(
                "action '{}' is not in the Privileged Execution Broker allowlist",
                req.action
            )));
        }

        self.permission_engine.enforce(
            granted,
            &PermissionScope::PrivilegedAction(req.action.clone()),
        )?;

        if !req.human_approved {
            let _ = audit.record(
                None,
                "privileged-broker",
                &req.action,
                "awaiting-approval",
                json!({"target": req.target_device}),
            );
            return Err(WarkamError::AwaitingAuthorization(format!(
                "allowlisted privileged action '{}' requires explicit human approval",
                req.action
            )));
        }

        let _ = audit.record(
            None,
            "privileged-broker",
            &req.action,
            "authorized-dry-run",
            json!({"target": req.target_device}),
        );

        Ok(PrivilegedActionReceipt {
            action: req.action.clone(),
            approved: true,
            executed: false,
            risk: RiskLevel::High,
            message:
                "Authorized via broker allowlist; device bridge execution pending Android daemon"
                    .to_string(),
            verified_at: Utc::now().to_rfc3339(),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AndroidCapabilityEvaluation {
    pub mechanism: String,
    pub requires_root: bool,
    pub status: ImplementationStatus,
    pub security_notes: String,
}

pub fn default_android_evaluation() -> Vec<AndroidCapabilityEvaluation> {
    vec![
        AndroidCapabilityEvaluation { mechanism: "ADB".into(), requires_root: false, status: ImplementationStatus::Experimental, security_notes: "Device probe wired via `adb devices`; user-authorized debugging only".into() },
        AndroidCapabilityEvaluation { mechanism: "Android Accessibility APIs".into(), requires_root: false, status: ImplementationStatus::InterfaceOnly, security_notes: "Standard non-rooted semantic UI tier; requires explicit user toggle".into() },
        AndroidCapabilityEvaluation { mechanism: "Android Intents & Native APIs".into(), requires_root: false, status: ImplementationStatus::InterfaceOnly, security_notes: "Preferred non-rooted interaction tier".into() },
        AndroidCapabilityEvaluation { mechanism: "Shizuku".into(), requires_root: false, status: ImplementationStatus::InterfaceOnly, security_notes: "Scoped ADB-level permission bridge for non-rooted devices".into() },
        AndroidCapabilityEvaluation { mechanism: "Termux".into(), requires_root: false, status: ImplementationStatus::InterfaceOnly, security_notes: "Local CLI/sandbox execution environment candidate".into() },
        AndroidCapabilityEvaluation { mechanism: "Rust background service (aarch64-linux-android)".into(), requires_root: false, status: ImplementationStatus::InterfaceOnly, security_notes: "Target installed in rustup; NDK linking not yet configured".into() },
        AndroidCapabilityEvaluation { mechanism: "Magisk".into(), requires_root: true, status: ImplementationStatus::Unimplemented, security_notes: "Optional POCO X4 Pro lab only; must route strictly through Privileged Execution Broker".into() },
        AndroidCapabilityEvaluation { mechanism: "LSPosed".into(), requires_root: true, status: ImplementationStatus::Unimplemented, security_notes: "Optional lab only; strict app-boundary and safety policies apply".into() },
    ]
}

/// Honest interface-only UltraLink distributed intelligence stub (no faked RAM/VRAM pooling).
#[derive(Debug, Clone, Default)]
pub struct DistributedUltraLinkStub;

#[async_trait]
impl UltraLinkContract for DistributedUltraLinkStub {
    fn status(&self) -> ImplementationStatus {
        ImplementationStatus::InterfaceOnly
    }

    async fn discover_peers(&self) -> Result<Vec<DevicePeerDescriptor>> {
        Ok(Vec::new())
    }

    async fn send_encrypted_envelope(&self, target: &DeviceId, _payload: &[u8]) -> Result<String> {
        Err(WarkamError::NotImplemented {
            capability: "ultralink-transport".to_string(),
            reason: format!("UltraLink peer transport to {target} is interface-only in v0.1; no distributed RAM/VRAM sharing assumed"),
        })
    }

    async fn query_remote_knowledge(&self, target: &DeviceId, _query: &str) -> Result<Vec<Value>> {
        Err(WarkamError::NotImplemented {
            capability: "ultralink-remote-knowledge".to_string(),
            reason: format!("remote knowledge query to {target} awaits UltraLink protocol spec"),
        })
    }
}

/// Configurable peer mesh implementing `UltraLinkContract` for authenticated peer dispatch.
#[derive(Debug, Clone, Default)]
pub struct ConfiguredUltraLinkMesh {
    peers: Arc<Mutex<Vec<DevicePeerDescriptor>>>,
    peer_events: Arc<Mutex<HashMap<TaskId, Vec<ExecutionEvent>>>>,
}

impl ConfiguredUltraLinkMesh {
    pub fn new(peers: Vec<DevicePeerDescriptor>) -> Self {
        Self {
            peers: Arc::new(Mutex::new(peers)),
            peer_events: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn push_peer_event(&self, event: ExecutionEvent) -> Result<()> {
        if let Some(task_id) = event.task_id.clone() {
            let mut map = self
                .peer_events
                .lock()
                .map_err(|_| WarkamError::StorageError("UltraLink event buffer poisoned".into()))?;
            map.entry(task_id).or_default().push(event);
        }
        Ok(())
    }
}

#[async_trait]
impl UltraLinkContract for ConfiguredUltraLinkMesh {
    fn status(&self) -> ImplementationStatus {
        ImplementationStatus::Experimental
    }

    async fn discover_peers(&self) -> Result<Vec<DevicePeerDescriptor>> {
        let guard = self
            .peers
            .lock()
            .map_err(|_| WarkamError::StorageError("UltraLink peer registry poisoned".into()))?;
        Ok(guard.clone())
    }

    async fn send_encrypted_envelope(&self, target: &DeviceId, payload: &[u8]) -> Result<String> {
        let peers = self.discover_peers().await?;
        let Some(peer) = peers.iter().find(|p| &p.device_id == target) else {
            return Err(WarkamError::NotFound(format!("ultralink peer {target}")));
        };
        if !peer.authenticated {
            return Err(WarkamError::Unauthorized(format!(
                "ultralink peer {target} is not authenticated"
            )));
        }
        Ok(format!(
            "ultralink://{}/accepted/{}_bytes",
            target.as_str(),
            payload.len()
        ))
    }

    async fn query_remote_knowledge(&self, target: &DeviceId, _query: &str) -> Result<Vec<Value>> {
        let peers = self.discover_peers().await?;
        let Some(peer) = peers.iter().find(|p| &p.device_id == target) else {
            return Err(WarkamError::NotFound(format!("ultralink peer {target}")));
        };
        if !peer.authenticated || !peer.supports_knowledge_host {
            return Err(WarkamError::Unauthorized(format!(
                "ultralink peer {target} does not authorize remote knowledge queries"
            )));
        }
        Ok(Vec::new())
    }

    async fn dispatch_work_envelope(
        &self,
        target: &DeviceId,
        work_unit_id: &WorkUnitId,
        payload: &[u8],
    ) -> Result<String> {
        let receipt = self.send_encrypted_envelope(target, payload).await?;
        Ok(format!("{receipt}:unit={}", work_unit_id.as_str()))
    }

    async fn drain_peer_events(&self, task_id: &TaskId) -> Result<Vec<ExecutionEvent>> {
        let mut map = self
            .peer_events
            .lock()
            .map_err(|_| WarkamError::StorageError("UltraLink event buffer poisoned".into()))?;
        Ok(map.remove(task_id).unwrap_or_default())
    }
}

/// Ecosystem interoperability registry preserving separate app identities & boundaries (Section 36).
pub fn default_ecosystem_apps() -> Vec<EcosystemAppDescriptor> {
    vec![
        EcosystemAppDescriptor {
            app_id: "pocketnpu".into(),
            display_name: "PocketNPU".into(),
            domain: "inference".into(),
            isolated_data_namespace: "adapter:pocketnpu".into(),
            required_policies: vec!["local_inference".into()],
            integration_status: ImplementationStatus::Experimental,
        },
        EcosystemAppDescriptor {
            app_id: "ultralink".into(),
            display_name: "UltraLink".into(),
            domain: "distributed_mesh".into(),
            isolated_data_namespace: "mesh:ultralink".into(),
            required_policies: vec!["device_auth".into(), "encryption".into()],
            integration_status: ImplementationStatus::InterfaceOnly,
        },
        EcosystemAppDescriptor {
            app_id: "medimind".into(),
            display_name: "Medimind".into(),
            domain: "medicine".into(),
            isolated_data_namespace: "app:medimind".into(),
            required_policies: vec!["clinical_safety".into(), "human_oversight".into()],
            integration_status: ImplementationStatus::InterfaceOnly,
        },
        EcosystemAppDescriptor {
            app_id: "alice".into(),
            display_name: "Alice".into(),
            domain: "personal_assistant".into(),
            isolated_data_namespace: "app:alice".into(),
            required_policies: vec!["memory_privacy".into()],
            integration_status: ImplementationStatus::InterfaceOnly,
        },
        EcosystemAppDescriptor {
            app_id: "edurave_ai".into(),
            display_name: "eduRave.ai".into(),
            domain: "education".into(),
            isolated_data_namespace: "app:edurave".into(),
            required_policies: vec!["citation_integrity".into()],
            integration_status: ImplementationStatus::InterfaceOnly,
        },
        EcosystemAppDescriptor {
            app_id: "pptmaker_ai".into(),
            display_name: "PPTmakerAI".into(),
            domain: "presentations".into(),
            isolated_data_namespace: "app:pptmaker".into(),
            required_policies: vec!["artifact_verification".into()],
            integration_status: ImplementationStatus::InterfaceOnly,
        },
        EcosystemAppDescriptor {
            app_id: "indica_anime".into(),
            display_name: "Indica Anime".into(),
            domain: "creative_media".into(),
            isolated_data_namespace: "app:indica".into(),
            required_policies: vec!["synthetic_tagging".into()],
            integration_status: ImplementationStatus::InterfaceOnly,
        },
        EcosystemAppDescriptor {
            app_id: "godseye7".into(),
            display_name: "God'sEye7".into(),
            domain: "defensive_cybersecurity".into(),
            isolated_data_namespace: "app:godseye7".into(),
            required_policies: vec!["authorization_only".into(), "isolation".into()],
            integration_status: ImplementationStatus::InterfaceOnly,
        },
        EcosystemAppDescriptor {
            app_id: "android_launcher".into(),
            display_name: "Android Launcher".into(),
            domain: "mobile_shell".into(),
            isolated_data_namespace: "app:launcher".into(),
            required_policies: vec!["least_privilege".into()],
            integration_status: ImplementationStatus::InterfaceOnly,
        },
        EcosystemAppDescriptor {
            app_id: "rust_os".into(),
            display_name: "Future Rust OS".into(),
            domain: "operating_system".into(),
            isolated_data_namespace: "os:rust".into(),
            required_policies: vec!["protected_kernel".into()],
            integration_status: ImplementationStatus::Unimplemented,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use warkam_security::{EmergencyStop, ProtectedPolicyKernel};

    #[test]
    fn privileged_broker_blocks_root_unlisted_and_unapproved_actions() {
        let dir = std::env::temp_dir().join(format!(
            "warkam_broker_{}",
            warkam_core::TaskId::new().as_str()
        ));
        let audit = AuditLedger::open(dir.join("audit.jsonl")).unwrap();
        let perms = PermissionEngine::new(ProtectedPolicyKernel::default(), EmergencyStop::new());
        let broker = PrivilegedExecutionBroker::new(perms);
        let granted = vec![PermissionScope::PrivilegedAction(
            "android.getprop.model".into(),
        )];

        let root_req = PrivilegedActionRequest {
            action: "su".into(),
            target_device: "lab".into(),
            rationale: "test".into(),
            human_approved: true,
        };
        assert!(matches!(
            broker.request(&root_req, &granted, &audit),
            Err(WarkamError::PolicyViolation(_))
        ));

        let unlisted = PrivilegedActionRequest {
            action: "android.rm_system".into(),
            ..root_req.clone()
        };
        assert!(matches!(
            broker.request(&unlisted, &granted, &audit),
            Err(WarkamError::Unauthorized(_))
        ));

        let unapproved = PrivilegedActionRequest {
            action: "android.getprop.model".into(),
            human_approved: false,
            ..root_req.clone()
        };
        assert!(matches!(
            broker.request(&unapproved, &granted, &audit),
            Err(WarkamError::AwaitingAuthorization(_))
        ));

        let ok_req = PrivilegedActionRequest {
            action: "android.getprop.model".into(),
            human_approved: true,
            ..root_req.clone()
        };
        assert!(matches!(
            broker.request(&ok_req, &granted, &audit),
            Err(WarkamError::AwaitingAuthorization(_))
        ));

        let mut enabled_perms =
            PermissionEngine::new(ProtectedPolicyKernel::default(), EmergencyStop::new());
        enabled_perms.allow_privileged = true;
        let enabled_broker = PrivilegedExecutionBroker::new(enabled_perms);
        assert!(matches!(
            enabled_broker.request(&root_req, &granted, &audit),
            Err(WarkamError::PolicyViolation(_))
        ));
        let receipt = enabled_broker.request(&ok_req, &granted, &audit).unwrap();
        assert!(receipt.approved);
        assert!(!receipt.executed);
        assert_eq!(audit.verify_chain().unwrap(), 4);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scoped_sandbox_blocks_traversal_and_truncates_output() {
        let dir = std::env::temp_dir().join(format!(
            "warkam_sbx_{}",
            warkam_core::TaskId::new().as_str()
        ));
        fs::create_dir_all(&dir).unwrap();
        let runner = LocalScopedSandboxRunner::new(&dir);

        let escape_req = SandboxRequest {
            command_label: "escape".into(),
            capability_id: "fs.read".into(),
            args: json!({}),
            timeout_ms: 1000,
            network_allowed: false,
            squad_id: None,
            work_unit_id: None,
            working_dir: Some("../outside".into()),
        };
        assert!(matches!(
            runner.execute_sandboxed(&escape_req),
            Err(WarkamError::PolicyViolation(_))
        ));

        let huge_payload = "x".repeat(MAX_SANDBOX_OUTPUT_BYTES + 2048);
        let ok_req = SandboxRequest {
            command_label: "bounded".into(),
            capability_id: "fs.read".into(),
            args: json!({ "blob": huge_payload }),
            timeout_ms: 1000,
            network_allowed: false,
            squad_id: None,
            work_unit_id: Some(WorkUnitId::new()),
            working_dir: None,
        };
        let outcome = runner.execute_sandboxed(&ok_req).unwrap();
        assert!(outcome.succeeded);
        assert_eq!(outcome.output["truncated"], Value::Bool(true));

        let mgr = WorkUnitSandboxManager::new(&dir);
        let unit_id = WorkUnitId::new();
        let sbx = mgr.prepare(&unit_id).unwrap();
        assert!(sbx.path.exists());
        mgr.cleanup(&sbx).unwrap();
        assert!(!sbx.path.exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
