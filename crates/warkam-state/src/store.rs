//! Append-only JSONL event sourcing, atomic task snapshots, checkpoints, branching, and idempotency.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use warkam_core::{
    CheckpointId, CheckpointRef, ExecutionEvent, ImplementationStatus, Result, SessionId, TaskId,
    TaskStatus, UniversalTaskContract, WarkamError,
};

/// Atomic write helper (write temp file, fsync, rename) to prevent partial snapshot corruption.
pub fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp.{}", uuid::Uuid::new_v4()));
    let bytes = serde_json::to_vec_pretty(value)?;
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_data()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

/// Append-only structured execution event store.
#[derive(Debug, Clone)]
pub struct EventStore {
    path: PathBuf,
}

impl EventStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        Ok(Self { path })
    }

    pub fn append(&self, event: &ExecutionEvent) -> Result<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        let line = serde_json::to_string(event)?;
        writeln!(file, "{line}")?;
        file.sync_data()?;
        Ok(())
    }

    pub fn read_all(&self) -> Result<Vec<ExecutionEvent>> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let reader = BufReader::new(fs::File::open(&self.path)?);
        let mut events = Vec::new();
        for line in reader.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            events.push(serde_json::from_str(&line)?);
        }
        Ok(events)
    }

    pub fn for_task(&self, task_id: &TaskId) -> Result<Vec<ExecutionEvent>> {
        Ok(self
            .read_all()?
            .into_iter()
            .filter(|e| e.task_id.as_ref() == Some(task_id))
            .collect())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotRecord {
    pub checkpoint: CheckpointRef,
    pub task: UniversalTaskContract,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdempotencyEntry {
    pub key: String,
    pub output_summary: String,
    pub recorded_at: DateTime<Utc>,
}

/// Durable task state store with checkpoints, rollback, session branching, and idempotency tracking.
#[derive(Debug, Clone)]
pub struct TaskStateStore {
    root_dir: PathBuf,
}

impl TaskStateStore {
    pub fn open(root_dir: impl AsRef<Path>) -> Result<Self> {
        let root_dir = root_dir.as_ref().to_path_buf();
        fs::create_dir_all(root_dir.join("tasks"))?;
        fs::create_dir_all(root_dir.join("checkpoints"))?;
        Ok(Self { root_dir })
    }

    fn task_path(&self, id: &TaskId) -> PathBuf {
        self.root_dir
            .join("tasks")
            .join(format!("{}.json", id.as_str()))
    }

    fn checkpoint_path(&self, id: &CheckpointId) -> PathBuf {
        self.root_dir
            .join("checkpoints")
            .join(format!("{}.json", id.as_str()))
    }

    fn idempotency_path(&self) -> PathBuf {
        self.root_dir.join("idempotency.json")
    }

    pub fn save_task(&self, task: &UniversalTaskContract) -> Result<()> {
        atomic_write_json(&self.task_path(&task.id), task)
    }

    pub fn load_task(&self, id: &TaskId) -> Result<UniversalTaskContract> {
        let path = self.task_path(id);
        if !path.exists() {
            return Err(WarkamError::NotFound(format!("task {}", id)));
        }
        let bytes = fs::read(path)?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    pub fn list_tasks(&self) -> Result<Vec<UniversalTaskContract>> {
        let mut tasks = Vec::new();
        for entry in fs::read_dir(self.root_dir.join("tasks"))? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                let bytes = fs::read(path)?;
                if let Ok(task) = serde_json::from_slice::<UniversalTaskContract>(&bytes) {
                    tasks.push(task);
                }
            }
        }
        tasks.sort_by_key(|t| std::cmp::Reverse(t.updated_at));
        Ok(tasks)
    }

    pub fn create_checkpoint(
        &self,
        task: &mut UniversalTaskContract,
        label: impl Into<String>,
    ) -> Result<CheckpointRef> {
        let checkpoint = CheckpointRef {
            id: CheckpointId::new(),
            label: label.into(),
            created_at: Utc::now(),
            state_hash: task.compute_state_digest(),
        };
        let record = SnapshotRecord {
            checkpoint: checkpoint.clone(),
            task: task.clone(),
        };
        atomic_write_json(&self.checkpoint_path(&checkpoint.id), &record)?;
        task.checkpoints.push(checkpoint.clone());
        task.touch();
        self.save_task(task)?;
        Ok(checkpoint)
    }

    pub fn rollback_to_checkpoint(
        &self,
        checkpoint_id: &CheckpointId,
    ) -> Result<UniversalTaskContract> {
        let path = self.checkpoint_path(checkpoint_id);
        if !path.exists() {
            return Err(WarkamError::NotFound(format!(
                "checkpoint {}",
                checkpoint_id
            )));
        }
        let bytes = fs::read(path)?;
        let mut record: SnapshotRecord = serde_json::from_slice(&bytes)?;
        record.task.current_state = TaskStatus::Recovering;
        record.task.touch();
        self.save_task(&record.task)?;
        Ok(record.task)
    }

    /// Forks a new task session branch from an existing task contract.
    pub fn branch_task(
        &self,
        source_id: &TaskId,
        new_objective: Option<String>,
    ) -> Result<UniversalTaskContract> {
        let mut forked = self.load_task(source_id)?;
        forked.parent_task_id = Some(source_id.clone());
        forked.id = TaskId::new();
        forked.session_id = SessionId::new();
        if let Some(obj) = new_objective {
            forked.objective = obj;
        }
        forked.current_state = TaskStatus::Pending;
        forked.verified_result = None;
        forked.touch();
        self.save_task(&forked)?;
        Ok(forked)
    }

    /// Identifies tasks left in non-terminal states for crash recovery.
    pub fn recover_incomplete_tasks(&self) -> Result<Vec<UniversalTaskContract>> {
        let mut incomplete = Vec::new();
        for task in self.list_tasks()? {
            let terminal = matches!(
                task.current_state,
                TaskStatus::VerifiedComplete
                    | TaskStatus::Failed
                    | TaskStatus::Blocked
                    | TaskStatus::Cancelled
                    | TaskStatus::AwaitingAuthorization
            );
            if !terminal {
                incomplete.push(task);
            }
        }
        Ok(incomplete)
    }

    pub fn check_idempotency(&self, key: &str) -> Result<Option<String>> {
        let map = self.load_idempotency_map()?;
        Ok(map.get(key).map(|e| e.output_summary.clone()))
    }

    pub fn record_idempotency(
        &self,
        key: impl Into<String>,
        output_summary: impl Into<String>,
    ) -> Result<()> {
        let mut map = self.load_idempotency_map()?;
        let key = key.into();
        map.insert(
            key.clone(),
            IdempotencyEntry {
                key,
                output_summary: output_summary.into(),
                recorded_at: Utc::now(),
            },
        );
        atomic_write_json(&self.idempotency_path(), &map)
    }

    fn load_idempotency_map(&self) -> Result<HashMap<String, IdempotencyEntry>> {
        let path = self.idempotency_path();
        if !path.exists() {
            return Ok(HashMap::new());
        }
        let bytes = fs::read(path)?;
        Ok(serde_json::from_slice(&bytes)?)
    }
}

/// Honest descriptor of storage adapter availability across v0.1 and planned targets.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageAdapterDescriptor {
    pub name: String,
    pub role: String,
    pub status: ImplementationStatus,
    pub notes: String,
}

