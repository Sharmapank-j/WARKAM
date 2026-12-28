//! Dynamic Agent Factory (6), Role Synthesis (7), Multidisciplinary Fusion (8),
//! Intelligent Reasoning Router (9), and Adaptive Execution Graph (10).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use warkam_core::{
    AgentId, AgentLifecycleState, AgentRole, AgentSpec, ExecutionGraph, ExecutionNode, NodeStatus,
    ReasoningStrategy, RiskLevel, RoleSynthesisKind, SquadId, SquadSpec, TeamTier, WorkUnitId,
};
use warkam_resources::ElasticPlan;

const MAX_TOOLS_PER_UNIT: usize = 9;

/// Bounded unit of parallel work assigned to a worker inside a divided team.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DividedWorkItem {
    pub work_unit_id: WorkUnitId,
    #[serde(default)]
    pub squad_id: Option<SquadId>,
    pub label: String,
    pub objective: String,
    #[serde(default)]
    pub capability_id: Option<String>,
    #[serde(default)]
    pub allowed_tools: Vec<String>,
    #[serde(default)]
    pub scoped_paths: Vec<String>,
    #[serde(default)]
    pub token_budget: u64,
    #[serde(default)]
    pub assigned_agent: Option<AgentId>,
}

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
            role: AgentRole::Worker,
            squad_id: None,
            parent_agent_id: None,
            allowed_tools: Vec::new(),
            scoped_paths: Vec::new(),
            token_budget: 0,
            tokens_spent: 0,
        }
    }

    /// Creates a scoped agent with explicit role, squad binding, `<10` tool allow-list, and budget.
    #[allow(clippy::too_many_arguments)]
    pub fn create_scoped(
        role_name: impl Into<String>,
        disciplines: Vec<String>,
        synthesis_kind: RoleSynthesisKind,
        reasoning_strategies: Vec<ReasoningStrategy>,
        role: AgentRole,
        squad_id: Option<SquadId>,
        parent_agent_id: Option<AgentId>,
        allowed_tools: Vec<String>,
        scoped_paths: Vec<String>,
        token_budget: u64,
    ) -> AgentSpec {
        let mut spec = Self::create(role_name, disciplines, synthesis_kind, reasoning_strategies);
        spec.role = role;
        spec.squad_id = squad_id;
        spec.parent_agent_id = parent_agent_id;
        spec.allowed_tools = allowed_tools.into_iter().take(MAX_TOOLS_PER_UNIT).collect();
        spec.scoped_paths = scoped_paths;
        spec.token_budget = token_budget;
        spec
    }

    /// Synthesizes a 2-in-1 or N-in-1 multidisciplinary agent integrating multiple disciplines.
    pub fn fuse(agents: &mut [AgentSpec], target_role: impl Into<String>) -> AgentSpec {
        let mut disciplines: Vec<String> = Vec::new();
        let mut strategies: Vec<ReasoningStrategy> = Vec::new();
        let mut fused_from = Vec::new();
        let mut allowed_tools = Vec::new();
        let mut scoped_paths = Vec::new();
        let mut token_budget = 0u64;

        for a in agents.iter_mut() {
            a.state = AgentLifecycleState::Merged;
            fused_from.push(a.id.clone());
            token_budget = token_budget.saturating_add(a.token_budget);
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
            for tool in &a.allowed_tools {
                if allowed_tools.len() < MAX_TOOLS_PER_UNIT && !allowed_tools.contains(tool) {
                    allowed_tools.push(tool.clone());
                }
            }
            for path in &a.scoped_paths {
                if !scoped_paths.contains(path) {
                    scoped_paths.push(path.clone());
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
            role: AgentRole::SquadLead,
            squad_id: None,
            parent_agent_id: None,
            allowed_tools,
            scoped_paths,
            token_budget,
            tokens_spent: 0,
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
        let mut integrator = Self::create(
            format!(
                "Cross-Disciplinary Integrator ({})",
                disciplines.join(" + ")
            ),
            disciplines.to_vec(),
            RoleSynthesisKind::CrossDisciplinaryFusion,
            strategies.to_vec(),
        );
        integrator.role = AgentRole::Master;
        specs.push(integrator);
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
        Self::create_scoped(
            new_role,
            old_agent.disciplines.clone(),
            RoleSynthesisKind::DynamicSwitch,
            old_agent.reasoning_strategies.clone(),
            old_agent.role,
            old_agent.squad_id.clone(),
            old_agent.parent_agent_id.clone(),
            old_agent.allowed_tools.clone(),
            old_agent.scoped_paths.clone(),
            old_agent.token_budget,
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

fn base_node(
    id: impl Into<String>,
    label: impl Into<String>,
    kind: impl Into<String>,
    depends_on: Vec<String>,
    idempotency_key: String,
) -> ExecutionNode {
    ExecutionNode {
        id: id.into(),
        label: label.into(),
        kind: kind.into(),
        depends_on,
        capability_id: None,
        assigned_agent: None,
        status: NodeStatus::Pending,
        attempts: 0,
        idempotency_key,
        output_summary: None,
        error: None,
        squad_id: None,
        work_unit_id: None,
        allowed_tools: Vec::new(),
        scoped_paths: Vec::new(),
        token_budget: 0,
        tokens_spent: 0,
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
            base_node(
                "n_observe_init",
                "Initialize observer & inspect resources",
                "observer",
                vec![],
                format!("{task_id}:r{revision}:init"),
            ),
            base_node(
                "n_knowledge",
                "Compile task knowledge view & virtualize context",
                "knowledge",
                vec!["n_observe_init".into()],
                format!("{task_id}:r{revision}:knowledge"),
            ),
        ];

        // Independent tool steps fan out concurrently from `n_knowledge`.
        let mut fan_in_deps = Vec::new();
        for (idx, (cap_id, label)) in tool_steps.iter().enumerate() {
            let nid = format!("n_tool_{idx}");
            let mut node = base_node(
                nid.clone(),
                label.clone(),
                "tool",
                vec!["n_knowledge".into()],
                format!("{task_id}:r{revision}:tool:{idx}:{cap_id}"),
            );
            node.capability_id = Some(cap_id.clone());
            node.allowed_tools = vec![cap_id.clone()];
            nodes.push(node);
            fan_in_deps.push(nid);
        }

        if fan_in_deps.is_empty() {
            fan_in_deps.push("n_knowledge".to_string());
        }

        let infer_deps = if include_fusion {
            nodes.push(base_node(
                "n_fusion",
                "Cross-disciplinary fusion & synthesis",
                "fusion",
                fan_in_deps,
                format!("{task_id}:r{revision}:fusion"),
            ));
            vec!["n_fusion".to_string()]
        } else {
            fan_in_deps
        };

        nodes.push(base_node(
            "n_infer",
            "Routed reasoning & synthesis",
            "inference",
            infer_deps,
            format!("{task_id}:r{revision}:infer"),
        ));

        nodes.push(base_node(
            "n_verify",
            "Independent verification & proof-of-completion",
            "verification",
            vec!["n_infer".into()],
            format!("{task_id}:r{revision}:verify"),
        ));

        ExecutionGraph {
            revision,
            nodes,
            team_tier: Some(TeamTier::SmallGroup),
            squads: Vec::new(),
            directives: Vec::new(),
        }
    }

    /// Builds a divided-team execution DAG with concurrent fan-out from `n_knowledge`,
    /// `<10` tools per work unit, and incremental `squad_fusion` barriers for `BigGroup`/`HugeTeam`.
    pub fn build_divided_graph(
        task_id: &str,
        revision: u32,
        team_tier: TeamTier,
        squads: Vec<SquadSpec>,
        work_items: &[DividedWorkItem],
    ) -> ExecutionGraph {
        let mut nodes = vec![
            base_node(
                "n_observe_init",
                "Initialize observer & inspect resources",
                "observer",
                vec![],
                format!("{task_id}:r{revision}:init"),
            ),
            base_node(
                "n_knowledge",
                "Compile task knowledge view & virtualize context",
                "knowledge",
                vec!["n_observe_init".into()],
                format!("{task_id}:r{revision}:knowledge"),
            ),
        ];

        let mut squad_node_ids: HashMap<SquadId, Vec<String>> = HashMap::new();
        let mut all_unit_node_ids = Vec::new();

        for (idx, item) in work_items.iter().enumerate() {
            let nid = format!("n_unit_{idx}");
            let mut node = base_node(
                nid.clone(),
                item.label.clone(),
                "work_unit",
                vec!["n_knowledge".into()],
                format!(
                    "{task_id}:r{revision}:unit:{idx}:{}",
                    item.work_unit_id.as_str()
                ),
            );
            node.capability_id = item.capability_id.clone();
            node.assigned_agent = item.assigned_agent.clone();
            node.squad_id = item.squad_id.clone();
            node.work_unit_id = Some(item.work_unit_id.clone());
            node.allowed_tools = item
                .allowed_tools
                .iter()
                .take(MAX_TOOLS_PER_UNIT)
                .cloned()
                .collect();
            node.scoped_paths = item.scoped_paths.clone();
            node.token_budget = item.token_budget;
            nodes.push(node);

            if let Some(sq_id) = &item.squad_id {
                squad_node_ids
                    .entry(sq_id.clone())
                    .or_default()
                    .push(nid.clone());
            }
            all_unit_node_ids.push(nid);
        }

        let mut fusion_deps = Vec::new();
        if matches!(team_tier, TeamTier::BigGroup | TeamTier::HugeTeam) && !squads.is_empty() {
            for (s_idx, squad) in squads.iter().enumerate() {
                let deps = squad_node_ids.get(&squad.id).cloned().unwrap_or_default();
                if deps.is_empty() {
                    continue;
                }
                let barrier_id = format!("n_squad_fusion_{s_idx}");
                let mut barrier = base_node(
                    barrier_id.clone(),
                    format!("Squad fusion barrier ({})", squad.name),
                    "squad_fusion",
                    deps,
                    format!(
                        "{task_id}:r{revision}:squad_fusion:{s_idx}:{}",
                        squad.id.as_str()
                    ),
                );
                barrier.squad_id = Some(squad.id.clone());
                barrier.assigned_agent = squad.lead_agent_id.clone();
                barrier.token_budget = squad.token_budget;
                nodes.push(barrier);
                fusion_deps.push(barrier_id);
            }
        }

        if fusion_deps.is_empty() {
            fusion_deps = if all_unit_node_ids.is_empty() {
                vec!["n_knowledge".to_string()]
            } else {
                all_unit_node_ids
            };
        }

        nodes.push(base_node(
            "n_fusion",
            "Master fusion across verified blackboard artifacts",
            "fusion",
            fusion_deps,
            format!("{task_id}:r{revision}:fusion"),
        ));

        nodes.push(base_node(
            "n_infer",
            "Master synthesis & final response generation",
            "inference",
            vec!["n_fusion".into()],
            format!("{task_id}:r{revision}:infer"),
        ));

        nodes.push(base_node(
            "n_verify",
            "Independent verification & proof-of-completion",
            "verification",
            vec!["n_infer".into()],
            format!("{task_id}:r{revision}:verify"),
        ));

        ExecutionGraph {
            revision,
            nodes,
            team_tier: Some(team_tier),
            squads,
            directives: Vec::new(),
        }
    }
}
