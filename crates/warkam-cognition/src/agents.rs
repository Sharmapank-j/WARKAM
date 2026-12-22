//! Dynamic Agent Factory (6), Role Synthesis (7), Multidisciplinary Fusion (8),
//! Intelligent Reasoning Router (9), and Adaptive Execution Graph (10).

use serde::{Deserialize, Serialize};
use warkam_core::{
    AgentId, AgentLifecycleState, AgentSpec, ExecutionGraph, ExecutionNode, NodeStatus,
    ReasoningStrategy, RiskLevel, RoleSynthesisKind,
};
use warkam_resources::ElasticPlan;

/// Manages creation, fusion (2-in-1, N-in-1), suspension, resumption, replacement, and retirement.
#[derive(Debug, Clone, Default)]
pub struct DynamicAgentFactory;

impl DynamicAgentFactory {
    pub fn create(
        role_name: impl Into<String>,
        disciplines: Vec<String>,
        synthesis_kind: RoleSynthesisKind,
        reasoning_strategies: Vec<ReasoningStrategy>,
    ) -> AgentSpec {
        AgentSpec {
            id: AgentId::new(),
            role_name: role_name.into(),
            disciplines,
            synthesis_kind,
            reasoning_strategies,
            assigned_capabilities: Vec::new(),
            state: AgentLifecycleState::Active,
            fused_from: Vec::new(),
        }
    }

    /// Synthesizes a 2-in-1 or N-in-1 multidisciplinary agent integrating multiple disciplines.
    pub fn fuse(agents: &mut [AgentSpec], target_role: impl Into<String>) -> AgentSpec {
        let mut disciplines: Vec<String> = Vec::new();
        let mut strategies: Vec<ReasoningStrategy> = Vec::new();
        let mut fused_from = Vec::new();

        for a in agents.iter_mut() {
            a.state = AgentLifecycleState::Merged;
            fused_from.push(a.id.clone());
            for d in &a.disciplines {
                if !disciplines.contains(d) {
                    disciplines.push(d.clone());
                }
            }
            for s in &a.reasoning_strategies {
                if !strategies.contains(s) {
                    strategies.push(*s);
                }
            }
        }

        let synthesis_kind = match fused_from.len() {
            0 | 1 => RoleSynthesisKind::SingleSpecialist,
            2 => RoleSynthesisKind::TwoInOne,
            _ => RoleSynthesisKind::NInOne,
        };

        AgentSpec {
            id: AgentId::new(),
            role_name: target_role.into(),
            disciplines,
            synthesis_kind,
            reasoning_strategies: strategies,
            assigned_capabilities: Vec::new(),
            state: AgentLifecycleState::Active,
            fused_from,
        }
    }

    pub fn synthesize_for_objective(
        disciplines: &[String],
        strategies: &[ReasoningStrategy],
        elastic: &ElasticPlan,
    ) -> Vec<AgentSpec> {
        if disciplines.is_empty() {
            return vec![Self::create(
                "Universal Problem Solver",
                vec!["general".to_string()],
                RoleSynthesisKind::SingleSpecialist,
                strategies.to_vec(),
            )];
        }
        if disciplines.len() == 1 {
            return vec![Self::create(
                format!("{} Specialist", disciplines[0]),
                disciplines.to_vec(),
                RoleSynthesisKind::SingleSpecialist,
                strategies.to_vec(),
            )];
        }
        if elastic.max_active_agents == 1 {
            // Fuse into a single N-in-1 agent under constrained hardware without losing disciplines.
            let kind = if disciplines.len() == 2 {
                RoleSynthesisKind::TwoInOne
            } else {
                RoleSynthesisKind::NInOne
            };
            return vec![Self::create(
                format!("Fused {} Specialist", disciplines.join(" × ")),
                disciplines.to_vec(),
                kind,
                strategies.to_vec(),
            )];
        }
        let mut specs: Vec<AgentSpec> = disciplines
            .iter()
            .take(elastic.max_active_agents.saturating_sub(1).max(1))
            .map(|d| {
                Self::create(
                    format!("{d} Analyst"),
                    vec![d.clone()],
                    RoleSynthesisKind::ParallelCollaboration,
                    strategies.to_vec(),
                )
            })
            .collect();
        specs.push(Self::create(
            format!(
                "Cross-Disciplinary Integrator ({})",
                disciplines.join(" + ")
            ),
            disciplines.to_vec(),
            RoleSynthesisKind::CrossDisciplinaryFusion,
            strategies.to_vec(),
        ));
        specs
    }

    pub fn suspend(agent: &mut AgentSpec) {
        agent.state = AgentLifecycleState::Suspended;
    }

