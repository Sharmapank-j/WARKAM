//! Universal Task Contract (Section 32) and related execution, grading, reasoning, and completion types.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::config::{OperatingMode, ResourceProfile, TaskBudget};
use crate::ids::{
    AgentId, CapabilityId, CheckpointId, DirectiveId, EvidenceId, ExperienceId, KnowledgeNodeId,
    ObserverId, ProposalId, SessionId, SquadId, TaskId, WorkUnitId,
};
use crate::security_types::{DomainPolicyKind, EpistemicStatus, PermissionScope, RiskLevel};
use crate::version::TASK_CONTRACT_SCHEMA_VERSION;

/// Scalable divided-team execution tier selected by task complexity and hardware headroom.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum TeamTier {
    #[default]
    SmallGroup,
    BigGroup,
    HugeTeam,
}

impl std::fmt::Display for TeamTier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SmallGroup => f.write_str("small_group"),
            Self::BigGroup => f.write_str("big_group"),
            Self::HugeTeam => f.write_str("huge_team"),
        }
    }
}

/// Role inside a divided multi-agent hierarchy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentRole {
    Master,
    SquadLead,
    #[default]
    Worker,
    ChiefObserver,
}

/// Specification for a squad partitioning work units with a shared KV-cache system prefix.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SquadSpec {
    pub id: SquadId,
    pub name: String,
    #[serde(default)]
    pub lead_agent_id: Option<AgentId>,
    #[serde(default)]
    pub worker_agent_ids: Vec<AgentId>,
    #[serde(default)]
    pub work_unit_ids: Vec<WorkUnitId>,
    #[serde(default)]
    pub system_prefix: String,
    #[serde(default)]
    pub token_budget: u64,
    #[serde(default)]
    pub tokens_spent: u64,
}

/// Durable audit record of an Observer -> Master directive and its application outcome.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirectiveRecord {
    pub id: DirectiveId,
    pub issued_at: DateTime<Utc>,
    #[serde(default)]
    pub applied: bool,
    pub directive_kind: String,
    #[serde(default)]
    pub target_squad_id: Option<SquadId>,
    #[serde(default)]
    pub target_work_unit_id: Option<WorkUnitId>,
    pub rationale: String,
    #[serde(default)]
    pub graph_revision: u32,
}

/// Current execution state of a task inside the Durable Execution Engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Pending,
    Initializing,
    Compiling,
    Executing,
    Observing,
    Verifying,
    AwaitingAuthorization,
    Paused,
    Recovering,
    VerifiedComplete,
    PartiallyComplete,
    Failed,
    Blocked,
    Unverified,
    Cancelled,
}

impl std::fmt::Display for TaskStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Pending => "pending",
            Self::Initializing => "initializing",
            Self::Compiling => "compiling",
            Self::Executing => "executing",
            Self::Observing => "observing",
            Self::Verifying => "verifying",
            Self::AwaitingAuthorization => "awaiting_authorization",
            Self::Paused => "paused",
            Self::Recovering => "recovering",
            Self::VerifiedComplete => "verified_complete",
            Self::PartiallyComplete => "partially_complete",
            Self::Failed => "failed",
            Self::Blocked => "blocked",
            Self::Unverified => "unverified",
            Self::Cancelled => "cancelled",
        };
        f.write_str(s)
    }
}

/// Proof-of-Completion outcome classification (Section 25).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompletionStatus {
    VerifiedComplete,
    PartiallyComplete,
    Failed,
    Blocked,
    AwaitingAuthorization,
    Unverified,
}

/// The 14 reasoning strategies orchestrated by the Intelligent Reasoning Router (Section 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasoningStrategy {
    DeductiveInductiveAbductive,
    CausalMechanistic,
    ProbabilisticMathematical,
    SymbolicProgrammatic,
    TemporalSpatial,
    FirstPrinciples,
    Analogical,
    Counterfactual,
    DivergentConvergent,
    GraphBased,
    ConstraintBased,
    Simulation,
    CriticalEvaluation,
    MetacognitiveSelection,
}

