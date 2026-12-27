//! Universal Environment Engine, Privileged Execution Broker, Android evaluation, and UltraLink stub.

use async_trait::async_trait;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::process::Command;
use std::time::Duration;
use warkam_core::{
    run_command_with_timeout, DeviceId, DevicePeerDescriptor, EcosystemAppDescriptor,
    ImplementationStatus, PermissionScope, Result, RiskLevel, UltraLinkContract, WarkamError,
};
use warkam_security::{AuditLedger, PermissionEngine};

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

        // Even with human_approved=true, default PermissionEngine (allow_privileged=false) holds for explicit broker opt-in.
        let ok_req = PrivilegedActionRequest {
            action: "android.getprop.model".into(),
            human_approved: true,
            ..root_req.clone()
        };
        assert!(matches!(
            broker.request(&ok_req, &granted, &audit),
            Err(WarkamError::AwaitingAuthorization(_))
        ));

        // When broker explicitly enables allow_privileged=true, allowlisted + approved yields a dry-run receipt,
        // while unrestricted `su` remains unconditionally denied.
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
}
