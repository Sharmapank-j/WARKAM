//! Append-only JSONL event sourcing, atomic task snapshots, checkpoints, branching, and idempotency.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use warkam_core::{
    CheckpointId, CheckpointRef, EventKind, ExecutionEvent, ImplementationStatus, Result,
    SessionId, TaskId, TaskStatus, UniversalTaskContract, WarkamError,
};

/// Atomic write helper (write temp file, fsync, rename) to prevent partial snapshot corruption.
pub use warkam_core::atomic_write_json;

/// Append-only structured execution event store.
#[derive(Debug, Clone)]
pub struct EventStore {
    path: PathBuf,
    write_lock: Arc<Mutex<()>>,
    offsets: Arc<Mutex<HashMap<TaskId, Vec<u64>>>>,
}

impl EventStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        // Rebuild once on open, including journals written before cursor support.
        let mut offsets = HashMap::<TaskId, Vec<u64>>::new();
        if path.exists() {
            let mut reader = BufReader::new(fs::File::open(&path)?);
            let mut line = String::new();
            let mut offset = 0;
            loop {
                line.clear();
                let n = reader.read_line(&mut line)?;
                if n == 0 {
                    break;
                }
                if !line.ends_with('\n') {
                    return Err(WarkamError::StorageError("Incomplete event journal. Preserve and reconcile the final record before reopening.".into()));
                }
                if !line.trim().is_empty() {
                    if let Some(id) = serde_json::from_str::<ExecutionEvent>(&line)?.task_id {
                        offsets.entry(id).or_default().push(offset);
                    }
                }
                offset += n as u64;
            }
        }
        Ok(Self {
            path,
            write_lock: Arc::new(Mutex::new(())),
            offsets: Arc::new(Mutex::new(offsets)),
        })
    }

    pub fn append(&self, event: &ExecutionEvent) -> Result<()> {
        let _write_guard = self
            .write_lock
            .lock()
            .map_err(|_| WarkamError::StorageError("EventStore write lock poisoned".into()))?;
        let mut offsets = self
            .offsets
            .lock()
            .map_err(|_| WarkamError::StorageError("Journal unavailable".into()))?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        let line = serde_json::to_string(event)?;
        let offset = file.metadata()?.len();
        file.write_all(format!("{line}\n").as_bytes())?;
        let is_high_frequency_telemetry = matches!(
            event.kind,
            EventKind::WorkerProgress | EventKind::ProductivitySampled
        );
        if !is_high_frequency_telemetry {
            file.sync_data()?;
        }
        if let Some(id) = &event.task_id {
            offsets.entry(id.clone()).or_default().push(offset);
        }
        Ok(())
    }

    pub fn read_all(&self) -> Result<Vec<ExecutionEvent>> {
        let _write_guard = self
            .write_lock
            .lock()
            .map_err(|_| WarkamError::StorageError("EventStore write lock poisoned".into()))?;
        let _guard = self
            .offsets
            .lock()
            .map_err(|_| WarkamError::StorageError("Journal unavailable".into()))?;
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
        self.for_task_since(task_id, 0, usize::MAX)
    }

    pub fn count(&self, id: &TaskId) -> Result<usize> {
        Ok(self
            .offsets
            .lock()
            .map_err(|_| WarkamError::StorageError("Journal unavailable".into()))?
            .get(id)
            .map_or(0, Vec::len))
    }

    /// Replay a page after a task-local offset. The persisted event sequence
    /// belongs to the entire journal and may have gaps between these rows.
    pub fn for_task_since(
        &self,
        id: &TaskId,
        after_sequence: u64,
        limit: usize,
    ) -> Result<Vec<ExecutionEvent>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let rows = {
            let index = self
                .offsets
                .lock()
                .map_err(|_| WarkamError::StorageError("Journal unavailable".into()))?;
            let Some(rows) = index.get(id) else {
                return Ok(Vec::new());
            };
            let start = usize::try_from(after_sequence).unwrap_or(usize::MAX);
            let remaining = rows.get(start..).unwrap_or_default();
            remaining[..remaining.len().min(limit)].to_vec()
        };
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let mut reader = BufReader::new(fs::File::open(&self.path)?);
        let mut out = Vec::new();
        for pos in rows {
            reader.seek(SeekFrom::Start(pos))?;
            let mut row = String::new();
            reader.read_line(&mut row)?;
            let event: ExecutionEvent = serde_json::from_str(&row)?;
            if event.task_id.as_ref() != Some(id) {
                return Err(WarkamError::StorageError(
                    "Journal changed during replay".into(),
                ));
            }
            out.push(event);
        }
        Ok(out)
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
    idempotency_lock: Arc<Mutex<()>>,
}

