//! Closed-loop Observer -> Master directive engine with cooldown-guarded deduplication.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use warkam_core::{
    ExecutionEvent, ObservationTrigger, ObserverConfig, ObserverDirective, StreamObserver, TaskId,
};

use crate::stream_monitor::DeterministicStreamMonitor;

/// Cooldown-guarded deduplicator preventing directive storms during parallel worker execution.
#[derive(Debug, Clone)]
pub struct DirectiveDeduplicator {
    cooldown_ms: u64,
    last_emitted: HashMap<String, DateTime<Utc>>,
}

impl DirectiveDeduplicator {
    pub fn new(cooldown_ms: u64) -> Self {
        Self {
            cooldown_ms,
            last_emitted: HashMap::new(),
        }
    }

    pub fn cooldown_ms(&self) -> u64 {
        self.cooldown_ms
    }

    fn dedup_key(directive: &ObserverDirective) -> String {
        let unit = directive
            .target_work_unit_id()
            .map(|id| id.as_str())
            .unwrap_or("_");
        let squad = directive
            .target_squad_id()
            .map(|id| id.as_str())
            .unwrap_or("_");
        format!("{}:{}:{}", directive.kind_label(), squad, unit)
    }

    pub fn allow_at(&mut self, directive: &ObserverDirective, now: DateTime<Utc>) -> bool {
        let key = Self::dedup_key(directive);
        if let Some(prev) = self.last_emitted.get(&key) {
            let elapsed_ms = now.signed_duration_since(*prev).num_milliseconds().max(0) as u64;
            if elapsed_ms < self.cooldown_ms {
                return false;
            }
        }
        self.last_emitted.insert(key, now);
        true
    }
}

/// Real-time closed-loop Observer consuming `ExecutionEvent`s and emitting `ObserverDirective`s.
#[derive(Debug, Clone)]
pub struct ClosedLoopObserver {
    pub monitor: DeterministicStreamMonitor,
    pub deduplicator: DirectiveDeduplicator,
    pub config: ObserverConfig,
}

impl ClosedLoopObserver {
    pub fn new(config: ObserverConfig, token_budget: u64) -> Self {
        let monitor = DeterministicStreamMonitor::new(
            config.loop_error_threshold,
            config.stall_timeout_ms,
            token_budget,
        );
        let deduplicator = DirectiveDeduplicator::new(config.directive_cooldown_ms);
        Self {
            monitor,
            deduplicator,
            config,
        }
    }

    pub fn evaluate_triggers_at(
        &mut self,
        _task_id: &TaskId,
        triggers: &[ObservationTrigger],
        now: DateTime<Utc>,
    ) -> Vec<ObserverDirective> {
        let mut directives = Vec::new();
        for trigger in triggers {
            let candidate = match trigger {
                ObservationTrigger::LoopDetected {
                    work_unit_id,
                    signature,
                    count,
                } => {
                    if *count > self.config.loop_error_threshold {
                        ObserverDirective::PruneBranch {
                            squad_id: None,
                            work_unit_id: work_unit_id.clone(),
                            reason: format!(
                                "persistent error loop ({count}x) on unit '{}': {signature}",
                                work_unit_id.as_str()
                            ),
                        }
                    } else {
                        ObserverDirective::SwapModelTier {
                            target_tier: "medium_local".to_string(),
                            escalate_effort: true,
                            target_squad_id: None,
                            reason: format!(
                                "loop detected ({count}x) on unit '{}': escalating effort without reload ({signature})",
                                work_unit_id.as_str()
                            ),
                        }
                    }
                }
                ObservationTrigger::StallDetected {
                    work_unit_id,
                    elapsed_ms,
                } => ObserverDirective::ReassignUnit {
                    work_unit_id: work_unit_id.clone(),
                    target_squad_id: None,
                    new_agent_role: None,
                    reason: format!(
                        "work unit '{}' stalled for {elapsed_ms}ms",
                        work_unit_id.as_str()
                    ),
                },
                ObservationTrigger::BudgetBurnHigh {
                    tokens_spent,
                    token_budget,
                } => ObserverDirective::ThrottleConcurrency {
                    max_workers: 1,
                    max_local_inference: 1,
                    reason: format!(
                        "token burn {tokens_spent}/{token_budget} exceeded 80% threshold"
                    ),
                },
                ObservationTrigger::LowProductivity {
                    yield_per_1k_tokens,
                } => ObserverDirective::ThrottleConcurrency {
                    max_workers: 2,
                    max_local_inference: 1,
                    reason: format!(
                        "low squad yield ({yield_per_1k_tokens:.2} verified artifacts / 1K tokens)"
                    ),
                },
                ObservationTrigger::BranchConflict { paths, squad_ids } => {
                    ObserverDirective::ResolveConflict {
                        conflicting_paths: paths.clone(),
                        squad_ids: squad_ids.clone(),
                        reason: format!(
                            "cross-squad conflict across {} overlapping path(s)",
                            paths.len()
                        ),
                    }
                }
                ObservationTrigger::HardwarePressure {
                    free_ram_mb,
                    free_vram_mb,
                } => ObserverDirective::ThrottleConcurrency {
                    max_workers: 1,
                    max_local_inference: 1,
                    reason: format!(
                        "hardware pressure detected (free_ram={}MB, free_vram={:?}MB)",
                        free_ram_mb, free_vram_mb
                    ),
                },
                ObservationTrigger::OperatorOverride { reason } => {
                    ObserverDirective::RequestHumanApproval {
                        action_summary: "Operator override review".to_string(),
                        work_unit_id: None,
                        reason: reason.clone(),
                    }
                }
            };

            if self.deduplicator.allow_at(&candidate, now) {
                directives.push(candidate);
            }
        }
        directives
    }
}

