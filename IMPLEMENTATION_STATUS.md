# Implementation Status (v0.2.0-beta.3)

## Source changes after beta.3

BLOOD routes bounded findings within a single eligible review plan. A local reviewer can challenge the previous finding. Untrusted content is screened, wrapped and subject to pre-model hooks. Independent or supervised reviews have no peer context. The task trace exposes only counts, bytes, mode and allowance for this feature. No cross-task learning or additional inference calls are involved.

The chat renderer and Studio share a browser preview. Static HTML and SVG update during generation. Running scripts takes a separate action. The optional console accepts text from the active frame. Replacing the source invalidates script approval.

The inference path handles split control markers, preserves adjacent answer text and rejects empty final answers. The coding observer flags missing or incomplete implementations, invalid JSON and some unsupported test claims. A local model can make one corrective pass within the original call and context limits. Its guarded excerpt is bounded to 1,200 characters. These checks do not run project tests.

The locked workspace requires Rust 1.88. CI also builds on that minimum version. The local runtime test uses synthetic providers, two browser widths and controlled streaming responses. Its success establishes integration behavior. Real model quality and physical Android behavior require separate evaluation.

## v0.2.0-beta.3

The beta builds the 13 Rust crates, web client, Android shell and portable desktop packages. Release validation checks the version in each manifest, inspects each archive, verifies APK signatures and hashes every package. Real-model quality, physical device behavior and production signing remain open.

## Runtime foundations

Experimental · The kernel uses task phrasing and image presence to automatically select up to four built-in [skills](skills/README.md) per task. Ordered guidance shares the existing synthesis call and any eligible reviewer slots. The deterministic provider skips guidance.

Native llama.cpp and PocketNPU CLI requests size the context window using the composed prompt, requested generation length and current device profile.

Chat can stream public draft text from local Ollama, llama.cpp and the PocketNPU command-line runner. Image input is experimental through a local Ollama model advertising vision. Each image task uses a single visual synthesis pass. Text-only workers and reviewers cannot inspect the images.

Deep and Maximum Quality allocate sequential reviews. Adaptive teams run only when every worker and the final answer fit the call budget. The controller records worker dispatches after admission. Worker checks cover provider identity, size and stored content integrity. Their findings carry no independent factual verification.

Divided-team multi-agent execution (`SmallGroup`/`BigGroup`/`HugeTeam`), lock-free `EventStreamHub` SSE streaming with `Last-Event-ID` replay, atomic `ArtifactBlackboard` cross-squad conflict detection, `ClosedLoopObserver` mid-flight directive steering, and non-destructive `AdaptiveHarnessCompiler::recompile_delta` are implemented and covered by unit/integration tests while preserving all 7 v0.1 milestone scenarios.

Experimental · PR #25 adds a pure-Rust `wasmi` `0.47.2` WASM sandbox (`POST /api/sandbox/wasm`), `lopdf` `0.42.0` PDF/container metadata ingestion (`POST /api/multimodal/ingest`), OpenAI-compatible `/v1/images/generations` routing (with instant SVG preview fallback when no raster server is active), opt-in Wikipedia/DuckDuckGo/Google CSE web grounding, a localhost Chrome/Edge CDP browser bridge (`POST /api/browser/*`), native multi-turn & project context with `UserKnowledgeProfile` injection, pinned/editable/exportable memory and `GET /api/context/preview`, decode repetition controls + static code checks + 1-retry auto-repair, opt-in zero-execution Python AST checking (`syntax_check.rs`), `InferenceRequest::native_context()` system-prompt preservation, opt-in `WARKAM_LLAMA_NGL` GPU offload for `llama.cpp`, 27 permission-governed chat tool actions (28 names incl. `memory.list`/`memory.search` alias), progressive live SSE step messages, numbered Error Cards, and offline SVG Mindmap/Flowchart/Timeline/Action Checklist blocks.

The Observer allocates up to two sequential specialist reviews for eligible requests. A task with a one-call limit skips optional reviews. The project-scoped trace shows the latest 100 recorded events and task counters. Status is experimental pending independent review. See [the Antigravity handoff](docs/development/ANTIGRAVITY_V0_2.md).


## Integrated components

Named projects use separate task, memory, knowledge, audit and workspace directories under the data directory. The default HTTP workspace is now data-dir/workspace. The CLI retains its own workspace settings. Saved conversations are reconstructed from task sessions. Human reviews are advisory and tied to an existing proof. Local GGUF uses an installed PocketNPU CLI.


