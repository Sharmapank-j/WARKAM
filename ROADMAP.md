# WARKAM Roadmap (`v0.1` -> `v1.0`)

All versions share the same unified modular-monolith architecture established in `v0.1`. No fundamental architectural responsibility is deferred until later versions.

The [v0.2 implementation prompt](docs/development/ANTIGRAVITY_V0_2.md) defines the next acceptance checks. The initial changes keep the v0.1 package identifiers until release preparation.

| Version | Refinement Priority | Key Milestones |
| --- | --- | --- |
| **v0.1** (current) | Complete architectural DNA & working end-to-end vertical slice | 13-crate Rust workspace, all 48 subsystems mapped, typed contracts, CLI, Axum API + web UI shell, 7 milestone scenarios passing |
| **v0.2** | Agent execution, reliability and interface refinement | Budget-aware reviews and task traces, then per-step verification, cancellation, recovery, SQLite (`rusqlite`) & Tantivy optional feature flags, Wasmtime/WASI plugin sandbox adapter, MCP stdio transport |
| **v0.3** | Observer governance, agents & adaptive compilation | Real multi-step agent scheduling, dynamic parallel Tokio DAG execution, expanded meta-observer failure tests |
| **v0.4** | Knowledge, memory & reasoning | LanceDB/pgvector embedding backend, Zstandard cold archive compression, Tree-sitter code graph indexer |
| **v0.5** | Inference & resource adaptation | Pulled local Ollama & PocketNPU (`v0.1.1`) benchmarks vs deterministic engine, llama.cpp server benchmarks, TLS/HTTPS client feature |
| **v0.6** | Environment, device & distributed execution | Android Kotlin+Rust JNI agent (`aarch64-linux-android`), Shizuku/Accessibility/Termux bridge, POCO X4 Pro brokered lab tests, UltraLink protocol implementation |
| **v0.7** | Creativity, research & learning | Python scientific bridge, reproducible ablation suite, literature adapter, automated hypothesis validation loops |
| **v0.8** | Persistent intelligence & controlled evolution | Background scheduler daemon, event triggers, isolated git-worktree evolution candidate testing & rollback |
| **v0.9** | Security, benchmarking & hardening | Independent security audit, dependency scanning (`cargo-audit`), fuzzing `PathGuard` & expression parsers, SWE-bench/GAIA/BFCL harness |
| **v1.0** | Mature first-generation release | Validated across Windows/WSL2/Android/iPad UI, reproducible benchmark baseline, documented extension ecosystem |
