//! Experience recording & reuse, verified skill promotion, meta-learning,
//! 11-stage controlled self-evolution, and protected governance enforcement.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use warkam_core::{ExperienceId, ProposalId, Result, SkillId, TaskId, WarkamError};
use warkam_security::ProtectedPolicyKernel;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExperienceRecord {
    pub id: ExperienceId,
    pub task_id: TaskId,
    pub objective_pattern: String,
    pub disciplines: Vec<String>,
    pub strategy_summary: String,
    pub tool_sequence: Vec<String>,
    pub succeeded: bool,
    pub observer_score: f64,
    pub failure_lesson: Option<String>,
    pub reuse_count: u32,
    pub recorded_at: DateTime<Utc>,
}

/// Persistent self-learning experience & failure memory store.
#[derive(Debug, Clone)]
pub struct ExperienceStore {
    path: PathBuf,
    pub records: Vec<ExperienceRecord>,
}

impl ExperienceStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let records = if path.exists() {
            serde_json::from_slice(&fs::read(&path)?)?
        } else {
            Vec::new()
        };
        Ok(Self { path, records })
    }

    pub fn record(&mut self, rec: ExperienceRecord) -> Result<()> {
        self.records.push(rec);
        self.persist()
    }

    /// Finds a validated prior experience matching the incoming objective and disciplines.
    pub fn find_reusable(
        &mut self,
        objective: &str,
        disciplines: &[String],
    ) -> Option<ExperienceRecord> {
        let terms: HashSet<String> = objective
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() >= 4)
            .map(str::to_string)
            .collect();
        let disc_lower: HashSet<String> = disciplines.iter().map(|d| d.to_lowercase()).collect();

        let mut best: Option<(usize, usize)> = None;
        for (idx, r) in self.records.iter().enumerate() {
            if !r.succeeded || r.observer_score < 0.7 {
                continue;
            }
            let hay = r.objective_pattern.to_lowercase();
            let term_hits = terms.iter().filter(|t| hay.contains(t.as_str())).count();
            let disc_hits = r
                .disciplines
                .iter()
                .filter(|d| disc_lower.contains(&d.to_lowercase()))
                .count();
            let score = term_hits * 2 + disc_hits;
            if term_hits >= 1 && score >= 2 {
                match best {
                    Some((_, bs)) if score <= bs => {}
                    _ => best = Some((idx, score)),
                }
            }
        }

        let (idx, _) = best?;
        self.records[idx].reuse_count += 1;
        let cloned = self.records[idx].clone();
        let _ = self.persist();
        Some(cloned)
    }

    pub fn failure_lessons(&self) -> Vec<&ExperienceRecord> {
        self.records.iter().filter(|r| !r.succeeded).collect()
    }

    fn persist(&self) -> Result<()> {
        warkam_core::atomic_write_json(&self.path, &self.records)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillManifest {
    pub id: SkillId,
    pub name: String,
    pub version: String,
    pub disciplines: Vec<String>,
    pub tool_sequence: Vec<String>,
    pub source_experience_id: ExperienceId,
    pub verified: bool,
    pub promoted_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default)]
pub struct SkillRegistry {
    path: Option<PathBuf>,
    pub skills: Vec<SkillManifest>,
}

