# WARKAM Architecture (V1 / v0.1.0)

## 1. Backend vs Frontend Separation & Modular Monolith

WARKAM cleanly separates its **Rust backend runtime** from its **web frontend client** while keeping a single-binary distribution:

| Layer | Location | Responsibilities |
| --- | --- | --- |
| **Backend Core (13 crates)** | `crates/` | All 48 architectural subsystems, `UniversalTaskContract`, security/policy kernel, durable state, telemetry, knowledge/hybrid retrieval, inference gateway, tools, MCP stdio (`warkam mcp-serve`), observer, evolution |
| **Backend HTTP API** | `crates/warkam-cli/src/api.rs` | Axum JSON REST API (`/api/status`, `/api/hardware`, `/api/capabilities`, `/api/audit`, `/api/subsystems`, `/api/architecture`, `POST /api/tasks`) |
| **Frontend Web Client** | `frontend/` | Standalone `index.html`, `styles.css`, `app.js`, and `README.md` (zero bundler; consumes `/api/*` exclusively and embeds cleanly via `include_str!`) |
| **Brand Assets** | `assets/` | Original minimalist `warkam-logo.svg` |

WARKAM consolidates all **48 required architectural subsystems** into a single **13-crate acyclic Rust workspace**. No premature microservices or per-engine processes are introduced. All subsystems share:

- One **Universal Task Contract** (`warkam_core::UniversalTaskContract`)
- One **Protected Policy Kernel & Permission Engine** (`warkam_security`)
- One **Knowledge & Memory Infrastructure** (`warkam_knowledge`)
- One **Durable Event-Sourced State Store** (`warkam_state`)
- One **Hardware Telemetry & Elastic Resource Budget** (`warkam_resources`)
- One **Independent Observer & Proof-of-Completion Framework** (`warkam_observer`)

```mermaid
flowchart TD
    CLI["warkam-cli (CLI + Axum API + Web UI)"] --> K["warkam-kernel (Kernel, Meta-Control, Compiler, Objective Intel)"]
    K --> OBS["warkam-observer (Observer, Meta-Observer, Verifier, Proof-of-Completion)"]
    K --> COG["warkam-cognition (Agents, Fusion, Reasoning, DAG, Creative, Research, Personal)"]
    K --> EVO["warkam-evolution (Experience, Skills, Meta-Learning, Evolution Governance)"]
    K --> INF["warkam-inference (Model Gateway, Router, Deterministic, Ollama, OpenAI-compat, PocketNPU hook)"]
    K --> CAP["warkam-capabilities (Capability Graph, Acquisition, Sandboxed Tools, Pipelines, MCP)"]
    K --> ENV["warkam-environment (OS/ADB Discovery, Privileged Broker, UltraLink & Ecosystem Contracts)"]
    K --> KNW["warkam-knowledge (11-Class Memory, Multi-Graph, Adaptive Tiers, Context Virt, User Knowledge)"]
    K --> RES["warkam-resources (Telemetry, Elastic Intelligence, Cognitive Budget Optimizer)"]
    K --> ST["warkam-state (Event WAL, Atomic Snapshots, Checkpoints, Branching, Idempotency)"]
    K --> SEC["warkam-security (Protected Policy Kernel, Permissions, Risk, Injection Guard, Audit Chain)"]
    OBS --> SEC
    OBS --> KNW
    EVO --> OBS
    EVO --> SEC
    EVO --> KNW
    COG --> KNW
    COG --> RES
    CAP --> SEC
    CAP --> RES
    ENV --> SEC
    ENV --> RES
    INF --> RES
    KNW --> RES
    SEC --> CORE["warkam-core (Types, Task Contract, Events, Errors, Traits, 48-Subsystem Registry)"]
    ST --> CORE
    RES --> CORE
```

## 2. End-to-End Execution Pipeline

1. **Task Initialization:** Allocates `UniversalTaskContract`, persists initial snapshot, logs event & SHA-256 audit entry.
2. **Resource Inspection:** Captures live OS/GPU telemetry (or injected snapshot in constrained tests) and classifies `ResourceProfile` (`Critical` / `Constrained` / `Balanced` / `HighCapacity`).
3. **Objective Intelligence:** Extracts explicit/implicit requirements, arbitrary open-ended disciplines, `DomainPolicyKind`, complexity, acceptance criteria, and capability gaps.
4. **Adaptive Harness Compilation:** Produces a `CompiledHarness` (elastic envelope, observer depth, reasoning strategies from 14 modes, dynamically synthesized agents, execution DAG, risk assessment, domain verification rules).
5. **Observer Initialization:** Creates task-specific `TaskObserver` (plus hierarchical sub-observer for multidisciplinary or high-risk tasks).
6. **Knowledge & Experience Activation:** Adapts Hot/Warm/Cold tiers, checks cold-archive integrity, compiles minimal task knowledge view, checks reusable validated experiences, and virtualizes 8-layer context within byte budget.
7. **Checkpoint:** Persists atomic pre-execution snapshot for rollback/recovery.
8. **Authorized Tool Execution:** Runs sandboxed native tools under `PermissionEngine` + `PathGuard` with bounded retries and live harness recompilation on transient failures. Security denials are never retried.
9. **Multidisciplinary Fusion:** Integrates shared constraints, cross-domain tensions, and unified methodology (never concatenates separate answers).
10. **Model Routing & Inference:** Multi-factor router chooses deterministic-first or eligible local/remote adapter respecting `offline_only`, `privacy_strict`, `cost_limit_usd`, and available VRAM.
11. **Independent Verification & Proof:** Issues SHA-256 `ProofOfCompletion` distinguishing all 6 completion states; grades all 7 dimensions with hard safety/verification overrides; runs `MetaObserverAssessment`.
12. **Self-Learning & Persistence:** Records experience (or failure lesson), promotes high-scoring verified experiences to typed skills, updates meta-learning stats, saves episodic/failure memory, and appends tamper-evident audit entry.

## 3. Mapping All 48 Subsystems to Crates

Run `warkam version` to print the live compiled canonical registry (`warkam_core::canonical_subsystems()`), or inspect [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md).
