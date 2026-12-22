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
        let tmp = self.path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&self.records)?)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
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
    pub skills: Vec<SkillManifest>,
}

impl SkillRegistry {
    pub fn promote_from_experience(&mut self, exp: &ExperienceRecord) -> Result<SkillManifest> {
        if !exp.succeeded || exp.observer_score < 0.75 {
            return Err(WarkamError::VerificationFailed(
                "only verified high-scoring experiences may be promoted to reusable skills"
                    .to_string(),
            ));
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
        Ok(skill)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MetaLearningTracker {
    pub strategy_stats: HashMap<String, (u64, u64)>,
}

impl MetaLearningTracker {
    pub fn record(&mut self, strategy: &str, succeeded: bool) {
        let entry = self
            .strategy_stats
            .entry(strategy.to_string())
            .or_insert((0, 0));
        entry.1 += 1;
        if succeeded {
            entry.0 += 1;
        }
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

    pub fn rollback(&mut self, id: &ProposalId) -> Result<()> {
        if let Some(p) = self.proposals.iter_mut().find(|p| &p.id == id) {
            p.stage = EvolutionStage::RolledBack;
            self.persist()?;
        }
        Ok(())
    }

    fn persist(&self) -> Result<()> {
        let tmp = self.path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&self.proposals)?)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}
