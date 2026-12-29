//! Universal Capability Graph (13), Acquisition (14), Universal Tools (15), and Programmatic Pipelines (16).

pub mod mcp;
pub mod registry;
pub mod tools;
pub mod wasm;

pub use mcp::{McpRequest, McpResponse, McpServer, MCP_PROTOCOL_VERSION};
pub use registry::{
    AcquisitionRecord, AcquisitionStage, CapabilityAcquisitionEngine, CapabilityGraph,
    CapabilityManifest,
};
pub use tools::{
    PipelineStep, ProgrammaticPipeline, ToolExecutionResult, ToolExecutor, WorkspaceSandboxRunner,
};
pub use wasm::{WasmExecutionResult, WasmSandboxRunner, DEFAULT_WASM_FUEL, MAX_WASM_BYTES};
