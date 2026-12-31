# Capability Matrix (v0.2.0-beta.3)

## Source changes after beta.3

| Area | Status | Scope and evidence |
| --- | --- | --- |
| BLOOD | Tested | Optional peer feedback for local reviews within a single task. Scoped counters are exposed by the task trace API. Review slots and final answer reservation stay under the observer plan. |
| Live preview | Tested | Chat and Studio use a shared frame with static updates, optional inline JS, console, scale and stop. See `scripts/check_chat.py`. |
| Coding and skill selection | Tested | 50 guides, up to four per request. The multilingual routing set has 300 examples. Static checks and the model call budget are tested separately. |
| Video input | Functional | The user selects still images locally. A compatible vision model receives JPEGs. Audio and video file details are metadata only. |
| GGUF vision | Experimental | Select a projector for an installed llama.cpp vision runner or choose text only. Auto pairing requires a unique matching candidate. Actual compatibility depends on the files and runner. |
| WebAssembly | Tested | `POST /api/sandbox/wasm/inspect` reports numeric signatures before a separate execution request. The multi-function fixture checks the exported function's own parameters. |

## v0.2.0-beta.3

The skill router includes 50 on-demand guides and multilingual matching. Research uses per-message consent. Named backend projects enforce strict privacy and cannot control the shared browser. Browser-side project folders are organizational. API authentication is optional. Estimated spending checks do not enforce provider billing.

## Runtime foundations

Experimental · [50 task-scoped model guides](skills/README.md) are available from Chat, `warkam skills` and `GET /api/skills`. Matching guides are applied automatically to eligible model requests. The task response lists applied guide names in `inference_config.applied_skills` when present. They share the existing model and permission boundaries. Native tool counts are unchanged.

Native context limits range from 1,024 to 8,192 tokens by resource profile. Short prompts can use a smaller window.

Experimental · GET /api/models/vision checks local vision support across Ollama and llama.cpp (`?provider=llama-cpp|ollama-local|auto`), returning `{model, provider, vision}`. GET /api/models/gguf reports `projectors`, `projector_pairs`, and `mtmd_ready`; POST /api/models/gguf rejects standalone `mmproj-*.gguf` loads and auto-pairs matching projectors with `llama-mtmd-cli` for local CPU vision. POST /api/tasks accepts up to three base64 images (PNG or JPEG, 6 MiB encoded total), storing them only in ephemeral temp files cleaned up on drop for `llama-mtmd-cli` (never in the task journal). Set async_run and preview to true, then use GET /api/tasks/{id}/stream?preview=true with the matching X-Warkam-Project header. Each connection starts a fresh draft from memory. Append preview.delta within one connection and replace the draft with the saved task answer at end. Preview frames have no journal ID.

Experimental · PR #25 also adds: 27 permission-governed chat tool actions (28 names incl. `memory.list`/`memory.search` alias: cross-chat search, project/profile/memory/automation controls, hardware telemetry, ADB device details, workspace tools, `web.search`, `browser.browse`, `diagram.{mindmap,flowchart,timeline}`, `actions.extract`); opt-in Wikipedia/DuckDuckGo/Google CSE web search (`search.rs`); localhost Chrome/Edge CDP browser endpoints (`/api/browser/*`); opt-in isolated zero-execution Python AST check (`syntax_check.rs`); `InferenceRequest::native_context()` system-prompt preservation; and opt-in `WARKAM_LLAMA_NGL` GPU offload for `llama.cpp`.

Experimental · The task trace exposes running and team_active flags. Live streams use task-local event offsets. Team controls return 409 outside an active team. The model library can stream a GGUF copy to the browser or Android document picker.

Experimental · POST /api/tasks accepts an optional positive max_inference_calls up to the runtime ceiling. GET /api/tasks/{id}/trace returns schema version 1 with state, budget, plan and event metadata in reverse journal order. Legacy records can lack a plan. The UI exposes 1, 2, 3 or default calls per task.


## Integrated components

Experimental features include saved sessions, distinct Ollama reviewer pairs, GGUF file selection, preference learning from explicit output formats, and an append-only review log. Specialist slots run sequentially on eligible local Ollama tasks. No credentials are verified.


## Built-in Native Tools (`warkam-capabilities`)

| Capability ID | Risk | Sandbox | Status |
| --- | --- | --- | --- |
| `fs.list` | Low | `PathGuard` + `PermissionScope::FsRead` | tested |
| `fs.read` | Low | `PathGuard` + `PermissionScope::FsRead` | tested |
| `fs.write` | Medium | `PathGuard` + `PermissionScope::FsWrite` | tested |
| `fs.delete` | High | `PathGuard` + `PermissionScope::FsDelete` | tested |
| `compute.sha256` | Low | Pure deterministic | tested |
| `compute.eval_math` | Low | Pure recursive-descent (no shell/eval) | tested |
| `json.inspect` | Low | Pure `serde_json` | tested |
| `text.analyze` | Low | Pure deterministic | tested |
| `env.probe_os` | Low | `PermissionScope::EnvironmentDiscover` | tested |
| `sim.flaky_probe` | Low | Controlled recovery test probe | tested |

## Inference Adapters (`warkam-inference`)

