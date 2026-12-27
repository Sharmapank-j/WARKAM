//! Elastic Intelligence Engine (22) and Cognitive Budget Optimizer (41).

use serde::{Deserialize, Serialize};
use warkam_core::{
    ObserverDepth, OperatingMode, ResourceProfile, ResourceSnapshot, Result, RiskLevel, TaskBudget,
    WarkamError,
};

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
                context_budget_bytes: 6_144,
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
            },
            ResourceProfile::Balanced => ElasticPlan {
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
                context_budget_bytes: 16_384,
                knowledge_tier: KnowledgeTierTarget::Hot,
                allow_parallel_execution: complexity >= 3,
                research_depth: 3,
                compression_aggressiveness: 0.25,
                hibernation_recommended: false,
                degradation_notice: None,
                preserve_mandatory_gates: true,
            },
            ResourceProfile::HighCapacity => ElasticPlan {
                resource_profile: ResourceProfile::HighCapacity,
                max_active_agents: 6,
                observer_depth: if risk >= RiskLevel::Medium {
                    ObserverDepth::DeepIndependent
                } else {
                    ObserverDepth::Hierarchical
                },
                preferred_model_tier: ModelTier::MediumLocal,
                context_budget_bytes: 49_152,
                knowledge_tier: KnowledgeTierTarget::Hot,
                allow_parallel_execution: true,
                research_depth: 5,
                compression_aggressiveness: 0.1,
                hibernation_recommended: false,
                degradation_notice: None,
                preserve_mandatory_gates: true,
            },
        };

        // Honor explicit user mode preferences without exceeding critical safety envelopes.
        match mode {
            OperatingMode::Quick | OperatingMode::ResourceSaver => {
                plan.max_active_agents = 1;
                plan.allow_parallel_execution = false;
                plan.context_budget_bytes = plan.context_budget_bytes.min(4_096);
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
                }
            }
            OperatingMode::AutoAdaptive | OperatingMode::Balanced => {}
        }

        // Keep low-complexity, low-risk tasks lightweight (single agent, sequential),
        // while allowing AutoAdaptive/Balanced+ modes to route open-ended conversation
        // to an available local neural model. Kernel overrides to Deterministic when a
        // deterministic tool already satisfies the objective (e.g. exact math).
        if complexity <= 1 && risk == RiskLevel::Low {
            plan.max_active_agents = 1;
            plan.allow_parallel_execution = false;
        }

        plan
    }

    /// Detects whether resources have recovered enough to expand intelligence back up.
    pub fn should_expand(previous: &ElasticPlan, current: &ElasticPlan) -> bool {
        current.resource_profile > previous.resource_profile
            || current.context_budget_bytes > previous.context_budget_bytes
            || current.max_active_agents > previous.max_active_agents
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
        assert!(plan_low.preserve_mandatory_gates);
        assert_eq!(plan_low.observer_depth, ObserverDepth::DeepIndependent);
        assert!(plan_low.degradation_notice.is_some());

        let recovered = HardwareTelemetryCollector::synthetic_snapshot(12_000, Some(6000), false);
        let plan_high = ElasticIntelligenceEngine::plan(
            &recovered,
            OperatingMode::AutoAdaptive,
            RiskLevel::High,
            4,
        );
        assert!(ElasticIntelligenceEngine::should_expand(
            &plan_low, &plan_high
        ));
        assert!(plan_high.context_budget_bytes > plan_low.context_budget_bytes);

        let balanced = HardwareTelemetryCollector::synthetic_snapshot(6_000, Some(4000), false);
        let plan_chat = ElasticIntelligenceEngine::plan(
            &balanced,
            OperatingMode::AutoAdaptive,
            RiskLevel::Low,
            1,
        );
        assert_eq!(plan_chat.preferred_model_tier, ModelTier::SmallLocal);
        assert_eq!(plan_chat.max_active_agents, 1);

        let plan_quick =
            ElasticIntelligenceEngine::plan(&balanced, OperatingMode::Quick, RiskLevel::Low, 1);
        assert_eq!(plan_quick.preferred_model_tier, ModelTier::Deterministic);
    }
}
