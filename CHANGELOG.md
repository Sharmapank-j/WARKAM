# Changelog

## Unreleased (develop)

- **Studio responsive website designer & interactive sandbox (`web/src/views/StudioView.tsx`, `StateBlocks.tsx`):** Added opt-in `Run Interactive` CSP-sandboxed HTML preview (`sandbox="allow-scripts"` with `default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:;`), Desktop / Tablet (`768px`) / Mobile (`390px`) viewport switcher, built-in zero-CDN starter templates (`Responsive Landing`, `SVG Badge`, `Python CLI`), shared `downloadFilenameForLang` export extensions (including `.svg` for SVG-in-XML, `.py`, `.rs`, `.js`), and full-height SVG framing in Studio.
- **Studio `Check Code` endpoint & UI (`crates/warkam-cli/src/extensions.rs`, `api.rs`, `web/src/views/StudioView.tsx`, `web/src/lib/api.ts`):** Added `POST /api/code/check` (bounded 256 KiB, `emergency_stop`-guarded, semaphore-limited for optional isolated `python -I -S -B` AST check) reusing `warkam_observer::inspect_generated_output` as the single source of truth, plus a `Check Code` button and inline warning report in Studio.
- **Static Observer runtime pitfall checks (`crates/warkam-observer/src/code_check.rs`):** Caught undeclared JS `clearInterval`/`clearTimeout` handles (`ReferenceError`), missing `document.getElementById('...')` DOM targets, `alert`/`confirm`/`prompt` calls inside sandboxed HTML, `argparse` `hasattr(args, ...)` with `add_subparsers(dest=...)`, and brittle `globals()[f...]` dispatch patterns surfaced during live `qwen2.5:1.5b` coding/web testing.
- **WASM sandbox verification presets (`web/src/views/DeveloperView.tsx`):** Added 5 one-click presets (`Add (Safe)`, `Fuel Trap (Loop)`, `Block WASI Import`, `Block Start Fn`, `Memory > 16 MiB`) and clearer `Blocked / Trapped:` alert labeling.
- **Voice & TTS hardening (`web/src/lib/voice.ts`, `SettingsView.tsx`, `ChatView.tsx`, `BrowserSidePanel.tsx`):** Upgraded `sanitizeForSpeech()` to strip SVG/diagram/checklist fences, unclosed trailing code fences, and raw HTML/style/script tags with word-boundary truncation; added `pauseSpeaking()` / `resumeSpeaking()`, `onError` surfacing in Settings, live `Audio:` status badge, `Reset Voice Defaults`, slider `aria-label`s, automatic TTS cancellation on session switch/unmount in Chat (plus fresh `voiceSettingsRef` for auto-speak), inline fullscreen `Allow & Listen` / `Cancel` voice consent bar, fullscreen `SpeechRecognition` error surfacing, and a `Listening…` badge.

## v0.2.0-beta.3

- Updated the Android workspace, launcher mark, native tabs, Pulse and Device. Kept the current WebView alive during tab changes and made disconnected sessions recoverable.
- Improved mobile model selection, touch controls, keyboard clearance and navigation. Added editable prompt shortcuts and kept unsent text in memory while visiting Models.
- Bound shared text insertion to the chat composer. Added regression coverage for narrow screens, dialog dismissal and conversation changes.
- Bumped Android version code to 4. Retained the reviewed Wasmi 0.47.2 dependency.

## v0.2.0-beta.2

