# Changelog

## Unreleased integration branch

Added recent chats, a permission warning for browser dictation and cleanup of pending capture requests when switching chats.

Integrated the Compose workspace and profile hooks. Added a local Ollama model test, bounded chat history and stricter evidence gates. Automatic skill promotion is paused. Recipes require a separate user grant for writes.


## [0.1.1] - Unreleased

### Added
- **Definition seams & provider decoupling (`warkam-core`, `warkam-capabilities`, `warkam-inference`, `warkam-kernel`):** Added pure definition traits (`ToolProvider`, `SandboxRunner`, `EnvironmentAdapter`, `VerifierPolicy`, `LifecycleHook`), `WorkspaceSandboxRunner`, `ProviderRegistry`, `verify_adapter_descriptor`, and `WarkamKernel::initialize_with_providers` to replace hardcoded adapter construction in the kernel and honor `disabled_providers` (retaining `deterministic-local` as offline fallback).
- **Lifecycle hook pipeline (`warkam-kernel`):** Added `HookRegistry` (`ArgValidationHook`, `SecretRedactionHook`, `TelemetryMetricsHook`) executing deterministically across `PreTool` (immediate deny before tool execution without retries, emitting `EventKind::HookRejected` + audit log), `PostTool` (redacting secret token patterns before evidence/context storage), `PreModel`, and `PostVerify`.
- **Declarative profiles, recipes, and non-weakening patches (`warkam-core`, `profiles/`, `recipes/`, `warkam-cli`, `api.rs`):** Added `CapabilityBundle`, `HarnessProfile` (6 builtins + `profiles/*.toml`), `HarnessRecipe` (`--recipe` / `--var` template interpolation), `HarnessPatch` (`--patch` and automatic `patch.toml` discovery, omitting all `ProtectedPolicyKernel`/`PermissionEngine`/`PathGuard`/`AuditLedger`/Observer hard-gate overrides), `warkam --profile`/`--patch` CLI flags, context-budget capping, and `GET /api/status` profile/hook fields.
- **Experimental Android on-device inference:** Add a model selector for pinned Qwen2.5 0.5B Instruct GGUF Q4_K_M/Q5_K_M/Q8_0 files, explicit HTTPS downloads with size/SHA-256 verification, live device RAM/storage display, and the PocketNPU ARM64 CLI. The Q4_K_M path was smoke-tested through the WARKAM CLI on POCO X4 Pro and selected `pocketnpu`; this does not establish performance or answer quality. Retain the deterministic offline harness path and disclose that model file size is not runtime memory use.
- **CLI provider selection:** Add `warkam run --provider` to set the preferred inference provider for an objective.

### Fixed
- **Deterministic arithmetic phrasing:** Allow `DeterministicEngine` to strip `" deterministically ..."` label suffixes from recipe objectives (such as `recipes/math_verify.toml`) so verified math objectives no longer report false parsing errors when `[ActiveWorkingContext]` already computed the result.

## [0.1.0] - 2026-12-23

### Audit Fixes
- **Inference HTTP parsing:** Decode chunked response bodies as bytes so UTF-8 code points may safely span chunk boundaries; require complete chunk/trailer framing and cover malformed and truncated responses with regression tests.
- **Frontend dependencies:** Upgrade Vite to `^6.4.6` and refresh the lockfile; `npm audit` reports zero vulnerabilities.
- **Out-of-track Android Lab:** Add a debug APK proof of concept that runs the local Rust CLI on Android without network or elevated permissions; production JNI and Android service integrations remain unimplemented.

