//! Objective & Expectation Intelligence (5) and Adaptive Harness Compiler (4).

use serde::{Deserialize, Serialize};
use warkam_cognition::{DynamicAgentFactory, ExecutionPlanner, IntelligentReasoningRouter};
use warkam_core::{
    AcceptanceCriterion, AgentSpec, DomainPolicyKind, ExecutionGraph, ObserverConfig,
    OperatingMode, PermissionScope, ReasoningStrategy, Requirement, ResourceSnapshot, RiskLevel,
};
use warkam_observer::UniversalVerificationEngine;
use warkam_resources::{ElasticIntelligenceEngine, ElasticPlan};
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
                description: "Multidisciplinary fusion brief identifies shared constraints & tensions".into(),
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
}

/// Compiles and live-recompiles per-objective execution topology.
#[derive(Debug, Clone, Default)]
pub struct AdaptiveHarnessCompiler;

impl AdaptiveHarnessCompiler {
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
        let agents = DynamicAgentFactory::synthesize_for_objective(
            &profile.disciplines,
            &reasoning_strategies,
            &elastic_plan,
        );
        let execution_graph = ExecutionPlanner::build_graph(
            task_id,
            revision,
            tool_steps,
            profile.disciplines.len() > 1,
        );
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
        }
    }
}
