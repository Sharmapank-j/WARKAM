//! Objective & Expectation Intelligence (5) and Adaptive Harness Compiler (4).

use chrono::Utc;
use serde::{Deserialize, Serialize};
use warkam_cognition::{
    DividedWorkItem, DynamicAgentFactory, ExecutionPlanner, IntelligentReasoningRouter,
};
use warkam_core::{
    AcceptanceCriterion, AgentRole, AgentSpec, DirectiveId, DirectiveRecord, DomainPolicyKind,
    ExecutionGraph, NodeStatus, ObserverConfig, ObserverDirective, OperatingMode, PermissionScope,
    ReasoningStrategy, Requirement, ResourceProfile, ResourceSnapshot, RiskLevel,
    RoleSynthesisKind, SquadId, SquadSpec, TeamTier, WorkUnitId,
};
use warkam_observer::UniversalVerificationEngine;
use warkam_resources::{ElasticIntelligenceEngine, ElasticPlan, ModelTier};
use warkam_security::{RiskAssessment, RiskEngine};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectiveProfile {
    pub objective: String,
    pub disciplines: Vec<String>,
    pub domain_policy: DomainPolicyKind,
    pub complexity: u8,
    pub requirements: Vec<Requirement>,
    pub acceptance_criteria: Vec<AcceptanceCriterion>,
    pub inferred_capabilities: Vec<String>,
    pub inferred_math_expr: Option<String>,
}

/// Extracts explicit/implicit requirements, disciplines, domain policy, and verification criteria.
#[derive(Debug, Clone, Default)]
pub struct ObjectiveIntelligence;

/// Avoids classifying institutional/educational mentions like "medical college" as
/// clinical medicine requiring human oversight, while failing safe on any clinical signal.
fn is_educational_medical_only(lower: &str) -> bool {
    const CLINICAL_TERMS: &[&str] = &[
        "medicine",
        "clinical",
        "patient",
        "drug",
        "implant",
        "pharma",
        "diagnosis",
        "diagnose",
        "dosage",
        "dose",
        "medication",
        "surgery",
        "surgical",
        "biocompat",
        "therapy",
        "treatment",
        "symptom",
        "disease",
        "prescri",
        "toxicity",
        "triage",
        "telemetry",
        "sensor",
    ];
    const EDU_INSTITUTION_TERMS: &[&str] = &[
        "medical college",
        "medical school",
        "medical university",
        "medical institute",
        "medical academy",
        "medical degree",
        "medical education",
        "medical student",
        "medical history",
        "medical exam",
        "medical entrance",
    ];
    !CLINICAL_TERMS.iter().any(|k| lower.contains(k))
        && EDU_INSTITUTION_TERMS.iter().any(|k| lower.contains(k))
}