/// The 7 configurable observer grading dimensions (Section 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GradingDimension {
    Correctness,
    ObjectiveAlignment,
    Completeness,
    EvidenceReliability,
    WorkflowIntegrity,
    AdditionalValue,
    ResourceEfficiency,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradingWeight {
    pub dimension: GradingDimension,
    pub weight: f64,
    pub min_threshold: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DimensionScore {
    pub dimension: GradingDimension,
    pub score: f64,
    pub rationale: String,
    pub evidence_ids: Vec<EvidenceId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradingReport {
    pub observer_id: ObserverId,
    pub evaluated_at: DateTime<Utc>,
    pub scores: Vec<DimensionScore>,
    pub aggregate_score: f64,
    pub safety_gate_passed: bool,
    pub verification_gate_passed: bool,
    pub effective_pass: bool,
    pub notes: Vec<String>,
}

/// Observer operating depth selected elastically by task complexity and hardware pressure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObserverDepth {
    DeterministicLight,
    Standard,
    Hierarchical,
    DeepIndependent,
}

fn default_directive_cooldown_ms() -> u64 {
    2_000
}

fn default_stall_timeout_ms() -> u64 {
    15_000
}

fn default_loop_error_threshold() -> u32 {
    3
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObserverConfig {
    pub observer_id: ObserverId,
    pub depth: ObserverDepth,
    pub grading_weights: Vec<GradingWeight>,
    pub mandatory_safety_gate: bool,
    pub mandatory_verification_gate: bool,
    pub max_stagnation_steps: u32,
    pub enable_independent_meta_check: bool,
    #[serde(default = "default_directive_cooldown_ms")]
    pub directive_cooldown_ms: u64,
    #[serde(default = "default_stall_timeout_ms")]
    pub stall_timeout_ms: u64,
    #[serde(default = "default_loop_error_threshold")]
    pub loop_error_threshold: u32,
}

impl ObserverConfig {
    pub fn default_for_risk(risk: RiskLevel) -> Self {
        let depth = match risk {
            RiskLevel::Low => ObserverDepth::DeterministicLight,
            RiskLevel::Medium => ObserverDepth::Standard,
            RiskLevel::High | RiskLevel::Critical => ObserverDepth::DeepIndependent,
        };
        let weights = vec![
            GradingWeight {
                dimension: GradingDimension::Correctness,
                weight: 0.25,
                min_threshold: 0.7,
            },
            GradingWeight {
                dimension: GradingDimension::ObjectiveAlignment,
                weight: 0.20,
                min_threshold: 0.7,
            },
            GradingWeight {
                dimension: GradingDimension::Completeness,
                weight: 0.15,
                min_threshold: 0.6,
            },
            GradingWeight {
                dimension: GradingDimension::EvidenceReliability,
                weight: 0.15,
                min_threshold: 0.6,
            },
            GradingWeight {
                dimension: GradingDimension::WorkflowIntegrity,
                weight: 0.10,
                min_threshold: 0.6,
            },
            GradingWeight {
                dimension: GradingDimension::AdditionalValue,
                weight: 0.05,
                min_threshold: 0.0,
            },
            GradingWeight {
                dimension: GradingDimension::ResourceEfficiency,
                weight: 0.10,
                min_threshold: 0.4,
            },
        ];
        Self {
            observer_id: ObserverId::new(),
            depth,
            grading_weights: weights,
            mandatory_safety_gate: true,
            mandatory_verification_gate: true,
            max_stagnation_steps: 3,
            enable_independent_meta_check: risk >= RiskLevel::Medium,
            directive_cooldown_ms: default_directive_cooldown_ms(),
            stall_timeout_ms: default_stall_timeout_ms(),
            loop_error_threshold: default_loop_error_threshold(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Requirement {
    pub id: String,
    pub description: String,
    pub explicit: bool,
    pub satisfied: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcceptanceCriterion {
    pub id: String,
    pub description: String,
    pub verification_method: String,
    pub verified: bool,
    pub evidence_id: Option<EvidenceId>,
}

/// How an agent's role is synthesized dynamically (Section 6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoleSynthesisKind {
    SingleSpecialist,
    TwoInOne,
    NInOne,
    ParallelCollaboration,
    DynamicSwitch,
    CrossDisciplinaryFusion,
    EmergentSpecialization,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentLifecycleState {
    Active,
    Suspended,
    Merged,
    Replaced,
    Retired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSpec {
    pub id: AgentId,
    pub role_name: String,
    pub disciplines: Vec<String>,
    pub synthesis_kind: RoleSynthesisKind,
    pub reasoning_strategies: Vec<ReasoningStrategy>,
    pub assigned_capabilities: Vec<CapabilityId>,
    pub state: AgentLifecycleState,
    pub fused_from: Vec<AgentId>,
    #[serde(default)]
    pub role: AgentRole,
    #[serde(default)]
    pub squad_id: Option<SquadId>,
    #[serde(default)]
    pub parent_agent_id: Option<AgentId>,
    #[serde(default)]
    pub allowed_tools: Vec<String>,
    #[serde(default)]
    pub scoped_paths: Vec<String>,
    #[serde(default)]
    pub token_budget: u64,
    #[serde(default)]
    pub tokens_spent: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceRecord {
    pub id: EvidenceId,
    pub source: String,
    pub summary: String,
    pub sha256_digest: String,
    pub epistemic_status: EpistemicStatus,
    pub recorded_at: DateTime<Utc>,
    pub source_artifact_ref: Option<String>,
}

impl EvidenceRecord {
    pub fn from_content(
        source: impl Into<String>,
        summary: impl Into<String>,
        raw_content: &[u8],
        epistemic_status: EpistemicStatus,
        source_artifact_ref: Option<String>,
    ) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(raw_content);
        let digest = hex::encode(hasher.finalize());
        Self {
            id: EvidenceId::new(),
            source: source.into(),
            summary: summary.into(),
            sha256_digest: digest,
            epistemic_status,
            recorded_at: Utc::now(),
            source_artifact_ref,
        }
    }
}

/// Hardware snapshot stored on the task contract and emitted with resource events.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceSnapshot {
    pub captured_at: DateTime<Utc>,
    pub cpu_cores_logical: usize,
    pub cpu_usage_pct: Option<f32>,
    pub total_ram_mb: u64,
    pub free_ram_mb: u64,
    pub gpu_name: Option<String>,
    pub total_vram_mb: Option<u64>,
    pub free_vram_mb: Option<u64>,
    pub npu_detected: bool,
    pub npu_details: Option<String>,
    pub disk_free_mb: Option<u64>,
    pub battery_pct: Option<f32>,
    pub temperature_c: Option<f32>,
    pub thermal_throttling: bool,
    pub network_available: bool,
    pub profile: ResourceProfile,
    pub telemetry_source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeStatus {
    Pending,
    Ready,
    Running,
    Succeeded,
    Failed,
    Skipped,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionNode {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub depends_on: Vec<String>,
    pub capability_id: Option<String>,
    pub assigned_agent: Option<AgentId>,
    pub status: NodeStatus,
    pub attempts: u32,
    pub idempotency_key: String,
    pub output_summary: Option<String>,
    pub error: Option<String>,
    #[serde(default)]
    pub squad_id: Option<SquadId>,
    #[serde(default)]
    pub work_unit_id: Option<WorkUnitId>,
    #[serde(default)]
    pub allowed_tools: Vec<String>,
    #[serde(default)]
    pub scoped_paths: Vec<String>,
    #[serde(default)]
    pub token_budget: u64,
    #[serde(default)]
    pub tokens_spent: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExecutionGraph {
    pub revision: u32,
    pub nodes: Vec<ExecutionNode>,
    #[serde(default)]
    pub team_tier: Option<TeamTier>,
    #[serde(default)]
    pub squads: Vec<SquadSpec>,
    #[serde(default)]
    pub directives: Vec<DirectiveRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskInferenceConfig {
    pub mode: OperatingMode,
    pub require_local_only: bool,
    pub require_privacy: bool,
    pub preferred_provider: Option<String>,
    pub selected_provider: Option<String>,
    pub selected_model: Option<String>,
    /// Display names of guides included in the successful synthesis request.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub applied_skills: Vec<String>,
    pub estimated_cost_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskEnvironmentConfig {
    pub os_family: String,
    pub interaction_tier: String,
    pub workspace_root: String,
    pub isolated_execution: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckpointRef {
    pub id: CheckpointId,
    pub label: String,
    pub created_at: DateTime<Utc>,
    pub state_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofOfCompletion {
    pub task_id: TaskId,
    pub status: CompletionStatus,
    pub criteria_total: usize,
    pub criteria_verified: usize,
    pub safety_gate_passed: bool,
    pub verification_gate_passed: bool,
    pub evidence_ids: Vec<EvidenceId>,
    pub attestation_sha256: String,
    pub summary: String,
    pub attested_at: DateTime<Utc>,
}

/// The Universal Task Contract (Section 32): typed, versioned, and shared across all engines.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UniversalTaskContract {
    pub schema_version: u32,
    pub id: TaskId,
    pub parent_task_id: Option<TaskId>,
    pub session_id: SessionId,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub objective: String,
    pub requirements: Vec<Requirement>,
    pub constraints: Vec<String>,
    pub acceptance_criteria: Vec<AcceptanceCriterion>,
    pub observer_config: ObserverConfig,
    pub grading_reports: Vec<GradingReport>,
    pub agents: Vec<AgentSpec>,
    pub relevant_disciplines: Vec<String>,
    pub reasoning_strategies: Vec<ReasoningStrategy>,
    pub required_capabilities: Vec<String>,
    pub missing_capabilities: Vec<String>,
    pub inference_config: TaskInferenceConfig,
    pub environment_config: TaskEnvironmentConfig,
    pub knowledge_references: Vec<KnowledgeNodeId>,
    pub evidence_references: Vec<EvidenceRecord>,
    pub resource_availability: Option<ResourceSnapshot>,
    pub execution_graph: ExecutionGraph,
    pub permissions: Vec<PermissionScope>,
    pub budget: TaskBudget,
    pub risk_classification: RiskLevel,
    pub domain_policy: DomainPolicyKind,
    pub verification_requirements: Vec<String>,
    pub checkpoints: Vec<CheckpointRef>,
    pub current_state: TaskStatus,
    pub verified_result: Option<ProofOfCompletion>,
    pub output_summary: Option<String>,
    pub blockers: Vec<String>,
    pub validated_experience: Vec<ExperienceId>,
    pub candidate_improvements: Vec<ProposalId>,
    pub compiler_revision: u32,
    #[serde(default)]
    pub team_tier: Option<TeamTier>,
    #[serde(default)]
    pub squads: Vec<SquadSpec>,
    #[serde(default)]
    pub directive_history: Vec<DirectiveRecord>,
    #[serde(default)]
    pub total_tokens_spent: u64,
}

impl UniversalTaskContract {
    pub fn new(
        objective: impl Into<String>,
        session_id: SessionId,
        mode: OperatingMode,
        workspace_root: impl Into<String>,
        permissions: Vec<PermissionScope>,
        budget: TaskBudget,
    ) -> Self {
        let now = Utc::now();
        let risk = RiskLevel::Low;
        Self {
            schema_version: TASK_CONTRACT_SCHEMA_VERSION,
            id: TaskId::new(),
            parent_task_id: None,
            session_id,
            created_at: now,
            updated_at: now,
            objective: objective.into(),
            requirements: Vec::new(),
            constraints: Vec::new(),
            acceptance_criteria: Vec::new(),
            observer_config: ObserverConfig::default_for_risk(risk),
            grading_reports: Vec::new(),
            agents: Vec::new(),
            relevant_disciplines: Vec::new(),
            reasoning_strategies: Vec::new(),
            required_capabilities: Vec::new(),
            missing_capabilities: Vec::new(),
            inference_config: TaskInferenceConfig {
                mode,
                require_local_only: mode == OperatingMode::Offline,
                require_privacy: false,
                preferred_provider: None,
                selected_provider: None,
                selected_model: None,
                applied_skills: Vec::new(),
                estimated_cost_usd: 0.0,
            },
            environment_config: TaskEnvironmentConfig {
                os_family: std::env::consts::OS.to_string(),
                interaction_tier: "native_api".to_string(),
                workspace_root: workspace_root.into(),
                isolated_execution: true,
            },
            knowledge_references: Vec::new(),
            evidence_references: Vec::new(),
            resource_availability: None,
            execution_graph: ExecutionGraph::default(),
            permissions,
            budget,
            risk_classification: risk,
            domain_policy: DomainPolicyKind::General,
            verification_requirements: Vec::new(),
            checkpoints: Vec::new(),
            current_state: TaskStatus::Pending,
            verified_result: None,
            output_summary: None,
            blockers: Vec::new(),
            validated_experience: Vec::new(),
            candidate_improvements: Vec::new(),
            compiler_revision: 0,
            team_tier: None,
            squads: Vec::new(),
            directive_history: Vec::new(),
            total_tokens_spent: 0,
        }
    }

    pub fn touch(&mut self) {
        self.updated_at = Utc::now();
    }

    pub fn compute_state_digest(&self) -> String {
        let serialized = serde_json::to_vec(self).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(&serialized);
        hex::encode(hasher.finalize())
    }
}
