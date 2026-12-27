//! Creative Intelligence (24), Scientific Research (25), Hypothesis Generation (26),
//! Synthetic Cognition (27), and Persistent Personal Intelligence (29).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use warkam_core::{EpistemicStatus, Result};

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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyntheticSimulation {
    pub scenario: String,
    pub outcome_summary: String,
    pub epistemic_status: EpistemicStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonalObjective {
    pub id: String,
    pub title: String,
    pub active: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledTask {
    pub id: String,
    pub trigger: String,
    pub objective: String,
    pub enabled: bool,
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
    use crate::agents::DynamicAgentFactory;
    use warkam_core::{AgentLifecycleState, ReasoningStrategy, RoleSynthesisKind};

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
