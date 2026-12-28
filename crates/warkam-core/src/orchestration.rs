//! Multi-agent orchestration telemetry and Observer -> Master steering directives.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::ids::{SquadId, TaskId, WorkUnitId};
use crate::task::AgentRole;

/// Live productivity and efficiency telemetry sampled during divided-team execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductivitySnapshot {
    pub task_id: TaskId,
    pub sampled_at: DateTime<Utc>,
    #[serde(default)]
    pub active_workers: usize,
    #[serde(default)]
    pub completed_units: usize,
    #[serde(default)]
    pub failed_units: usize,
    #[serde(default)]
    pub total_units: usize,
    #[serde(default)]
    pub tokens_spent: u64,
    #[serde(default)]
    pub verified_artifacts: usize,
    #[serde(default)]
    pub yield_per_1k_tokens: f64,
    #[serde(default)]
    pub squad_yields: BTreeMap<String, f64>,
    #[serde(default)]
    pub free_ram_mb: Option<u64>,
    #[serde(default)]
    pub free_vram_mb: Option<u64>,
}

impl ProductivitySnapshot {
    pub fn compute_yield(verified_artifacts: usize, tokens_spent: u64) -> f64 {
        if tokens_spent == 0 {
            verified_artifacts as f64
        } else {
            (verified_artifacts as f64) * 1000.0 / (tokens_spent as f64)
        }
    }
}

/// Live mid-flight steering directive issued by the Observer (or operator) to the Master harness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ObserverDirective {
    ThrottleConcurrency {
        max_workers: usize,
        max_local_inference: usize,
        reason: String,
    },
    SwapModelTier {
        target_tier: String,
        #[serde(default)]
        escalate_effort: bool,
        #[serde(default)]
        target_squad_id: Option<SquadId>,
        reason: String,
    },
    PruneBranch {
        #[serde(default)]
        squad_id: Option<SquadId>,
        work_unit_id: WorkUnitId,
        reason: String,
    },
    ReassignUnit {
        work_unit_id: WorkUnitId,
        #[serde(default)]
        target_squad_id: Option<SquadId>,
        #[serde(default)]
        new_agent_role: Option<AgentRole>,
        reason: String,
    },
    ResolveConflict {
        conflicting_paths: Vec<String>,
        squad_ids: Vec<SquadId>,
        reason: String,
    },
    RequestHumanApproval {
        action_summary: String,
        #[serde(default)]
        work_unit_id: Option<WorkUnitId>,
        reason: String,
    },
}

impl ObserverDirective {
    pub fn kind_label(&self) -> &'static str {
        match self {
            Self::ThrottleConcurrency { .. } => "throttle_concurrency",
            Self::SwapModelTier { .. } => "swap_model_tier",
            Self::PruneBranch { .. } => "prune_branch",
            Self::ReassignUnit { .. } => "reassign_unit",
            Self::ResolveConflict { .. } => "resolve_conflict",
            Self::RequestHumanApproval { .. } => "request_human_approval",
        }
    }

    pub fn reason(&self) -> &str {
        match self {
            Self::ThrottleConcurrency { reason, .. }
            | Self::SwapModelTier { reason, .. }
            | Self::PruneBranch { reason, .. }
            | Self::ReassignUnit { reason, .. }
            | Self::ResolveConflict { reason, .. }
            | Self::RequestHumanApproval { reason, .. } => reason,
        }
    }

    pub fn target_work_unit_id(&self) -> Option<&WorkUnitId> {
        match self {
            Self::PruneBranch { work_unit_id, .. } | Self::ReassignUnit { work_unit_id, .. } => {
                Some(work_unit_id)
            }
            Self::RequestHumanApproval { work_unit_id, .. } => work_unit_id.as_ref(),
            _ => None,
        }
    }

    pub fn target_squad_id(&self) -> Option<&SquadId> {
        match self {
            Self::SwapModelTier {
                target_squad_id, ..
            }
            | Self::ReassignUnit {
                target_squad_id, ..
            } => target_squad_id.as_ref(),
            Self::PruneBranch { squad_id, .. } => squad_id.as_ref(),
            Self::ResolveConflict { squad_ids, .. } => squad_ids.first(),
            _ => None,
        }
    }
}
