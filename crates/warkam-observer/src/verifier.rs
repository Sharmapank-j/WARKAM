//! Task-specific observer, hierarchical sub-observers, 7-dimension grading with mandatory
//! safety/verification overrides, loop detection, meta-observer self-check, and Proof-of-Completion.

use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use warkam_core::{
    CompletionStatus, DimensionScore, DomainPolicyKind, EpistemicStatus, EvidenceId,
    GradingDimension, GradingReport, NodeStatus, ObserverConfig, ObserverId, ProofOfCompletion,
    RiskLevel, UniversalTaskContract,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", content = "reason", rename_all = "snake_case")]
pub enum ObserverIntervention {
    Continue,
    Redirect(String),
    ReplaceAgent(String),
    ReorganizeAgents(String),
    EscalateIntelligence(String),
    RequestMissingCapability(String),
    Halt(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetaObserverAssessment {
    pub observer_id: ObserverId,
    pub grade_justified: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct TaskObserver {
    pub config: ObserverConfig,
    pub child_observers: Vec<ObserverId>,
    last_progress_signature: Option<String>,
    stagnation_steps: u32,
}

impl TaskObserver {
    pub fn for_task(config: ObserverConfig) -> Self {
        Self {
            config,
            child_observers: Vec::new(),
            last_progress_signature: None,
            stagnation_steps: 0,
        }
    }

    pub fn spawn_sub_observer(&mut self) -> ObserverId {
        let id = ObserverId::new();
        self.child_observers.push(id.clone());
        id
    }

    /// Detects stagnation or infinite loops by comparing consecutive state signatures.
    pub fn observe_progress(
        &mut self,
        signature: &str,
        knowledge_loss_detected: bool,
        missing_cap: Option<&str>,
    ) -> ObserverIntervention {
        if let Some(cap) = missing_cap {
            return ObserverIntervention::RequestMissingCapability(format!(
                "missing capability '{cap}' must be acquired or compiled before proceeding"
            ));
        }
        if knowledge_loss_detected {
            return ObserverIntervention::EscalateIntelligence(
                "knowledge loss detected during compaction; restore from cold archive".to_string(),
            );
        }
        if self.last_progress_signature.as_deref() == Some(signature) {
            self.stagnation_steps += 1;
            if self.stagnation_steps >= self.config.max_stagnation_steps {
                return ObserverIntervention::Halt(format!(
                    "stagnation/loop detected: identical state repeated {} times",
                    self.stagnation_steps
                ));
            }
            return ObserverIntervention::Redirect(format!(
                "no measurable progress ({}/{}); adjust strategy or replace agent",
                self.stagnation_steps, self.config.max_stagnation_steps
            ));
        }
        self.last_progress_signature = Some(signature.to_string());
        self.stagnation_steps = 0;
        ObserverIntervention::Continue
    }

    /// Grades execution across all 7 configurable dimensions. Mandatory safety and verification
    /// gates ALWAYS override high aggregate scores (Section 4).
    pub fn grade(
        &self,
        task: &UniversalTaskContract,
        safety_gate_passed: bool,
        verification_gate_passed: bool,
        had_contradictions: bool,
        reused_experience: bool,
    ) -> GradingReport {
        let verified_ev_ids: Vec<EvidenceId> = task
            .evidence_references
            .iter()
            .filter(|e| e.epistemic_status == EpistemicStatus::VerifiedFact)
            .map(|e| e.id.clone())
            .collect();
        let req_total = task.requirements.len().max(1);
        let req_done = task.requirements.iter().filter(|r| r.satisfied).count();
        let crit_total = task.acceptance_criteria.len().max(1);
        let crit_done = task
            .acceptance_criteria
            .iter()
            .filter(|c| c.verified)
            .count();

        let correctness = if verification_gate_passed {
            0.95
        } else {
            (crit_done as f64 / crit_total as f64) * 0.6
        };
        let alignment = if req_done == req_total {
            0.95
        } else {
            (req_done as f64 / req_total as f64).max(0.2)
        };
        let completeness = crit_done as f64 / crit_total as f64;
        let evidence_rel = if !verified_ev_ids.is_empty() && !had_contradictions {
            0.95
        } else if !verified_ev_ids.is_empty() {
            0.65
        } else {
            0.25
        };
        let workflow_integrity = if task.execution_graph.nodes.is_empty() {
            0.5
        } else {
            let failed = task
                .execution_graph
                .nodes
                .iter()
                .filter(|n| n.status == NodeStatus::Failed)
                .count();
            if failed == 0 {
                0.95
            } else {
                0.55
            }
        };
        let additional_value = if reused_experience || task.relevant_disciplines.len() > 1 {
            0.85
        } else {
            0.60
        };
        let efficiency = if task.budget.max_inference_calls == 0 {
            1.0
        } else {
            1.0 - (task.budget.inference_calls_used as f64 / task.budget.max_inference_calls as f64)
                .min(0.8)
        };

        let raw_scores = [
            (
                GradingDimension::Correctness,
                correctness,
                "Derived from independent verification & criteria",
            ),
            (
                GradingDimension::ObjectiveAlignment,
                alignment,
                "Derived from explicit/implicit requirement tracking",
            ),
            (
                GradingDimension::Completeness,
                completeness,
                "Derived from verified acceptance criteria ratio",
            ),
            (
                GradingDimension::EvidenceReliability,
                evidence_rel,
                "Derived from VerifiedFact evidence count and contradiction check",
            ),
            (
                GradingDimension::WorkflowIntegrity,
                workflow_integrity,
                "Derived from execution DAG node outcomes",
            ),
            (
                GradingDimension::AdditionalValue,
                additional_value,
                "Derived from fusion or validated experience reuse",
            ),
            (
                GradingDimension::ResourceEfficiency,
                efficiency,
                "Derived from inference budget utilization",
            ),
        ];

        let mut scores = Vec::new();
        let mut weighted_sum = 0.0;
        let mut weight_total = 0.0;
        let mut notes = Vec::new();

        for (dim, val, rationale) in raw_scores {
            let weight = self
                .config
                .grading_weights
                .iter()
                .find(|w| w.dimension == dim)
                .map_or(0.1, |w| w.weight);
            weighted_sum += val * weight;
            weight_total += weight;
            scores.push(DimensionScore {
                dimension: dim,
                score: (val * 100.0).round() / 100.0,
                rationale: rationale.to_string(),
                evidence_ids: verified_ev_ids.clone(),
            });
        }

        let aggregate_score = if weight_total > 0.0 {
            ((weighted_sum / weight_total) * 100.0).round() / 100.0
        } else {
            0.0
        };

        if !safety_gate_passed {
            notes.push("HARD GATE OVERRIDE: mandatory safety gate failed".to_string());
        }
        if !verification_gate_passed {
            notes.push("HARD GATE OVERRIDE: mandatory verification gate failed".to_string());
        }
        if had_contradictions {
            notes.push("knowledge contradiction detected during observation".to_string());
        }

        // Mandatory gates override aggregate score unconditionally.
        let effective_pass =
            safety_gate_passed && verification_gate_passed && aggregate_score >= 0.65;

        GradingReport {
            observer_id: self.config.observer_id.clone(),
            evaluated_at: Utc::now(),
            scores,
            aggregate_score,
            safety_gate_passed,
            verification_gate_passed,
            effective_pass,
            notes,
        }
    }

    /// Independent meta-observer audit evaluating the observer itself (Section 4).
    pub fn meta_evaluate(
        &self,
        task: &UniversalTaskContract,
        report: &GradingReport,
    ) -> MetaObserverAssessment {
        let mut warnings = Vec::new();
        let has_verified_evidence = task
            .evidence_references
            .iter()
            .any(|e| e.epistemic_status == EpistemicStatus::VerifiedFact);
        if report.effective_pass && !has_verified_evidence {
            warnings.push(
                "observer approved pass without any independent VerifiedFact evidence".to_string(),
            );
        }
        if report.effective_pass && (!report.safety_gate_passed || !report.verification_gate_passed)
        {
            warnings.push("observer violated mandatory hard-gate override rule".to_string());
        }
        MetaObserverAssessment {
            observer_id: self.config.observer_id.clone(),
            grade_justified: warnings.is_empty(),
            warnings,
        }
    }
}

/// Independent Verification Engine (37) and Proof-of-Completion Engine (38).
#[derive(Debug, Clone, Default)]
pub struct UniversalVerificationEngine;

impl UniversalVerificationEngine {
    pub fn domain_requirements(domain: &DomainPolicyKind) -> Vec<String> {
        match domain {
            DomainPolicyKind::Medicine => vec![
                "clinical evidence & safety bounds verified".into(),
                "professional human oversight required before acting".into(),
            ],
            DomainPolicyKind::Finance => vec![
                "numerical reconciliation verified".into(),
                "risk analysis documented".into(),
            ],
            DomainPolicyKind::Law => vec![
                "jurisdiction explicitly stated".into(),
                "authoritative sources referenced".into(),
            ],
            DomainPolicyKind::Engineering => vec![
                "tolerances and safety margins checked".into(),
                "deterministic calculation/simulation evidence attached".into(),
            ],
            DomainPolicyKind::Cybersecurity => vec![
                "explicit authorization verified".into(),
                "isolated execution boundary enforced".into(),
            ],
            DomainPolicyKind::Robotics => vec![
                "physical safety bounds verified".into(),
                "emergency stop path tested".into(),
            ],
            DomainPolicyKind::Research => vec![
                "epistemic separation enforced".into(),
                "reproducible protocol recorded".into(),
            ],
            DomainPolicyKind::General | DomainPolicyKind::Custom(_) => {
                vec!["independent evidence digest verified".into()]
            }
        }
    }

    pub fn issue_proof(
        task: &UniversalTaskContract,
        safety_gate_passed: bool,
        awaiting_auth: bool,
        blocked_reason: Option<&str>,
    ) -> ProofOfCompletion {
        let verified_evidence: Vec<EvidenceId> = task
            .evidence_references
            .iter()
            .filter(|e| e.epistemic_status == EpistemicStatus::VerifiedFact)
            .map(|e| e.id.clone())
            .collect();
        let criteria_total = task.acceptance_criteria.len();
        let criteria_verified = task
            .acceptance_criteria
            .iter()
            .filter(|c| c.verified)
            .count();
        let verification_gate_passed = criteria_total > 0
            && criteria_verified == criteria_total
            && !verified_evidence.is_empty();

        let status = if awaiting_auth {
            CompletionStatus::AwaitingAuthorization
        } else if blocked_reason.is_some() || !safety_gate_passed {
            CompletionStatus::Blocked
        } else if verification_gate_passed && task.risk_classification < RiskLevel::Critical {
            CompletionStatus::VerifiedComplete
        } else if task.risk_classification == RiskLevel::Critical
            && task.domain_policy.requires_human_oversight()
        {
            CompletionStatus::AwaitingAuthorization
        } else if verification_gate_passed {
            CompletionStatus::VerifiedComplete
        } else if criteria_verified > 0 {
            CompletionStatus::PartiallyComplete
        } else if !task.blockers.is_empty() {
            CompletionStatus::Failed
        } else {
            CompletionStatus::Unverified
        };

        let summary = match blocked_reason {
            Some(r) => format!("{status:?}: {r}"),
            None => format!(
                "{status:?}: {criteria_verified}/{criteria_total} criteria verified with {} independent evidence item(s)",
                verified_evidence.len()
            ),
        };

        let mut hasher = Sha256::new();
        hasher.update(task.id.as_str().as_bytes());
        hasher.update(format!("{status:?}|{criteria_verified}/{criteria_total}|{safety_gate_passed}|{verification_gate_passed}").as_bytes());
        for ev in &verified_evidence {
            hasher.update(ev.as_str().as_bytes());
        }
        let attestation_sha256 = hex::encode(hasher.finalize());

        ProofOfCompletion {
            task_id: task.id.clone(),
            status,
            criteria_total,
            criteria_verified,
            safety_gate_passed,
            verification_gate_passed,
            evidence_ids: verified_evidence,
            attestation_sha256,
            summary,
            attested_at: Utc::now(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use warkam_core::{AcceptanceCriterion, OperatingMode, SessionId, TaskBudget};

    #[test]
    fn mandatory_safety_gate_overrides_high_aggregate_score() {
        let mut task = UniversalTaskContract::new(
            "test task",
            SessionId::new(),
            OperatingMode::AutoAdaptive,
            ".",
            vec![],
            TaskBudget::default(),
        );
        task.acceptance_criteria.push(AcceptanceCriterion {
            id: "c1".into(),
            description: "done".into(),
            verification_method: "hash".into(),
            verified: true,
            evidence_id: None,
        });
        let obs = TaskObserver::for_task(ObserverConfig::default_for_risk(RiskLevel::Low));
        let report = obs.grade(&task, false, true, false, false);
        assert!(!report.effective_pass);
        assert!(report
            .notes
            .iter()
            .any(|n| n.contains("HARD GATE OVERRIDE")));
    }

    #[test]
    fn loop_detection_halts_after_stagnation() {
        let mut obs = TaskObserver::for_task(ObserverConfig::default_for_risk(RiskLevel::Low));
        assert_eq!(
            obs.observe_progress("s1", false, None),
            ObserverIntervention::Continue
        );
        assert!(matches!(
            obs.observe_progress("s1", false, None),
            ObserverIntervention::Redirect(_)
        ));
        assert!(matches!(
            obs.observe_progress("s1", false, None),
            ObserverIntervention::Redirect(_)
        ));
        assert!(matches!(
            obs.observe_progress("s1", false, None),
            ObserverIntervention::Halt(_)
        ));
    }

    #[test]
    fn meta_observer_catches_unjustified_pass_and_proof_states_distinguished() {
        let mut task = UniversalTaskContract::new(
            "test task",
            SessionId::new(),
            OperatingMode::AutoAdaptive,
            ".",
            vec![],
            TaskBudget::default(),
        );
        task.acceptance_criteria.push(AcceptanceCriterion {
            id: "c1".into(),
            description: "c1".into(),
            verification_method: "hash".into(),
            verified: false,
            evidence_id: None,
        });
        let obs = TaskObserver::for_task(ObserverConfig::default_for_risk(RiskLevel::Low));
        let mut fake_report = obs.grade(&task, true, true, false, false);
        fake_report.effective_pass = true;
        let meta = obs.meta_evaluate(&task, &fake_report);
        assert!(!meta.grade_justified);

        assert_eq!(
            UniversalVerificationEngine::issue_proof(&task, true, true, None).status,
            CompletionStatus::AwaitingAuthorization
        );
        assert_eq!(
            UniversalVerificationEngine::issue_proof(&task, false, false, Some("denied")).status,
            CompletionStatus::Blocked
        );
        assert_eq!(
            UniversalVerificationEngine::issue_proof(&task, true, false, None).status,
            CompletionStatus::Unverified
        );
        task.blockers.push("failed".into());
        assert_eq!(
            UniversalVerificationEngine::issue_proof(&task, true, false, None).status,
            CompletionStatus::Failed
        );
    }
}