| Provider | Local | Cloud Cost | Status | Notes |
| --- | --- | --- | --- | --- |
| `deterministic-local` | Yes | `$0.00` | tested | Always available offline; never misrepresented as an LLM |
| `ollama-local` | Yes | `$0.00` | tested | Real HTTP/1.1 `/api/tags` + `/api/chat` (with chunked decoding, `num_predict`, 120s cold-load timeout); live-verified with `qwen2.5:1.5b` |
| `openai-compat` | Configurable | Disabled by default | functional | Real HTTP/HTTPS `/v1/chat/completions` & `/v1/models` (OS-native TLS via system `curl --config -` stdin secrets on desktop/server; no C toolchain); auto-avoids double `/v1` |
| `cloud-apis` | Remote (opt-in) | Disabled by default | functional | Explicit `Cloud Models & APIs` manager (`GET/POST/DELETE /api/models/cloud*`) with 9 presets (OpenAI, Anthropic Messages API, Gemini, OpenRouter, Groq, DeepSeek, Mistral, Together, Custom). Local-only default (`allow_cloud: false`); API keys stay strictly in server RAM or env vars (never written to disk, Git, or audit logs); Auto routing never spends cloud tokens unless explicitly selected |
| `pocketnpu` | Yes | `$0.00` | experimental | Audited `Sharmapank-j/pocketnpu` (`v0.1.1`, `Apache-2.0 OR MIT`); real HTTP `/health` + `/v1/chat/completions` & CLI `--json` adapter; separate Android Lab APK adds a pinned local-model chooser/downloader and PocketNPU CLI path, with Q4_K_M CPU inference smoke-tested on POCO X4 Pro. Exp. Vulkan prefill, QNN NPU probe-only; see [pocketnpu-audit.md](docs/architecture/pocketnpu-audit.md) |
| `llama-cpp-native` | Planned | `$0.00` | interface-only | Native C++ FFI deferred (no cmake/clang on host) |
| `mlc-llm` | Planned | `$0.00` | interface-only | Future mobile/GPU compiled model adapter |
| `distributed-node` | Mesh | `$0.00` | interface-only | Pending UltraLink peer verification |

## Storage & Retrieval Adapters

| Adapter | Status | Notes |
| --- | --- | --- |
| Atomic JSON + JSONL WAL | tested | Active zero-C-dep store |
| Pure-Rust inverted index (`InMemoryFullTextStore`) | tested | Implements `FullTextStoreBackend` + TF-IDF scoring |
| Pure-Rust cosine vector store (`InMemoryVectorStore`) | tested | Implements `VectorStoreBackend` + deterministic lexical `hash_embed_text` + RRF hybrid fusion (not neural embeddings) |
| MCP stdio JSON-RPC 2.0 server (`warkam mcp-serve`) | tested | Routed strictly through `ToolExecutor` + `PermissionEngine` + `PathGuard` |
| SQLite (`rusqlite`) | interface-only | Deferred native C build dependency |
| PostgreSQL (`sqlx`) | unimplemented | Planned for multi-user deployments |
| LanceDB / pgvector | interface-only | `VectorStoreBackend` trait defined |
| Tantivy | interface-only | `FullTextStoreBackend` trait defined |

## Definition Seams, Profiles, Recipes & Lifecycle Hooks

| Component | Module | Status | Notes |
| --- | --- | --- | --- |
| `ToolProvider` & `WorkspaceSandboxRunner` (`SandboxRunner`) | `warkam-core`, `warkam-capabilities` | tested | Pure-Rust provider/consumer decoupling; `PathGuard` + `PermissionEngine` always enforced |
| `WasmSandboxRunner` (`SandboxRunner`) | `warkam-capabilities` | tested | Pure-Rust `wasmi` (`2.0.6`, zero C deps) fuel-metered WebAssembly sandbox (1 MiB module cap, 16 MiB memory cap, zero host/WASI imports); exposed at `POST /api/sandbox/wasm` |
| `ingest_bytes` (PDF / Container Metadata) | `warkam-cognition` | tested | Pure-Rust `lopdf` (`0.48.0`) PDF text extraction (≤ 32 KiB) + WAV/FLAC/MP3/OGG/MP4/WebM/PNG/JPEG/WebP container headers (`POST /api/multimodal/ingest`); honestly flags missing OCR/ASR/video decoders |
| `ImageGenerationAdapter` | `warkam-inference` | tested | OpenAI-compatible `/v1/images/generations` adapter for local (`sd-server`, LocalAI, ComfyUI bridge) or opt-in cloud endpoints (`POST /api/images/generate`); never fabricates fake images |
| `ProviderRegistry` & `verify_adapter_descriptor` | `warkam-inference` | tested | Dynamic inference adapter registration honoring `disabled_providers` (keeping `deterministic-local` safety fallback) |
| `EnvironmentAdapter` & `VerifierPolicy` traits | `warkam-core` | interface-only | Pure extensible contracts for future environment probes and domain verifiers |
| `HarnessProfile`, `HarnessPatch`, `HarnessRecipe`, `CapabilityBundle` | `warkam-core`, `profiles/`, `recipes/`, `warkam-cli` | tested | Builtin + TOML/JSON profiles (`--profile`), variable-interpolated recipes (`--recipe --var`), and unpatchable-security `patch.toml` (`--patch`) |
| `HookRegistry` (`ArgValidationHook`, `SecretRedactionHook`, `TelemetryMetricsHook`) | `warkam-core`, `warkam-kernel` | tested | Deterministic `PreTool` deny/arg-guard, `PostTool` secret redaction, `PreModel` scrubbing, and `PostVerify` hooks |

## Ecosystem Interoperability Contracts

PocketNPU (`experimental`), UltraLink (`interface-only`), Medimind (`interface-only`), Alice (`interface-only`), eduRave.ai (`interface-only`), PPTmakerAI (`interface-only`), Indica Anime (`interface-only`), God'sEye7 (`interface-only`), Android Launcher (`interface-only`), Future Rust OS (`unimplemented`). Each preserves an isolated data namespace and domain policy boundary.
