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

    pub fn export_json(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(&self.items)?)
    }

    /// Formats profile items for LLM prompt injection:
    /// - `core_directive`: concise personalization instruction (name, role, language, tone, style, custom instructions)
    /// - `profile_block`: structured user background keeping epistemic labels explicit so beliefs stay separate from facts
    pub fn format_for_prompt(&self) -> (Option<String>, Option<String>) {
        if self.items.is_empty() {
            return (None, None);
        }
        let get = |cats: &[&str]| -> Option<&str> {
            self.items
                .iter()
                .find(|i| cats.iter().any(|c| i.category.eq_ignore_ascii_case(c)))
                .map(|i| i.value.trim())
                .filter(|v| !v.is_empty())
        };
        let mut directive_parts: Vec<String> = Vec::new();
        if let Some(name) = get(&["name", "display_name"]) {
            directive_parts.push(format!("Address the user as '{name}'."));
        }
        if let Some(role) = get(&["role", "occupation"]) {
            directive_parts.push(format!("User role: {role}."));
        }
        if let Some(lang) = get(&["language"]) {
            directive_parts.push(format!("Preferred language: {lang}."));
        }
        if let Some(tone) = get(&["tone"]) {
            directive_parts.push(format!("Preferred tone: {tone}."));
        }
        if let Some(style) = get(&["response_style", "style"]) {
            directive_parts.push(format!("Response style: {style}."));
        }
        if let Some(inst) = get(&["custom_instructions", "instructions"]) {
            directive_parts.push(format!("User custom instructions: {inst}"));
        }

        let core_cats = [
            "name",
            "display_name",
            "role",
            "occupation",
            "language",
            "tone",
            "response_style",
            "style",
            "custom_instructions",
            "instructions",
        ];
        let mut background_lines: Vec<String> = Vec::new();
        for item in &self.items {
            if core_cats
                .iter()
                .any(|c| item.category.eq_ignore_ascii_case(c))
            {
                continue;
            }
            let status = format!("{:?}", item.epistemic_status);
            background_lines.push(format!(
                "- [{} | {}] {}: {}",
                item.category, status, item.key, item.value
            ));
        }

        let directive = if directive_parts.is_empty() {
            None
        } else {
            Some(format!(
                "User personalization profile: {}",
                directive_parts.join(" ")
            ))
        };
        let background = if background_lines.is_empty() {
            None
        } else {
            Some(format!(
                "User background (keep preferences, beliefs, hypotheses, and verified facts distinct):\n{}",
                background_lines.join("\n")
            ))
        };
        (directive, background)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_personalization_directive_and_epistemic_background() {
        let dir = std::env::temp_dir().join(format!("warkam_prof_test_{}", uuid::Uuid::new_v4()));
        let mut profile = UserKnowledgeProfile::open(dir.join("user.json")).expect("open profile");
        profile
            .upsert(
                "name",
                "display_name",
                "Pankaj",
                EpistemicStatus::VerifiedFact,
            )
            .expect("upsert name");
        profile
            .upsert(
                "tone",
                "default",
                "direct and technical",
                EpistemicStatus::UserPreference,
            )
            .expect("upsert tone");
        profile
            .upsert(
                "interest",
                "rust",
                "Embedded Rust",
                EpistemicStatus::UserPreference,
            )
            .expect("upsert interest");
        profile
            .upsert(
                "expertise",
                "ml",
                "Local GGUF inference",
                EpistemicStatus::UserBelief,
            )
            .expect("upsert belief");

        let (directive, bg) = profile.format_for_prompt();
        let dir_txt = directive.expect("directive present");
        let bg_txt = bg.expect("background present");
        assert!(dir_txt.contains("Pankaj"));
        assert!(dir_txt.contains("direct and technical"));
        assert!(bg_txt.contains("Embedded Rust"));
        assert!(bg_txt.contains("UserBelief"));
        assert!(bg_txt.contains("UserPreference"));
        let _ = fs::remove_dir_all(dir);
    }
}
