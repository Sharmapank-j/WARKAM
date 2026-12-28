//! Structured, versioned execution event sourcing model.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ids::{EventId, TaskId};
use crate::version::EVENT_SCHEMA_VERSION;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventSeverity {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    TaskInitialized,
    TaskStateChanged,
    ObserverCreated,
    ObserverGraded,
    ObserverIntervention,
    MetaObserverEvaluated,
    HarnessCompiled,
    HarnessRecompiled,
    AgentCreated,
    AgentFused,
    AgentSuspended,
    AgentReplaced,
    AgentRetired,
    ReasoningSelected,
    ResourceInspected,
    ElasticAdaptationApplied,
    KnowledgeRetrieved,
    KnowledgeCompressed,
    KnowledgeIntegrityChecked,
    ContextVirtualized,
    InferenceRouted,
    InferenceCompleted,
    CapabilityGapDetected,
    CapabilityRegistered,
    ToolInvoked,
    ToolCompleted,
    ToolFailed,
    HookExecuted,
    HookRejected,
    PipelineExecuted,
    SecurityAllowed,
    SecurityDenied,
    ApprovalRequested,
    ApprovalGranted,
    CheckpointCreated,
    RollbackExecuted,
    VerificationCompleted,
    ProofIssued,
    ExperienceRecorded,
    ExperienceReused,
    SkillPromoted,
    EvolutionProposed,
    EvolutionBlocked,
    EmergencyStopTriggered,
    WorkUnitAssigned,
    WorkUnitCompleted,
    WorkUnitFailed,
    ObserverDirectiveIssued,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionEvent {
    pub schema_version: u32,
    pub id: EventId,
    pub task_id: Option<TaskId>,
    pub timestamp: DateTime<Utc>,
    pub severity: EventSeverity,
    pub kind: EventKind,
    pub source_subsystem: String,
    pub message: String,
    pub payload: Value,
}

impl ExecutionEvent {
    pub fn new(
        task_id: Option<TaskId>,
        severity: EventSeverity,
        kind: EventKind,
        source_subsystem: impl Into<String>,
        message: impl Into<String>,
        payload: Value,
    ) -> Self {
        Self {
            schema_version: EVENT_SCHEMA_VERSION,
            id: EventId::new(),
            task_id,
            timestamp: Utc::now(),
            severity,
            kind,
            source_subsystem: source_subsystem.into(),
            message: message.into(),
            payload,
        }
    }
}