Status taxonomy: `unimplemented` · `interface-only` · `experimental` · `functional` · `tested` · `validated`.

Every entry below reflects actual code present in the workspace as of `v0.1.0`. Nothing is marked `validated` until externally benchmarked and field-tested beyond automated unit/integration tests.

| # | Subsystem | Crate | Status | Notes |
| --- | --- | --- | --- | --- |
| 1 | Unified Intelligence Kernel | `warkam-kernel` | tested | End-to-end 12-stage orchestration, `ProviderRegistry`, `HookRegistry` (`PreTool`/`PostTool`/`PreModel`/`PostVerify`), hybrid RRF search, prompt-injection isolation, rollback/cancel, 7 milestone scenarios |
| 2 | Universal Observer Engine | `warkam-observer` | tested | Task observer, hierarchical sub-observer, 7 dimensions, hard gates, loop detection, meta-observer |
| 3 | Meta-Control Engine | `warkam-kernel` | tested | Reconciles observer, budget, risk, DAG preconditions, and retry/recompilation |
| 4 | Adaptive Harness Compiler | `warkam-kernel` | tested | Compiles, extracts safe deterministic math calls, and increments revision on retry |
| 5 | Objective and Expectation Intelligence | `warkam-kernel` | tested | Extracts explicit/implicit reqs, arbitrary disciplines, criteria |
| 6 | Dynamic Agent Factory | `warkam-cognition` | tested | Create, fuse, suspend, resume, replace, retire |
| 7 | Dynamic Role Synthesis | `warkam-cognition` | tested | Single, 2-in-1, N-in-1, parallel, cross-disciplinary |
| 8 | Multidisciplinary Fusion | `warkam-cognition` | tested | Shared constraints & cross-domain tension integration |
| 9 | Intelligent Reasoning Router | `warkam-cognition` | tested | Selects across all 14 `ReasoningStrategy` variants |
| 10 | Adaptive Execution Graph | `warkam-cognition` | tested | Sequential DAG execution with revision & idempotency keys |
| 11 | Universal Model Gateway | `warkam-inference` | tested | `ProviderRegistry` seam + descriptor verifier, Deterministic, live-verified Ollama (`qwen2.5:1.5b`), experimental PocketNPU (`Sharmapank-j/pocketnpu` v0.1.1 HTTP/CLI), `llama.cpp` CLI with `native_context()` system-prompt fix, repetition controls, and opt-in `WARKAM_LLAMA_NGL` GPU offload, OpenAI-compat HTTP/HTTPS adapter (OS-native TLS via system `curl --config -` on desktop/server), opt-in `/v1/images/generations` adapter, stubs for native FFI/MLC/mesh |
| 12 | Intelligent Inference Router | `warkam-inference` | tested | Tier-aware multi-factor scoring (`Deterministic` vs `SmallLocal`+), privacy, offline, cost=0, VRAM, history |
| 13 | Universal Capability Graph | `warkam-capabilities` | tested | 10 built-in typed versioned manifests + gap detection |
| 14 | Capability Acquisition Engine | `warkam-capabilities` | experimental | 10-stage lifecycle state machine; automatic download/synthesis pending |
| 15 | Universal Tool Engine | `warkam-capabilities` | tested | `ToolProvider` + `WorkspaceSandboxRunner` + `WasmSandboxRunner` (`wasmi` `2.0.6`, fuel-metered, zero host imports) seams, sandboxed fs/sha256/math/json/text/env/flaky tools, MCP JSON-RPC 2.0 stdio server (`warkam mcp-serve`), plus 27 permission-governed chat tool actions (28 names incl. alias) in `warkam-kernel` |
| 16 | Programmatic Execution Engine | `warkam-capabilities` | tested | Compiled sequential deterministic tool pipelines |
| 17 | Context Virtualization Engine | `warkam-knowledge` | tested | 8-layer budget, dedup, compaction, cache prefix SHA-256 |
| 18 | Hierarchical Memory Engine | `warkam-knowledge` | tested | 11 memory classes + pinned-always retrieval + inspect/update/correct/delete/export/retention (`PATCH /api/memory/{id}`, `GET /api/memory/export`, `GET /api/context/preview`) |
| 19 | Knowledge Intelligence Engine | `warkam-knowledge` | tested | Multi-graph taxonomy, provenance, dedup, contradiction detection + pure-Rust inverted index, cosine vector store & RRF hybrid fusion |
| 20 | Resource-Adaptive Knowledge Engine | `warkam-knowledge` | tested | Hot/Warm/Cold tiers, lossy-flagged compression, archive reconstruct, integrity check |
| 21 | Dynamic Knowledge Compiler | `warkam-knowledge` | tested | Compiles minimal task-specific view |
| 22 | Elastic Intelligence Engine | `warkam-resources` | tested | Contraction under Critical pressure & recovery expansion |
| 23 | User Knowledge Intelligence | `warkam-knowledge` | tested | Separates beliefs, assumptions, prefs, hypotheses, verified facts; injected via `format_for_prompt()` into non-greeting chats + `GET /api/user-profile/export` |
| 24 | Creative Intelligence Engine | `warkam-cognition` | experimental | Cross-domain recombination tagged `SyntheticOutput` |
| 25 | Scientific Research Engine | `warkam-cognition` | experimental | 10-stage scientific workflow draft |
| 26 | Hypothesis Generation Engine | `warkam-cognition` | experimental | Competing hypotheses tagged `Hypothesis` |
| 27 | Synthetic Cognition Engine | `warkam-cognition` | experimental | Epistemic segregation types |
| 28 | Universal Multimodal Engine | `warkam-cognition` | experimental | Typed `MultimodalArtifact` envelope in `warkam-core`, pure-Rust `lopdf` PDF text extraction + WAV/FLAC/MP3/OGG/MP4/WebM/PNG/JPEG/WebP container metadata (`POST /api/multimodal/ingest`); OCR/ASR/video decoding still pending |
| 29 | Persistent Personal Intelligence | `warkam-cognition` | experimental | Persistent objectives & schedule registry (daemon loop pending) |
| 30 | Universal Environment Engine | `warkam-environment` | tested | OS/arch/WSL2/Python/Node/Ollama/ADB discovery + read-only Android device detail probe |
| 31 | Universal Device Interaction Engine | `warkam-environment` | experimental | ADB device probe + Android capability evaluation matrix; separate out-of-track Lab APK bundles the ARM64 CLI and PocketNPU runtime with a checksum-pinned Qwen2.5 model picker/downloader; Q4_K_M CPU inference smoke-tested on POCO X4 Pro; production native integrations remain unimplemented |
| 32 | Privileged Execution Broker | `warkam-environment` | tested | Allowlist + human approval + unconditional root ban + audit log |
| 33 | Environment Capability Evolution | `warkam-environment` | interface-only | Planned dynamic adapter discovery |
| 34 | Distributed Intelligence Engine | `warkam-environment` | interface-only | `UltraLinkContract` stub; no RAM/VRAM pooling claimed |
| 35 | Durable Execution Engine | `warkam-state` | tested | Checkpoints, rollback, branching, idempotency, incomplete recovery |
| 36 | Transactional State Engine | `warkam-state` | tested | Atomic temp-rename JSON snapshots + append-only JSONL event log |
| 37 | Universal Verification Engine | `warkam-observer` | tested | Domain policies (Medicine/Finance/Law/Eng/Cyber/Robotics/Research) + pure-Rust static code checker (`code_check.rs`) + opt-in zero-execution Python AST check (`syntax_check.rs`) |
| 38 | Proof-of-Completion Engine | `warkam-observer` | tested | SHA-256 attestations across all 6 completion states |
| 39 | Risk and Safety Engine | `warkam-security` | tested | Risk floors, keyword escalation, emergency stop |
| 40 | Security and Permission Engine | `warkam-security` | tested | Least privilege, `PathGuard`, prompt-injection boundaries |
| 41 | Cognitive Budget Optimizer | `warkam-resources` | tested | Call ceilings & marginal-value agent admission |
| 42 | Hardware Resource Engine | `warkam-resources` | tested | Safe-Rust live CPU/RAM/disk/nvidia-smi + NPU probe |
| 43 | Self-Learning Engine | `warkam-evolution` | tested | Persistent experience/failure store + reuse |
| 44 | Meta-Learning Engine | `warkam-evolution` | experimental | Provider/strategy outcome counters |
| 45 | Verified Skill Evolution | `warkam-evolution` | tested | Promotes verified high-score experiences to typed skills |
| 46 | Controlled Self-Evolution Engine | `warkam-evolution` | experimental | 11-stage proposal lifecycle + rollback |
| 47 | Evolution Governance Engine | `warkam-evolution` | tested | Blocks autonomous edits to protected policies/permissions/verifiers |
| 48 | Observability and Audit Engine | `warkam-security` | tested | `tracing` + tamper-evident SHA-256 hash-chained audit ledger |
