//! Elastic Intelligence Engine (22) and Cognitive Budget Optimizer (41).

use serde::{Deserialize, Serialize};
use warkam_core::{
    ObserverDepth, ObserverDirective, OperatingMode, ProductivitySnapshot, ResourceProfile,
    ResourceSnapshot, Result, RiskLevel, TaskBudget, TeamTier, WarkamError,
};

const CONSTRAINED_MEMORY_FLOOR_MB: u64 = 6_144;

fn default_one() -> usize {
    1
}

fn default_worker_context_bytes() -> usize {
    4_096
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelTier {
    Deterministic,
    SmallLocal,
    MediumLocal,
    LargeOrRemote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeTierTarget {
    Hot,
    Warm,
    Cold,
}

/// Elastic execution envelope dynamically expanded or contracted based on resource availability.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElasticPlan {
    pub resource_profile: ResourceProfile,
    pub max_active_agents: usize,
    pub observer_depth: ObserverDepth,
    pub preferred_model_tier: ModelTier,
    pub context_budget_bytes: usize,
    pub knowledge_tier: KnowledgeTierTarget,
    pub allow_parallel_execution: bool,
    pub research_depth: u8,
    pub compression_aggressiveness: f32,
    pub hibernation_recommended: bool,
    pub degradation_notice: Option<String>,
    /// Mandatory correctness and safety are never silently dropped.
    pub preserve_mandatory_gates: bool,
    #[serde(default)]
    pub recommended_team_tier: TeamTier,
    #[serde(default = "default_one")]
    pub max_parallel_workers: usize,
    #[serde(default = "default_one")]
    pub max_concurrent_local_inference: usize,
    #[serde(default = "default_worker_context_bytes")]
    pub per_worker_context_bytes: usize,
}

impl ElasticPlan {
    /// Applies a live Observer -> Master directive to the active elastic envelope.
    pub fn apply_directive(&mut self, directive: &ObserverDirective) -> bool {
        match directive {
            ObserverDirective::ThrottleConcurrency {
                max_workers,
                max_local_inference,
                ..
            } => {
                let target_workers = (*max_workers).max(1);
                let target_inf = (*max_local_inference).max(1);
                self.max_parallel_workers = self.max_parallel_workers.min(target_workers).max(1);
                self.max_active_agents = self.max_active_agents.min(target_workers).max(1);
                self.max_concurrent_local_inference =
                    self.max_concurrent_local_inference.min(target_inf).max(1);
                if self.max_parallel_workers <= 1 {
                    self.allow_parallel_execution = false;
                }
                true
            }
            ObserverDirective::SwapModelTier { target_tier, .. } => {
                let lower = target_tier.to_lowercase();
                let next = match lower.as_str() {
                    "deterministic" => Some(ModelTier::Deterministic),
                    "small_local" | "small" => Some(ModelTier::SmallLocal),
                    "medium_local" | "medium" => Some(ModelTier::MediumLocal),
                    "large_or_remote" | "large" | "remote" => Some(ModelTier::LargeOrRemote),
                    _ => None,
                };
                if let Some(tier) = next {
                    self.preferred_model_tier = tier;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ElasticIntelligenceEngine;

impl ElasticIntelligenceEngine {
    pub fn plan(
        snapshot: &ResourceSnapshot,
        mode: OperatingMode,
        risk: RiskLevel,
        complexity: u8,
    ) -> ElasticPlan {
        // Hardware Envelope Protection: serialize local LLM inference whenever free RAM or VRAM < 6 GB.
        let memory_constrained = snapshot.free_ram_mb < CONSTRAINED_MEMORY_FLOOR_MB
            || snapshot
                .free_vram_mb
                .is_none_or(|v| v < CONSTRAINED_MEMORY_FLOOR_MB);
        let max_concurrent_local_inference = if memory_constrained || snapshot.thermal_throttling {
            1
        } else if snapshot.profile == ResourceProfile::HighCapacity {
            2
        } else {
            1
        };

        let mut plan = match snapshot.profile {
            ResourceProfile::Critical => ElasticPlan {
                resource_profile: ResourceProfile::Critical,
                max_active_agents: 1,
                observer_depth: if risk >= RiskLevel::High {
                    ObserverDepth::DeepIndependent
                } else {
                    ObserverDepth::DeterministicLight
                },
                preferred_model_tier: ModelTier::Deterministic,
                context_budget_bytes: 2_048,
                knowledge_tier: KnowledgeTierTarget::Cold,
                allow_parallel_execution: false,
                research_depth: 1,
                compression_aggressiveness: 0.85,
                hibernation_recommended: snapshot.thermal_throttling,
                degradation_notice: Some(
                    "Critical resource pressure: contracted to single-agent deterministic-first mode and paged knowledge; mandatory safety/verification gates preserved"
                        .to_string(),
                ),
                preserve_mandatory_gates: true,
                recommended_team_tier: TeamTier::SmallGroup,
                max_parallel_workers: 1,
                max_concurrent_local_inference: 1,
                per_worker_context_bytes: 2_048,
            },
            ResourceProfile::Constrained => ElasticPlan {
                resource_profile: ResourceProfile::Constrained,
                max_active_agents: 1,
                observer_depth: if risk >= RiskLevel::High {
                    ObserverDepth::DeepIndependent
                } else {
                    ObserverDepth::Standard
                },
                preferred_model_tier: ModelTier::SmallLocal,
                context_budget_bytes: 12_288,
                knowledge_tier: KnowledgeTierTarget::Warm,
                allow_parallel_execution: false,
                research_depth: 2,
                compression_aggressiveness: 0.55,
                hibernation_recommended: false,
                degradation_notice: Some(
                    "Constrained hardware profile: sequential execution with semantic knowledge compression active"
                        .to_string(),
                ),
                preserve_mandatory_gates: true,
                recommended_team_tier: TeamTier::SmallGroup,
                max_parallel_workers: 1,
                max_concurrent_local_inference: 1,
                per_worker_context_bytes: 4_096,
            },
            ResourceProfile::Balanced => {
                let workers = if complexity >= 4 {
                    4
                } else if complexity >= 3 {
                    3
                } else {
                    2
                };
                ElasticPlan {
                    resource_profile: ResourceProfile::Balanced,
                    max_active_agents: if complexity >= 3 { 3 } else { 2 },
                    observer_depth: if risk >= RiskLevel::High {
                        ObserverDepth::DeepIndependent
                    } else if complexity >= 3 {
                        ObserverDepth::Hierarchical
                    } else {
                        ObserverDepth::Standard
                    },
                    preferred_model_tier: ModelTier::SmallLocal,
                    context_budget_bytes: 32_768,
                    knowledge_tier: KnowledgeTierTarget::Hot,
                    allow_parallel_execution: complexity >= 3,
                    research_depth: 3,
                    compression_aggressiveness: 0.25,
                    hibernation_recommended: false,
                    degradation_notice: None,
                    preserve_mandatory_gates: true,
                    recommended_team_tier: if complexity >= 4 {
                        TeamTier::BigGroup
                    } else {
                        TeamTier::SmallGroup
                    },
                    max_parallel_workers: workers,
                    max_concurrent_local_inference,
                    per_worker_context_bytes: (16_384 / workers).max(2_048),
                }
            }
            ResourceProfile::HighCapacity => {
                let workers = if complexity >= 5 { 8 } else { 6 };
                ElasticPlan {
                    resource_profile: ResourceProfile::HighCapacity,
                    max_active_agents: 6,
                    observer_depth: if risk >= RiskLevel::Medium {
                        ObserverDepth::DeepIndependent
                    } else {
                        ObserverDepth::Hierarchical
                    },
                    preferred_model_tier: ModelTier::MediumLocal,
                    context_budget_bytes: 65_536,
                    knowledge_tier: KnowledgeTierTarget::Hot,
                    allow_parallel_execution: true,
                    research_depth: 5,
                    compression_aggressiveness: 0.1,
                    hibernation_recommended: false,
                    degradation_notice: None,
                    preserve_mandatory_gates: true,
                    recommended_team_tier: if complexity >= 5 {
                        TeamTier::HugeTeam
                    } else if complexity >= 3 {
                        TeamTier::BigGroup
                    } else {
                        TeamTier::SmallGroup
                    },
                    max_parallel_workers: workers,
                    max_concurrent_local_inference,
                    per_worker_context_bytes: (49_152 / workers).max(4_096),
                }
            }
        };

        // Honor explicit user mode preferences without exceeding critical safety envelopes.
        match mode {
            OperatingMode::Quick | OperatingMode::ResourceSaver => {
                plan.max_active_agents = 1;
                plan.max_parallel_workers = 1;
                plan.max_concurrent_local_inference = 1;
                plan.allow_parallel_execution = false;
                plan.recommended_team_tier = TeamTier::SmallGroup;
                plan.context_budget_bytes = plan.context_budget_bytes.min(4_096);
                plan.per_worker_context_bytes = plan.context_budget_bytes;
                plan.preferred_model_tier = ModelTier::Deterministic;
            }
            OperatingMode::Offline => {
                if plan.preferred_model_tier == ModelTier::LargeOrRemote {
                    plan.preferred_model_tier = ModelTier::SmallLocal;
                }
            }
            OperatingMode::DeepIntelligence
            | OperatingMode::MaximumQuality
            | OperatingMode::Research => {
                if snapshot.profile >= ResourceProfile::Balanced {
                    plan.observer_depth = ObserverDepth::DeepIndependent;
                    plan.research_depth = plan.research_depth.max(4);
                    plan.max_active_agents = plan.max_active_agents.max(3);
                    plan.max_parallel_workers = plan.max_parallel_workers.max(3);
                    if plan.recommended_team_tier == TeamTier::SmallGroup && complexity >= 3 {
                        plan.recommended_team_tier = TeamTier::BigGroup;
                    }
                }
            }
            OperatingMode::AutoAdaptive | OperatingMode::Balanced => {}
        }

        // Keep low-complexity, low-risk tasks lightweight (single agent, sequential).
        if complexity <= 1 && risk == RiskLevel::Low {
            plan.max_active_agents = 1;
            plan.max_parallel_workers = 1;
            plan.allow_parallel_execution = false;
            plan.recommended_team_tier = TeamTier::SmallGroup;
        }

        plan
    }

    /// Detects whether resources have recovered enough to expand intelligence back up.
    pub fn should_expand(previous: &ElasticPlan, current: &ElasticPlan) -> bool {
        current.resource_profile > previous.resource_profile
            || current.context_budget_bytes > previous.context_budget_bytes
            || current.max_active_agents > previous.max_active_agents
    }

    /// Detects whether hardware pressure increased enough to contract concurrency/context.
    pub fn should_contract(previous: &ElasticPlan, current: &ElasticPlan) -> bool {
        current.resource_profile < previous.resource_profile
            || current.max_parallel_workers < previous.max_parallel_workers
            || current.max_concurrent_local_inference < previous.max_concurrent_local_inference
            || current.context_budget_bytes < previous.context_budget_bytes
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetDecision {
    pub approved: bool,
    pub marginal_value_score: f64,
    pub reason: String,
}

/// Optimizes verified useful output per unit of compute, latency, energy, and cost.
#[derive(Debug, Clone, Default)]
pub struct CognitiveBudgetOptimizer;

impl CognitiveBudgetOptimizer {
    pub fn check_inference_budget(budget: &mut TaskBudget) -> Result<()> {
        if budget.inference_calls_used >= budget.max_inference_calls {
            return Err(WarkamError::BudgetExhausted(format!(
                "inference call limit {} reached",
                budget.max_inference_calls
            )));
        }
        budget.inference_calls_used += 1;
        Ok(())
    }

    pub fn check_tool_budget(budget: &mut TaskBudget) -> Result<()> {
        if budget.tool_calls_used >= budget.max_tool_calls {
            return Err(WarkamError::BudgetExhausted(format!(
                "tool call limit {} reached",
                budget.max_tool_calls
            )));
        }
        budget.tool_calls_used += 1;
        Ok(())
    }

    /// Marginal-value heuristic deciding whether adding an extra agent or reasoning step pays off.
    pub fn should_add_agent(
        current_agents: usize,
        elastic: &ElasticPlan,
        expected_gain: f64,
        estimated_overhead: f64,
    ) -> BudgetDecision {
        if current_agents >= elastic.max_active_agents {
            return BudgetDecision {
                approved: false,
                marginal_value_score: 0.0,
                reason: format!(
                    "active agent count {current_agents} already at elastic ceiling {}",
                    elastic.max_active_agents
                ),
            };
        }
        let score = expected_gain - estimated_overhead;
        if score > 0.1 {
            BudgetDecision {
                approved: true,
                marginal_value_score: score,
                reason: "positive expected marginal value within resource ceiling".to_string(),
            }
        } else {
            BudgetDecision {
                approved: false,
                marginal_value_score: score,
                reason: "expected marginal gain does not justify extra agent overhead".to_string(),
            }
        }
    }

    /// Evaluates live yield per 1K tokens and budget burn rate during divided-team execution.
    pub fn evaluate_live_productivity(
        snapshot: &ProductivitySnapshot,
        budget: &TaskBudget,
    ) -> BudgetDecision {
        let burn_ratio = if budget.max_inference_calls == 0 {
            0.0
        } else {
            budget.inference_calls_used as f64 / budget.max_inference_calls as f64
        };
        if snapshot.tokens_spent >= 4_000 && snapshot.yield_per_1k_tokens < 0.25 {
            return BudgetDecision {
                approved: false,
                marginal_value_score: snapshot.yield_per_1k_tokens - burn_ratio,
                reason: format!(
                    "low live productivity ({:.2} verified artifacts / 1K tokens) at {:.0}% call budget",
                    snapshot.yield_per_1k_tokens,
                    burn_ratio * 100.0
                ),
            };
        }
        if snapshot.failed_units > snapshot.completed_units && snapshot.failed_units >= 2 {
            return BudgetDecision {
                approved: false,
                marginal_value_score: -0.5,
                reason: format!(
                    "failure rate exceeds completions ({} failed vs {} completed)",
                    snapshot.failed_units, snapshot.completed_units
                ),
            };
        }
        BudgetDecision {
            approved: true,
            marginal_value_score: snapshot.yield_per_1k_tokens,
            reason: format!(
                "healthy team yield ({:.2} verified artifacts / 1K tokens)",
                snapshot.yield_per_1k_tokens
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry::HardwareTelemetryCollector;

    #[test]
    fn elastic_contracts_under_pressure_and_expands_on_recovery() {
        let low = HardwareTelemetryCollector::synthetic_snapshot(900, Some(512), true);
        let plan_low =
            ElasticIntelligenceEngine::plan(&low, OperatingMode::AutoAdaptive, RiskLevel::High, 4);
        assert_eq!(plan_low.resource_profile, ResourceProfile::Critical);
        assert_eq!(plan_low.max_active_agents, 1);
        assert_eq!(plan_low.max_parallel_workers, 1);
        assert_eq!(plan_low.max_concurrent_local_inference, 1);
        assert!(plan_low.preserve_mandatory_gates);
        assert_eq!(plan_low.observer_depth, ObserverDepth::DeepIndependent);
        assert!(plan_low.degradation_notice.is_some());

        let recovered = HardwareTelemetryCollector::synthetic_snapshot(12_000, Some(8000), false);
        let plan_high = ElasticIntelligenceEngine::plan(
            &recovered,
            OperatingMode::AutoAdaptive,
            RiskLevel::High,
            5,
        );
        assert!(ElasticIntelligenceEngine::should_expand(
            &plan_low, &plan_high
        ));
        assert!(ElasticIntelligenceEngine::should_contract(
            &plan_high, &plan_low
        ));
        assert_eq!(plan_high.recommended_team_tier, TeamTier::HugeTeam);
        assert!(plan_high.context_budget_bytes > plan_low.context_budget_bytes);

        let balanced = HardwareTelemetryCollector::synthetic_snapshot(4_500, Some(4_000), false);
        let plan_chat = ElasticIntelligenceEngine::plan(
            &balanced,
            OperatingMode::AutoAdaptive,
            RiskLevel::Low,
            1,
        );
        assert_eq!(plan_chat.preferred_model_tier, ModelTier::SmallLocal);
        assert_eq!(plan_chat.max_active_agents, 1);
        assert_eq!(plan_chat.max_concurrent_local_inference, 1);

        let mut unknown = recovered.clone();
        unknown.free_vram_mb = None;
        assert_eq!(
            ElasticIntelligenceEngine::plan(
                &unknown,
                OperatingMode::AutoAdaptive,
                RiskLevel::Low,
                5
            )
            .max_concurrent_local_inference,
            1
        );

        let mut mutable_plan = plan_high.clone();
        assert!(
            mutable_plan.apply_directive(&ObserverDirective::ThrottleConcurrency {
                max_workers: 2,
                max_local_inference: 1,
                reason: "thermal".into(),
            })
        );
        assert_eq!(mutable_plan.max_parallel_workers, 2);
        assert_eq!(mutable_plan.max_concurrent_local_inference, 1);

        let plan_quick =
            ElasticIntelligenceEngine::plan(&balanced, OperatingMode::Quick, RiskLevel::Low, 1);
        assert_eq!(plan_quick.preferred_model_tier, ModelTier::Deterministic);
    }
}