impl SkillRegistry {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let skills = if path.exists() {
            let bytes = fs::read(&path)?;
            if bytes.is_empty() {
                Vec::new()
            } else {
                serde_json::from_slice(&bytes)?
            }
        } else {
            Vec::new()
        };
        Ok(Self {
            path: Some(path),
            skills,
        })
    }

    pub fn persist(&self) -> Result<()> {
        if let Some(path) = &self.path {
            warkam_core::atomic_write_json(path, &self.skills)?;
        }
        Ok(())
    }

    pub fn promote_from_experience(&mut self, exp: &ExperienceRecord) -> Result<SkillManifest> {
        if !exp.succeeded || exp.observer_score < 0.75 {
            return Err(WarkamError::VerificationFailed(
                "only verified high-scoring experiences may be promoted to reusable skills"
                    .to_string(),
            ));
        }
        if let Some(existing) = self
            .skills
            .iter()
            .find(|s| s.source_experience_id == exp.id)
        {
            return Ok(existing.clone());
        }
        let skill = SkillManifest {
            id: SkillId::new(),
            name: format!("skill_{}", exp.id.as_str()),
            version: "0.1.0".to_string(),
            disciplines: exp.disciplines.clone(),
            tool_sequence: exp.tool_sequence.clone(),
            source_experience_id: exp.id.clone(),
            verified: true,
            promoted_at: Utc::now(),
        };
        self.skills.push(skill.clone());
        self.persist()?;
        Ok(skill)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MetaLearningTracker {
    #[serde(skip)]
    path: Option<PathBuf>,
    pub strategy_stats: HashMap<String, (u64, u64)>,
}

impl MetaLearningTracker {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut tracker = if path.exists() {
            let bytes = fs::read(&path)?;
            if bytes.is_empty() {
                Self::default()
            } else {
                serde_json::from_slice(&bytes)?
            }
        } else {
            Self::default()
        };
        tracker.path = Some(path);
        Ok(tracker)
    }

    pub fn persist(&self) -> Result<()> {
        if let Some(path) = &self.path {
            warkam_core::atomic_write_json(path, self)?;
        }
        Ok(())
    }

    pub fn record(&mut self, strategy: &str, succeeded: bool) {
        let entry = self
            .strategy_stats
            .entry(strategy.to_string())
            .or_insert((0, 0));
        entry.1 += 1;
        if succeeded {
            entry.0 += 1;
        }
        let _ = self.persist();
    }
}

/// 11-stage Controlled Self-Evolution lifecycle (Section 24).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvolutionStage {
    Observed,
    WeaknessIdentified,
    Proposed,
    IsolatedCandidate,
    Tested,
    Benchmarked,
    SecurityEvaluated,
    AwaitingAuthorization,
    Integrated,
    Monitored,
    RolledBack,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvolutionProposal {
    pub id: ProposalId,
    pub target_component: String,
    pub description: String,
    pub rationale: String,
    pub stage: EvolutionStage,
    pub human_authorized: bool,
    pub benchmark_delta: Option<f64>,
    pub created_at: DateTime<Utc>,
}

/// Evolution Governance Engine (47): enforces immutable protected security boundaries.
#[derive(Debug, Clone)]
pub struct EvolutionGovernanceEngine {
    pub policy_kernel: ProtectedPolicyKernel,
}

impl EvolutionGovernanceEngine {
    pub fn new(policy_kernel: ProtectedPolicyKernel) -> Self {
        Self { policy_kernel }
    }

    pub fn validate_proposal(&self, proposal: &EvolutionProposal) -> Result<()> {
        self.policy_kernel
            .guard_evolution_target(&proposal.target_component, proposal.human_authorized)
    }
}

/// Controlled Self-Evolution Engine (46).
#[derive(Debug, Clone)]
pub struct SelfEvolutionEngine {
    pub governance: EvolutionGovernanceEngine,
    path: PathBuf,
    pub proposals: Vec<EvolutionProposal>,
}