impl ObjectiveIntelligence {
    pub fn analyze(objective: &str, explicit_tool_caps: &[String]) -> ObjectiveProfile {
        let lower = objective.to_lowercase();
        let mut disciplines = Vec::new();
        let discipline_keywords: &[(&str, &[&str])] = &[
            (
                "medicine",
                &[
                    "medicine",
                    "medical",
                    "clinical",
                    "patient",
                    "drug",
                    "implant",
                    "pharma",
                    "diagnosis",
                    "dosage",
                    "dose",
                    "medication",
                    "prescrib",
                    "discharge summary",
                    "diagnose",
                    "मरीज",
                    "मरीज़",
                    "रोगी",
                    "खुराक",
                    "इलाज",
                    "दवा",
                    "dawai",
                    "mareez",
                ],
            ),
            (
                "engineering",
                &[
                    "engineering",
                    "implant",
                    "battery",
                    "hardware",
                    "thermal",
                    "voltage",
                    "tolerance",
                    "sensor",
                    "circuit",
                ],
            ),
            (
                "computer science",
                &[
                    "algorithm",
                    "runtime",
                    "architecture",
                    "rust",
                    "software",
                    "compiler",
                    "database",
                    "system",
                ],
            ),
            (
                "pharmacology",
                &[
                    "pharmacology",
                    "drug",
                    "pk/pd",
                    "dose",
                    "medication",
                    "therapeutic",
                ],
            ),
            (
                "biology",
                &["biology", "protein", "cell", "gene", "biocompat", "tissue"],
            ),
            (
                "mathematics",
                &[
                    "calculate",
                    "compute",
                    "equation",
                    "probability",
                    "statistics",
                    "math",
                    "+ ",
                    "* ",
                ],
            ),
            (
                "physics",
                &[
                    "physics",
                    "energy",
                    "force",
                    "power",
                    "thermal",
                    "electromagnetic",
                ],
            ),
            (
                "finance",
                &[
                    "finance",
                    "financial",
                    "budget",
                    "cost",
                    "revenue",
                    "risk model",
                    "portfolio",
                    "investment advice",
                    "निवेश",
                    "वित्तीय",
                ],
            ),
            (
                "law",
                &[
                    "law",
                    "legal",
                    "compliance",
                    "regulation",
                    "jurisdiction",
                    "liability",
                    "कानूनी",
                    "kanooni",
                    "hipaa",
                    "gdpr",
                ],
            ),
            (
                "cybersecurity",
                &[
                    "cybersecurity",
                    "security",
                    "encryption",
                    "audit",
                    "unauthorized",
                    "permission",
                    "attack",
                    "root",
                ],
            ),
            (
                "robotics",
                &[
                    "robotics",
                    "robot",
                    "actuator",
                    "lidar",
                    "autonomous motion",
                ],
            ),
            (
                "psychology",
                &["psychology", "cognitive", "ux", "human factor", "behavior"],
            ),
            (
                "design",
                &["design", "ui", "interface", "logo", "theme", "minimalist"],
            ),
            (
                "research",
                &[
                    "research",
                    "hypothesis",
                    "experiment",
                    "literature",
                    "ablation",
                    "benchmark",
                ],
            ),
        ];

        for (disc, keywords) in discipline_keywords {
            if *disc == "medicine" && is_educational_medical_only(&lower) {
                continue;
            }
            if keywords.iter().any(|k| lower.contains(*k)) {
                disciplines.push((*disc).to_string());
            }
        }
        if disciplines.is_empty() {
            disciplines.push("general".to_string());
        }

        let domain_policy = if disciplines.iter().any(|d| d == "medicine") {
            DomainPolicyKind::Medicine
        } else if disciplines.iter().any(|d| d == "cybersecurity") {
            DomainPolicyKind::Cybersecurity
        } else if disciplines.iter().any(|d| d == "robotics") {
            DomainPolicyKind::Robotics
        } else if disciplines.iter().any(|d| d == "finance") {
            DomainPolicyKind::Finance
        } else if disciplines.iter().any(|d| d == "law") {
            DomainPolicyKind::Law
        } else if disciplines.iter().any(|d| d == "engineering") {
            DomainPolicyKind::Engineering
        } else if disciplines.iter().any(|d| d == "research") {
            DomainPolicyKind::Research
        } else {
            DomainPolicyKind::General
        };

        let complexity = ((disciplines.len() as u8)
            + u8::from(!explicit_tool_caps.is_empty())
            + u8::from(objective.len() > 100))
        .clamp(1, 5);

        let mut requirements = vec![Requirement {
            id: "req_primary".into(),
            description: format!("Fulfill objective accurately: {}", objective.trim()),
            explicit: true,
            satisfied: false,
        }];
        requirements.push(Requirement {
            id: "req_evidence".into(),
            description: "Attach verifiable execution or synthesis evidence (no unverified claims)"
                .into(),
            explicit: false,
            satisfied: false,
        });
        if disciplines.len() > 1 {
            requirements.push(Requirement {
                id: "req_fusion".into(),
                description: format!(
                    "Integrate constraints across [{}] rather than concatenating answers",
                    disciplines.join(", ")
                ),
                explicit: false,
                satisfied: false,
            });
        }

        let mut acceptance_criteria = vec![AcceptanceCriterion {
            id: "ac_output".into(),
            description: "Objective produced grounded output or tool artifact".into(),
            verification_method: "evidence_sha256_check".into(),
            verified: false,
            evidence_id: None,
        }];
        if !explicit_tool_caps.is_empty() {
            acceptance_criteria.push(AcceptanceCriterion {
                id: "ac_tools".into(),
                description: format!(
                    "All authorized tool step(s) executed and verified ({})",
                    explicit_tool_caps.join(", ")
                ),
                verification_method: "tool_digest_check".into(),
                verified: false,
                evidence_id: None,
            });
        }
        if disciplines.len() > 1 {
            acceptance_criteria.push(AcceptanceCriterion {
                id: "ac_fusion".into(),
                description:
                    "Multidisciplinary fusion brief identifies shared constraints & tensions".into(),
                verification_method: "fusion_integrity_check".into(),
                verified: false,
                evidence_id: None,
            });
        }

        let inferred_math_expr = extract_math_expression(objective);
        let mut inferred_capabilities = explicit_tool_caps.to_vec();
        if inferred_math_expr.is_some()
            && !inferred_capabilities.contains(&"compute.eval_math".to_string())
        {
            inferred_capabilities.push("compute.eval_math".to_string());
        }

        ObjectiveProfile {
            objective: objective.to_string(),
            disciplines,
            domain_policy,
            complexity,
            requirements,
            acceptance_criteria,
            inferred_capabilities,
            inferred_math_expr,
        }
    }
}

