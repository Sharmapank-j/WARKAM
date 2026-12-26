# Harness Synthesis & Capability-First Roadmap (23 Systems → WARKAM)

This document records WARKAM's architectural synthesis across **DeepSeek Harness (`dsh`)** and **22 additional agent harnesses / orchestration systems**, mapped onto WARKAM's existing **13-crate pure-Rust modular monolith** (`unsafe_code = "forbid"`).

**Guiding approach:** *Capability-first, version-last.* Keep `v0.x` releases genuinely usable, ship each slice once verified, and tag `v1.0.0` only when core contracts stop breaking. Every slice preserves WARKAM's immutable security core: **nothing may bypass `ProtectedPolicyKernel`, `PermissionEngine`, `PathGuard`, `PrivilegedExecutionBroker`, `AuditLedger`, or mandatory Observer hard gates.**

*(External system mechanisms referenced below reflect architecture research synthesized 2026-12-26; no unverified external benchmarks are claimed as WARKAM results.)*

---

## 1. DeepSeek Harness (`deepseek-ai/deepseek-harness`) Takeaways

- **Core design:** *"Model + Harness = Agent"* / *"Everything is a Plugin"* on **Cordis** (dynamic DI microkernel supporting mount/unmount/hot-reload).
- **Three-tier composition:** **Profiles** (`web`, `tui`, `headless`) → **Bundles** (cooperating plugin stacks) → **Plugins + patch overlays**.
- **Capability Seam Trio:** Split subsystems into **Definition** (types/traits only) / **Provider** (swappable backend) / **Consumer** (loop/tool/UI injecting the Definition). Provider and Consumer depend only on the Definition.
- **Event-sourced runtime & prefix caching:** Append-only session log supporting fork/resume/replay, plus byte-stable prompt prefixes for KV-cache reuse.
- **Creator Mode:** In-chat draft → test → hot-reload of plugins.

| Area | Decision for WARKAM |
| --- | --- |
| Security boundary | **Keep WARKAM's model.** Never make `ProtectedPolicyKernel`, permissions, or verifiers swappable/patchable. |
| Core runtime | **Keep pure-Rust monolith.** Ideal for local-first, low-RAM, offline, and Android ARM64 targets. |
| Subsystem seams | **Borrow fully** (`warkam-core` Definitions, provider registry, contract tests). |
| Config & composition | **Borrow concept** as `warkam.toml` + `profiles/*.toml` + user `patch.toml`. |
| Session replay / fork | **Upgrade** `warkam-state` JSONL WAL into deterministic replay/fork by event offset. |
| Prefix-cache economics | **Borrow & measure** against Ollama / `openai-compat` / PocketNPU (`cache_prefix_sha256` already exists in `context.rs`). |
| Creator Mode | **Borrow with gates:** isolate → test → security check → explicit approval → register (never bypass governance). |

---

## 2. All 23 Harnesses — Adopt vs. Avoid

### A. Plugin, Minimal & Local Harnesses

| Harness | Adopt in WARKAM | Avoid |
| --- | --- | --- |
| **DeepSeek Harness (`dsh`)** | Seam trio, declarative profiles/bundles/patches, prefix caching, guarded Creator Mode | Removing the privileged security kernel |
| **Pi** | Lean `<1k`-token default prompt profile for small local models (`qwen2.5:1.5b` / PocketNPU) | Stripping out permissions & observer checks |
| **OpenCode** | First-class MCP client + optional LSP tool adapter + Plan vs. Act toggle | Large (`~6k+` token) default tool payload on constrained hardware |
| **Goose** | Portable YAML/TOML **Recipes** (reusable task bundles) + OpenTelemetry `gen_ai` traces | Requiring MCP subprocesses for trivial pure-Rust ops |
| **Open Interpreter** | Seamless loopback switching across local inference engines | Unsandboxed host shell execution by default |

### B. Coding & IDE Agent Harnesses

