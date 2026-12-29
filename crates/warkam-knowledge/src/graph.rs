//! Knowledge Intelligence (19), Resource-Adaptive Knowledge (20), and Dynamic Knowledge Compiler (21).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use warkam_core::{EpistemicStatus, KnowledgeNodeId, ResourceProfile, Result, WarkamError};

/// Multi-graph taxonomy supported by the Universal Knowledge Architecture (Section 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphKind {
    Knowledge,
    Hypergraph,
    GraphOfGraphs,
    Causal,
    Temporal,
    Evidence,
    Multimodal,
}

/// Active storage tier (Section 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeTier {
    Hot,
    Warm,
    Cold,
    Distributed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeNode {
    pub id: KnowledgeNodeId,
    pub subject: String,
    pub predicate: String,
    pub content: String,
    pub compressed_summary: Option<String>,
    pub is_lossy_compressed: bool,
    pub pinned_facts: Vec<String>,
    pub tier: KnowledgeTier,
    pub graph_kind: GraphKind,
    pub disciplines: Vec<String>,
    pub epistemic_status: EpistemicStatus,
    pub source_provenance: String,
    pub source_sha256: String,
    pub version: u32,
    pub priority: u8,
    pub updated_at: DateTime<Utc>,
    pub cold_archive_ref: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeEdge {
    pub from: KnowledgeNodeId,
    pub to: KnowledgeNodeId,
    pub relation: String,
    pub graph_kind: GraphKind,
    pub weight: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Contradiction {
    pub subject: String,
    pub predicate: String,
    pub node_a: KnowledgeNodeId,
    pub node_b: KnowledgeNodeId,
    pub value_a: String,
    pub value_b: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrityReport {
    pub total_nodes: usize,
    pub checked_archives: usize,
    pub missing_pinned_facts: Vec<(KnowledgeNodeId, String)>,
    pub digest_mismatches: Vec<KnowledgeNodeId>,
    pub healthy: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledKnowledgeView {
    pub objective: String,
    pub active_tier_limit: KnowledgeTier,
    pub selected_nodes: Vec<KnowledgeNode>,
    pub contradictions: Vec<Contradiction>,
    pub total_store_nodes: usize,
    pub estimated_bytes: usize,
}

/// Persistent provenance-tracked knowledge graph with cold-archive source preservation.
#[derive(Debug, Clone)]
pub struct KnowledgeGraph {
    root_dir: PathBuf,
    pub nodes: Vec<KnowledgeNode>,
    pub edges: Vec<KnowledgeEdge>,
}

impl KnowledgeGraph {
    pub fn open(root_dir: impl AsRef<Path>) -> Result<Self> {
        let root_dir = root_dir.as_ref().to_path_buf();
        fs::create_dir_all(root_dir.join("cold_archive"))?;
        let graph_path = root_dir.join("knowledge_graph.json");
        let (nodes, edges) = if graph_path.exists() {
            let bytes = fs::read(&graph_path)?;
            let data: PersistedGraph = serde_json::from_slice(&bytes)?;
            (data.nodes, data.edges)
        } else {
            (Vec::new(), Vec::new())
        };
        Ok(Self {
            root_dir,
            nodes,
            edges,
        })
    }

    pub fn persist(&self) -> Result<()> {
        let data = PersistedGraph {
            nodes: self.nodes.clone(),
            edges: self.edges.clone(),
        };
        let path = self.root_dir.join("knowledge_graph.json");
        warkam_core::atomic_write_json(&path, &data)
    }

    /// Inserts a node with SHA-256 semantic deduplication and full original source archival.
    #[allow(clippy::too_many_arguments)]
    pub fn add_node(
        &mut self,
        subject: impl Into<String>,
        predicate: impl Into<String>,
        content: impl Into<String>,
        pinned_facts: Vec<String>,
        graph_kind: GraphKind,
        disciplines: Vec<String>,
        epistemic_status: EpistemicStatus,
        source_provenance: impl Into<String>,
        priority: u8,
    ) -> Result<KnowledgeNode> {
        let content = content.into();
        let digest = sha256_hex(content.as_bytes());
        // Semantic/content deduplication by exact source hash.
        if let Some(existing) = self.nodes.iter().find(|n| n.source_sha256 == digest) {
            return Ok(existing.clone());
        }

        let id = KnowledgeNodeId::new();
        let archive_path = self
            .root_dir
            .join("cold_archive")
            .join(format!("{}.txt", id.as_str()));
        fs::write(&archive_path, content.as_bytes())?;

        let node = KnowledgeNode {
            id,
            subject: subject.into(),
            predicate: predicate.into(),
            content,
            compressed_summary: None,
            is_lossy_compressed: false,
            pinned_facts,
            tier: KnowledgeTier::Hot,
            graph_kind,
            disciplines,
            epistemic_status,
            source_provenance: source_provenance.into(),
            source_sha256: digest,
            version: 1,
            priority,
            updated_at: Utc::now(),
            cold_archive_ref: Some(archive_path.to_string_lossy().to_string()),
        };
        self.nodes.push(node.clone());
        self.persist()?;
        Ok(node)
    }

    pub fn add_edge(
        &mut self,
        from: KnowledgeNodeId,
        to: KnowledgeNodeId,
        relation: impl Into<String>,
        graph_kind: GraphKind,
        weight: f32,
    ) -> Result<()> {
        self.edges.push(KnowledgeEdge {
            from,
            to,
            relation: relation.into(),
            graph_kind,
            weight,
        });
        self.persist()
    }

    pub fn remove_node(&mut self, id: &KnowledgeNodeId) -> Result<bool> {
        let before = self.nodes.len();
        self.nodes.retain(|n| &n.id != id);
        if self.nodes.len() == before {
            return Ok(false);
        }
        self.edges.retain(|e| &e.from != id && &e.to != id);
        let archive = self
            .root_dir
            .join("cold_archive")
            .join(format!("{}.txt", id.as_str()));
        let _ = fs::remove_file(archive);
        self.persist()?;
        Ok(true)
    }

    /// Detects factual contradictions sharing the same subject & predicate with differing verified content.
    pub fn detect_contradictions(&self) -> Vec<Contradiction> {
        let mut by_key: HashMap<(String, String), Vec<&KnowledgeNode>> = HashMap::new();
        for node in &self.nodes {
            if node.epistemic_status == EpistemicStatus::Rejected {
                continue;
            }
            by_key
                .entry((node.subject.to_lowercase(), node.predicate.to_lowercase()))
                .or_default()
                .push(node);
        }
        let mut out = Vec::new();
        for ((subject, predicate), group) in by_key {
            if group.len() < 2 {
                continue;
            }
            for i in 0..group.len() {
                for j in (i + 1)..group.len() {
                    if group[i].source_sha256 != group[j].source_sha256 {
                        out.push(Contradiction {
                            subject: subject.clone(),
                            predicate: predicate.clone(),
                            node_a: group[i].id.clone(),
                            node_b: group[j].id.clone(),
                            value_a: group[i].content.chars().take(120).collect(),
                            value_b: group[j].content.chars().take(120).collect(),
                        });
                    }
                }
            }
        }
        out
    }

    /// Restores full original content from the cold archive (lossless recovery).
    pub fn reconstruct(&self, id: &KnowledgeNodeId) -> Result<String> {
        let node = self
            .nodes
            .iter()
            .find(|n| &n.id == id)
            .ok_or_else(|| WarkamError::NotFound(format!("knowledge node {}", id)))?;
        let Some(archive_ref) = &node.cold_archive_ref else {
            return Ok(node.content.clone());
        };
        let bytes = fs::read(archive_ref)?;
        let digest = sha256_hex(&bytes);
        if digest != node.source_sha256 {
            return Err(WarkamError::KnowledgeIntegrity(format!(
                "archive hash mismatch for node {}",
                id
            )));
        }
        Ok(String::from_utf8_lossy(&bytes).to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedGraph {
    nodes: Vec<KnowledgeNode>,
    edges: Vec<KnowledgeEdge>,
}

/// Resource-Adaptive Knowledge Engine (Subsystem 20): tiering, compression, paging, integrity.
#[derive(Debug, Clone, Default)]
pub struct ResourceAdaptiveKnowledgeEngine;

impl ResourceAdaptiveKnowledgeEngine {
    /// Distills a node while preserving pinned exact facts and marking compression as lossy.
    pub fn compress_node(node: &mut KnowledgeNode, max_chars: usize) {
        if node.content.chars().count() <= max_chars {
            node.compressed_summary = Some(node.content.clone());
            node.is_lossy_compressed = false;
            return;
        }
        // Keep exact pinned facts first, then fill remaining budget from leading content.
        let mut distilled = String::new();
        for fact in &node.pinned_facts {
            if !distilled.is_empty() {
                distilled.push_str(" | ");
            }
            distilled.push_str(fact);
        }
        let current_chars = distilled.chars().count();
        if current_chars < max_chars {
            let remaining = max_chars.saturating_sub(current_chars + 3);
            let lead: String = node.content.chars().take(remaining).collect();
            if !distilled.is_empty() {
                distilled.push_str(" | ");
            }
            distilled.push_str(&lead);
        }
        // Append any missing exact numeric tokens so values are never silently lost.
        for token in node.content.split_whitespace() {
            let has_digit = token.chars().any(|c| c.is_ascii_digit());
            if has_digit && !distilled.contains(token) {
                distilled.push(' ');
                distilled.push_str(token);
            }
        }
        node.compressed_summary = Some(distilled);
        node.is_lossy_compressed = true;
        node.version += 1;
        node.updated_at = Utc::now();
    }

    /// Reorganizes Hot/Warm/Cold tiers according to hardware resource profile.
    pub fn adapt_tiers(graph: &mut KnowledgeGraph, profile: ResourceProfile) -> Result<usize> {
        let mut changed = 0usize;
        for node in &mut graph.nodes {
            let new_tier = match profile {
                ResourceProfile::Critical => {
                    if node.priority >= 9 {
                        KnowledgeTier::Hot
                    } else if node.priority >= 6 {
                        KnowledgeTier::Warm
                    } else {
                        KnowledgeTier::Cold
                    }
                }
                ResourceProfile::Constrained => {
                    if node.priority >= 6 {
                        KnowledgeTier::Hot
                    } else if node.priority >= 3 {
                        KnowledgeTier::Warm
                    } else {
                        KnowledgeTier::Cold
                    }
                }
                ResourceProfile::Balanced => {
                    if node.priority >= 3 {
                        KnowledgeTier::Hot
                    } else {
                        KnowledgeTier::Warm
                    }
                }
                ResourceProfile::HighCapacity => KnowledgeTier::Hot,
            };

            if node.tier != new_tier {
                node.tier = new_tier;
                changed += 1;
            }
            if matches!(new_tier, KnowledgeTier::Warm | KnowledgeTier::Cold)
                && node.compressed_summary.is_none()
            {
                Self::compress_node(
                    node,
                    if new_tier == KnowledgeTier::Cold {
                        120
                    } else {
                        240
                    },
                );
            }
            if new_tier == KnowledgeTier::Hot {
                // Keep original representation accessible when resources recover.
                node.compressed_summary = None;
                node.is_lossy_compressed = false;
            }
        }
        if changed > 0 {
            graph.persist()?;
        }
        Ok(changed)
    }

    /// Validates that every pinned fact survived compression and every cold archive matches SHA-256.
    pub fn validate_integrity(graph: &KnowledgeGraph) -> IntegrityReport {
        let mut missing_pinned_facts = Vec::new();
        let mut digest_mismatches = Vec::new();
        let mut checked_archives = 0usize;

        for node in &graph.nodes {
            if let Some(summary) = &node.compressed_summary {
                for fact in &node.pinned_facts {
                    if !summary.contains(fact) {
                        missing_pinned_facts.push((node.id.clone(), fact.clone()));
                    }
                }
            }
            if let Some(archive_ref) = &node.cold_archive_ref {
                checked_archives += 1;
                match fs::read(archive_ref) {
                    Ok(bytes) if sha256_hex(&bytes) == node.source_sha256 => {}
                    _ => digest_mismatches.push(node.id.clone()),
                }
            }
        }

        let healthy = missing_pinned_facts.is_empty() && digest_mismatches.is_empty();
        IntegrityReport {
            total_nodes: graph.nodes.len(),
            checked_archives,
            missing_pinned_facts,
            digest_mismatches,
            healthy,
        }
    }
}

/// Dynamic Knowledge Compiler (Subsystem 21): builds task-specific minimal views.
#[derive(Debug, Clone, Default)]
pub struct DynamicKnowledgeCompiler;

impl DynamicKnowledgeCompiler {
    pub fn compile_view(
        graph: &KnowledgeGraph,
        objective: &str,
        disciplines: &[String],
        max_bytes: usize,
        active_tier_limit: KnowledgeTier,
    ) -> CompiledKnowledgeView {
        let terms: HashSet<String> = objective
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() >= 3)
            .map(str::to_string)
            .collect();
        let disc_lower: HashSet<String> = disciplines.iter().map(|d| d.to_lowercase()).collect();

        let mut scored: Vec<(usize, &KnowledgeNode)> = graph
            .nodes
            .iter()
            .filter_map(|n| {
                let hay = format!("{} {} {}", n.subject, n.predicate, n.content).to_lowercase();
                let term_hits = terms.iter().filter(|t| hay.contains(t.as_str())).count();
                let disc_hits = n
                    .disciplines
                    .iter()
                    .filter(|d| disc_lower.contains(&d.to_lowercase()))
                    .count();
                let score = term_hits * 2 + disc_hits * 3 + usize::from(n.priority / 4);
                if score > 0 {
                    Some((score, n))
                } else {
                    None
                }
            })
            .collect();
        scored.sort_by_key(|a| std::cmp::Reverse(a.0));

        let mut selected = Vec::new();
        let mut used = 0usize;
        for (_, node) in scored {
            let repr_len = node
                .compressed_summary
                .as_ref()
                .map_or(node.content.len(), String::len);
            if used + repr_len > max_bytes && !selected.is_empty() {
                break;
            }
            used += repr_len;
            selected.push(node.clone());
        }

        let contradictions = graph.detect_contradictions();
        CompiledKnowledgeView {
            objective: objective.to_string(),
            active_tier_limit,
            selected_nodes: selected,
            contradictions,
            total_store_nodes: graph.nodes.len(),
            estimated_bytes: used,
        }
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_compression_preserves_pinned_facts_and_lossless_archive() {
        let dir = std::env::temp_dir().join(format!("warkam_knw_{}", uuid::Uuid::new_v4()));
        let mut graph = KnowledgeGraph::open(&dir).unwrap();
        let body = "Long technical specification describing telemetry rules. ".repeat(15)
            + "Max voltage is 5.25V and timeout is 120ms.";
        let node = graph
            .add_node(
                "hardware",
                "limits",
                body.clone(),
                vec!["5.25V".to_string(), "120ms".to_string()],
                GraphKind::Evidence,
                vec!["engineering".to_string()],
                EpistemicStatus::VerifiedFact,
                "unit-test",
                2,
            )
            .unwrap();

        let changed =
            ResourceAdaptiveKnowledgeEngine::adapt_tiers(&mut graph, ResourceProfile::Critical)
                .unwrap();
        assert!(changed > 0);
        assert_eq!(graph.nodes[0].tier, KnowledgeTier::Cold);
        assert!(graph.nodes[0].is_lossy_compressed);

        let report = ResourceAdaptiveKnowledgeEngine::validate_integrity(&graph);
        assert!(report.healthy);

        // Lossless reconstruction from cold archive returns the exact original string.
        let restored = graph.reconstruct(&node.id).unwrap();
        assert_eq!(restored, body);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_contradictions() {
        let dir = std::env::temp_dir().join(format!("warkam_knw_c_{}", uuid::Uuid::new_v4()));
        let mut graph = KnowledgeGraph::open(&dir).unwrap();
        graph
            .add_node(
                "drug_x",
                "max_dose",
                "500mg daily",
                vec![],
                GraphKind::Evidence,
                vec!["medicine".into()],
                EpistemicStatus::VerifiedFact,
                "src-a",
                8,
            )
            .unwrap();
        graph
            .add_node(
                "drug_x",
                "max_dose",
                "1000mg daily",
                vec![],
                GraphKind::Evidence,
                vec!["medicine".into()],
                EpistemicStatus::VerifiedFact,
                "src-b",
                8,
            )
            .unwrap();
        assert_eq!(graph.detect_contradictions().len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
