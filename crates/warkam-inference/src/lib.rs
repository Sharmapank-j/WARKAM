//! Universal Model Gateway (11), Intelligent Inference Router (12), and PocketNPU audit hook.

pub mod adapters;
pub mod gateway;
pub mod http;
pub mod math;

pub use adapters::{
    pocketnpu_audit_report, DeterministicEngine, DistributedNodeAdapter, LlamaCppNativeAdapter,
    MlcLlmAdapter, OllamaAdapter, OpenAiCompatAdapter, PocketNpuAdapter,
};
pub use gateway::{
    InferenceAdapter, InferenceRequest, InferenceResponse, IntelligentInferenceRouter,
    ModelCapabilityKind, ProviderDescriptor, RoutingContext, RoutingDecision,
    UniversalModelGateway,
};
pub use math::eval_math_expression;
