//! Tamper-evident SHA-256 hash-chained audit ledger (Subsystem 48).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use warkam_core::{Result, TaskId, WarkamError};

const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub sequence: u64,
    pub timestamp: DateTime<Utc>,
    pub task_id: Option<TaskId>,
    pub actor: String,
    pub action: String,
    pub outcome: String,
    pub details: serde_json::Value,
    pub prev_hash: String,
    pub entry_hash: String,
}

impl AuditEntry {
    fn compute_hash(
        sequence: u64,
        timestamp: &DateTime<Utc>,
        task_id: &Option<TaskId>,
        actor: &str,
        action: &str,
        outcome: &str,
        details: &serde_json::Value,
        prev_hash: &str,
    ) -> String {
        let canonical = format!(
            "{sequence}|{}|{:?}|{actor}|{action}|{outcome}|{}|{prev_hash}",
            timestamp.to_rfc3339(),
            task_id,
            details
        );
        let mut hasher = Sha256::new();
        hasher.update(canonical.as_bytes());
        hex::encode(hasher.finalize())
    }
}

#[derive(Debug, Clone)]
pub struct AuditLedger {
    path: PathBuf,
    tail: Arc<Mutex<(u64, String)>>,
}

impl AuditLedger {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let initial_tail = if path.exists() {
            let file = fs::File::open(&path)?;
            let mut last = (0u64, GENESIS_HASH.to_string());
            for line in BufReader::new(file).lines() {
                let line = line?;
                if line.trim().is_empty() {
                    continue;
                }
                if let Ok(entry) = serde_json::from_str::<AuditEntry>(&line) {
                    last = (entry.sequence, entry.entry_hash);
                }
            }
            last
        } else {
            (0u64, GENESIS_HASH.to_string())
        };
        Ok(Self {
            path,
            tail: Arc::new(Mutex::new(initial_tail)),
        })
    }

    /// Snapshot only. Use verify_chain for integrity checks.
    pub fn entry_count(&self) -> u64 {
        self.tail.lock().unwrap_or_else(|e| e.into_inner()).0
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn record(
        &self,
        task_id: Option<TaskId>,
        actor: impl Into<String>,
        action: impl Into<String>,
        outcome: impl Into<String>,
        details: serde_json::Value,
    ) -> Result<AuditEntry> {
        let mut tail = self
            .tail
            .lock()
            .map_err(|_| WarkamError::StorageError("audit ledger mutex poisoned".to_string()))?;
        let sequence = tail.0 + 1;
        let prev_hash = tail.1.clone();

        let timestamp = Utc::now();
        let actor = actor.into();
        let action = action.into();
        let outcome = outcome.into();
        let entry_hash = AuditEntry::compute_hash(
            sequence, &timestamp, &task_id, &actor, &action, &outcome, &details, &prev_hash,
        );

        let entry = AuditEntry {
            sequence,
            timestamp,
            task_id,
            actor,
            action,
            outcome,
            details,
            prev_hash,
            entry_hash: entry_hash.clone(),
        };

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        let line = serde_json::to_string(&entry)?;
        writeln!(file, "{line}")?;
        file.sync_data()?;

        *tail = (sequence, entry_hash);
        Ok(entry)
    }

    pub fn read_all(&self) -> Result<Vec<AuditEntry>> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let file = fs::File::open(&self.path)?;
        let reader = BufReader::new(file);
        let mut entries = Vec::new();
        for line in reader.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let entry: AuditEntry = serde_json::from_str(&line)?;
            entries.push(entry);
        }
        Ok(entries)
    }

    /// Recomputes every link in the SHA-256 chain and detects tampering.
    pub fn verify_chain(&self) -> Result<usize> {
        let entries = self.read_all()?;
        let mut expected_prev = GENESIS_HASH.to_string();
        for (idx, entry) in entries.iter().enumerate() {
            let expected_seq = (idx + 1) as u64;
            if entry.sequence != expected_seq {
                return Err(WarkamError::KnowledgeIntegrity(format!(
                    "audit sequence gap at entry {}: expected {expected_seq}, got {}",
                    idx, entry.sequence
                )));
            }
            if entry.prev_hash != expected_prev {
                return Err(WarkamError::KnowledgeIntegrity(format!(
                    "audit chain broken at sequence {}",
                    entry.sequence
                )));
            }
            let recomputed = AuditEntry::compute_hash(
                entry.sequence,
                &entry.timestamp,
                &entry.task_id,
                &entry.actor,
                &entry.action,
                &entry.outcome,
                &entry.details,
                &entry.prev_hash,
            );
            if recomputed != entry.entry_hash {
                return Err(WarkamError::KnowledgeIntegrity(format!(
                    "audit entry hash mismatch at sequence {}",
                    entry.sequence
                )));
            }
            expected_prev = entry.entry_hash.clone();
        }
        Ok(entries.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_ledger_verifies_and_detects_tampering() {
        let dir = std::env::temp_dir().join(format!("warkam_audit_{}", uuid::Uuid::new_v4()));
        let path = dir.join("audit.jsonl");
        let ledger = AuditLedger::open(&path).unwrap();
        ledger
            .record(None, "kernel", "init", "ok", serde_json::json!({"v": 1}))
            .unwrap();
        ledger
            .record(
                None,
                "security",
                "deny",
                "blocked",
                serde_json::json!({"op": "root"}),
            )
            .unwrap();
        assert_eq!(ledger.verify_chain().unwrap(), 2);

        // Tamper with the log line.
        let tampered = fs::read_to_string(&path)
            .unwrap()
            .replace("blocked", "allowed");
        fs::write(&path, tampered).unwrap();
        assert!(ledger.verify_chain().is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