pub fn default_storage_adapters() -> Vec<StorageAdapterDescriptor> {
    vec![
        StorageAdapterDescriptor {
            name: "atomic-json-wal".to_string(),
            role: "primary local task/checkpoint/event store".to_string(),
            status: ImplementationStatus::Tested,
            notes:
                "Pure Rust, zero C dependencies, atomic rename snapshots + append-only JSONL WAL"
                    .to_string(),
        },
        StorageAdapterDescriptor {
            name: "sqlite".to_string(),
            role: "embedded relational storage".to_string(),
            status: ImplementationStatus::InterfaceOnly,
            notes: "Deferred native rusqlite binding to avoid requiring gcc/cmake on windows-gnu"
                .to_string(),
        },
        StorageAdapterDescriptor {
            name: "postgresql".to_string(),
            role: "production multi-user persistence".to_string(),
            status: ImplementationStatus::Unimplemented,
            notes: "Planned for server deployments via sqlx feature flag".to_string(),
        },
        StorageAdapterDescriptor {
            name: "lancedb".to_string(),
            role: "vector retrieval".to_string(),
            status: ImplementationStatus::InterfaceOnly,
            notes: "Trait boundary defined in warkam-core::VectorStoreBackend".to_string(),
        },
        StorageAdapterDescriptor {
            name: "tantivy".to_string(),
            role: "full-text search".to_string(),
            status: ImplementationStatus::InterfaceOnly,
            notes: "Trait boundary defined in warkam-core::FullTextStoreBackend".to_string(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use warkam_core::{OperatingMode, TaskBudget};

    #[test]
    fn checkpoint_rollback_and_idempotency_work() {
        let dir = std::env::temp_dir().join(format!("warkam_state_{}", uuid::Uuid::new_v4()));
        let store = TaskStateStore::open(&dir).unwrap();
        let mut task = UniversalTaskContract::new(
            "Initial objective",
            SessionId::new(),
            OperatingMode::AutoAdaptive,
            ".",
            vec![],
            TaskBudget::default(),
        );
        store.save_task(&task).unwrap();
        let chk = store.create_checkpoint(&mut task, "before-edit").unwrap();

        task.objective = "Mutated objective".to_string();
        store.save_task(&task).unwrap();

        let restored = store.rollback_to_checkpoint(&chk.id).unwrap();
        assert_eq!(restored.objective, "Initial objective");
        assert_eq!(restored.current_state, TaskStatus::Recovering);

        let branched = store
            .branch_task(&restored.id, Some("Forked".to_string()))
            .unwrap();
        assert_eq!(branched.parent_task_id, Some(restored.id.clone()));

        store.record_idempotency("k1", "done").unwrap();
        assert_eq!(
            store.check_idempotency("k1").unwrap().as_deref(),
            Some("done")
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
