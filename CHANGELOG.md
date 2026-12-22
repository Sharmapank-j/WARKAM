# Changelog

## [0.1.0] - 2026-12-22

### Added
- Initialized 13-crate pure-Rust modular-monolith workspace (`warkam-core`, `warkam-security`, `warkam-state`, `warkam-resources`, `warkam-knowledge`, `warkam-inference`, `warkam-capabilities`, `warkam-environment`, `warkam-cognition`, `warkam-observer`, `warkam-evolution`, `warkam-kernel`, `warkam-cli`).
- Defined `UniversalTaskContract` (schema v1) and canonical registry of all 48 architectural subsystems with honest status classifications.
- Implemented `ProtectedPolicyKernel`, `PermissionEngine`, `PathGuard`, `RiskEngine`, `PromptBoundaryGuard`, `EmergencyStop`, and tamper-evident SHA-256 hash-chained `AuditLedger`.
- Implemented atomic JSON task/checkpoint/branch/idempotency persistence and append-only JSONL event sourcing.
- Implemented safe-Rust live hardware telemetry (`windows-cim`/`/proc/meminfo`, `nvidia-smi`, disk, NPU probe), `ElasticIntelligenceEngine`, and `CognitiveBudgetOptimizer`.
- Implemented 11-class `MemoryStore` with user controls, provenance-tracked `KnowledgeGraph` with contradiction detection, resource-adaptive Hot/Warm/Cold tiering with lossy-flagged semantic compression and lossless cold-archive reconstruction, 8-layer `ContextVirtualizationEngine`, and `UserKnowledgeProfile`.
- Implemented `UniversalModelGateway`, `IntelligentInferenceRouter`, always-available `DeterministicEngine`, real pure-Rust HTTP/1.1 `OllamaAdapter` and `OpenAiCompatAdapter`, and honest `InterfaceOnly` adapters (`PocketNpuAdapter`, `LlamaCppNativeAdapter`, `MlcLlmAdapter`, `DistributedNodeAdapter`).
- Implemented typed `CapabilityManifest` (10 builtins), `CapabilityAcquisitionEngine`, sandboxed `ToolExecutor`, `ProgrammaticPipeline`, and MCP JSON-RPC message contracts.
- Implemented `EnvironmentDiscovery` (OS/WSL2/ADB), `PrivilegedExecutionBroker`, Android evaluation matrix, `DistributedUltraLinkStub`, and 10 ecosystem app contracts.
- Implemented `DynamicAgentFactory`, `MultidisciplinaryFusionEngine`, 14-strategy `IntelligentReasoningRouter`, `ExecutionPlanner`, creative/scientific/hypothesis/personal intelligence foundations.
- Implemented `TaskObserver` (hierarchical sub-observers, 7 grading dimensions, mandatory safety/verification overrides, loop detection, meta-observer), `UniversalVerificationEngine` (domain policies), and cryptographic `ProofOfCompletion` (all 6 states).
- Implemented `ExperienceStore` with validated reuse, `SkillRegistry`, `MetaLearningTracker`, 11-stage `SelfEvolutionEngine`, and `EvolutionGovernanceEngine`.
- Added `warkam` CLI, Axum local HTTP API (`warkam serve`), original SVG logo, minimalist light/dark web dashboard, and full 7-scenario vertical-slice integration test (`warkam demo`).
- Completed PocketNPU public repository audit and documented findings honestly in `docs/architecture/pocketnpu-audit.md` and `BLOCKERS.md`.