impl SelfEvolutionEngine {
    pub fn open(path: impl AsRef<Path>, policy_kernel: ProtectedPolicyKernel) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let proposals = if path.exists() {
            serde_json::from_slice(&fs::read(&path)?)?
        } else {
            Vec::new()
        };
        Ok(Self {
            governance: EvolutionGovernanceEngine::new(policy_kernel),
            path,
            proposals,
        })
    }

    pub fn propose(
        &mut self,
        target_component: impl Into<String>,
        description: impl Into<String>,
        rationale: impl Into<String>,
    ) -> Result<EvolutionProposal> {
        let proposal = EvolutionProposal {
            id: ProposalId::new(),
            target_component: target_component.into(),
            description: description.into(),
            rationale: rationale.into(),
            stage: EvolutionStage::Proposed,
            human_authorized: false,
            benchmark_delta: None,
            created_at: Utc::now(),
        };
        // Reject immediately if proposal attempts autonomous mutation of protected boundaries.
        self.governance.validate_proposal(&proposal)?;
        self.proposals.push(proposal.clone());
        self.persist()?;
        Ok(proposal)
    }

    pub fn advance_stage(
        &mut self,
        id: &ProposalId,
        human_authorize: bool,
        benchmark_delta: Option<f64>,
    ) -> Result<EvolutionProposal> {
        let idx = self
            .proposals
            .iter()
            .position(|p| &p.id == id)
            .ok_or_else(|| WarkamError::NotFound(format!("evolution proposal {id}")))?;
        let mut candidate = self.proposals[idx].clone();
        if human_authorize {
            candidate.human_authorized = true;
        }
        if let Some(delta) = benchmark_delta {
            candidate.benchmark_delta = Some(delta);
        }
        let next = match candidate.stage {
            EvolutionStage::Observed => EvolutionStage::WeaknessIdentified,
            EvolutionStage::WeaknessIdentified => EvolutionStage::Proposed,
            EvolutionStage::Proposed => EvolutionStage::IsolatedCandidate,
            EvolutionStage::IsolatedCandidate => EvolutionStage::Tested,
            EvolutionStage::Tested => EvolutionStage::Benchmarked,
            EvolutionStage::Benchmarked => EvolutionStage::SecurityEvaluated,
            EvolutionStage::SecurityEvaluated => EvolutionStage::AwaitingAuthorization,
            EvolutionStage::AwaitingAuthorization => {
                if !candidate.human_authorized {
                    return Err(WarkamError::AwaitingAuthorization(format!(
                        "proposal {id} requires explicit human authorization before integration"
                    )));
                }
                EvolutionStage::Integrated
            }
            EvolutionStage::Integrated => EvolutionStage::Monitored,
            EvolutionStage::Monitored => EvolutionStage::Monitored,
            EvolutionStage::RolledBack => {
                return Err(WarkamError::Validation(format!(
                    "rolled-back proposal {id} cannot advance"
                )))
            }
        };
        candidate.stage = next;
        self.governance.validate_proposal(&candidate)?;
        self.proposals[idx] = candidate.clone();
        self.persist()?;
        Ok(candidate)
    }

    pub fn rollback(&mut self, id: &ProposalId) -> Result<()> {
        if let Some(p) = self.proposals.iter_mut().find(|p| &p.id == id) {
            p.stage = EvolutionStage::RolledBack;
            self.persist()?;
        }
        Ok(())
    }

    fn persist(&self) -> Result<()> {
        warkam_core::atomic_write_json(&self.path, &self.proposals)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn experience_reuse_skill_threshold_and_protected_governance_work() {
        let dir = std::env::temp_dir().join(format!("warkam_evo_{}", TaskId::new().as_str()));
        let mut exp_store = ExperienceStore::open(dir.join("exp.json")).unwrap();
        let good = ExperienceRecord {
            id: ExperienceId::new(),
            task_id: TaskId::new(),
            objective_pattern: "optimize battery thermal schedule".into(),
            disciplines: vec!["engineering".into()],
            strategy_summary: "reduce polling under load".into(),
            tool_sequence: vec!["hardware.probe".into()],
            succeeded: true,
            observer_score: 0.88,
            failure_lesson: None,
            reuse_count: 0,
            recorded_at: Utc::now(),
        };
        let low = ExperienceRecord {
            id: ExperienceId::new(),
            observer_score: 0.50,
            ..good.clone()
        };
        exp_store.record(good.clone()).unwrap();
        let reused = exp_store
            .find_reusable("check battery thermal curve", &["engineering".into()])
            .expect("should match");
        assert_eq!(reused.reuse_count, 1);

        let mut skills = SkillRegistry::open(dir.join("skills.json")).unwrap();
        assert!(skills.promote_from_experience(&low).is_err());
        let promoted = skills.promote_from_experience(&good).unwrap();
        assert!(promoted.verified);
        // Re-promoting same experience deduplicates cleanly
        let promoted_again = skills.promote_from_experience(&good).unwrap();
        assert_eq!(promoted_again.id, promoted.id);
        // Skills & meta-learning survive reload
        let reloaded_skills = SkillRegistry::open(dir.join("skills.json")).unwrap();
        assert_eq!(reloaded_skills.skills.len(), 1);

        let mut meta = MetaLearningTracker::open(dir.join("meta.json")).unwrap();
        meta.record("deterministic-local", true);
        let reloaded_meta = MetaLearningTracker::open(dir.join("meta.json")).unwrap();
        assert_eq!(
            reloaded_meta.strategy_stats.get("deterministic-local"),
            Some(&(1, 1))
        );

        let mut evo =
            SelfEvolutionEngine::open(dir.join("evo.json"), ProtectedPolicyKernel::default())
                .unwrap();
        assert!(evo
            .propose("ProtectedPolicyKernel", "weaken gate", "speed")
            .is_err());
        assert!(evo
            .propose("ui/theme_spacing", "tighten grid", "readability")
            .is_ok());

        let _ = fs::remove_dir_all(&dir);
    }
}
