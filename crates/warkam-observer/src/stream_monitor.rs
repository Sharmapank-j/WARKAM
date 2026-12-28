//! Deterministic real-time stream monitor tracking per-WorkUnitId loops, stalls, budget burn, and squad yield.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Utc};
use warkam_core::{
    EventKind, ExecutionEvent, ObservationTrigger, ProductivitySnapshot, SquadId, TaskId,
    WorkUnitId,
};

#[derive(Debug, Clone)]
pub struct DeterministicStreamMonitor {
    pub loop_error_threshold: u32,
    pub stall_timeout_ms: u64,
    pub token_budget: u64,
    pub tokens_spent: u64,
    pub total_units: usize,
    pub completed_units: usize,
    pub failed_units: usize,
    pub verified_artifacts: usize,
    unit_error_counts: HashMap<(WorkUnitId, String), u32>,
    unit_last_activity: HashMap<WorkUnitId, DateTime<Utc>>,
    active_units: HashMap<WorkUnitId, Option<SquadId>>,
    squad_tokens: HashMap<SquadId, u64>,
    squad_verified_artifacts: HashMap<SquadId, usize>,
}

impl Default for DeterministicStreamMonitor {
    fn default() -> Self {
        Self::new(3, 15_000, 16_000)
    }
}

impl DeterministicStreamMonitor {
    pub fn new(loop_error_threshold: u32, stall_timeout_ms: u64, token_budget: u64) -> Self {
        Self {
            loop_error_threshold: loop_error_threshold.max(1),
            stall_timeout_ms,
            token_budget,
            tokens_spent: 0,
            total_units: 0,
            completed_units: 0,
            failed_units: 0,
            verified_artifacts: 0,
            unit_error_counts: HashMap::new(),
            unit_last_activity: HashMap::new(),
            active_units: HashMap::new(),
            squad_tokens: HashMap::new(),
            squad_verified_artifacts: HashMap::new(),
        }
    }

    pub fn set_total_units(&mut self, total_units: usize) {
        self.total_units = total_units;
    }