impl StreamObserver for ClosedLoopObserver {
    fn observe_event(&mut self, event: &ExecutionEvent) -> Vec<ObservationTrigger> {
        self.monitor.observe(event)
    }

    fn evaluate_triggers(
        &mut self,
        task_id: &TaskId,
        triggers: &[ObservationTrigger],
    ) -> Vec<ObserverDirective> {
        self.evaluate_triggers_at(task_id, triggers, Utc::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    use serde_json::json;
    use warkam_core::{EventKind, EventSeverity, RiskLevel, WorkUnitId};

    #[test]
    fn alternating_parallel_work_unit_errors_trigger_independent_loops_and_honor_cooldown() {
        let mut cfg = ObserverConfig::default_for_risk(RiskLevel::Medium);
        cfg.loop_error_threshold = 2;
        cfg.directive_cooldown_ms = 5_000;

        let mut observer = ClosedLoopObserver::new(cfg, 10_000);
        let task_id = TaskId::new();
        let unit_a = WorkUnitId::new();
        let unit_b = WorkUnitId::new();
        let t0 = Utc::now();

        let make_err = |unit: &WorkUnitId, msg: &str, ts: DateTime<Utc>| {
            let mut ev = ExecutionEvent::new(
                Some(task_id.clone()),
                EventSeverity::Error,
                EventKind::WorkUnitFailed,
                "worker",
                msg,
                json!({ "error_signature": msg }),
            )
            .with_correlation(None, Some(unit.clone()), None, None);
            ev.timestamp = ts;
            ev
        };

        // Interleave errors across 2 parallel WorkUnitIds: A1, B1, A2, B2.
        assert!(observer
            .observe_event(&make_err(&unit_a, "compile error E0425", t0))
            .is_empty());
        assert!(observer
            .observe_event(&make_err(&unit_b, "timeout waiting on tool", t0))
            .is_empty());

        let triggers_a = observer.observe_event(&make_err(&unit_a, "compile error E0425", t0));
        assert_eq!(triggers_a.len(), 1);
        assert!(matches!(
            &triggers_a[0],
            ObservationTrigger::LoopDetected { work_unit_id, count: 2, .. } if work_unit_id == &unit_a
        ));

        let triggers_b = observer.observe_event(&make_err(&unit_b, "timeout waiting on tool", t0));
        assert_eq!(triggers_b.len(), 1);
        assert!(matches!(
            &triggers_b[0],
            ObservationTrigger::LoopDetected { work_unit_id, count: 2, .. } if work_unit_id == &unit_b
        ));

        // First evaluation emits SwapModelTier; immediate second within cooldown is deduplicated.
        let dirs_first = observer.evaluate_triggers_at(&task_id, &triggers_a, t0);
        assert_eq!(dirs_first.len(), 1);
        assert!(matches!(
            dirs_first[0],
            ObserverDirective::SwapModelTier {
                escalate_effort: true,
                ..
            }
        ));

        let dirs_cooldown =
            observer.evaluate_triggers_at(&task_id, &triggers_b, t0 + Duration::milliseconds(1000));
        assert!(
            dirs_cooldown.is_empty(),
            "same directive kind within cooldown_ms must be suppressed"
        );

        // After cooldown expires, directive is allowed again.
        let dirs_after =
            observer.evaluate_triggers_at(&task_id, &triggers_b, t0 + Duration::milliseconds(6000));
        assert_eq!(dirs_after.len(), 1);
    }
}
