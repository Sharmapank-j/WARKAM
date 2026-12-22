//! Universal Capability Graph (13) and 10-stage Capability Acquisition Engine (14).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use warkam_core::{
    ImplementationStatus, PermissionScope, Result, RiskLevel, CAPABILITY_MANIFEST_SCHEMA_VERSION,
};

/// Typed, versioned manifest required for every capability (Section 15).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilityManifest {
    pub schema_version: u32,
    pub id: String,
    pub version: String,
    pub display_name: String,
    pub description: String,
    pub input_schema: Value,
    pub output_schema: Value,
    pub dependencies: Vec<String>,
    pub supported_platforms: Vec<String>,
    pub required_permissions: Vec<PermissionScope>,
    pub preconditions: Vec<String>,
    pub postconditions: Vec<String>,
    pub min_ram_mb: u64,
    pub risk_level: RiskLevel,
    pub success_count: u64,
    pub failure_count: u64,
    pub validators: Vec<String>,
    pub provenance: String,
    pub recovery_mechanism: String,
    pub status: ImplementationStatus,
}

impl CapabilityManifest {
    pub fn reliability_rate(&self) -> f64 {
        let total = self.success_count + self.failure_count;
        if total == 0 {
            1.0
        } else {
            self.success_count as f64 / total as f64
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CapabilityGraph {
    manifests: Vec<CapabilityManifest>,
}

impl CapabilityGraph {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers the built-in sandboxed WARKAM v0.1 native capabilities.
    pub fn with_builtins() -> Self {
        let mut graph = Self::new();
        let all_os = vec![
            "windows".to_string(),
            "linux".to_string(),
            "macos".to_string(),
        ];
        let builtins = vec![
            (
                "fs.list",
                "List directory contents inside isolated workspace",
                RiskLevel::Low,
                "read-only retry",
            ),
            (
                "fs.read",
                "Read UTF-8 file inside isolated workspace",
                RiskLevel::Low,
                "read-only retry",
            ),
            (
                "fs.write",
                "Write UTF-8 file inside isolated workspace",
                RiskLevel::Medium,
                "checkpoint rollback",
            ),
            (
                "fs.delete",
                "Delete file inside isolated workspace",
                RiskLevel::High,
                "checkpoint restore",
            ),
            (
                "compute.sha256",
                "Compute SHA-256 digest of text payload",
                RiskLevel::Low,
                "idempotent rerun",
            ),
            (
                "compute.eval_math",
                "Evaluate deterministic arithmetic expression",
                RiskLevel::Low,
                "idempotent rerun",
            ),
            (
                "json.inspect",
                "Inspect JSON structure and extract top-level keys",
                RiskLevel::Low,
                "idempotent rerun",
            ),
            (
                "text.analyze",
                "Extract word/line/numeric statistics deterministically",
                RiskLevel::Low,
                "idempotent rerun",
            ),
            (
                "env.probe_os",
                "Inspect local OS/arch/runtime facts",
                RiskLevel::Low,
                "idempotent rerun",
            ),
            (
                "sim.flaky_probe",
                "Controlled fail-once recovery test probe",
                RiskLevel::Low,
                "bounded retry succeeds on attempt 2",
            ),
        ];
        for (id, desc, risk, rec) in builtins {
            graph.register(CapabilityManifest {
                schema_version: CAPABILITY_MANIFEST_SCHEMA_VERSION,
                id: id.to_string(),
                version: "0.1.0".to_string(),
                display_name: id.to_string(),
                description: desc.to_string(),
                input_schema: serde_json::json!({"type": "object"}),
                output_schema: serde_json::json!({"type": "object"}),
                dependencies: vec![],
                supported_platforms: all_os.clone(),
                required_permissions: vec![],
                preconditions: vec!["permission scope verified".to_string()],
                postconditions: vec!["output evidence recorded".to_string()],
                min_ram_mb: 16,
                risk_level: risk,
                success_count: 0,
                failure_count: 0,
                validators: vec!["postcondition_check".to_string()],
                provenance: "warkam-core-builtin".to_string(),
                recovery_mechanism: rec.to_string(),
                status: ImplementationStatus::Tested,
            });
        }
        graph
    }

    pub fn register(&mut self, manifest: CapabilityManifest) {
        self.manifests.retain(|m| m.id != manifest.id);
        self.manifests.push(manifest);
    }

    pub fn list(&self) -> &[CapabilityManifest] {
        &self.manifests
    }

    pub fn get(&self, id: &str) -> Option<&CapabilityManifest> {
        self.manifests.iter().find(|m| m.id == id)
    }

    pub fn find_gaps(&self, required: &[String]) -> Vec<String> {
        required
            .iter()
            .filter(|id| self.get(id).is_none())
            .cloned()
            .collect()
    }

    pub fn record_outcome(&mut self, id: &str, ok: bool) {
        if let Some(m) = self.manifests.iter_mut().find(|m| m.id == id) {
            if ok {
                m.success_count += 1;
            } else {
                m.failure_count += 1;
            }
        }
    }
}

/// 10-stage Dynamic Capability Acquisition lifecycle (Section 15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcquisitionStage {
    GapDetected,
    SolutionDiscovered,
    CompatibilityEvaluated,
    AcquiredOrDeveloped,
    IsolatedTestPassed,
    SecurityValidated,
    Registered,
    SupervisedExecution,
    ResultVerified,
    PreservedForReuse,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcquisitionRecord {
    pub capability_id: String,
    pub stage: AcquisitionStage,
    pub license: Option<String>,
    pub notes: Vec<String>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default)]
pub struct CapabilityAcquisitionEngine {
    pub records: Vec<AcquisitionRecord>,
}

impl CapabilityAcquisitionEngine {
    pub fn start_gap(
        &mut self,
        capability_id: impl Into<String>,
        reason: impl Into<String>,
    ) -> AcquisitionRecord {
        let rec = AcquisitionRecord {
            capability_id: capability_id.into(),
            stage: AcquisitionStage::GapDetected,
            license: None,
            notes: vec![reason.into()],
            updated_at: Utc::now(),
        };
        self.records.push(rec.clone());
        rec
    }

    pub fn advance(
        &mut self,
        capability_id: &str,
        stage: AcquisitionStage,
        note: impl Into<String>,
    ) -> Result<()> {
        if let Some(rec) = self
            .records
            .iter_mut()
            .find(|r| r.capability_id == capability_id)
        {
            rec.stage = stage;
            rec.notes.push(note.into());
            rec.updated_at = Utc::now();
        }
        Ok(())
    }
}
