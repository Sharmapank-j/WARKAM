//! Extensible interface contracts for subsystems, external engines, storage, and ecosystem apps.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Result;
use crate::events::ExecutionEvent;
use crate::ids::{DeviceId, SquadId, TaskId, WorkUnitId};
use crate::orchestration::ObserverDirective;
use crate::security_types::PermissionScope;
use crate::version::ImplementationStatus;
use std::path::Path;

/// Health snapshot reported by any subsystem or adapter.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubsystemHealth {
    pub name: String,
    pub status: ImplementationStatus,
    pub available: bool,
    pub details: String,
}

/// Typed multimodal artifact envelope shared across tasks, memory, and tools.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModalityKind {
    Text,
    Image,
    Audio,
    Video,
    Document,
    Table,
    Chart,
    Equation,
    Diagram,
    SensorData,
    Code,
    StructuredData,
    AuthorizedAction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultimodalArtifact {
    pub id: String,
    pub modality: ModalityKind,
    pub mime_type: String,
    pub source_ref: String,
    pub sha256_digest: String,
    pub byte_len: usize,
    pub metadata: Value,
    pub preview_text: Option<String>,
}

/// Contract for live event streaming buses (SSE / in-process broadcast).
pub trait EventStreamBus: Send + Sync {
    fn publish(&self, event: ExecutionEvent);
    fn next_sequence(&self) -> u64;
}

/// Trigger emitted by deterministic stream monitors when an anomaly or threshold is crossed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "trigger", rename_all = "snake_case")]
pub enum ObservationTrigger {
    LoopDetected {
        work_unit_id: WorkUnitId,
        signature: String,
        count: u32,
    },
    StallDetected {
        work_unit_id: WorkUnitId,
        elapsed_ms: u64,
    },
    BudgetBurnHigh {
        tokens_spent: u64,
        token_budget: u64,
    },
    LowProductivity {
        yield_per_1k_tokens: f64,
    },
    BranchConflict {
        paths: Vec<String>,
        squad_ids: Vec<SquadId>,
    },
    HardwarePressure {
        free_ram_mb: u64,
        free_vram_mb: Option<u64>,
    },
    OperatorOverride {
        reason: String,
    },
}

/// Contract for streaming observers that consume execution events and emit steering directives.
pub trait StreamObserver: Send + Sync {
    fn observe_event(&mut self, event: &ExecutionEvent) -> Vec<ObservationTrigger>;
    fn evaluate_triggers(
        &mut self,
        task_id: &TaskId,
        triggers: &[ObservationTrigger],
    ) -> Vec<ObserverDirective>;
}

/// Contract for optional vector retrieval adapters (e.g., LanceDB, pgvector).
#[async_trait]
pub trait VectorStoreBackend: Send + Sync {
    fn backend_name(&self) -> &str;
    fn status(&self) -> ImplementationStatus;
    async fn upsert(&self, id: &str, embedding: &[f32], metadata: Value) -> Result<()>;
    async fn query(&self, embedding: &[f32], top_k: usize) -> Result<Vec<(String, f32)>>;
    async fn remove_document(&self, _id: &str) -> Result<()> {
        Ok(())
    }
    async fn clear(&self) -> Result<()> {
        Ok(())
    }
}

/// Contract for optional full-text retrieval adapters (e.g., Tantivy).
#[async_trait]
pub trait FullTextStoreBackend: Send + Sync {
    fn backend_name(&self) -> &str;
    fn status(&self) -> ImplementationStatus;
    async fn index_document(&self, id: &str, text: &str) -> Result<()>;
    async fn search(&self, query: &str, top_k: usize) -> Result<Vec<(String, f32)>>;
    async fn remove_document(&self, _id: &str) -> Result<()> {
        Ok(())
    }
    async fn clear(&self) -> Result<()> {
        Ok(())
    }
}

/// Optional integration contract for UltraLink distributed device mesh (Section 20 & 36).
#[async_trait]
pub trait UltraLinkContract: Send + Sync {
    fn status(&self) -> ImplementationStatus;
    async fn discover_peers(&self) -> Result<Vec<DevicePeerDescriptor>>;
    async fn send_encrypted_envelope(&self, target: &DeviceId, payload: &[u8]) -> Result<String>;
    async fn query_remote_knowledge(&self, target: &DeviceId, query: &str) -> Result<Vec<Value>>;

    async fn dispatch_work_envelope(
        &self,
        target: &DeviceId,
        _work_unit_id: &WorkUnitId,
        payload: &[u8],
    ) -> Result<String> {
        self.send_encrypted_envelope(target, payload).await
    }