### Added & Upgraded (React/TS v0.1 UI, Adaptive Workspaces & Master Spec Alignment)
- **Full `web/` React 18 + TypeScript + Vite + Tailwind CSS + Radix/shadcn + Zustand + TanStack Query UI:** Implemented exact WARKAM design tokens (`#101114` Obsidian, `#1B1D22` Graphite, `#303238` Slate, `#A5BAFF` Accent, `#73CBA0` Verified, `#F4F5F7` Light), Light/Dark/AMOLED/System themes, customizable accents/density/typography/nav, bundled offline `Inter` & `JetBrains Mono` fonts, Lucide icons, **3 interchangeable adaptive workspace layouts** (`conversational`, `professional` with resizable Monaco/Markdown/xterm.js panels, `advanced` control grid), **all 18 core navigation views** (lazy-loaded), Universal Composer (attachments, Web Speech voice, local camera/screen preview, intelligence-depth slider, manual provider routing), `Ctrl+K` command palette, `Alt+1..8` shortcuts, and explicit loading/empty/error/offline/permission-denied states.
- **Additive Real Backend REST Contracts (`crates/warkam-cli/src/api.rs` & `crates/warkam-kernel/src/kernel.rs`):** Wired `TaskRequest.preferred_provider` into `RoutingContext`, added `/api/health`, `/api/evolution`, `/api/evolution/proposals`, `/api/automation*`, `/api/research/draft`, `POST /api/knowledge`, enriched `/api/tasks` summaries, and added safe canonical-contained static serving of `web/dist/` (with embedded `frontend/` legacy fallback).
- **Security, Models Panel & GitHub Release Automation:** Hardened `ProtectedPolicyKernel::is_protected_target` against PascalCase/spaced/zero-width component bypasses (with unit test + live HTTP `403` verification), improved `Control` telemetry loading states, removed the spotlighted PocketNPU audit card from the `Models` view so all inference engines appear symmetrically as peers (always registering `OpenAiCompatAdapter` for vLLM/`llama-server`/LM Studio/compatible APIs), configured `@Sharmapank-j` in `CODEOWNERS`, upgraded `ci.yml` / `desktop.yml` / `docs.yml` / `release.yml` (multi-OS CLI+server+SPA bundles + `SHA256SUMS.txt` + GitHub Release publishing), and refreshed `README.md`.
- **Desktop, Mobile & Master Spec Docs:** Added `desktop/src-tauri/` Tauri 2 scaffold (excluded from root pure-Rust Cargo workspace), `UI_DESIGN_SYSTEM.md`, `UI_IMPLEMENTATION_STATUS.md`, `docs/development/mobile-ui-evaluation.md`, `docs/architecture/master-85-component-matrix.md`, and kernel restart recovery assertion in `crates/warkam-kernel/tests/milestone.rs`.

### Added & Upgraded (PocketNPU Audit & UI Redesign — `feature/v0.4-pocketnpu-and-ui`)
- **PocketNPU Repository Inspection & Live Adapter:** Inspected `https://github.com/Sharmapank-j/pocketnpu` (`v0.1.1`, commit `2954dbc`, `Apache-2.0 OR MIT`; **143 passed, 1 ignored** Rust tests on host), rewrote `docs/architecture/pocketnpu-audit.md` and `pocketnpu_audit_report()`, resolved `B-001` in `BLOCKERS.md` with explicit NPU/QNN probe-only honesty caveats, and upgraded `PocketNpuAdapter` in `crates/warkam-inference/src/adapters.rs` from `InterfaceOnly` to a real `Experimental` HTTP (`/health` + `/v1/chat/completions`) and CLI (`--json`) adapter with `WarkamConfig` / `.env.example` overrides (`WARKAM_POCKETNPU_*`) and unit tests (`24` workspace tests passing).
- **PocketNPU Benchmark:** Recorded reproducible Windows host benchmark of `pocketnpu` (`cpu_x86_avx2` 27.3 tok/s vs `--vulkan-prefill` 295.7 prefill / 27.9 tok/s decode) on the same local `986 MB` `qwen2.5:1.5b` GGUF weights in `BENCHMARKS.md`.
- **Conversational Workspace Home & Separated Settings (`frontend/`):** Made the `Workspace` conversational screen (session history rail, starter cards, multi-turn thread stream, bottom composer dock with attachment & Web Speech voice controls, and on-demand slide-over Observer drawer) the clean landing experience, moving administrative telemetry, hardware meters, inference gateway/PocketNPU diagnostics, 48 subsystems, audit chain, durable tasks, and Emergency Stop cleanly into `Settings & Diagnostics` (plus dedicated `Knowledge` view), with `localStorage`-persisted light/dark themes.