impl TaskStateStore {
    pub fn open(root_dir: impl AsRef<Path>) -> Result<Self> {
        let root_dir = root_dir.as_ref().to_path_buf();
        fs::create_dir_all(root_dir.join("tasks"))?;
        fs::create_dir_all(root_dir.join("checkpoints"))?;
        Ok(Self {
            root_dir,
            idempotency_lock: Arc::new(Mutex::new(())),
        })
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
                    | TaskStatus::PartiallyComplete
                    | TaskStatus::Unverified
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

    fn operation_path(&self, key: &str) -> PathBuf {
        self.root_dir
            .join("operations")
            .join(hex::encode(Sha256::digest(key.as_bytes())))
    }

    /// An existing claim without a result is uncertain even after restart.
    /// Never replay the effect automatically. `create_new` arbitrates across processes.
    pub fn claim_idempotency(&self, key: &str) -> Result<bool> {
        let _guard = self
            .idempotency_lock
            .lock()
            .map_err(|_| WarkamError::StorageError("Idempotency lock poisoned".into()))?;
        if self.check_idempotency_unlocked(key)?.is_some() {
            return Ok(false);
        }
        let path = self.operation_path(key).with_extension("claim");
        fs::create_dir_all(self.root_dir.join("operations"))?;
        match OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(mut file) => {
                file.write_all(key.as_bytes())?;
                file.sync_all()?;
                #[cfg(unix)]
                fs::File::open(self.root_dir.join("operations"))?.sync_all()?;
                Ok(true)
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
            Err(err) => Err(err.into()),
        }
    }

    pub fn check_idempotency(&self, key: &str) -> Result<Option<String>> {
        let _guard = self
            .idempotency_lock
            .lock()
            .map_err(|_| WarkamError::StorageError("Idempotency lock poisoned".into()))?;
        self.check_idempotency_unlocked(key)
    }

    fn check_idempotency_unlocked(&self, key: &str) -> Result<Option<String>> {
        let path = self.operation_path(key).with_extension("json");
        if path.try_exists()? {
            let result: IdempotencyEntry = serde_json::from_slice(&fs::read(path)?)?;
            if result.key != key {
                return Err(WarkamError::StorageError("Operation key mismatch".into()));
            }
            return Ok(Some(result.output_summary));
        }
        Ok(self
            .load_idempotency_map()?
            .get(key)
            .map(|e| e.output_summary.clone()))
    }

    pub fn record_idempotency(
        &self,
        key: impl Into<String>,
        output_summary: impl Into<String>,
    ) -> Result<()> {
        let _guard = self
            .idempotency_lock
            .lock()
            .map_err(|_| WarkamError::StorageError("Idempotency lock poisoned".into()))?;
        let key = key.into();
        let entry = IdempotencyEntry {
            key: key.clone(),
            output_summary: output_summary.into(),
            recorded_at: Utc::now(),
        };
        atomic_write_json(&self.operation_path(&key).with_extension("json"), &entry)?;
        let mut map = self.load_idempotency_map()?;
        map.insert(key, entry);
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
    use warkam_core::{EventSeverity, OperatingMode, TaskBudget};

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

    #[test]
    fn event_store_for_task_since_replays_newer_sequences() {
        let dir = std::env::temp_dir().join(format!("warkam_evt_{}", uuid::Uuid::new_v4()));
        let store = EventStore::open(dir.join("events.jsonl")).unwrap();
        let task_id = TaskId::new();
        for seq in 1..=5u64 {
            let ev = ExecutionEvent::new(
                Some(task_id.clone()),
                EventSeverity::Info,
                if seq % 2 == 0 {
                    EventKind::WorkerProgress
                } else {
                    EventKind::WorkUnitCompleted
                },
                "test",
                format!("event {seq}"),
                serde_json::json!({ "seq": seq }),
            )
            .with_sequence(seq * 7);
            store.append(&ev).unwrap();
        }
        let replayed = store.for_task_since(&task_id, 3, 10).unwrap();
        assert_eq!(replayed.len(), 2);
        assert_eq!(replayed[0].sequence, 28);
        assert_eq!(replayed[1].sequence, 35);
        assert_eq!(
            store.for_task_since(&task_id, 2, 1).unwrap()[0].sequence,
            21
        );
        assert!(store
            .for_task_since(&task_id, u64::MAX, 1)
            .unwrap()
            .is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod concurrency {
    use super::*;
    use crate::blackboard::{ArtifactBlackboard, BlackboardArtifact};
    use warkam_core::SquadId;

    #[test]
    fn claims_survive_reopen_and_independent_keys_survive_concurrency() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let db = TaskStateStore::open(&root).unwrap();
        let workers: Vec<_> = (0..16)
            .map(|i| {
                let db = db.clone();
                std::thread::spawn(move || {
                    db.record_idempotency(i.to_string(), "saved").unwrap();
                    db.claim_idempotency("effect").unwrap()
                })
            })
            .collect();
        assert_eq!(
            workers
                .into_iter()
                .map(|j| j.join().unwrap())
                .filter(|won| *won)
                .count(),
            1
        );
        let db = TaskStateStore::open(&root).unwrap();
        assert!(!db.claim_idempotency("effect").unwrap());
        for i in 0..16 {
            assert_eq!(
                db.check_idempotency(&i.to_string()).unwrap().as_deref(),
                Some("saved")
            );
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn concurrent_idempotency_and_cross_squad_conflict_detection() {
        let root = std::env::temp_dir().join(format!("warkam_conc_{}", uuid::Uuid::new_v4()));
        let store = TaskStateStore::open(&root).unwrap();
        let handles: Vec<_> = (0..24)
            .map(|idx| {
                let s = store.clone();
                std::thread::spawn(move || {
                    s.record_idempotency(format!("unit_{idx}"), format!("ok_{idx}"))
                        .unwrap();
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        let reloaded = TaskStateStore::open(&root).unwrap();
        for idx in 0..24 {
            assert_eq!(
                reloaded
                    .check_idempotency(&format!("unit_{idx}"))
                    .unwrap()
                    .as_deref(),
                Some(format!("ok_{idx}").as_str())
            );
        }
        let idemp_map = reloaded.load_idempotency_map().unwrap();
        assert_eq!(idemp_map.len(), 24);

        let board = ArtifactBlackboard::open(&root).unwrap();
        let task_id = TaskId::new();
        let sq_a = SquadId::new();
        let sq_b = SquadId::new();
        let a1 = BlackboardArtifact::new(
            task_id.clone(),
            Some(sq_a.clone()),
            None,
            None,
            "patch",
            "squad A edit",
            "fn a() {}",
            vec!["crates/warkam-core/src/task.rs".into(), "src/a.rs".into()],
            true,
        );
        let a2 = BlackboardArtifact::new(
            task_id.clone(),
            Some(sq_b.clone()),
            None,
            None,
            "patch",
            "squad B edit",
            "fn b() {}",
            vec![
                "crates\\warkam-core\\src\\task.rs".into(),
                "src/b.rs".into(),
            ],
            true,
        );
        board.publish(&a1).unwrap();
        board.publish(&a2).unwrap();

        let conflicts = board.detect_cross_squad_conflicts(&task_id).unwrap();
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].path, "crates/warkam-core/src/task.rs");
        assert_eq!(conflicts[0].squad_ids.len(), 2);
        let mut damaged = a1.clone();
        damaged.content.push_str("changed");
        board.publish(&damaged).unwrap();
        assert!(board.get(&task_id, &a1.id).is_err());
        assert!(!board
            .list_for_task(&task_id)
            .unwrap()
            .iter()
            .any(|item| item.id == a1.id));

        let _ = fs::remove_dir_all(&root);
    }
}