    async fn drain_peer_events(&self, _task_id: &TaskId) -> Result<Vec<ExecutionEvent>> {
        Ok(Vec::new())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DevicePeerDescriptor {
    pub device_id: DeviceId,
    pub display_name: String,
    pub os_family: String,
    pub authenticated: bool,
    pub available_ram_mb: u64,
    pub available_vram_mb: Option<u64>,
    pub supports_inference: bool,
    pub supports_knowledge_host: bool,
}

/// Ecosystem interoperability contract (Section 36): Medimind, Alice, eduRave.ai,
/// PPTmakerAI, Indica Anime, God'sEye7, Android launcher, future Rust OS.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EcosystemAppDescriptor {
    pub app_id: String,
    pub display_name: String,
    pub domain: String,
    pub isolated_data_namespace: String,
    pub required_policies: Vec<String>,
    pub integration_status: ImplementationStatus,
}

/// PocketNPU native inference integration contract (Section 14).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PocketNpuAuditStatus {
    pub public_repo_verified: bool,
    pub gguf_support_verified: bool,
    pub android_support_verified: bool,
    pub cpu_backend_verified: bool,
    pub gpu_backend_verified: bool,
    pub npu_backend_verified: bool,
    pub streaming_verified: bool,
    pub embedding_verified: bool,
    pub license_verified: bool,
    pub notes: String,
}

/// Definition Seam: swappable tool provider contract (Provider/Consumer decouple).
pub trait ToolProvider: Send + Sync {
    fn provider_id(&self) -> &str;
    fn status(&self) -> ImplementationStatus;
    fn provided_capabilities(&self) -> Vec<String>;
    fn execute_tool(
        &self,
        capability_id: &str,
        args: &Value,
        workspace_root: &Path,
        granted: &[PermissionScope],
    ) -> Result<Value>;
}

/// Definition Seam: isolated sandbox runner contract (for WASM/WASI, OS sandboxes, worktrees).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxRequest {
    pub command_label: String,
    pub capability_id: String,
    pub args: Value,
    pub timeout_ms: u64,
    pub network_allowed: bool,
    #[serde(default)]
    pub squad_id: Option<SquadId>,
    #[serde(default)]
    pub work_unit_id: Option<WorkUnitId>,
    #[serde(default)]
    pub working_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxOutcome {
    pub runner_id: String,
    pub succeeded: bool,
    pub output: Value,
    pub duration_ms: u64,
}

pub trait SandboxRunner: Send + Sync {
    fn runner_id(&self) -> &str;
    fn status(&self) -> ImplementationStatus;
    fn execute_sandboxed(&self, req: &SandboxRequest) -> Result<SandboxOutcome>;
}

/// Definition Seam: host/device environment adapter discovery contract.
pub trait EnvironmentAdapter: Send + Sync {
    fn adapter_id(&self) -> &str;
    fn platform_family(&self) -> &str;
    fn status(&self) -> ImplementationStatus;
    fn is_available(&self) -> bool;
}

/// Definition Seam: pluggable domain-specific verifier policy contract.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationVerdict {
    pub policy_name: String,
    pub passed: bool,
    pub reason: String,
}

pub trait VerifierPolicy: Send + Sync {
    fn policy_name(&self) -> &str;
    fn domain(&self) -> &str;
    fn verify_claim(
        &self,
        objective: &str,
        output: &str,
        evidence_count: usize,
    ) -> VerificationVerdict;
}

/// Typed lifecycle hook contexts and deterministic Allow/Modify/Deny decision.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "decision", content = "detail", rename_all = "snake_case")]
pub enum HookDecision {
    Allow,
    ModifyArgs(Value),
    Deny(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreToolHookContext {
    pub task_id: TaskId,
    pub capability_id: String,
    pub args: Value,
    pub workspace_root: String,
    #[serde(default)]
    pub squad_id: Option<SquadId>,
    #[serde(default)]
    pub work_unit_id: Option<WorkUnitId>,
    #[serde(default)]
    pub working_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostToolHookContext {
    pub task_id: TaskId,
    pub capability_id: String,
    pub output: Value,
    pub evidence_digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreModelHookContext {
    pub task_id: TaskId,
    pub provider_hint: Option<String>,
    pub prompt: String,
    pub offline_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostVerifyHookContext {
    pub task_id: TaskId,
    pub objective: String,
    pub completion_status: String,
    pub verified: bool,
}

/// Definition Seam: deterministic lifecycle hook contract (`PreTool`, `PostTool`, `PreModel`, `PostVerify`).
/// Hooks may inspect, redact, or deny operations, but can never widen permissions or disable security gates.
pub trait LifecycleHook: Send + Sync {
    fn hook_id(&self) -> &str;

    fn pre_tool(&self, _ctx: &PreToolHookContext) -> HookDecision {
        HookDecision::Allow
    }

    fn post_tool(&self, _ctx: &mut PostToolHookContext) -> Result<()> {
        Ok(())
    }

    fn pre_model(&self, _ctx: &mut PreModelHookContext) -> HookDecision {
        HookDecision::Allow
    }

    fn post_verify(&self, _ctx: &PostVerifyHookContext) -> Result<()> {
        Ok(())
    }
}
