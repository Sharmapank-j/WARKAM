//! Hardware Resource Engine (42), Cognitive Budget Optimizer (41), and Elastic Intelligence Engine (22).

pub mod elastic;
pub mod telemetry;

pub use elastic::{
    BudgetDecision, CognitiveBudgetOptimizer, ElasticIntelligenceEngine, ElasticPlan,
    KnowledgeTierTarget, ModelTier,
};
pub use telemetry::HardwareTelemetryCollector;