| Harness | Adopt in WARKAM | Avoid |
| --- | --- | --- |
| **Claude Code & Agent SDK** | Typed lifecycle hooks (`PreTool`, `PostTool`, `PreModel`, `PostVerify`) + isolated subagent contexts | Letting hooks silently widen permissions |
| **OpenAI Codex & Agents SDK** | Explicit `handoff()` vs `as_tool()`, OS-native sandbox backends behind `SandboxRunner`, I/O guardrail tripwires | Hardcoding a single OS sandbox |
| **Cursor** | **Git worktree isolation** for parallel coding agents and `SelfEvolutionEngine` candidates | Mutating the user's active working tree during background runs |
| **Aider** | Graph-ranked **Tree-sitter repo/symbol map** in `warkam-knowledge` (optional feature) | Naive regex symbol scraping or dumping whole files |
| **Cline** | Diff/action preview + one-click approve/reject inside `web/` & Android UI | Approval fatigue for pre-authorized safe reads |
| **Google Antigravity** | Progressive-disclosure `SKILL.md` bundles, token-budgeted rules, structured Artifacts, parallel isolated subagents | Dumping every rule/skill body into every prompt |

### C. Orchestration, State, Typed Graphs & Sandboxes

| Harness | Adopt in WARKAM | Avoid |
| --- | --- | --- |
| **OpenHands** | Strict typed **Action/Observation** event log decoupling UI, kernel, and runtime backends | Making Docker mandatory for lightweight local tasks |
| **LangGraph** | First-class **`interrupt()`** human-in-the-loop pause/resume integrated with Observer & UI approvals | Mutating state outside checkpointed transitions |
| **Deep Agents** | Offloading large tool/search outputs to disk handles + explicit structured task-plan state | Keeping megabyte tool outputs raw inside chat history |
| **Pydantic AI** | Extending strict serde/trait typing to durable step journaling | Untyped stringly-typed tool JSON payloads |
| **Temporal** | **Activity-isolated** LLM/tool calls + `Continue-As-New` compaction + webhook/event dedup keys | Running non-deterministic calls directly during replay |
| **AutoGen v0.4** | Bounded Tokio actor message passing for parallel specialist agents | Unbounded free-form agent chatter loops |
| **CrewAI** | Declarative team templates compiled into `AdaptiveExecutionGraph` | Rigid hardcoded roles as the default |
| **LlamaIndex Workflows** | Event-driven async ingestion/indexing pipelines inside `warkam-knowledge` | Coupling orchestration directly to one vector DB |

### D. Persistent Personal, Multi-Channel & Cyber-Physical

| Harness | Adopt in WARKAM | Avoid |
| --- | --- | --- |
| **Hermes Agent (Nous)** | Post-task **Skill Curator** (grade, merge, prune stale skills) + lean retrieval | Letting unverified skills auto-promote without Observer score |
| **OpenClaw** | Unified **WebSocket/SSE control plane** bridging PC, Android, web & optional adapters | Embedding OpenClaw branding/deps or unbounded context bloat |
| **n8n** | Signed **approval callback tokens** + thin connector adapters handing off into durable WARKAM tasks | Running complex cyclic/multi-day reasoning in visual glue alone |
| **Home Assistant** | **Entity/device state bus** + mandatory **verify-after-act** checks (`Action → Wait → Re-read state`) | Assuming a device/tool command succeeded from exit code alone |

---

## 3. 14 Universal Winning Components (vs. `v0.1.0`)

