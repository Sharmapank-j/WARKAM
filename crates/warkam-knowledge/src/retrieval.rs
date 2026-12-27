//! Pure-Rust full-text inverted index (`FullTextStoreBackend`), cosine vector store
//! (`VectorStoreBackend`), and Reciprocal Rank Fusion hybrid retrieval.
//!
//! Note: `hash_embed_text` is a deterministic lexical feature-hashing baseline embedding,
//! NOT a neural semantic embedding model. Swap in an embedding model when available.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::sync::RwLock;
use warkam_core::{
    FullTextStoreBackend, ImplementationStatus, Result, VectorStoreBackend, WarkamError,
};

fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 2)
        .map(str::to_string)
        .collect()
}

/// Deterministic normalized feature-hashing baseline embedding (lexical, not neural).
pub fn hash_embed_text(text: &str, dims: usize) -> Vec<f32> {
    let mut vec = vec![0.0f32; dims.max(1)];
    for tok in tokenize(text) {
        let mut h = Sha256::new();
        h.update(tok.as_bytes());
        let digest = h.finalize();
        let idx =
            (u32::from_le_bytes([digest[0], digest[1], digest[2], digest[3]]) as usize) % vec.len();
        let sign = if digest[4] & 1 == 0 { 1.0 } else { -1.0 };
        vec[idx] += sign;
    }
    let norm = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 0.0 {
        for v in &mut vec {
            *v /= norm;
        }
    }
    vec
}

fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0f32;
    let mut na = 0.0f32;
    let mut nb = 0.0f32;
    for (x, y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    let denom = na.sqrt() * nb.sqrt();
    if denom > 0.0 {
        dot / denom
    } else {
        0.0
    }
}

/// Pure-Rust in-memory full-text inverted index implementing `FullTextStoreBackend`.
#[derive(Debug, Default)]
pub struct InMemoryFullTextStore {
    docs: RwLock<HashMap<String, HashMap<String, u32>>>,
    doc_lens: RwLock<HashMap<String, usize>>,
}

impl InMemoryFullTextStore {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl FullTextStoreBackend for InMemoryFullTextStore {
    fn backend_name(&self) -> &str {
        "pure-rust-inverted-index"
    }

    fn status(&self) -> ImplementationStatus {
        ImplementationStatus::Tested
    }

    async fn index_document(&self, id: &str, text: &str) -> Result<()> {
        let tokens = tokenize(text);
        let len = tokens.len().max(1);
        let mut tf: HashMap<String, u32> = HashMap::new();
        for tok in tokens {
            *tf.entry(tok).or_insert(0) += 1;
        }
        self.docs
            .write()
            .map_err(|_| WarkamError::StorageError("full-text lock poisoned".to_string()))?
            .insert(id.to_string(), tf);
        self.doc_lens
            .write()
            .map_err(|_| WarkamError::StorageError("full-text lens lock poisoned".to_string()))?
            .insert(id.to_string(), len);
        Ok(())
    }

    async fn search(&self, query: &str, top_k: usize) -> Result<Vec<(String, f32)>> {
        let q_tokens: HashSet<String> = tokenize(query).into_iter().collect();
        if q_tokens.is_empty() || top_k == 0 {
            return Ok(Vec::new());
        }
        let docs = self
            .docs
            .read()
            .map_err(|_| WarkamError::StorageError("full-text lock poisoned".to_string()))?;
        let lens = self
            .doc_lens
            .read()
            .map_err(|_| WarkamError::StorageError("full-text lens lock poisoned".to_string()))?;
        let total_docs = docs.len() as f32;
        if total_docs == 0.0 {
            return Ok(Vec::new());
        }

        let mut df: HashMap<&str, f32> = HashMap::new();
        for term in &q_tokens {
            let count = docs.values().filter(|tf| tf.contains_key(term)).count() as f32;
            df.insert(term.as_str(), count);
        }

        let mut scores: Vec<(String, f32)> = docs
            .iter()
            .filter_map(|(id, tf)| {
                let dlen = *lens.get(id).unwrap_or(&1) as f32;
                let mut score = 0.0f32;
                for term in &q_tokens {
                    if let Some(&freq) = tf.get(term) {
                        let doc_freq = *df.get(term.as_str()).unwrap_or(&1.0);
                        let idf = ((total_docs + 1.0) / (doc_freq + 0.5)).ln() + 1.0;
                        score += ((freq as f32) / dlen) * idf;
                    }
                }
                if score > 0.0 {
                    Some((id.clone(), score))
                } else {
                    None
                }
            })
            .collect();
        scores.sort_by(|a, b| b.1.total_cmp(&a.1));
        scores.truncate(top_k);
        Ok(scores)
    }

    async fn remove_document(&self, id: &str) -> Result<()> {
        self.docs
            .write()
            .map_err(|_| WarkamError::StorageError("full-text lock poisoned".to_string()))?
            .remove(id);
        self.doc_lens
            .write()
            .map_err(|_| WarkamError::StorageError("full-text lens lock poisoned".to_string()))?
            .remove(id);
        Ok(())
    }

