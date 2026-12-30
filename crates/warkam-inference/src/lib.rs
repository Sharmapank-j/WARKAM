//! Universal Model Gateway (11), Intelligent Inference Router (12), and PocketNPU audit hook.

pub mod adapters;
pub mod images;
pub mod llama;
pub use images::{
    default_image_presets, ImageBackendPreset, ImageBackendRecord, ImageGenerationAdapter,
    ImageGenerationOutput, ALLOWED_IMAGE_SIZES,
};
pub use llama::LlamaCppAdapter;
pub mod generation;
mod public_text;
pub use generation::{Generation, Preview};
pub use public_text::clean_public_text;
pub mod gateway;
pub mod http;
pub mod math;
pub mod search;

pub use adapters::{
    default_cloud_presets, pocketnpu_audit_report, CloudPreset, CloudProtocol,
    CloudProviderAdapter, CloudProviderRecord, DeterministicEngine, DistributedNodeAdapter,
    LlamaCppNativeAdapter, MlcLlmAdapter, OllamaAdapter, OpenAiCompatAdapter, PocketNpuAdapter,
};
pub use gateway::{
    verify_adapter_descriptor, ChatMessage, InferenceAdapter, InferenceRequest, InferenceResponse,
    IntelligentInferenceRouter, ModelCapabilityKind, ProviderDescriptor, ProviderRegistry,
    ReasoningEffort, RoutingContext, RoutingDecision, UniversalModelGateway,
};
pub use math::eval_math_expression;
pub use search::{
    build_search_query, search_provider_infos, search_web, search_wikipedia, SearchProvider,
    SearchProviderInfo, WebSource,
};