| # | Component | Source Inspiration | WARKAM Today (`v0.1.0`) |
| ---: | --- | --- | --- |
| 1 | Strict **Definition / Provider / Consumer** seams | DeepSeek Harness, Goose | Partial (`InferenceAdapter`, knowledge stores) |
| 2 | **Profiles, Bundles, Recipes & `patch.toml`** | DeepSeek Harness, Goose | Missing (env vars + hardcoded adapter list in `kernel.rs`) |
| 3 | **Minimal prompt mode** (`<1k` tokens) + **progressive-disclosure skills** | Pi, Antigravity | Partial (`ContextVirtualizationEngine` exists; skills not lazy-loaded) |
| 4 | **Prefix-cache-ordered prompt builder** (stable head, volatile tail) | DeepSeek Harness | Partial (`cache_prefix_sha256` hashed, order/hit-rate unmeasured) |
| 5 | **Virtual filesystem / artifact offloading** (anti-context-rot) | Deep Agents, OpenHands | Partial (cold archive exists; tool outputs not auto-spilled) |
| 6 | **Tree-sitter / graph-ranked repo & doc map** | Aider | Missing (optional feature candidate) |
| 7 | **Lifecycle hooks** (`PreTool`, `PostTool`, `PreModel`, `PostVerify`) | Claude Code, Codex | Missing (logic inline inside `kernel.rs`) |
| 8 | **Action/Observation event log + deterministic Replay / Fork / `Continue-As-New`** | OpenHands, Temporal, LangGraph | Partial (`warkam-state` JSONL WAL + snapshot rollback) |
| 9 | **Typed `interrupt()` / human approval tokens + Plan/Act preview** | LangGraph, Cline, n8n | Partial (UI gates & E-Stop exist; mid-run graph pause/resume pending) |
| 10 | **Activity-isolated retries + parallel Tokio actors + Git worktree isolation** | Temporal, AutoGen v0.4, Cursor | Partial (sequential retries exist; parallel DAG & worktrees pending) |
| 11 | **First-class MCP client + OS-native / WASM sandboxing** | OpenCode, Goose, Codex | Partial (MCP **server** exists; MCP **client** & OS/WASM sandbox pending) |
| 12 | **Guarded Creator Mode + Skill Curator** (grade/prune/rollback) | DeepSeek Harness, Hermes | Partial (11-stage `SelfEvolutionEngine` + `ProtectedPolicyKernel` exist) |
| 13 | **Always-on WS/SSE Gateway + Verify-After-Act device state bus** | OpenClaw, Home Assistant | Partial (REST polling + Android foreground service exist) |
| 14 | **Reproducible ablation eval harness + OTel `gen_ai` traces** | Goose, `BENCHMARKS.md` | Partial (manual local Ollama & PocketNPU timings recorded) |

---

## 4. Capability-First 8-Slice Plan

### Slice 1 — Stabilize Daily Driver *(In Progress)*
- Reconcile `main` / `develop`, land PR #11 (`android/` Kotlin/Compose app), keep Dependabot alerts at `0`, smoke-test `app-debug.apk` on POCO X4 Pro (`2201116PI`), plan `chrono` (`RUSTSEC-2026-0543`) migration to `jiff` or `time`.
- **Exit gate:** Clean `main`/`develop`, green CI/Security/Android, zero critical/high Dependabot alerts, verified phone run.

### Slice 2 — Seams, Profiles, Recipes & Hooks
- Move pure trait **Definitions** into `warkam-core`: `InferenceAdapter`, `ToolProvider`, `SandboxRunner`, `StorageBackend`, `EnvironmentAdapter`, `VerifierPolicy`, `LifecycleHook`.
- Replace hardcoded adapter setup in `kernel.rs` with a **Provider Registry**.
- Add `profiles/{minimal,balanced,coding,research,android,headless}.toml`, reusable **Recipes**, and a user `patch.toml` overlay (`ProtectedPolicyKernel` invariants stay unpatchable).
- Wire `PreTool` / `PostTool` / `PreModel` / `PostVerify` hooks.
- **Exit gate:** Same binary boots via `--profile` / `patch.toml`; a `PreTool` hook deterministically blocks a disallowed call before execution.

### Slice 3 — Context Hygiene, Prefix Caching & Lean Local Mode
- Order `context.rs` strictly stable → volatile: `ProtectedPolicies` → `ToolSchemas` → `StaticProjectFacts` → `CurrentObjective` → `History` → *volatile tail*.
- Progressive-disclosure skills + `<1k`-token `minimal` prompt profile.
- Auto-spill large tool outputs (`> 8 KB`) to virtual artifact file handles with summary + retrieval pointer.
- Optional Tree-sitter repo map (`feature = "repo-map"`, built in Linux/WSL2 CI per `B-002`) + optional SQLite/FTS5 memory backend.
- **Exit gate:** Measured prompt bytes, TTFT, and cached-token hit rate improve on repeated multi-turn prompts.