    pub fn resume(agent: &mut AgentSpec) {
        agent.state = AgentLifecycleState::Active;
    }

    pub fn retire(agent: &mut AgentSpec) {
        agent.state = AgentLifecycleState::Retired;
    }

    pub fn replace(old_agent: &mut AgentSpec, new_role: impl Into<String>) -> AgentSpec {
        old_agent.state = AgentLifecycleState::Replaced;
        Self::create(
            new_role,
            old_agent.disciplines.clone(),
            RoleSynthesisKind::DynamicSwitch,
            old_agent.reasoning_strategies.clone(),
        )
    }
}

/// Integrated cross-disciplinary synthesis structure (not naive concatenation).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FusionBrief {
    pub disciplines: Vec<String>,
    pub shared_constraints: Vec<String>,
    pub cross_domain_tensions: Vec<String>,
    pub unified_methodology: String,
    pub integrated_reasoning: String,
}

#[derive(Debug, Clone, Default)]
pub struct MultidisciplinaryFusionEngine;

impl MultidisciplinaryFusionEngine {
    pub fn synthesize(
        objective: &str,
        disciplines: &[String],
        evidence_count: usize,
    ) -> FusionBrief {
        let mut shared_constraints = vec![
            "preserve provenance and epistemic status across all disciplines".to_string(),
            "mandatory verification gate overrides single-domain confidence".to_string(),
        ];
        let mut tensions = Vec::new();
        let lower_set: Vec<String> = disciplines.iter().map(|d| d.to_lowercase()).collect();

        if lower_set.contains(&"medicine".to_string())
            && lower_set.contains(&"engineering".to_string())
        {
            shared_constraints.push(
                "biocompatibility, fail-safe margins, and clinical safety standards".to_string(),
            );
            tensions.push(
                "performance optimization vs clinical safety margin & regulatory compliance"
                    .to_string(),
            );
        }
        if lower_set.contains(&"finance".to_string()) && lower_set.contains(&"law".to_string()) {
            shared_constraints.push(
                "numerical reconciliation tied to jurisdictional statutory authority".to_string(),
            );
            tensions.push(
                "capital efficiency vs regulatory liability and fiduciary obligations".to_string(),
            );
        }
        if lower_set.contains(&"cybersecurity".to_string())
            && lower_set.contains(&"robotics".to_string())
        {
            shared_constraints.push(
                "zero autonomous privilege escalation plus physical emergency stop".to_string(),
            );
            tensions.push(
                "low-latency control loops vs cryptographic verification overhead".to_string(),
            );
        }
        if tensions.is_empty() && disciplines.len() > 1 {
            tensions.push(format!(
                "balancing competing constraints and evidence standards between {}",
                disciplines.join(" and ")
            ));
        }

        let unified_methodology = if disciplines.len() > 1 {
            format!(
                "Joint constraint-satisfaction & causal synthesis across [{}] grounded in {} evidence record(s)",
                disciplines.join(", "),
                evidence_count
            )
        } else {
            format!(
                "Focused single-discipline methodology grounded in {} evidence record(s)",
                evidence_count
            )
        };

        let integrated_reasoning = format!(
            "Integrated model for '{objective}': evaluates {} shared constraint(s) and resolves {} cross-domain tension(s) prior to accepting conclusions.",
            shared_constraints.len(),
            tensions.len()
        );

        FusionBrief {
            disciplines: disciplines.to_vec(),
            shared_constraints,
            cross_domain_tensions: tensions,
            unified_methodology,
            integrated_reasoning,
        }
    }
}

/// Intelligent Reasoning Router (Subsystem 9) selecting among all 14 strategies.
#[derive(Debug, Clone, Default)]
pub struct IntelligentReasoningRouter;

