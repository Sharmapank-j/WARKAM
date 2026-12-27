//! User Knowledge Intelligence (Subsystem 23) keeping beliefs, prefs, hypotheses, and facts distinct.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use warkam_core::{EpistemicStatus, Result};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserKnowledgeItem {
    pub category: String,
    pub key: String,
    pub value: String,
    pub epistemic_status: EpistemicStatus,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct UserKnowledgeProfile {
    path: PathBuf,
    pub items: Vec<UserKnowledgeItem>,
}

impl UserKnowledgeProfile {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let items = if path.exists() {
            serde_json::from_slice(&fs::read(&path)?)?
        } else {
            Vec::new()
        };
        Ok(Self { path, items })
    }

    pub fn upsert(
        &mut self,
        category: impl Into<String>,
        key: impl Into<String>,
        value: impl Into<String>,
        epistemic_status: EpistemicStatus,
    ) -> Result<()> {
        let category = category.into();
        let key = key.into();
        let value = value.into();
        if let Some(existing) = self
            .items
            .iter_mut()
            .find(|i| i.category == category && i.key == key)
        {
            existing.value = value;
            existing.epistemic_status = epistemic_status;
            existing.updated_at = Utc::now();
        } else {
            self.items.push(UserKnowledgeItem {
                category,
                key,
                value,
                epistemic_status,
                updated_at: Utc::now(),
            });
        }
        warkam_core::atomic_write_json(&self.path, &self.items)
    }

    pub fn remove(&mut self, category: &str, key: &str) -> Result<bool> {
        let before = self.items.len();
        self.items
            .retain(|i| !(i.category == category && i.key == key));
        let removed = self.items.len() != before;
        if removed {
            warkam_core::atomic_write_json(&self.path, &self.items)?;
        }
        Ok(removed)
    }

    pub fn verified_facts(&self) -> Vec<&UserKnowledgeItem> {
        self.items
            .iter()
            .filter(|i| i.epistemic_status == EpistemicStatus::VerifiedFact)
            .collect()
    }
}