### Slice 4 — Replayable Event Stream, `interrupt()` & Streaming Gateway
- Typed `Action` / `Observation` events in `warkam-state` with `warkam replay <id>`, `warkam fork <id> --at <seq>`, and `Continue-As-New` compaction.
- Activity-isolated retries + `interrupt()` / Resume checkpointing with signed approval tokens + UI **Plan / Act** diff preview.
- **SSE/WebSocket streaming** in `crates/warkam-cli/src/api.rs` and `web/`.
- **Exit gate:** Task pauses for approval, survives process restart, resumes cleanly, and streams live into the UI.

### Slice 5 — Parallel Execution, Sandboxes & MCP Client
- Bounded Tokio actor/DAG concurrency (capped by `ElasticIntelligenceEngine` & thermal state) supporting `handoff()` vs `as_tool()`.
- **Git worktree** sandbox helper for concurrent coding/evolution tasks.
- First-class **MCP client** (behind `PermissionEngine`), optional **LSP** adapter, and optional `wasmtime`/WASI + OS-native sandboxes behind `SandboxRunner`.
- **Exit gate:** Independent DAG branches run concurrently, MCP tools obey permissions, and untrusted code stays isolated.

### Slice 6 — Guarded Creator Mode & Skill Curator
- `Detect gap → Inspect manifests (read-only) → Draft isolated MCP/pipeline/WASM skill → Sandbox test → Security/permission scan → Human approval → Register in CapabilityGraph → One-click rollback.`
- Periodic **Skill Curator** grading skills by real reuse/success/failure rates, deduplicating overlaps, and archiving stale ones.
- **Exit gate:** Prompt-created reusable tool works safely while protected-boundary modification attempts still return HTTP `403`.

### Slice 7 — Always-On Personal Intelligence, Android & Device Bus
- Background scheduler + event-bus daemon (cron, file watchers, webhooks, idempotent dedup keys).
- Mandatory **verify-after-act** state checks for every external/device action.
- Deepen `android/`: ARM64 on-device inference benchmarks, brokered Shizuku / Accessibility / Intents behind `PrivilegedExecutionBroker`, optional `rustls` HTTPS (`B-006`) + bearer token/RBAC before non-loopback binding, and encrypted `UltraLinkContract` sync once specified (`B-004`).
- **Exit gate:** Offline idempotent schedules fire cleanly, device actions self-verify actual state, remote links require TLS + auth.

### Slice 8 — Eval Suite, Hardening & Optional `v1.0` Freeze
- Local OpenTelemetry `gen_ai` spans (zero paid cloud required).
- Automated **ablation benchmark runner** (identical model/prompts comparing bare model vs. WARKAM across BFCL/GAIA/SWE-bench subsets).
- Fuzz `PathGuard` & `eval_math_expression`, add Playwright E2E tests for all 18 `web/` views, configure signed release keystores for Android APK & Tauri 2 installers.
- Tag `v1.0.0` once core contracts stop breaking and field evidence justifies `validated` status flips in `IMPLEMENTATION_STATUS.md`.

---

## 5. Five Anti-Patterns to Avoid Across All Slices

1. **Prompt & tool bloat on small local models** — default to lean prompts and progressive disclosure.
2. **Swappable security boundaries** — keep policy, permission, verifier, and audit enforcement immutable.
3. **Trusting exit codes or model self-reports** — enforce verify-after-act and independent Observer grading.
4. **Dumping raw tool outputs into chat memory** — spill large payloads to disk handles and keep immutable prefixes clean for KV caching.
5. **Premature microservices** — stay a pure-Rust modular monolith until real measurements justify splitting.