    pub fn observe(&mut self, event: &ExecutionEvent) -> Vec<ObservationTrigger> {
        let mut triggers = Vec::new();

        if let Some(unit_id) = &event.work_unit_id {
            self.unit_last_activity
                .insert(unit_id.clone(), event.timestamp);
        }

        if let Some(tokens) = event.payload.get("tokens_used").and_then(|v| v.as_u64()) {
            self.tokens_spent = self.tokens_spent.saturating_add(tokens);
            if let Some(sq) = &event.squad_id {
                *self.squad_tokens.entry(sq.clone()).or_insert(0) += tokens;
            }
            if self.token_budget > 0 && self.tokens_spent * 10 >= self.token_budget * 8 {
                triggers.push(ObservationTrigger::BudgetBurnHigh {
                    tokens_spent: self.tokens_spent,
                    token_budget: self.token_budget,
                });
            }
        }

        match event.kind {
            EventKind::WorkUnitAssigned => {
                if let Some(unit_id) = &event.work_unit_id {
                    self.active_units
                        .insert(unit_id.clone(), event.squad_id.clone());
                }
            }
            EventKind::WorkUnitCompleted => {
                self.completed_units += 1;
                if let Some(unit_id) = &event.work_unit_id {
                    self.active_units.remove(unit_id);
                    self.unit_last_activity.remove(unit_id);
                }
            }
            EventKind::ArtifactProduced => {
                let verified = event
                    .payload
                    .get("verified")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if verified {
                    self.verified_artifacts += 1;
                    if let Some(sq) = &event.squad_id {
                        *self.squad_verified_artifacts.entry(sq.clone()).or_insert(0) += 1;
                    }
                }
            }
            EventKind::WorkUnitFailed | EventKind::ToolFailed => {
                if event.kind == EventKind::WorkUnitFailed {
                    self.failed_units += 1;
                }
                if let Some(unit_id) = &event.work_unit_id {
                    let signature = event
                        .payload
                        .get("error_signature")
                        .and_then(|v| v.as_str())
                        .unwrap_or(event.message.as_str())
                        .trim()
                        .to_lowercase();
                    let count = self
                        .unit_error_counts
                        .entry((unit_id.clone(), signature.clone()))
                        .or_insert(0);
                    *count += 1;
                    if *count >= self.loop_error_threshold {
                        triggers.push(ObservationTrigger::LoopDetected {
                            work_unit_id: unit_id.clone(),
                            signature,
                            count: *count,
                        });
                    }
                }
            }
            EventKind::BranchConflictDetected => {
                let paths: Vec<String> = event
                    .payload
                    .get("paths")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|p| p.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                let squad_ids: Vec<SquadId> = event
                    .payload
                    .get("squad_ids")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|s| s.as_str().map(SquadId::from_raw))
                            .collect()
                    })
                    .unwrap_or_default();
                triggers.push(ObservationTrigger::BranchConflict { paths, squad_ids });
            }
            EventKind::ResourceInspected => {
                if let Some(free_ram_mb) = event.payload.get("free_ram_mb").and_then(|v| v.as_u64())
                {
                    let free_vram_mb = event.payload.get("free_vram_mb").and_then(|v| v.as_u64());
                    if free_ram_mb < 2_048 || free_vram_mb.is_some_and(|v| v < 1_024) {
                        triggers.push(ObservationTrigger::HardwarePressure {
                            free_ram_mb,
                            free_vram_mb,
                        });
                    }
                }
            }
            _ => {}
        }

        if self.tokens_spent >= 4_000 {
            let yield_per_1k =
                ProductivitySnapshot::compute_yield(self.verified_artifacts, self.tokens_spent);
            if yield_per_1k < 0.25 {
                triggers.push(ObservationTrigger::LowProductivity {
                    yield_per_1k_tokens: yield_per_1k,
                });
            }
        }

        triggers
    }

    /// Checks active work units for stalls exceeding `stall_timeout_ms`.
    pub fn check_stalls(&self, now: DateTime<Utc>) -> Vec<ObservationTrigger> {
        let mut out = Vec::new();
        for unit_id in self.active_units.keys() {
            if let Some(last) = self.unit_last_activity.get(unit_id) {
                let elapsed_ms = now.signed_duration_since(*last).num_milliseconds().max(0) as u64;
                if elapsed_ms >= self.stall_timeout_ms {
                    out.push(ObservationTrigger::StallDetected {
                        work_unit_id: unit_id.clone(),
                        elapsed_ms,
                    });
                }
            }
        }
        out
    }

    /// Produces a point-in-time productivity snapshot with per-squad yield per 1K tokens.
    pub fn snapshot(
        &self,
        task_id: TaskId,
        free_ram_mb: Option<u64>,
        free_vram_mb: Option<u64>,
    ) -> ProductivitySnapshot {
        let mut squad_yields = BTreeMap::new();
        for (sq, tokens) in &self.squad_tokens {
            let verified = self.squad_verified_artifacts.get(sq).copied().unwrap_or(0);
            squad_yields.insert(
                sq.as_str().to_string(),
                ProductivitySnapshot::compute_yield(verified, *tokens),
            );
        }
        for (sq, verified) in &self.squad_verified_artifacts {
            squad_yields
                .entry(sq.as_str().to_string())
                .or_insert_with(|| ProductivitySnapshot::compute_yield(*verified, 0));
        }

        ProductivitySnapshot {
            task_id,
            sampled_at: Utc::now(),
            active_workers: self.active_units.len(),
            completed_units: self.completed_units,
            failed_units: self.failed_units,
            total_units: self
                .total_units
                .max(self.completed_units + self.active_units.len()),
            tokens_spent: self.tokens_spent,
            verified_artifacts: self.verified_artifacts,
            yield_per_1k_tokens: ProductivitySnapshot::compute_yield(
                self.verified_artifacts,
                self.tokens_spent,
            ),
            squad_yields,
            free_ram_mb,
            free_vram_mb,
        }
    }
}
