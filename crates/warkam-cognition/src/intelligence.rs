//! Creative Intelligence (24), Scientific Research (25), Hypothesis Generation (26),
//! Synthetic Cognition (27), and Persistent Personal Intelligence (29).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use warkam_core::{EpistemicStatus, ObserverDirective, Result, TaskId, TeamTier, WorkUnitId};

use crate::agents::DividedWorkItem;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreativeIdea {
    pub title: String,
    pub combined_concepts: Vec<String>,
    pub novelty_score: f32,
    pub feasibility_score: f32,
    /// Self-generated ideation is always tagged SyntheticOutput, never independent evidence.
    pub epistemic_status: EpistemicStatus,
}

#[derive(Debug, Clone, Default)]
pub struct CreativeIntelligenceEngine;

impl CreativeIntelligenceEngine {
    pub fn recombine(concepts: &[String]) -> Vec<CreativeIdea> {
        let mut ideas = Vec::new();
        for i in 0..concepts.len() {
            for j in (i + 1)..concepts.len() {
                ideas.push(CreativeIdea {
                    title: format!("{} × {} hybrid architecture", concepts[i], concepts[j]),
                    combined_concepts: vec![concepts[i].clone(), concepts[j].clone()],
                    novelty_score: 0.72,
                    feasibility_score: 0.65,
                    epistemic_status: EpistemicStatus::SyntheticOutput,
                });
            }
        }
        ideas
    }

    /// Converts creative ideas into parallel exploration work items for divided-team execution.
    pub fn into_exploration_items(ideas: &[CreativeIdea]) -> Vec<DividedWorkItem> {
        ideas
            .iter()
            .enumerate()
            .map(|(idx, idea)| DividedWorkItem {
                work_unit_id: WorkUnitId::new(),
                squad_id: None,
                label: format!("Explore creative branch #{}: {}", idx + 1, idea.title),
                objective: format!(
                    "Evaluate feasibility ({:.2}) and novelty ({:.2}) of '{}' combining [{}]",
                    idea.feasibility_score,
                    idea.novelty_score,
                    idea.title,
                    idea.combined_concepts.join(", ")
                ),
                capability_id: None,
                allowed_tools: vec!["workspace.inspect".into()],
                scoped_paths: Vec::new(),
                token_budget: 1_500,
                assigned_agent: None,
            })
            .collect()
    }
}