- Upgraded Wasmi from 0.42.1 to 0.47.2 for [GHSA-g4v2-cjqp-rfmq](https://github.com/wasmi-labs/wasmi/security/advisories/GHSA-g4v2-cjqp-rfmq). Use beta.2 for all new installations.
- Moved Wasmi to workspace dependencies, refreshed the root lockfile and added a check against dependency regressions before packaging.
- Increased the Android version code to 3. Back up data before switching CI-signed APKs.

## v0.2.0-beta.1

- Added portable desktop launchers, an additional Android package with two local engines and a seven-package manifest check before release.
- Added session-scoped cloud budget controls, optional API login, project restrictions, browser origin checks, media worker limits and clearer professional review status.
- Restricted actions to user instructions. Model output and attached text cannot independently authorize a chat action. Sensitive work skips experience reuse.
- Extended the 50 automatic guides with Hindi and Hinglish triggers. Added labelled regression fixtures and negative tests.
- Updated Rust dependencies and pinned Android setup actions. Added cross-platform version checks.

### Runtime and interface

- **WASM sandbox, PDF/media ingest & image backend adapter (`warkam-capabilities`, `warkam-cognition`, `warkam-inference`, `warkam-cli`, `web/`):** Added pure-Rust `wasmi` `0.42.1` fuel-metered air-gapped WebAssembly sandbox (`POST /api/sandbox/wasm`), `lopdf` `0.42.0` PDF text extraction and audio/video/image container metadata ingestion (`POST /api/multimodal/ingest`), OpenAI-compatible `/v1/images/generations` backend adapter (`POST /api/images/generate`), and chat routing for image requests to an active raster backend or instant SVG preview (never fabricating fake raster images).
- **Grounded multi-source web search & headless CDP browser (`warkam-inference`, `warkam-cli`, `web/`):** Added opt-in Wikipedia/DuckDuckGo/Google CSE web search grounding (`search.rs`), fixed cross-topic query carry-forward, and added a localhost Chrome/Edge CDP browser bridge (`POST /api/browser/{start,stop,navigate,action,agent-step}` and `browser.browse` read-only chat tool) with an interactive `BrowserView` panel.
- **Native multi-turn/project context, profile injection & memory controls (`warkam-knowledge`, `warkam-kernel`, `warkam-cli`, `web/`):** Wired native multi-turn & project-scoped context handling, injected `UserKnowledgeProfile::format_for_prompt()` into non-greeting chats, added pinned-always memory retrieval plus `MemoryStore::update()`, `KnowledgeGraph::remove_node()`, stopped boilerplate unverified-task memory spam, and added `PATCH /api/memory/{id}`, `GET /api/memory/export`, `DELETE /api/knowledge/{id}`, `GET /api/user-profile/export`, and `GET /api/context/preview`.
- **Repetition controls, static code checks, opt-in Python AST check & llama.cpp GPU offload (`warkam-inference`, `warkam-observer`, `warkam-kernel`, `warkam-cli`, `web/`):** Added decode repetition controls, pure-Rust static code checks with 1-retry Observer auto-repair, opt-in isolated zero-execution Python AST checking (`syntax_check.rs`), fixed `InferenceRequest::native_context()` omitting `DEFAULT_SYSTEM_PROMPT`, added opt-in `WARKAM_LLAMA_NGL` Vulkan/GPU offload support for `llama.cpp`, and added an opt-in CSP-sandboxed `Run Interactive` HTML preview and `Truncated / incomplete` badge.
- Chat now supports direct user intents, progressive steps and visual diagram blocks. The model can use tool results as data. Follow-up requests from generated text do not run.
- Expanded automatic routing for everyday requests and images. Chat now shows applied guides linked to Observer.

- Added 50 built-in skills, automatic and manual composition, a per-message skills picker, CLI controls and Observer trace metadata.

- Fixed a PocketNPU context limit that counted the prompt against a 512-token reply. Both GGUF runners now size their windows using current resources.

- Added live draft text with reconnect support, vision capability checks, image attachments, paste and still-frame capture. Fixed the mobile drawer covering a new chat. Measured cancellation starting at the actual stall.

- Fixed duplicate team and specialist calls, missing worker charges, stale controls, trace replay gaps and sensitive event text in live updates. Added project-scoped GGUF export and a broader Android file chooser.

- **Model-agnostic divided-team orchestration (`warkam-core`, `warkam-cognition`, `warkam-kernel`):** Added `TeamTier` (`SmallGroup` / `BigGroup` / `HugeTeam`), `AgentRole`, `SquadSpec`, `DirectiveRecord`, `ProductivitySnapshot`, `ObserverDirective`, `<10` tool-per-unit scoping, byte-identical squad `system_prefix` KV-cache reuse, and non-destructive `AdaptiveHarnessCompiler::recompile_delta` (incrementing `revision` without resetting `NodeStatus::Succeeded` nodes).
- **Concurrency-safe state, blackboard, & work-unit isolation (`warkam-state`, `warkam-environment`):** Guarded `EventStore::append` and `TaskStateStore` idempotency updates with mutexes, added `EventStore::for_task_since` monotonic sequence replay, skipped `sync_data()` on high-frequency `WorkerProgress`/`ProductivitySampled` telemetry while retaining durable sync on milestones, added pure-Rust atomic `ArtifactBlackboard` with cross-squad `touched_paths` conflict detection, and added `WorkUnitSandboxManager` (detached `git worktree` with `.warkam/sandboxes/` fallback) + `LocalScopedSandboxRunner`.
- **Hardware-envelope & zero-reload effort scaling (`warkam-resources`, `warkam-inference`):** Decoupled parallel worker `JoinSet` concurrency from local LLM inference (`Semaphore(1)` whenever free RAM/VRAM < 6 GB), kept `ResourceSaver` and `Critical` locked to single-agent execution, and added `ReasoningEffort` (`Low` -> `High`/`XHigh`) + `prefix_cache_key` forwarding without loading a second local model.
- **Closed-loop streaming Observer & evolution feedback (`warkam-observer`, `warkam-evolution`, `warkam-kernel`):** Added `DeterministicStreamMonitor`, cooldown-guarded `ClosedLoopObserver` (`DirectiveDeduplicator`), `EventStreamHub` (persist-before-broadcast), cancel-drain `JoinSet` safety on `PruneBranch`/`EmergencyStop`, verified-only blackboard fusion, and deduplicated `TeamRunFeedback` meta-learning + governance-checked evolution proposals.
- **Lock-free SSE streaming & live operator controls (`warkam-cli`, `web/`, `frontend/`):** Upgraded `GET /api/tasks/{id}/stream` with `Last-Event-ID` / `?after_sequence=` replay, `?project=` scoping, and 10s keep-alive; added lock-free `POST /api/tasks/{id}/directives` and `GET /api/tasks/{id}/blackboard`; added live `Throttle Workers`, `Increase worker effort`, and `Cancel Run` controls in `ObserverView.tsx` and `frontend/app.js`.

### Execution controls

Added an optional per-task inference limit, budget-aware specialist planning and a project-scoped Observer trace. A reduced call budget now leaves room for the primary answer. Existing release identifiers remain unchanged.


### Project integration

Added project selection and saved chat recovery, two configurable local reviewers, PocketNPU GGUF selection, reversible project format learning, advisory human review, and portable desktop packages. HTTP file tools now start inside each runtime data directory under workspace. Move only intended working files there.


### Changes carried forward from 0.1.1 development

### Added
- **Definition seams & provider decoupling (`warkam-core`, `warkam-capabilities`, `warkam-inference`, `warkam-kernel`):** Added pure definition traits (`ToolProvider`, `SandboxRunner`, `EnvironmentAdapter`, `VerifierPolicy`, `LifecycleHook`), `WorkspaceSandboxRunner`, `ProviderRegistry`, `verify_adapter_descriptor`, and `WarkamKernel::initialize_with_providers` to replace hardcoded adapter construction in the kernel and honor `disabled_providers` (retaining `deterministic-local` as offline fallback).
- **Lifecycle hook pipeline (`warkam-kernel`):** Added `HookRegistry` (`ArgValidationHook`, `SecretRedactionHook`, `TelemetryMetricsHook`) executing deterministically across `PreTool` (immediate deny before tool execution without retries, emitting `EventKind::HookRejected` + audit log), `PostTool` (redacting secret token patterns before evidence/context storage), `PreModel`, and `PostVerify`.
- **Declarative profiles, recipes, and non-weakening patches (`warkam-core`, `profiles/`, `recipes/`, `warkam-cli`, `api.rs`):** Added `CapabilityBundle`, `HarnessProfile` (6 builtins + `profiles/*.toml`), `HarnessRecipe` (`--recipe` / `--var` template interpolation), `HarnessPatch` (`--patch` and automatic `patch.toml` discovery, omitting all `ProtectedPolicyKernel`/`PermissionEngine`/`PathGuard`/`AuditLedger`/Observer hard-gate overrides), `warkam --profile`/`--patch` CLI flags, context-budget capping, and `GET /api/status` profile/hook fields.
- **Experimental Android on-device inference:** Add a model selector for pinned Qwen2.5 0.5B Instruct GGUF Q4_K_M/Q5_K_M/Q8_0 files, explicit HTTPS downloads with size/SHA-256 verification, live device RAM/storage display, and the PocketNPU ARM64 CLI. The Q4_K_M path was smoke-tested through the WARKAM CLI on POCO X4 Pro and selected `pocketnpu`; this does not establish performance or answer quality. Retain the deterministic offline harness path and disclose that model file size is not runtime memory use.
- **CLI provider selection:** Add `warkam run --provider` to set the preferred inference provider for an objective.

### Fixed
- **Decoupled HTTP safety/status controls (`warkam-cli`):** Split `AppState` so `GET/POST /api/security/emergency-stop`, `GET /api/status`, and `GET /api/audit` no longer block behind the `Mutex<WarkamKernel>` execution lock; added `X-Content-Type-Options`, `X-Frame-Options`, and `Referrer-Policy` headers; made `POST /api/tasks` honor config mode/budget defaults; and returned `409 Conflict` from `POST /api/demo` when the active profile disables `fs.write`.
- **Hybrid index purge on memory changes (`warkam-core`, `warkam-knowledge`, `warkam-kernel`, `warkam-cli`):** Added `remove_document`/`clear` to `FullTextStoreBackend` and `VectorStoreBackend`, cleared indexes before reindexing, and wired reindexing on HTTP `DELETE /api/memory/{id}` and CLI `memory add/correct/delete`.
- **Expanded secret redaction (`warkam-kernel`):** Extended `SecretRedactionHook` to redact AWS `AKIA`/`ASIA`, JWT `eyJ...`, `Bearer ...`, PEM private-key blocks, and URL userinfo credentials, and enforced word-boundary matching to eliminate false positives on normal identifiers such as `task-123...`.
- **Atomic durability & O(1) audit appends (`warkam-core`, `warkam-state`, `warkam-security`, `warkam-knowledge`, `warkam-cognition`, `warkam-evolution`):** Consolidated UUID-temp + `sync_data()` + rename `atomic_write_json` in `warkam-core` across all 6 stores (re-exported from `warkam-state`), and cached the `(sequence, entry_hash)` tail behind a mutex inside `AuditLedger` while keeping full-file chain verification in `verify_chain()`.
- **Bounded subprocess probes & telemetry caching (`warkam-core`, `warkam-environment`, `warkam-resources`):** Added `run_command_with_timeout` using temp-file capture (preventing Windows `adb` daemon pipe hangs) and added a 3s cache in `HardwareTelemetryCollector`.
- **Explicit context budget overflow accounting (`warkam-knowledge`):** Added `budget_overflow_bytes` to `VirtualizedContext` so tiny budgets honestly report when mandatory protected/objective layers exceed `budget_bytes` instead of silently hiding the excess.
- **UI & conversational upgrades (`web/`, `warkam-resources`, `warkam-kernel`, `warkam-inference`, `warkam-knowledge`, `warkam-cli`):** Fixed brand logo contrast & sizing, added `Midnight` theme, corner radius/width/accent/personalization options, user-created `Projects` with unlimited conversations, dedicated searchable `History` view, `/api/user-profile` CRUD + refreshing home-screen options (no hardcoded demo cards or home history clutter), fixed `DevicesView` table contract and `AgentsView`/`KnowledgeView` theme-token SVG graphs, fixed `navigation.ts` shortcut badges, upgraded `SafeProse` (headings/lists/code labels), `CommandPalette` (all 5 themes + arrow keys), `Sidebar` (pinned `Settings`), `TopBar` (mobile jump trigger + status dot), `UniversalComposer` (auto-resize + drag-and-drop + offline hint), `LazyEditors` (resolved theme), `ObserverSummary` (copy SHA/JSON + gate labels), and error/refresh/edit controls across secondary views.
- **Frontend dependencies doc sync:** Corrected `BLOCKERS.md` (`B-008`) and changelog notes to match `web/package.json` (`vite ^8.4.5`).
- **Deterministic arithmetic phrasing:** Allow `DeterministicEngine` to strip `" deterministically ..."` label suffixes from recipe objectives (such as `recipes/math_verify.toml`) so verified math objectives no longer report false parsing errors when `[ActiveWorkingContext]` already computed the result.

## [0.1.0] - 2026-12-23

### Audit Fixes
- **Inference HTTP parsing:** Decode chunked response bodies as bytes so UTF-8 code points may safely span chunk boundaries; require complete chunk/trailer framing and cover malformed and truncated responses with regression tests.
- **Frontend dependencies:** Upgrade Vite to `^8.4.5` and refresh the lockfile; `npm audit` reports zero vulnerabilities.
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
