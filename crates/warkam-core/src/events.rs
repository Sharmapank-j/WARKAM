//! Structured, versioned execution event sourcing model.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Result;
use crate::ids::{AgentId, EventId, SquadId, TaskId, WorkUnitId};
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
    WorkDivided,
    SquadCreated,
    WorkUnitAssigned,
    WorkUnitCompleted,
    WorkUnitFailed,
    WorkerProgress,
    ArtifactProduced,
    BranchConflictDetected,
    ProductivitySampled,
    ObserverDirectiveIssued,
    MasterDirectiveApplied,
    MasterDirectiveRejected,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionEvent {
    pub schema_version: u32,
    pub id: EventId,
    pub task_id: Option<TaskId>,
    #[serde(default)]
    pub squad_id: Option<SquadId>,
    #[serde(default)]
    pub work_unit_id: Option<WorkUnitId>,
    #[serde(default)]
    pub agent_id: Option<AgentId>,
    #[serde(default)]
    pub parent_event_id: Option<EventId>,
    #[serde(default)]
    pub sequence: u64,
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
            squad_id: None,
            work_unit_id: None,
            agent_id: None,
            parent_event_id: None,
            sequence: 0,
            timestamp: Utc::now(),
            severity,
            kind,
            source_subsystem: source_subsystem.into(),
            message: message.into(),
            payload,
        }
    }

    pub fn with_typed_payload<T: Serialize>(mut self, payload: &T) -> Result<Self> {
        self.payload = serde_json::to_value(payload)?;
        Ok(self)
    }

    pub fn with_correlation(
        mut self,
        squad_id: Option<SquadId>,
        work_unit_id: Option<WorkUnitId>,
        agent_id: Option<AgentId>,
        parent_event_id: Option<EventId>,
    ) -> Self {
        self.squad_id = squad_id;
        self.work_unit_id = work_unit_id;
        self.agent_id = agent_id;
        self.parent_event_id = parent_event_id;
        self
    }

    pub fn with_sequence(mut self, sequence: u64) -> Self {
        self.sequence = sequence;
        self
    }
}