impl IntelligentReasoningRouter {
    pub fn select(
        objective: &str,
        disciplines: &[String],
        risk: RiskLevel,
        complexity: u8,
    ) -> Vec<ReasoningStrategy> {
        let lower = objective.to_lowercase();
        let mut out = vec![ReasoningStrategy::MetacognitiveSelection];

        if lower.contains("calculate")
            || lower.contains("compute")
            || lower.contains("math")
            || lower.contains("probability")
        {
            out.push(ReasoningStrategy::ProbabilisticMathematical);
            out.push(ReasoningStrategy::SymbolicProgrammatic);
        }
        if lower.contains("why")
            || lower.contains("cause")
            || lower.contains("mechanism")
            || disciplines
                .iter()
                .any(|d| d.eq_ignore_ascii_case("medicine") || d.eq_ignore_ascii_case("biology"))
        {
            out.push(ReasoningStrategy::CausalMechanistic);
        }
        if lower.contains("what if")
            || lower.contains("counterfactual")
            || lower.contains("alternative")
        {
            out.push(ReasoningStrategy::Counterfactual);
        }
        if lower.contains("design")
            || lower.contains("invent")
            || lower.contains("creative")
            || lower.contains("novel")
        {
            out.push(ReasoningStrategy::DivergentConvergent);
            out.push(ReasoningStrategy::Analogical);
        }
        if lower.contains("simulate") || lower.contains("model") {
            out.push(ReasoningStrategy::Simulation);
        }
        if lower.contains("schedule")
            || lower.contains("timeline")
            || lower.contains("layout")
            || lower.contains("spatial")
        {
            out.push(ReasoningStrategy::TemporalSpatial);
        }
        if disciplines.len() > 1 {
            out.push(ReasoningStrategy::GraphBased);
            out.push(ReasoningStrategy::ConstraintBased);
            out.push(ReasoningStrategy::FirstPrinciples);
        }
        if complexity <= 1 && out.len() == 1 {
            out.push(ReasoningStrategy::DeductiveInductiveAbductive);
        }
        if risk >= RiskLevel::Medium || complexity >= 3 {
            out.push(ReasoningStrategy::CriticalEvaluation);
        }
        out
    }
}

/// Adaptive Execution Graph builder and recompiler (Subsystem 10).
#[derive(Debug, Clone, Default)]
pub struct ExecutionPlanner;

impl ExecutionPlanner {
    pub fn build_graph(
        task_id: &str,
        revision: u32,
        tool_steps: &[(String, String)],
        include_fusion: bool,
    ) -> ExecutionGraph {
        let mut nodes = vec![
            ExecutionNode {
                id: "n_observe_init".into(),
                label: "Initialize observer & inspect resources".into(),
                kind: "observer".into(),
                depends_on: vec![],
                capability_id: None,
                assigned_agent: None,
                status: NodeStatus::Pending,
                attempts: 0,
                idempotency_key: format!("{task_id}:r{revision}:init"),
                output_summary: None,
                error: None,
            },
            ExecutionNode {
                id: "n_knowledge".into(),
                label: "Compile task knowledge view & virtualize context".into(),
                kind: "knowledge".into(),
                depends_on: vec!["n_observe_init".into()],
                capability_id: None,
                assigned_agent: None,
                status: NodeStatus::Pending,
                attempts: 0,
                idempotency_key: format!("{task_id}:r{revision}:knowledge"),
                output_summary: None,
                error: None,
            },
        ];
        let mut last_id = "n_knowledge".to_string();

        for (idx, (cap_id, label)) in tool_steps.iter().enumerate() {
            let nid = format!("n_tool_{idx}");
            nodes.push(ExecutionNode {
                id: nid.clone(),
                label: label.clone(),
                kind: "tool".into(),
                depends_on: vec![last_id.clone()],
                capability_id: Some(cap_id.clone()),
                assigned_agent: None,
                status: NodeStatus::Pending,
                attempts: 0,
                idempotency_key: format!("{task_id}:r{revision}:tool:{idx}:{cap_id}"),
                output_summary: None,
                error: None,
            });
            last_id = nid;
        }

        if include_fusion {
            nodes.push(ExecutionNode {
                id: "n_fusion".into(),
                label: "Cross-disciplinary fusion & synthesis".into(),
                kind: "fusion".into(),
                depends_on: vec![last_id.clone()],
                capability_id: None,
                assigned_agent: None,
                status: NodeStatus::Pending,
                attempts: 0,
                idempotency_key: format!("{task_id}:r{revision}:fusion"),
                output_summary: None,
                error: None,
            });
            last_id = "n_fusion".to_string();
        }

        nodes.push(ExecutionNode {
            id: "n_infer".into(),
            label: "Routed reasoning & synthesis".into(),
            kind: "inference".into(),
            depends_on: vec![last_id],
            capability_id: None,
            assigned_agent: None,
            status: NodeStatus::Pending,
            attempts: 0,
            idempotency_key: format!("{task_id}:r{revision}:infer"),
            output_summary: None,
            error: None,
        });

        nodes.push(ExecutionNode {
            id: "n_verify".into(),
            label: "Independent verification & proof-of-completion".into(),
            kind: "verification".into(),
            depends_on: vec!["n_infer".into()],
            capability_id: None,
            assigned_agent: None,
            status: NodeStatus::Pending,
            attempts: 0,
            idempotency_key: format!("{task_id}:r{revision}:verify"),
            output_summary: None,
            error: None,
        });

        ExecutionGraph { revision, nodes }
    }
}
