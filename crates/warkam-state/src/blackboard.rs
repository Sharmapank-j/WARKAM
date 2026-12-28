//! Atomic per-(TaskId, ArtifactId) blackboard for cross-squad artifact sharing and conflict detection.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use warkam_core::{
    atomic_write_json, AgentId, ArtifactId, Result, SquadId, TaskId, WarkamError, WorkUnitId,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlackboardArtifact {
    pub id: ArtifactId,
    pub task_id: TaskId,
    #[serde(default)]
    pub squad_id: Option<SquadId>,
    #[serde(default)]
    pub work_unit_id: Option<WorkUnitId>,
    #[serde(default)]
    pub producer_agent_id: Option<AgentId>,
    pub kind: String,
    pub summary: String,
    pub content: String,
    #[serde(default)]
    pub touched_paths: Vec<String>,
    #[serde(default)]
    pub verified: bool,
    pub sha256_digest: String,
    pub created_at: DateTime<Utc>,
}

impl BlackboardArtifact {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        task_id: TaskId,
        squad_id: Option<SquadId>,
        work_unit_id: Option<WorkUnitId>,
        producer_agent_id: Option<AgentId>,
        kind: impl Into<String>,
        summary: impl Into<String>,
        content: impl Into<String>,
        touched_paths: Vec<String>,
        verified: bool,
    ) -> Self {
        let content = content.into();
        let mut hasher = Sha256::new();
        hasher.update(content.as_bytes());
        let sha256_digest = hex::encode(hasher.finalize());
        Self {
            id: ArtifactId::new(),
            task_id,
            squad_id,
            work_unit_id,
            producer_agent_id,
            kind: kind.into(),
            summary: summary.into(),
            content,
            touched_paths,
            verified,
            sha256_digest,
            created_at: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchConflict {
    pub path: String,
    pub squad_ids: Vec<SquadId>,
    pub artifact_ids: Vec<ArtifactId>,
}

/// Pure-Rust filesystem blackboard storing one atomic JSON file per `(TaskId, ArtifactId)`.
#[derive(Debug, Clone)]
pub struct ArtifactBlackboard {
    root_dir: PathBuf,
}

impl ArtifactBlackboard {
    pub fn open(root_dir: impl AsRef<Path>) -> Result<Self> {
        let root_dir = root_dir.as_ref().join("blackboard");
        fs::create_dir_all(&root_dir)?;
        Ok(Self { root_dir })
    }

    fn task_dir(&self, task_id: &TaskId) -> PathBuf {
        self.root_dir.join(task_id.as_str())
    }

    fn artifact_path(&self, task_id: &TaskId, artifact_id: &ArtifactId) -> PathBuf {
        self.task_dir(task_id)
            .join(format!("{}.json", artifact_id.as_str()))
    }

    pub fn publish(&self, artifact: &BlackboardArtifact) -> Result<()> {
        let path = self.artifact_path(&artifact.task_id, &artifact.id);
        atomic_write_json(&path, artifact)
    }

    pub fn get(&self, task_id: &TaskId, artifact_id: &ArtifactId) -> Result<BlackboardArtifact> {
        let path = self.artifact_path(task_id, artifact_id);
        if !path.exists() {
            return Err(WarkamError::NotFound(format!(
                "artifact {} for task {}",
                artifact_id, task_id
            )));
        }
        let bytes = fs::read(&path)?;
        let item: BlackboardArtifact = serde_json::from_slice(&bytes)?;
        if &item.task_id != task_id
            || &item.id != artifact_id
            || hex::encode(Sha256::digest(item.content.as_bytes())) != item.sha256_digest
        {
            return Err(WarkamError::StorageError(
                "Invalid blackboard artifact".into(),
            ));
        }
        Ok(item)
    }

    pub fn list_for_task(&self, task_id: &TaskId) -> Result<Vec<BlackboardArtifact>> {
        let dir = self.task_dir(task_id);
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut artifacts = Vec::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                let bytes = fs::read(&path)?;
                if let Ok(item) = serde_json::from_slice::<BlackboardArtifact>(&bytes) {
                    if &item.task_id == task_id
                        && self.artifact_path(task_id, &item.id) == path
                        && hex::encode(Sha256::digest(item.content.as_bytes()))
                            == item.sha256_digest
                    {
                        artifacts.push(item);
                    }
                }
            }
        }
        artifacts.sort_by_key(|a| a.created_at);
        Ok(artifacts)
    }

    pub fn list_for_squad(
        &self,
        task_id: &TaskId,
        squad_id: &SquadId,
    ) -> Result<Vec<BlackboardArtifact>> {
        Ok(self
            .list_for_task(task_id)?
            .into_iter()
            .filter(|a| a.squad_id.as_ref() == Some(squad_id))
            .collect())
    }

    pub fn list_verified_for_task(&self, task_id: &TaskId) -> Result<Vec<BlackboardArtifact>> {
        Ok(self
            .list_for_task(task_id)?
            .into_iter()
            .filter(|a| a.verified)
            .collect())
    }

    pub fn list_verified_for_squad(
        &self,
        task_id: &TaskId,
        squad_id: &SquadId,
    ) -> Result<Vec<BlackboardArtifact>> {
        Ok(self
            .list_for_squad(task_id, squad_id)?
            .into_iter()
            .filter(|a| a.verified)
            .collect())
    }

    /// Detects overlapping `touched_paths` written by two or more distinct squads.
    pub fn detect_cross_squad_conflicts(&self, task_id: &TaskId) -> Result<Vec<BranchConflict>> {
        let artifacts = self.list_for_task(task_id)?;
        let mut by_path: BTreeMap<String, (BTreeSet<SquadId>, BTreeSet<ArtifactId>)> =
            BTreeMap::new();
        for artifact in artifacts {
            let Some(squad_id) = artifact.squad_id else {
                continue;
            };
            for raw_path in artifact.touched_paths {
                let normalized = normalize_touched_path(&raw_path);
                if normalized.is_empty() {
                    continue;
                }
                let entry = by_path.entry(normalized).or_default();
                entry.0.insert(squad_id.clone());
                entry.1.insert(artifact.id.clone());
            }
        }
        let mut conflicts = Vec::new();
        for (path, (squads, artifact_ids)) in by_path {
            if squads.len() >= 2 {
                conflicts.push(BranchConflict {
                    path,
                    squad_ids: squads.into_iter().collect(),
                    artifact_ids: artifact_ids.into_iter().collect(),
                });
            }
        }
        Ok(conflicts)
    }
}

fn normalize_touched_path(raw: &str) -> String {
    let unified = raw.trim().replace('\\', "/");
    unified.trim_start_matches("./").to_string()
}
