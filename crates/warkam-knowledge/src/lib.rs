//! Knowledge, memory, resource-adaptive compression/paging, context virtualization, and user knowledge.

pub mod context;
pub mod graph;
pub mod memory;
pub mod retrieval;
pub mod user;

pub use context::{ContextLayer, ContextSegment, ContextVirtualizationEngine, VirtualizedContext};
pub use graph::{
    CompiledKnowledgeView, Contradiction, DynamicKnowledgeCompiler, GraphKind, IntegrityReport,
    KnowledgeEdge, KnowledgeGraph, KnowledgeNode, KnowledgeTier, ResourceAdaptiveKnowledgeEngine,
};
pub use memory::{MemoryEntry, MemoryKind, MemoryStore};
pub use retrieval::{
    hash_embed_text, reciprocal_rank_fusion, InMemoryFullTextStore, InMemoryVectorStore,
};
pub use user::{UserKnowledgeItem, UserKnowledgeProfile};