## [0.1.0] - 2026-12-22

### Added & Upgraded (Verified Codebase Audit & Upgrade Pass — `feature/v0.3-upgrades`)
- **Security & PathGuard corrections:** Canonicalized deepest existing path ancestor in `PathGuard::contain` (catching symlink escapes on new file creation), normalized `..` segments in `ProtectedPolicyKernel::is_protected_target`, added `crates/warkam-evolution/src/engine.rs` to protected paths, and expanded unrestricted-root rejection patterns.
- **Shared deterministic math evaluator:** Consolidated duplicated expression parsers into `warkam_core::eval_math_expression` (unary `+`/`-`, parentheses, modulo `%`, finite checks).
- **UTF-8 byte-budget & compression safety:** Fixed `ContextVirtualizationEngine` and `ResourceAdaptiveKnowledgeEngine` to enforce strict UTF-8 byte boundaries so `used_bytes <= budget_bytes` holds for multi-byte Unicode.
- **Kernel upgrades:** Wired `InMemoryFullTextStore` + `InMemoryVectorStore` + `reciprocal_rank_fusion` hybrid search into `WarkamKernel`, wired `PromptBoundaryGuard::wrap_untrusted` onto retrieved context segments, added automatic safe arithmetic tool extraction/execution, enforced DAG `depends_on` preconditions, honored `OperatingMode::ResourceSaver` for knowledge tiering, and added `rollback_task` / `cancel_task` helpers.
- **Backend REST API & Frontend Console upgrades:** Added proper HTTP status codes (`400`/`403`/`404`/`423`), `/api/events`, `/api/env`, `/api/tasks*` (`inspect`/`rollback`/`cancel`), `/api/memory*` (`list`/`add`/`delete`), `/api/knowledge`, `/api/demo`, `/api/security/emergency-stop`, and `/logo.svg`, plus full interactive UI controls in `frontend/` and `warkam tasks` / `warkam knowledge` CLI subcommands.

### Added (Refinements — `feature/v0.2-refinements`)
- Implemented permission-bounded MCP JSON-RPC 2.0 stdio server (`warkam-capabilities::McpServer` + `warkam mcp-serve` CLI command) with unit tests verifying `initialize`, `tools/list`, authorized `tools/call`, and path-escape rejection.
- Implemented pure-Rust `InMemoryFullTextStore` (`FullTextStoreBackend`), `InMemoryVectorStore` (`VectorStoreBackend`), deterministic lexical `hash_embed_text`, and `reciprocal_rank_fusion` hybrid retrieval in `warkam-knowledge`.
- Verified full 13-crate type-check for `aarch64-linux-android` (`exit 0`).
- Added `scripts/windows-gnu-ld-lld.{py,cmd}` helper and strict `scripts/validate_workflows.py` workflow/SHA-pin validator.
- Separated backend Axum HTTP API (`crates/warkam-cli/src/api.rs`) and standalone `frontend/` (`index.html`, `styles.css`, `app.js`, `README.md`) with `/api/architecture` and Open External Inputs dashboard.
- Added HTTP/1.1 chunked decoding, tuned `IntelligentInferenceRouter` so `SmallLocal`+ selects available local neural models while `Deterministic` stays deterministic-first, added `num_predict`/`temperature`/120s cold-load timeout to `OllamaAdapter`, pulled `qwen2.5:1.5b` (`986 MB`), and recorded live neural vs deterministic benchmark in `BENCHMARKS.md`.
- Fixed embedded web UI grid overflow (`minmax(0, ...)` + `overflow-wrap: anywhere`) and initial theme-toggle double-click.

### Added (Initial Foundation)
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
