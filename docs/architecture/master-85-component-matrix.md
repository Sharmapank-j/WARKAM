# Master Architecture Coverage Matrix — 85 Logical Responsibilities (`v0.1.0`)

Reconciles Section 4 of the Master Specification (85 logical components across Groups A–J) against the actual 13-crate modular monolith (`warkam-core`, `warkam-security`, `warkam-state`, `warkam-resources`, `warkam-knowledge`, `warkam-inference`, `warkam-capabilities`, `warkam-environment`, `warkam-cognition`, `warkam-observer`, `warkam-evolution`, `warkam-kernel`, `warkam-cli`) plus `web/` UI.

No empty crates were created solely to mirror 85 names. Status taxonomy: `unimplemented` · `interface-only` · `experimental` · `functional` · `tested` · `validated`.

| Group | # | Logical Component | Crate / Surface | Status | Honest Notes |
| --- | ---: | --- | --- | --- | --- |
| A. Observer (9) | 1 | Universal Observer Engine | `warkam-observer` | tested | Task observer, 7 dimensions, loop detection |
| A | 2 | Observer Compiler | `warkam-kernel` | tested | `ObserverConfig::default_for_risk` & adaptive depth |
| A | 3 | Recursive Observer Engine | `warkam-observer` | tested | Bounded hierarchical sub-observer spawning |
| A | 4 | Continuous Grading Engine | `warkam-observer` | tested | 7 configurable weighted dimensions |
| A | 5 | Workflow Integrity Engine | `warkam-observer` | tested | Stepwise DAG verification & stagnation halt |
| A | 6 | Agent Intervention Engine | `warkam-observer` | tested | Recommends retry/redirect/halt on failure |
| A | 7 | Expectation Intelligence Engine | `warkam-kernel` | tested | Extracts explicit/implicit requirements & criteria |
| A | 8 | Beyond Expectations Engine | `warkam-observer` | experimental | Tracks `AdditionalValue` grading dimension; L0–L5 rubric pending |
| A | 9 | Observer Assurance Engine | `warkam-observer` | tested | `MetaObserverAssessment` catches unjustified pass |
| B. Core Adaptive (9) | 10 | Meta-Control Engine | `warkam-kernel` | tested | Coordinates budget, risk, observer & recovery |
| B | 11 | Adaptive Harness Compiler | `warkam-kernel` | tested | Per-objective compilation & live revision increment |
| B | 12 | Objective Intelligence Engine | `warkam-kernel` | tested | Discipline/tool/math/risk extraction |
| B | 13 | Dynamic Agent Factory | `warkam-cognition` | tested | Create, merge, suspend, resume, replace, retire |
| B | 14 | Dynamic Role Synthesis Engine | `warkam-cognition` | tested | Single, 2-in-1, N-in-1, cross-disciplinary |
| B | 15 | Multidisciplinary Fusion Engine | `warkam-cognition` | tested | Tension/constraint integration brief |
| B | 16 | Expertise Allocation Engine | `warkam-cognition` | tested | Elastic agent budget scaling |
| B | 17 | Intelligent Reasoning Router | `warkam-cognition` | tested | Selects across 14 reasoning strategies |
| B | 18 | Adaptive Execution Graph | `warkam-cognition` | tested | Sequential DAG with `depends_on` & retries |
| C. Models & Caps (8) | 19 | Universal Capability Graph | `warkam-capabilities` | tested | 10 typed manifests + gap detection |
| C | 20 | Capability Acquisition Engine | `warkam-capabilities` | experimental | 10-stage gap lifecycle; auto-install pending |
| C | 21 | Universal Model Gateway | `warkam-inference` | tested | Deterministic, Ollama, OpenAI HTTP/1.1, PocketNPU |
| C | 22 | Intelligent Model Router | `warkam-inference` | tested | Tier/VRAM/cost/privacy + `preferred_provider` |
| C | 23 | Universal Tool Engine | `warkam-capabilities` | tested | Sandboxed fs/math/hash/json/text/env + MCP stdio |
| C | 24 | Programmatic Execution Engine | `warkam-capabilities` | tested | Compiled deterministic sequential pipelines |
| C | 25 | Native Inference Integration Engine | `warkam-inference` | experimental | PocketNPU HTTP/CLI adapter; llama.cpp FFI stub |
| C | 26 | Hardware Acceleration Router | `warkam-inference` | experimental | CPU/Vulkan prefill via PocketNPU; QNN probe-only |
| D. Knowledge (6) | 27 | Context Virtualization Engine | `warkam-knowledge` | tested | 8-layer UTF-8 byte-budgeted context + prefix hash |
| D | 28 | Hierarchical Memory Engine | `warkam-knowledge` | tested | 11 memory classes + CRUD + hybrid reindex |
| D | 29 | Knowledge Intelligence Engine | `warkam-knowledge` | tested | Provenance graph + TF-IDF + cosine vector + RRF |
| D | 30 | Semantic Alignment Engine | `warkam-knowledge` | experimental | Contradiction detection; neural alignment pending |
| D | 31 | User Knowledge Intelligence Engine | `warkam-knowledge` | tested | Separates beliefs, prefs, hypotheses, verified facts |
| D | 32 | Evidence and Uncertainty Engine | `warkam-core` / `observer` | tested | `EpistemicStatus` + SHA-256 `EvidenceRecord` |
| E. RAKE (13) | 33 | Resource-Adaptive Knowledge Engine | `warkam-knowledge` | tested | Tier adaptation & lossless cold-archive restore |
| E | 34 | Real-Time Resource Observer | `warkam-resources` | tested | Safe-Rust CPU/RAM/disk/nvidia-smi + NPU probe |
| E | 35 | Dynamic Knowledge Compiler | `warkam-knowledge` | tested | Minimal task-specific view compilation |
| E | 36 | Knowledge Compression Engine | `warkam-knowledge` | tested | Lossy-flagged UTF-8-safe compression w/ pinned facts |
| E | 37 | Adaptive Knowledge Graph Engine | `warkam-knowledge` | experimental | Node tiering; hypergraph/temporal pruning pending |
| E | 38 | Knowledge Paging Engine | `warkam-knowledge` | tested | Cold-archive disk offload & reconstruction |
| E | 39 | Semantic Priority Engine | `warkam-knowledge` | tested | Node `priority` + `pinned_facts` preservation |
| E | 40 | Knowledge Reconstruction Engine | `warkam-knowledge` | tested | Exact byte-equal restore from cold archive |
| E | 41 | Adaptive Precision Engine | `warkam-resources` | interface-only | Quantization choice delegated to external backends |
| E | 42 | Resource Prediction Engine | `warkam-resources` | unimplemented | Planned historical workload estimator |
| E | 43 | Elastic Intelligence Engine | `warkam-resources` | tested | Contracts/expands agents, tier, budget, observer |
| E | 44 | Knowledge Integrity Engine | `warkam-knowledge` | tested | Checks pinned facts & archive SHA-256 digests |
| E | 45 | Distributed Knowledge Engine | `warkam-environment` | interface-only | `UltraLinkContract::query_remote_knowledge` stub |
| F. Creative/Sci (6) | 46 | Cross-Domain Innovation Engine | `warkam-cognition` | experimental | Pairwise concept recombination (`SyntheticOutput`) |
| F | 47 | Creative Intelligence Engine | `warkam-cognition` | experimental | Exposed via `POST /api/research/draft` |
| F | 48 | Hypothesis Generation Engine | `warkam-cognition` | experimental | Competing falsifiable hypotheses |
| F | 49 | Autonomous Research Engine | `warkam-cognition` | experimental | 10-stage workflow draft; offline lit search pending |
| F | 50 | Synthetic Cognition Engine | `warkam-cognition` | experimental | Epistemic segregation types |
| F | 51 | Experimental Validation Engine | `warkam-cognition` | interface-only | Reproducible runner harness planned `v0.7` |
| G. Action/Device (14) | 52 | Autonomous Execution Engine | `warkam-kernel` | tested | Bounded-retry tool loop under observer |
| G | 53 | Multimodal Intelligence Engine | `warkam-core` / `web` | interface-only | Typed envelope + local camera/screen/file preview |
| G | 54 | Universal Device Interaction Engine | `warkam-environment` | experimental | ADB probe + Android evaluation matrix |
| G | 55 | Device Perception Engine | `warkam-environment` | unimplemented | Planned UI tree / screenshot ingestion |
| G | 56 | Semantic UI Engine | `warkam-environment` | interface-only | Tier hierarchy defined |
| G | 57 | Visual Grounding Engine | `warkam-environment` | unimplemented | Planned multimodal grounding |
| G | 58 | Action Compilation Engine | `warkam-capabilities` | tested | Deterministic pipeline compilation |
| G | 59 | Device Capability Discovery Engine | `warkam-environment` | tested | OS, WSL2, Python, Node, Ollama, ADB discovery |
| G | 60 | Cross-Device Orchestration Engine | `warkam-environment` | interface-only | `UltraLinkContract` stub |
| G | 61 | Environmental Intelligence Engine | `warkam-environment` | tested | `EnvironmentDiscovery::discover` |
| G | 62 | Event Intelligence Engine | `warkam-state` / `cognition` | experimental | Structured JSONL events; reactive trigger daemon pending |
| G | 63 | Offline Execution Engine | `warkam-inference` | tested | `offline_only = true` egress block + local fallback |
| G | 64 | Automation Learning Engine | `warkam-evolution` | experimental | Experience recording from workflows |
| G | 65 | Human Takeover Engine | `warkam-observer` / `web` | experimental | Approval/cancel/E-Stop/rollback UI controls |
| H. Env/Persist (4) | 66 | Universal Environment Engine | `warkam-environment` | tested | Host discovery & preferred interaction tier |
| H | 67 | Privileged Execution Broker | `warkam-environment` | tested | Allowlist + human gate + unconditional root ban |
| H | 68 | Environment Capability Evolution | `warkam-environment` | interface-only | Planned dynamic adapter validation |
| H | 69 | Persistent Personal Intelligence | `warkam-cognition` | experimental | Persisted objectives & schedules (`GET/POST /api/automation`) |
| I. State/Sec/Opt (11) | 70 | Transactional State Engine | `warkam-state` | tested | Atomic temp-rename snapshots + JSONL WAL |
| I | 71 | Durable Scheduling Engine | `warkam-cognition` | experimental | Persisted schedule definitions; cron daemon pending |
| I | 72 | Universal Verification Engine | `warkam-observer` | tested | Domain policies + gate overrides |
| I | 73 | Action Verification Engine | `warkam-capabilities` / `observer` | tested | Post-action receipts & filesystem verification |
| I | 74 | Proof-of-Completion Engine | `warkam-observer` | tested | SHA-256 attestations across all 6 states |
| I | 75 | Risk and Safety Engine | `warkam-security` | tested | Risk floors, keyword escalation, E-Stop |
| I | 76 | Security and Permission Engine | `warkam-security` | tested | `PathGuard`, `PermissionEngine`, prompt boundary |
| I | 77 | Device Security Engine | `warkam-environment` / `security` | tested | Root/su bans & scoped privilege checks |
| I | 78 | Cognitive Budget Optimizer | `warkam-resources` | tested | Tool/inference ceilings & deterministic bias |
| I | 79 | Hardware Resource Engine | `warkam-resources` | tested | Live hardware collector + snapshots |
| I | 80 | Observability and Audit Engine | `warkam-security` | tested | `tracing` + SHA-256 hash-chained audit ledger |
| J. Learning/Evo (5) | 81 | Self-Learning Engine | `warkam-evolution` | tested | Persistent experience & failure lesson store |
| J | 82 | Meta-Learning Engine | `warkam-evolution` | experimental | Strategy outcome stats |
| J | 83 | Verified Skill Evolution Engine | `warkam-evolution` | tested | Promotes verified experiences (`>= 0.75`) |
| J | 84 | Self-Evolution Engine | `warkam-evolution` | experimental | 11-stage proposal lifecycle + rollback |
| J | 85 | Evolution Governance Engine | `warkam-evolution` | tested | Blocks autonomous edits to protected boundaries |
