//! Context Virtualization Engine (Subsystem 17): 8-layer hierarchy with budgeting and dedup.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextLayer {
    ProtectedPolicies = 0,
    CurrentObjective = 1,
    ActiveWorkingContext = 2,
    ExternalEvidence = 3,
    PersistentProjectKnowledge = 4,
    UserKnowledge = 5,
    CompressedExecutionHistory = 6,
    ArchivedInformation = 7,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextSegment {
    pub layer: ContextLayer,
    pub label: String,
    pub content: String,
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualizedContext {
    pub budget_bytes: usize,
    pub used_bytes: usize,
    #[serde(default)]
    pub budget_overflow_bytes: usize,
    pub included: Vec<ContextSegment>,
    pub dropped_count: usize,
    pub deduplicated_count: usize,
    pub compacted_count: usize,
    pub cache_prefix_sha256: String,
}

#[derive(Debug, Clone, Default)]
pub struct ContextVirtualizationEngine;

impl ContextVirtualizationEngine {
    /// Virtualizes segments into a strict byte budget: protected/objective layers first,
    /// deduplicates exact payloads, compacts lower layers when tight, and computes a cache prefix hash.
    pub fn build(mut segments: Vec<ContextSegment>, budget_bytes: usize) -> VirtualizedContext {
        segments.sort_by_key(|s| (!s.pinned, s.layer));

        let mut seen = HashSet::new();
        let mut included = Vec::new();
        let mut used_bytes = 0usize;
        let mut dropped_count = 0usize;
        let mut deduplicated_count = 0usize;
        let mut compacted_count = 0usize;

        for mut seg in segments {
            let sig = seg.content.trim().to_string();
            if !seen.insert(sig) {
                deduplicated_count += 1;
                continue;
            }
            let len = seg.content.len();
            if used_bytes + len <= budget_bytes {
                used_bytes += len;
                included.push(seg);
            } else if seg.pinned || seg.layer <= ContextLayer::CurrentObjective {
                // Always retain core protected/objective layers (byte-safe UTF-8 truncation).
                let allow = budget_bytes.saturating_sub(used_bytes);
                if allow == 0 {
                    dropped_count += 1;
                    continue;
                }
                if seg.content.len() > allow {
                    seg.content = truncate_to_utf8_bytes(&seg.content, allow).to_string();
                    compacted_count += 1;
                }
                used_bytes += seg.content.len();
                included.push(seg);
            } else {
                let remaining = budget_bytes.saturating_sub(used_bytes);
                const SUFFIX: &str = "...[compacted]";
                if remaining >= 80 {
                    let take = remaining.saturating_sub(SUFFIX.len());
                    let mut truncated = truncate_to_utf8_bytes(&seg.content, take).to_string();
                    truncated.push_str(SUFFIX);
                    used_bytes += truncated.len();
                    seg.content = truncated;
                    compacted_count += 1;
                    included.push(seg);
                } else {
                    dropped_count += 1;
                }
            }
        }

        // Compute stable prefix hash over ProtectedPolicies + CurrentObjective for KV/prompt cache reuse.
        let mut hasher = Sha256::new();
        for seg in &included {
            if seg.layer <= ContextLayer::CurrentObjective {
                hasher.update([seg.layer as u8]);
                hasher.update(seg.content.as_bytes());
            }
        }
        let cache_prefix_sha256 = hex::encode(hasher.finalize());
        let budget_overflow_bytes = used_bytes.saturating_sub(budget_bytes);

        VirtualizedContext {
            budget_bytes,
            used_bytes,
            budget_overflow_bytes,
            included,
            dropped_count,
            deduplicated_count,
            compacted_count,
            cache_prefix_sha256,
        }
    }
}

fn truncate_to_utf8_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut idx = max_bytes;
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    &s[..idx]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_content_cannot_overrun_exhausted_budget() {
        let segment = ContextSegment {
            layer: ContextLayer::CurrentObjective,
            label: "input".into(),
            content: "abc".into(),
            pinned: true,
        };
        let ctx = ContextVirtualizationEngine::build(vec![segment], 0);
        assert!(ctx.included.is_empty());
        assert_eq!(ctx.used_bytes, 0);
    }

    #[test]
    fn enforces_strict_byte_budget_on_multibyte_unicode() {
        let segs = vec![
            ContextSegment {
                layer: ContextLayer::ProtectedPolicies,
                label: "p".into(),
                content: "policy".into(),
                pinned: true,
            },
            ContextSegment {
                layer: ContextLayer::UserKnowledge,
                label: "u".into(),
                content: "αβγδεζηθικλμνξοπρστυφχψω×°".repeat(12),
                pinned: false,
            },
        ];
        let v = ContextVirtualizationEngine::build(segs, 140);
        assert!(v.used_bytes <= 140);
        assert_eq!(v.budget_overflow_bytes, 0);
        assert_eq!(v.compacted_count, 1);
    }
}