    async fn clear(&self) -> Result<()> {
        self.docs
            .write()
            .map_err(|_| WarkamError::StorageError("full-text lock poisoned".to_string()))?
            .clear();
        self.doc_lens
            .write()
            .map_err(|_| WarkamError::StorageError("full-text lens lock poisoned".to_string()))?
            .clear();
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VectorEntry {
    embedding: Vec<f32>,
    metadata: Value,
}

/// Pure-Rust in-memory cosine-similarity vector store implementing `VectorStoreBackend`.
#[derive(Debug, Default)]
pub struct InMemoryVectorStore {
    dims: Option<usize>,
    entries: RwLock<HashMap<String, VectorEntry>>,
}

impl InMemoryVectorStore {
    pub fn new(dims: Option<usize>) -> Self {
        Self {
            dims,
            entries: RwLock::new(HashMap::new()),
        }
    }
}

#[async_trait]
impl VectorStoreBackend for InMemoryVectorStore {
    fn backend_name(&self) -> &str {
        "pure-rust-cosine-memory"
    }

    fn status(&self) -> ImplementationStatus {
        ImplementationStatus::Tested
    }

    async fn upsert(&self, id: &str, embedding: &[f32], metadata: Value) -> Result<()> {
        if embedding.is_empty() {
            return Err(WarkamError::Validation(
                "embedding must not be empty".to_string(),
            ));
        }
        if let Some(expected) = self.dims {
            if embedding.len() != expected {
                return Err(WarkamError::Validation(format!(
                    "embedding dimension mismatch: expected {expected}, got {}",
                    embedding.len()
                )));
            }
        }
        self.entries
            .write()
            .map_err(|_| WarkamError::StorageError("vector lock poisoned".to_string()))?
            .insert(
                id.to_string(),
                VectorEntry {
                    embedding: embedding.to_vec(),
                    metadata,
                },
            );
        Ok(())
    }

    async fn query(&self, embedding: &[f32], top_k: usize) -> Result<Vec<(String, f32)>> {
        if top_k == 0 || embedding.is_empty() {
            return Ok(Vec::new());
        }
        let entries = self
            .entries
            .read()
            .map_err(|_| WarkamError::StorageError("vector lock poisoned".to_string()))?;
        let mut scores: Vec<(String, f32)> = entries
            .iter()
            .map(|(id, e)| (id.clone(), cosine_similarity(embedding, &e.embedding)))
            .collect();
        scores.sort_by(|a, b| b.1.total_cmp(&a.1));
        scores.truncate(top_k);
        Ok(scores)
    }

    async fn remove_document(&self, id: &str) -> Result<()> {
        self.entries
            .write()
            .map_err(|_| WarkamError::StorageError("vector lock poisoned".to_string()))?
            .remove(id);
        Ok(())
    }

    async fn clear(&self) -> Result<()> {
        self.entries
            .write()
            .map_err(|_| WarkamError::StorageError("vector lock poisoned".to_string()))?
            .clear();
        Ok(())
    }
}

/// Combines full-text and vector rankings using Reciprocal Rank Fusion (k = 60).
pub fn reciprocal_rank_fusion(
    full_text: &[(String, f32)],
    vector: &[(String, f32)],
    top_k: usize,
) -> Vec<(String, f32)> {
    const K: f32 = 60.0;
    let mut fused: HashMap<String, f32> = HashMap::new();
    for (rank, (id, _)) in full_text.iter().enumerate() {
        *fused.entry(id.clone()).or_insert(0.0) += 1.0 / (K + (rank as f32) + 1.0);
    }
    for (rank, (id, _)) in vector.iter().enumerate() {
        *fused.entry(id.clone()).or_insert(0.0) += 1.0 / (K + (rank as f32) + 1.0);
    }
    let mut out: Vec<(String, f32)> = fused.into_iter().collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out.truncate(top_k);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn hybrid_retrieval_ranks_relevant_doc_first() {
        let fts = InMemoryFullTextStore::new();
        let vec_store = InMemoryVectorStore::new(Some(64));

        let docs = [
            (
                "d1",
                "implantable battery thermal safety limits and clinical telemetry",
            ),
            (
                "d2",
                "financial tax ledger reconciliation and quarterly audit",
            ),
            ("d3", "robotics lidar obstacle avoidance emergency stop"),
        ];
        for (id, text) in docs {
            fts.index_document(id, text).await.unwrap();
            vec_store
                .upsert(id, &hash_embed_text(text, 64), json!({"text": text}))
                .await
                .unwrap();
        }

        let q = "battery thermal telemetry";
        let ft_hits = fts.search(q, 3).await.unwrap();
        let vec_hits = vec_store.query(&hash_embed_text(q, 64), 3).await.unwrap();
        let fused = reciprocal_rank_fusion(&ft_hits, &vec_hits, 3);
        assert_eq!(fused[0].0, "d1");
        assert!(vec_store
            .upsert("bad", &[1.0, 2.0], json!({}))
            .await
            .is_err());

        fts.remove_document("d1").await.unwrap();
        vec_store.remove_document("d1").await.unwrap();
        assert!(fts
            .search(q, 3)
            .await
            .unwrap()
            .iter()
            .all(|(id, _)| id != "d1"));
        fts.clear().await.unwrap();
        vec_store.clear().await.unwrap();
        assert!(fts.search(q, 3).await.unwrap().is_empty());
        assert!(vec_store
            .query(&hash_embed_text(q, 64), 3)
            .await
            .unwrap()
            .is_empty());
    }
}