/// 10-stage scientific workflow (Section 22).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScientificStage {
    Observation,
    KnowledgeGap,
    Evidence,
    CompetingHypotheses,
    LiteratureAndPriorArt,
    ExperimentalDesign,
    AuthorizedExperimentation,
    Analysis,
    Validation,
    KnowledgeUpdate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hypothesis {
    pub statement: String,
    pub falsification_test: String,
    pub epistemic_status: EpistemicStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScientificStudy {
    pub question: String,
    pub stage: ScientificStage,
    pub hypotheses: Vec<Hypothesis>,
    pub reproducible_protocol: String,
}

#[derive(Debug, Clone, Default)]
pub struct HypothesisGenerationEngine;

impl HypothesisGenerationEngine {
    pub fn generate_competing(question: &str) -> Vec<Hypothesis> {
        vec![
            Hypothesis {
                statement: format!("Primary mechanistic hypothesis for: {question}"),
                falsification_test: "Compare baseline vs intervention under fixed resource budget"
                    .to_string(),
                epistemic_status: EpistemicStatus::Hypothesis,
            },
            Hypothesis {
                statement: format!(
                    "Null hypothesis: observed effect in '{question}' is due to variance"
                ),
                falsification_test: "Repeated trials with statistical variance reporting"
                    .to_string(),
                epistemic_status: EpistemicStatus::Hypothesis,
            },
        ]
    }
}

#[derive(Debug, Clone, Default)]
pub struct ScientificResearchEngine;

impl ScientificResearchEngine {
    pub fn draft_study(question: &str) -> ScientificStudy {
        ScientificStudy {
            question: question.to_string(),
            stage: ScientificStage::CompetingHypotheses,
            hypotheses: HypothesisGenerationEngine::generate_competing(question),
            reproducible_protocol: "Fix model, seed/inputs, and hardware profile; run baseline vs WARKAM ablation; record raw evidence digests.".to_string(),
        }
    }

    /// Converts competing hypotheses in a scientific study into parallel falsification work items.
    pub fn into_parallel_work_items(study: &ScientificStudy) -> Vec<DividedWorkItem> {
        study
            .hypotheses
            .iter()
            .enumerate()
            .map(|(idx, hyp)| DividedWorkItem {
                work_unit_id: WorkUnitId::new(),
                squad_id: None,
                label: format!("Test hypothesis #{} for '{}'", idx + 1, study.question),
                objective: format!(
                    "Hypothesis: {}. Falsification protocol: {}",
                    hyp.statement, hyp.falsification_test
                ),
                capability_id: None,
                allowed_tools: vec!["workspace.inspect".into(), "math.eval".into()],
                scoped_paths: Vec::new(),
                token_budget: 2_000,
                assigned_agent: None,
            })
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyntheticSimulation {
    pub scenario: String,
    pub outcome_summary: String,
    pub epistemic_status: EpistemicStatus,
}

/// Deterministic synthetic preview engine for evaluating Observer directives before applying them.
#[derive(Debug, Clone, Default)]
pub struct SyntheticSimulationEngine;

impl SyntheticSimulationEngine {
    pub fn preview_directive(
        directive: &ObserverDirective,
        active_workers: usize,
        tokens_spent: u64,
    ) -> SyntheticSimulation {
        let outcome_summary = match directive {
            ObserverDirective::ThrottleConcurrency {
                max_workers,
                max_local_inference,
                reason,
            } => format!(
                "Projected worker reduction from {active_workers} to {} (local inference cap={max_local_inference}); lowers contention. Reason: {reason}",
                (*max_workers).max(1)
            ),
            ObserverDirective::SwapModelTier {
                target_tier,
                escalate_effort,
                reason,
                ..
            } => format!(
                "Projected reasoning update to tier '{target_tier}' (zero-reload escalate_effort={escalate_effort}) at {tokens_spent} tokens spent. Reason: {reason}"
            ),
            ObserverDirective::PruneBranch {
                work_unit_id,
                reason,
                ..
            } => format!(
                "Projected cancellation and drain of work unit '{}' preserving completed sibling nodes. Reason: {reason}",
                work_unit_id.as_str()
            ),
            ObserverDirective::ReassignUnit {
                work_unit_id,
                reason,
                ..
            } => format!(
                "Projected reassignment of stalled unit '{}' to fresh worker context. Reason: {reason}",
                work_unit_id.as_str()
            ),
            ObserverDirective::ResolveConflict {
                conflicting_paths,
                reason,
                ..
            } => format!(
                "Projected conflict resolution barrier across {} overlapping path(s). Reason: {reason}",
                conflicting_paths.len()
            ),
            ObserverDirective::RequestHumanApproval {
                action_summary,
                reason,
                ..
            } => format!(
                "Projected pause into AwaitingAuthorization for '{action_summary}'. Reason: {reason}"
            ),
        };
        SyntheticSimulation {
            scenario: format!("directive_preview:{}", directive.kind_label()),
            outcome_summary,
            epistemic_status: EpistemicStatus::SyntheticOutput,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonalObjective {
    pub id: String,
    pub title: String,
    pub active: bool,
    pub updated_at: DateTime<Utc>,
    #[serde(default)]
    pub preferred_tier: Option<TeamTier>,
    #[serde(default)]
    pub last_task_id: Option<TaskId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledTask {
    pub id: String,
    pub trigger: String,
    pub objective: String,
    pub enabled: bool,
    #[serde(default)]
    pub preferred_tier: Option<TeamTier>,
    #[serde(default)]
    pub last_task_id: Option<TaskId>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PersonalState {
    identity: String,
    objectives: Vec<PersonalObjective>,
    schedules: Vec<ScheduledTask>,
}

/// Persistent Personal Intelligence (Subsystem 29) — independent WARKAM architecture.
#[derive(Debug, Clone)]
pub struct PersonalIntelligenceStore {
    path: PathBuf,
    state: PersonalState,
}

impl PersonalIntelligenceStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let state = if path.exists() {
            serde_json::from_slice(&fs::read(&path)?)?
        } else {
            PersonalState {
                identity: "WARKAM persistent local personal collaborator".to_string(),
                objectives: Vec::new(),
                schedules: Vec::new(),
            }
        };
        Ok(Self { path, state })
    }

    pub fn add_objective(&mut self, title: impl Into<String>) -> Result<PersonalObjective> {
        let next_num = self
            .state
            .objectives
            .iter()
            .filter_map(|o| o.id.strip_prefix("obj_")?.parse::<u64>().ok())
            .max()
            .unwrap_or(0)
            + 1;
        let obj = PersonalObjective {
            id: format!("obj_{next_num}"),
            title: title.into(),
            active: true,
            updated_at: Utc::now(),
            preferred_tier: None,
            last_task_id: None,
        };
        self.state.objectives.push(obj.clone());
        self.persist()?;
        Ok(obj)
    }

    pub fn schedule_task(
        &mut self,
        trigger: impl Into<String>,
        objective: impl Into<String>,
    ) -> Result<ScheduledTask> {
        let next_num = self
            .state
            .schedules
            .iter()
            .filter_map(|s| s.id.strip_prefix("sch_")?.parse::<u64>().ok())
            .max()
            .unwrap_or(0)
            + 1;
        let task = ScheduledTask {
            id: format!("sch_{next_num}"),
            trigger: trigger.into(),
            objective: objective.into(),
            enabled: true,
            preferred_tier: None,
            last_task_id: None,
        };
        self.state.schedules.push(task.clone());
        self.persist()?;
        Ok(task)
    }

    pub fn delete_objective(&mut self, id: &str) -> Result<bool> {
        let before = self.state.objectives.len();
        self.state.objectives.retain(|o| o.id != id);
        let removed = self.state.objectives.len() != before;
        if removed {
            self.persist()?;
        }
        Ok(removed)
    }

    pub fn delete_schedule(&mut self, id: &str) -> Result<bool> {
        let before = self.state.schedules.len();
        self.state.schedules.retain(|s| s.id != id);
        let removed = self.state.schedules.len() != before;
        if removed {
            self.persist()?;
        }
        Ok(removed)
    }

    pub fn list_objectives(&self) -> &[PersonalObjective] {
        &self.state.objectives
    }

    pub fn list_schedules(&self) -> &[ScheduledTask] {
        &self.state.schedules
    }

    fn persist(&self) -> Result<()> {
        warkam_core::atomic_write_json(&self.path, &self.state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::{DynamicAgentFactory, ExecutionPlanner};
    use warkam_core::{
        AgentLifecycleState, ReasoningStrategy, RoleSynthesisKind, SquadId, SquadSpec,
    };

    #[test]
    fn agent_fusion_and_personal_store_persistence_work() {
        let mut specialists = vec![
            DynamicAgentFactory::create(
                "Medicine Specialist",
                vec!["medicine".into()],
                RoleSynthesisKind::SingleSpecialist,
                vec![ReasoningStrategy::CausalMechanistic],
            ),
            DynamicAgentFactory::create(
                "Security Specialist",
                vec!["cybersecurity".into()],
                RoleSynthesisKind::SingleSpecialist,
                vec![ReasoningStrategy::ConstraintBased],
            ),
        ];
        let fused = DynamicAgentFactory::fuse(&mut specialists, "Telemetry Safety Integrator");
        assert_eq!(fused.synthesis_kind, RoleSynthesisKind::TwoInOne);
        assert_eq!(fused.disciplines, vec!["medicine", "cybersecurity"]);
        assert!(specialists
            .iter()
            .all(|a| a.state == AgentLifecycleState::Merged));

        let mut copy = fused.clone();
        DynamicAgentFactory::suspend(&mut copy);
        assert_eq!(copy.state, AgentLifecycleState::Suspended);
        DynamicAgentFactory::resume(&mut copy);
        assert_eq!(copy.state, AgentLifecycleState::Active);

        let study = ScientificResearchEngine::draft_study("Does prefix caching lower latency?");
        let mut items = ScientificResearchEngine::into_parallel_work_items(&study);
        let sq = SquadId::new();
        for item in &mut items {
            item.squad_id = Some(sq.clone());
        }
        let graph = ExecutionPlanner::build_divided_graph(
            "tsk_demo",
            1,
            TeamTier::BigGroup,
            vec![SquadSpec {
                id: sq,
                name: "Research Squad".into(),
                lead_agent_id: None,
                worker_agent_ids: vec![],
                work_unit_ids: items.iter().map(|i| i.work_unit_id.clone()).collect(),
                system_prefix: "Shared prefix".into(),
                token_budget: 4_000,
                tokens_spent: 0,
            }],
            &items,
        );
        assert!(graph.nodes.iter().any(|n| n.kind == "squad_fusion"));
        assert!(graph
            .nodes
            .iter()
            .filter(|n| n.kind == "work_unit")
            .all(|n| n.depends_on == vec!["n_knowledge".to_string()]));

        let preview = SyntheticSimulationEngine::preview_directive(
            &ObserverDirective::ThrottleConcurrency {
                max_workers: 2,
                max_local_inference: 1,
                reason: "ram ceiling".into(),
            },
            4,
            1200,
        );
        assert_eq!(preview.epistemic_status, EpistemicStatus::SyntheticOutput);

        let dir = std::env::temp_dir().join(format!(
            "warkam_cog_{}",
            warkam_core::TaskId::new().as_str()
        ));
        let path = dir.join("personal.json");
        let mut store = PersonalIntelligenceStore::open(&path).unwrap();
        store.add_objective("Ship v1").unwrap();
        store.schedule_task("daily 09:00", "audit").unwrap();
        let reloaded = PersonalIntelligenceStore::open(&path).unwrap();
        assert_eq!(reloaded.list_objectives().len(), 1);
        assert_eq!(reloaded.list_schedules().len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
