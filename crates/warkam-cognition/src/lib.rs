//! Cognition engines: Dynamic Agents (6,7), Fusion (8), Reasoning (9), Execution DAG (10),
//! Creative (24), Research/Hypothesis (25,26), Synthetic (27), Multimodal (28), Personal (29).

pub mod agents;
pub mod intelligence;
pub mod multimodal;

pub use agents::{
    DividedWorkItem, DynamicAgentFactory, ExecutionPlanner, FusionBrief,
    IntelligentReasoningRouter, MultidisciplinaryFusionEngine,
};
pub use intelligence::{
    CreativeIdea, CreativeIntelligenceEngine, Hypothesis, HypothesisGenerationEngine,
    PersonalIntelligenceStore, PersonalObjective, ScheduledTask, ScientificResearchEngine,
    ScientificStage, ScientificStudy, SyntheticSimulation, SyntheticSimulationEngine,
};
pub use multimodal::{
    ingest_bytes, MultimodalIngestionResult, MAX_EXTRACTED_TEXT_BYTES, MAX_INGEST_BYTES,
};
