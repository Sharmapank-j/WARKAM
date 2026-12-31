//! Unified Intelligence Kernel (1), Meta-Control Engine (3), Adaptive Harness Compiler (4),
//! and Objective & Expectation Intelligence (5).

mod blood;
pub mod chat_tools;
pub mod compiler;
pub mod hooks;
pub mod kernel;
pub mod skills;
pub mod stream;

pub use chat_tools::{BrowseCallback, ChatToolCall, ChatToolResult, CrossChatEntry};
pub use compiler::{
    AdaptiveHarnessCompiler, CompiledHarness, ObjectiveIntelligence, ObjectiveProfile,
};
pub use hooks::{ArgValidationHook, HookRegistry, SecretRedactionHook, TelemetryMetricsHook};
pub use kernel::{
    inference_permit, MilestoneScenarioResult, MilestoneSuiteReport, PlannedToolCall, RunControl,
    TaskOutcome, TaskRequest, WarkamKernel,
};
pub use stream::EventStreamHub;
