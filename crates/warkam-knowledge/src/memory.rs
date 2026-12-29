//! Hierarchical Memory Engine (18) supporting all 11 memory classes and full user controls.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use warkam_core::{EpistemicStatus, MemoryId, Result, WarkamError};

/// All 11 required memory categories (Section 11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryKind {
    Episodic,
    Semantic,
    Procedural,
    Project,
    Failure,
    Evidence,
    Creative,
    Research,
    Device,
    Performance,
    Evolutionary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEntry {
    pub id: MemoryId,
    pub kind: MemoryKind,
    pub title: String,
    pub content: String,
    pub tags: Vec<String>,
    pub epistemic_status: EpistemicStatus,
    pub source: String,
    pub pinned: bool,
    pub retention_days: Option<u32>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub revision: u32,
}

#[derive(Debug, Clone)]
pub struct MemoryStore {
    path: PathBuf,
    entries: Vec<MemoryEntry>,
}

impl MemoryStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let entries = if path.exists() {
            let bytes = fs::read(&path)?;
            if bytes.is_empty() {
                Vec::new()
            } else {
                serde_json::from_slice(&bytes)?
            }
        } else {
            Vec::new()
        };
        Ok(Self { path, entries })
    }

    pub fn persist(&self) -> Result<()> {
        warkam_core::atomic_write_json(&self.path, &self.entries)
    }

    pub fn record(
        &mut self,
        kind: MemoryKind,
        title: impl Into<String>,
        content: impl Into<String>,
        tags: Vec<String>,
        epistemic_status: EpistemicStatus,
        source: impl Into<String>,
        pinned: bool,
    ) -> Result<MemoryEntry> {
        let now = Utc::now();
        let entry = MemoryEntry {
            id: MemoryId::new(),
            kind,
            title: title.into(),
            content: content.into(),
            tags,
            epistemic_status,
            source: source.into(),
            pinned,
            retention_days: None,
            created_at: now,
            updated_at: now,
            revision: 1,
        };
        self.entries.push(entry.clone());
        self.persist()?;
        Ok(entry)
    }

    pub fn list(&self, kind: Option<MemoryKind>) -> Vec<&MemoryEntry> {
        self.entries
            .iter()
            .filter(|e| kind.is_none_or(|k| e.kind == k))
            .collect()
    }

    pub fn inspect(&self, id: &MemoryId) -> Option<&MemoryEntry> {
        self.entries.iter().find(|e| &e.id == id)
    }

    /// User control: correct an existing memory entry with revision tracking.
    pub fn correct(
        &mut self,
        id: &MemoryId,
        new_content: impl Into<String>,
        note: &str,
    ) -> Result<MemoryEntry> {
        let entry = self
            .entries
            .iter_mut()
            .find(|e| &e.id == id)
            .ok_or_else(|| WarkamError::NotFound(format!("memory {}", id)))?;
        entry.content = new_content.into();
        entry.tags.push(format!("corrected:{note}"));
        entry.revision += 1;
        entry.updated_at = Utc::now();
        let cloned = entry.clone();
        self.persist()?;
        Ok(cloned)
    }

    /// User control: permanently delete a memory entry.
    pub fn delete(&mut self, id: &MemoryId) -> Result<bool> {
        let before = self.entries.len();
        self.entries.retain(|e| &e.id != id);
        let removed = self.entries.len() != before;
        if removed {
            self.persist()?;
        }
        Ok(removed)
    }

    /// User control: export all memories as JSON.
    pub fn export_json(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(&self.entries)?)
    }

    /// Retention control: removes unpinned entries older than their retention window.
    pub fn apply_retention(&mut self) -> Result<usize> {
        let now = Utc::now();
        let before = self.entries.len();
        self.entries.retain(|e| {
            if e.pinned {
                return true;
            }
            match e.retention_days {
                Some(days) => now - e.updated_at <= Duration::days(i64::from(days)),
                None => true,
            }
        });
        let removed = before - self.entries.len();
        if removed > 0 {
            self.persist()?;
        }
        Ok(removed)
    }

    /// User control: update title/content/kind/epistemic status/pinned/retention with revision bump.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        id: &MemoryId,
        title: Option<String>,
        content: Option<String>,
        kind: Option<MemoryKind>,
        epistemic_status: Option<EpistemicStatus>,
        pinned: Option<bool>,
        retention_days: Option<Option<u32>>,
    ) -> Result<MemoryEntry> {
        let entry = self
            .entries
            .iter_mut()
            .find(|e| &e.id == id)
            .ok_or_else(|| WarkamError::NotFound(format!("memory {}", id)))?;
        if let Some(t) = title {
            let trimmed = t.trim();
            if !trimmed.is_empty() {
                entry.title = trimmed.to_string();
            }
        }
        if let Some(c) = content {
            let trimmed = c.trim();
            if !trimmed.is_empty() {
                entry.content = trimmed.to_string();
            }
        }
        if let Some(k) = kind {
            entry.kind = k;
        }
        if let Some(ep) = epistemic_status {
            entry.epistemic_status = ep;
        }
        if let Some(p) = pinned {
            entry.pinned = p;
        }
        if let Some(days) = retention_days {
            entry.retention_days = days;
        }
        entry.revision += 1;
        entry.updated_at = Utc::now();
        let cloned = entry.clone();
        self.persist()?;
        Ok(cloned)
    }

    /// Selective keyword retrieval with scoring over title, content, and tags.
    /// Pinned memories are always retained (newest-first, up to `top_k`) even without keyword overlap.
    pub fn retrieve(&self, query: &str, top_k: usize) -> Vec<&MemoryEntry> {
        if top_k == 0 {
            return Vec::new();
        }
        let mut pinned: Vec<&MemoryEntry> = self.entries.iter().filter(|e| e.pinned).collect();
        pinned.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
        let mut out: Vec<&MemoryEntry> = pinned.into_iter().take(top_k).collect();
        if out.len() >= top_k {
            return out;
        }
        let remaining = top_k - out.len();

        let terms: Vec<String> = query
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| t.len() >= 3)
            .map(str::to_string)
            .collect();
        if terms.is_empty() {
            let mut rest: Vec<&MemoryEntry> = self.entries.iter().filter(|e| !e.pinned).collect();
            rest.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
            out.extend(rest.into_iter().take(remaining));
            return out;
        }
        let mut scored: Vec<(usize, &MemoryEntry)> = self
            .entries
            .iter()
            .filter(|e| !e.pinned)
            .filter_map(|e| {
                let hay = format!("{} {} {}", e.title, e.content, e.tags.join(" ")).to_lowercase();
                let score = terms.iter().filter(|t| hay.contains(t.as_str())).count();
                if score > 0 {
                    Some((score, e))
                } else {
                    None
                }
            })
            .collect();
        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.updated_at.cmp(&a.1.updated_at))
        });
        out.extend(scored.into_iter().take(remaining).map(|(_, e)| e));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_memories_survive_unrelated_queries_and_updates_bump_revision() {
        let dir = std::env::temp_dir().join(format!("warkam_mem_test_{}", uuid::Uuid::new_v4()));
        let mut store = MemoryStore::open(dir.join("memory.json")).expect("open memory store");
        let pinned = store
            .record(
                MemoryKind::Procedural,
                "Concise rule",
                "Always answer concisely with concrete examples.",
                vec!["style".into()],
                EpistemicStatus::UserPreference,
                "user",
                true,
            )
            .expect("record pinned");
        let _ = store
            .record(
                MemoryKind::Semantic,
                "Unrelated note",
                "Bananas ripen faster near apples.",
                vec![],
                EpistemicStatus::VerifiedFact,
                "user",
                false,
            )
            .expect("record unpinned");

        let hits = store.retrieve("quantum field renormalization", 5);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, pinned.id);

        let updated = store
            .update(
                &pinned.id,
                None,
                Some("Always use short bullet points.".into()),
                None,
                Some(EpistemicStatus::UserPreference),
                Some(false),
                Some(Some(30)),
            )
            .expect("update memory");
        assert_eq!(updated.revision, 2);
        assert!(!updated.pinned);
        assert_eq!(updated.retention_days, Some(30));
        assert!(store.retrieve("quantum field", 5).is_empty());
        let _ = fs::remove_dir_all(dir);
    }
}
