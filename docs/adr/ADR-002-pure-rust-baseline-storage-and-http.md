# ADR-002: Pure-Rust Zero-C-Dependency Baseline for v0.1

- **Status:** Accepted
- **Date:** 2026-12-22

## Context
The Windows development machine uses `stable-x86_64-pc-windows-gnu` without `cmake`, `gcc`, or `clang` on `PATH`. Crates requiring native C/C++ builds (`rusqlite` bundled, `zstd-sys`, `tree-sitter`, `llama-cpp-sys-2`, `wasmtime`, `ring`) create immediate toolchain friction on Windows GNU and cross-compilation targets (`x86_64-unknown-linux-musl`, `aarch64-linux-android`).

## Decision
- Use atomic temp-rename JSON snapshots + append-only JSONL WAL (`warkam-state`) as the primary `v0.1` durable store, keeping trait contracts for SQLite, PostgreSQL, LanceDB, and Tantivy.
- Use a minimal pure-Rust async HTTP/1.1 client (`tokio::net::TcpStream`) for local Ollama and OpenAI-compatible inference servers, returning an explicit `NotImplemented` error for `https://` until a TLS feature flag is enabled.
- Enforce `#![forbid(unsafe_code)]` workspace-wide.

## Consequences
- Reliable zero-C-dependency builds on Windows GNU, Linux musl, and Android preparation.
- Heavy native integrations (SQLite, LanceDB, Tantivy, Wasmtime, Zstd, TLS) are isolated behind explicit feature flags / trait boundaries for `v0.2`–`v0.5`.