/// Extracts a valid arithmetic sub-expression when an objective begins with `calculate` or `compute`.
pub fn extract_math_expression(objective: &str) -> Option<String> {
    let lower = objective.trim().to_lowercase();
    let rest = lower
        .strip_prefix("calculate ")
        .or_else(|| lower.strip_prefix("compute "))?
        .trim();
    let candidate: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || "+-*/%(). ".contains(*c))
        .collect();
    let trimmed = candidate.trim();
    if trimmed.is_empty() || !trimmed.chars().any(|c| "+-*/%".contains(c)) {
        return None;
    }
    warkam_core::eval_math_expression(trimmed)
        .ok()
        .map(|_| trimmed.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledHarness {
    pub revision: u32,
    pub profile: ObjectiveProfile,
    pub risk: RiskAssessment,
    pub elastic_plan: ElasticPlan,
    pub observer_config: ObserverConfig,
    pub reasoning_strategies: Vec<ReasoningStrategy>,
    pub agents: Vec<AgentSpec>,
    pub execution_graph: ExecutionGraph,
    pub verification_requirements: Vec<String>,
    pub missing_capabilities: Vec<String>,
    #[serde(default)]
    pub team_tier: TeamTier,
    #[serde(default)]
    pub squads: Vec<SquadSpec>,
}

/// Compiles and live-recompiles per-objective execution topology.
#[derive(Debug, Clone, Default)]
pub struct AdaptiveHarnessCompiler;

impl AdaptiveHarnessCompiler {
    /// Selects the active team tier while strictly enforcing hardware and ResourceSaver envelopes.
    pub fn select_team_tier(
        profile: &ObjectiveProfile,
        plan: &ElasticPlan,
        mode: OperatingMode,
        preferred_tier: Option<TeamTier>,
    ) -> TeamTier {
        if mode == OperatingMode::ResourceSaver
            || plan.resource_profile == ResourceProfile::Critical
            || plan.max_parallel_workers <= 1
        {
            return TeamTier::SmallGroup;
        }
        let ceiling = plan.recommended_team_tier;
        let desired = preferred_tier.unwrap_or({
            if profile.disciplines.len() >= 4 && profile.complexity >= 4 {
                TeamTier::HugeTeam
            } else if profile.disciplines.len() >= 2 || profile.complexity >= 3 {
                TeamTier::BigGroup
            } else {
                TeamTier::SmallGroup
            }
        });
        desired.min(ceiling)
    }

    /// Partitions work items into squads with byte-identical `system_prefix` per squad
    /// to maximize local KV-cache prefix reuse.
    pub fn partition_squads(
        profile: &ObjectiveProfile,
        plan: &ElasticPlan,
        team_tier: TeamTier,
        agents: &mut Vec<AgentSpec>,
    ) -> (Vec<SquadSpec>, Vec<DividedWorkItem>) {
        if plan.max_parallel_workers <= 1 || profile.disciplines.len() <= 1 {
            return (Vec::new(), Vec::new());
        }

        let max_squads = match team_tier {
            TeamTier::SmallGroup => 1,
            TeamTier::BigGroup => 2,
            TeamTier::HugeTeam => 4,
        }
        .min(plan.max_parallel_workers.max(1));

        let disciplines = &profile.disciplines;
        let squad_count = max_squads.min(disciplines.len()).max(1);
        let chunk_size = disciplines.len().div_ceil(squad_count);
        let mut squads = Vec::new();
        let mut work_items = Vec::new();

        for (sq_idx, chunk) in disciplines.chunks(chunk_size).enumerate() {
            let squad_id = SquadId::new();
            let squad_name = format!("squad_{}", sq_idx + 1);
            // Byte-identical prefix shared across all workers in this squad for KV-cache reuse.
            let system_prefix = format!(
                "WARKAM::SQUAD={squad_name}::POLICY={:?}",
                profile.domain_policy
            );

            let lead = DynamicAgentFactory::create_scoped(
                format!("{squad_name}_lead"),
                chunk.to_vec(),
                RoleSynthesisKind::ParallelCollaboration,
                vec![ReasoningStrategy::CriticalEvaluation],
                AgentRole::SquadLead,
                Some(squad_id.clone()),
                None,
                profile.inferred_capabilities.clone(),
                Vec::new(),
                (plan.per_worker_context_bytes as u64).saturating_mul(2),
            );
            let lead_id = lead.id.clone();
            agents.push(lead);

            let mut worker_ids = Vec::new();
            let mut work_unit_ids = Vec::new();
            for (unit_idx, disc) in chunk.iter().enumerate() {
                let work_unit_id = WorkUnitId::new();
                let worker = DynamicAgentFactory::create_scoped(
                    format!("{squad_name}_worker_{disc}"),
                    vec![disc.clone()],
                    RoleSynthesisKind::SingleSpecialist,
                    vec![ReasoningStrategy::ConstraintBased],
                    AgentRole::Worker,
                    Some(squad_id.clone()),
                    Some(lead_id.clone()),
                    profile.inferred_capabilities.clone(),
                    vec![format!("squads/{squad_name}/unit_{unit_idx}")],
                    plan.per_worker_context_bytes as u64,
                );
                worker_ids.push(worker.id.clone());
                work_unit_ids.push(work_unit_id.clone());
                work_items.push(DividedWorkItem {
                    work_unit_id,
                    squad_id: Some(squad_id.clone()),
                    label: format!("Analyze {disc} constraints"),
                    objective: format!(
                        "Analyze {disc} constraints for {}",
                        profile.objective.trim()
                    ),
                    capability_id: None,
                    assigned_agent: Some(worker.id.clone()),
                    allowed_tools: worker.allowed_tools.clone(),
                    scoped_paths: worker.scoped_paths.clone(),
                    token_budget: worker.token_budget,
                });
                agents.push(worker);
            }

            squads.push(SquadSpec {
                id: squad_id,
                name: squad_name,
                lead_agent_id: Some(lead_id),
                worker_agent_ids: worker_ids,
                work_unit_ids,
                system_prefix,
                token_budget: (plan.per_worker_context_bytes as u64)
                    .saturating_mul(chunk.len() as u64 + 1),
                tokens_spent: 0,
            });
        }

        (squads, work_items)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn compile(
        task_id: &str,
        revision: u32,
        profile: ObjectiveProfile,
        snapshot: &ResourceSnapshot,
        mode: OperatingMode,
        requested_scopes: &[PermissionScope],
        tool_steps: &[(String, String)],
        missing_capabilities: Vec<String>,
    ) -> CompiledHarness {
        Self::compile_with_budget(
            task_id,
            revision,
            profile,
            snapshot,
            mode,
            requested_scopes,
            tool_steps,
            missing_capabilities,
            usize::MAX,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn compile_with_budget(
        task_id: &str,
        revision: u32,
        profile: ObjectiveProfile,
        snapshot: &ResourceSnapshot,
        mode: OperatingMode,
        requested_scopes: &[PermissionScope],
        tool_steps: &[(String, String)],
        missing_capabilities: Vec<String>,
        worker_calls: usize,
    ) -> CompiledHarness {
        let risk = RiskEngine::assess(&profile.objective, &profile.domain_policy, requested_scopes);
        let elastic_plan =
            ElasticIntelligenceEngine::plan(snapshot, mode, risk.level, profile.complexity);
        let mut observer_config = ObserverConfig::default_for_risk(risk.level);
        observer_config.depth = elastic_plan.observer_depth;
        if risk.level >= RiskLevel::High {
            observer_config.enable_independent_meta_check = true;
        }
        let reasoning_strategies = IntelligentReasoningRouter::select(
            &profile.objective,
            &profile.disciplines,
            risk.level,
            profile.complexity,
        );
        let mut agents = DynamicAgentFactory::synthesize_for_objective(
            &profile.disciplines,
            &reasoning_strategies,
            &elastic_plan,
        );
        let team_tier = Self::select_team_tier(&profile, &elastic_plan, mode, None);
        // Deep modes allocate their own specialist passes. Never run both
        // review paths or build an incomplete team that could starve synthesis.
        let (squads, divided_items) = if tool_steps.is_empty()
            && !matches!(
                mode,
                OperatingMode::DeepIntelligence | OperatingMode::MaximumQuality
            )
            && profile.disciplines.len() <= worker_calls
        {
            Self::partition_squads(&profile, &elastic_plan, team_tier, &mut agents)
        } else {
            (Vec::new(), Vec::new())
        };

        let mut execution_graph = if !divided_items.is_empty() && tool_steps.is_empty() {
            ExecutionPlanner::build_divided_graph(
                task_id,
                revision,
                team_tier,
                squads.clone(),
                &divided_items,
            )
        } else {
            let mut g = ExecutionPlanner::build_graph(
                task_id,
                revision,
                tool_steps,
                profile.disciplines.len() > 1,
            );
            g.team_tier = Some(team_tier);
            g.squads = squads.clone();
            g
        };
        execution_graph.team_tier = Some(team_tier);

        let verification_requirements =
            UniversalVerificationEngine::domain_requirements(&profile.domain_policy);

        CompiledHarness {
            revision,
            profile,
            risk,
            elastic_plan,
            observer_config,
            reasoning_strategies,
            agents,
            execution_graph,
            verification_requirements,
            missing_capabilities,
            team_tier,
            squads,
        }
    }

    /// Non-destructive mid-flight delta recompilation triggered by Observer -> Master directives.
    /// Increments `revision`, mutates only pending/running nodes (never resetting `NodeStatus::Succeeded`),
    /// updates `elastic_plan` constraints, and records durable `DirectiveRecord` entries.
    pub fn recompile_delta(
        harness: &mut CompiledHarness,
        directives: &[ObserverDirective],
    ) -> Vec<DirectiveRecord> {
        if directives.is_empty() {
            return Vec::new();
        }
        harness.revision = harness.revision.saturating_add(1);
        harness.execution_graph.revision = harness.revision;

        let mut records = Vec::new();
        for directive in directives {
            let applied = match directive {
                ObserverDirective::ThrottleConcurrency { .. } => {
                    harness.elastic_plan.apply_directive(directive);
                    if harness.elastic_plan.max_parallel_workers <= 1 {
                        harness.team_tier = TeamTier::SmallGroup;
                        harness.execution_graph.team_tier = Some(TeamTier::SmallGroup);
                    }
                    true
                }
                ObserverDirective::SwapModelTier {
                    target_tier,
                    escalate_effort,
                    ..
                } => {
                    harness.elastic_plan.apply_directive(directive);
                    let parsed = match target_tier.to_lowercase().as_str() {
                        "deterministic" => Some(ModelTier::Deterministic),
                        "small_local" | "smalllocal" => Some(ModelTier::SmallLocal),
                        "medium_local" | "mediumlocal" => Some(ModelTier::MediumLocal),
                        "large_local" | "largelocal" | "large_or_remote" | "largeorremote"
                        | "remote_api" | "remoteapi" => Some(ModelTier::LargeOrRemote),
                        _ => None,
                    };
                    if let Some(tier) = parsed {
                        harness.elastic_plan.preferred_model_tier = tier;
                    }
                    parsed.is_some() || *escalate_effort
                }
                ObserverDirective::PruneBranch { work_unit_id, .. } => {
                    let mut touched = false;
                    for node in &mut harness.execution_graph.nodes {
                        let matches = node.work_unit_id.as_ref() == Some(work_unit_id)
                            || node.id == work_unit_id.as_str();
                        if matches && node.status != NodeStatus::Succeeded {
                            node.status = NodeStatus::Skipped;
                            node.error =
                                Some(format!("Pruned by Observer: {}", directive.reason()));
                            touched = true;
                        }
                    }
                    touched
                }
                ObserverDirective::ReassignUnit {
                    work_unit_id,
                    target_squad_id,
                    ..
                } => {
                    let mut touched = false;
                    for node in &mut harness.execution_graph.nodes {
                        let matches = node.work_unit_id.as_ref() == Some(work_unit_id)
                            || node.id == work_unit_id.as_str();
                        if matches && node.status != NodeStatus::Succeeded {
                            if let Some(sq) = target_squad_id {
                                node.squad_id = Some(sq.clone());
                            }
                            if node.status == NodeStatus::Failed {
                                node.status = NodeStatus::Ready;
                            }
                            touched = true;
                        }
                    }
                    touched
                }
                ObserverDirective::ResolveConflict {
                    conflicting_paths, ..
                } => {
                    // Serialize any pending/ready nodes touching conflicting paths without resetting succeeded nodes.
                    let mut prev_id: Option<String> = None;
                    let mut touched = false;
                    for node in &mut harness.execution_graph.nodes {
                        if node.status == NodeStatus::Succeeded {
                            continue;
                        }
                        let overlaps = node
                            .scoped_paths
                            .iter()
                            .any(|p| conflicting_paths.contains(p));
                        if overlaps {
                            if let Some(prev) = &prev_id {
                                if !node.depends_on.contains(prev) {
                                    node.depends_on.push(prev.clone());
                                    touched = true;
                                }
                            }
                            prev_id = Some(node.id.clone());
                        }
                    }
                    touched || !conflicting_paths.is_empty()
                }
                ObserverDirective::RequestHumanApproval { .. } => true,
            };

            let record = DirectiveRecord {
                id: DirectiveId::new(),
                issued_at: Utc::now(),
                applied,
                directive_kind: directive.kind_label().to_string(),
                target_squad_id: directive.target_squad_id().cloned(),
                target_work_unit_id: directive.target_work_unit_id().cloned(),
                rationale: directive.reason().to_string(),
                graph_revision: harness.revision,
            };
            harness.execution_graph.directives.push(record.clone());
            records.push(record);
        }

        records
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use warkam_resources::HardwareTelemetryCollector;

    #[test]
    fn recompile_delta_applies_prune_and_swap_without_resetting_succeeded_nodes() {
        let snap = HardwareTelemetryCollector::synthetic_snapshot(8192, Some(8192), false);
        let profile = ObjectiveIntelligence::analyze(
            "Design a distributed robotics telemetry architecture with cybersecurity encryption and thermal hardware checks",
            &[],
        );
        let mut harness = AdaptiveHarnessCompiler::compile(
            "tsk_delta_test",
            1,
            profile,
            &snap,
            OperatingMode::AutoAdaptive,
            &[],
            &[],
            Vec::new(),
        );
        assert_eq!(harness.revision, 1);
        assert!(harness.execution_graph.nodes.len() >= 4);

        // Mark the first two work-unit nodes: one Succeeded, one Running/Pending.
        let mut work_unit_ids = Vec::new();
        for node in &mut harness.execution_graph.nodes {
            if let Some(wku) = &node.work_unit_id {
                if work_unit_ids.is_empty() {
                    node.status = NodeStatus::Succeeded;
                } else {
                    node.status = NodeStatus::Running;
                }
                work_unit_ids.push(wku.clone());
            }
        }
        assert!(work_unit_ids.len() >= 2);
        let succeeded_unit = work_unit_ids[0].clone();
        let prune_target = work_unit_ids[1].clone();

        let directives = vec![
            ObserverDirective::PruneBranch {
                squad_id: None,
                work_unit_id: prune_target.clone(),
                reason: "repeated loop detected".into(),
            },
            ObserverDirective::SwapModelTier {
                target_tier: "large_local".into(),
                escalate_effort: true,
                target_squad_id: None,
                reason: "escalate reasoning effort".into(),
            },
        ];

        let records = AdaptiveHarnessCompiler::recompile_delta(&mut harness, &directives);
        assert_eq!(harness.revision, 2);
        assert_eq!(harness.execution_graph.revision, 2);
        assert_eq!(records.len(), 2);
        assert!(records.iter().all(|r| r.applied));
        assert_eq!(
            harness.elastic_plan.preferred_model_tier,
            ModelTier::LargeOrRemote
        );

        let succeeded_node = harness
            .execution_graph
            .nodes
            .iter()
            .find(|n| n.work_unit_id.as_ref() == Some(&succeeded_unit))
            .expect("succeeded node present");
        assert_eq!(
            succeeded_node.status,
            NodeStatus::Succeeded,
            "Succeeded nodes must never be reset by recompile_delta"
        );

        let pruned_node = harness
            .execution_graph
            .nodes
            .iter()
            .find(|n| n.work_unit_id.as_ref() == Some(&prune_target))
            .expect("pruned node present");
        assert_eq!(pruned_node.status, NodeStatus::Skipped);
    }

    #[test]
    fn professional_requests_activate_review() {
        for text in [
            "मरीज की दवा और खुराक",
            "Mareez ko dawai",
            "Draft a discharge summary",
            "कानूनी समीक्षा",
            "Investment advice",
        ] {
            let profile = ObjectiveIntelligence::analyze(text, &[]);
            assert!(profile.domain_policy.requires_human_oversight(), "{text}");
        }
    }

    #[test]
    fn educational_medical_queries_do_not_trigger_medicine_policy() {
        let college = ObjectiveIntelligence::analyze("manipal tata medical college", &[]);
        assert_eq!(college.domain_policy, DomainPolicyKind::General);
        assert!(college.disciplines.iter().all(|d| d != "medicine"));

        let mbbs = ObjectiveIntelligence::analyze("medical college mbbs admission details", &[]);
        assert_eq!(mbbs.domain_policy, DomainPolicyKind::General);

        let clinical = ObjectiveIntelligence::analyze(
            "Implantable medical telemetry sensor: thermal safety, biocompatibility, clinical safety",
            &[],
        );
        assert_eq!(clinical.domain_policy, DomainPolicyKind::Medicine);

        let dosage = ObjectiveIntelligence::analyze("medical advice on ibuprofen dosage", &[]);
        assert_eq!(dosage.domain_policy, DomainPolicyKind::Medicine);

        let generic = ObjectiveIntelligence::analyze("medical triage workflow", &[]);
        assert_eq!(generic.domain_policy, DomainPolicyKind::Medicine);
    }
}
