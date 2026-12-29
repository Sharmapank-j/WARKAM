# AGENTS.md — Universal Coding Agent Instructions for WARKAM

All AI coding agents (Antigravity, Codex, Claude Code, GitHub Copilot, etc.) working on **WARKAM (`warkam`)** must follow these shared instructions.

## Identity & Scope

- **Product:** WARKAM — Universal Adaptive Intelligence and Action Harness (`V1`, currently `v0.2.0-beta.2`, mature target `v1.0.0`).
- **Architecture:** Rust-first modular monolith (13 acyclic crates under `crates/`), consolidating all 48 architectural subsystems.
- **Deployment default:** Local-first, offline-safe, zero paid cloud expenditure by default.
- **Primary docs to inspect before edits:**
  - `ARCHITECTURE.md`
  - `IMPLEMENTATION_STATUS.md`
  - `CAPABILITY_MATRIX.md`
  - `SECURITY.md`
  - `BLOCKERS.md`

## Mandatory Engineering Standards

1. **Zero `unsafe` Rust** (`[workspace.lints.rust] unsafe_code = "forbid"`).
2. **Preserve modular monolith boundaries:** Respect the acyclic crate DAG; do not introduce premature microservices or unnecessary C/C++ build dependencies.
3. **Maintain honest status reporting:** Use `unimplemented`, `interface-only`, `experimental`, `functional`, `tested`, or `validated`. Never present stubs or the `deterministic-local` engine as a neural LLM, and never fabricate test outputs or benchmarks.
4. **Never weaken protected security boundaries:** Do not bypass or relax `ProtectedPolicyKernel`, `PermissionEngine`, `PathGuard`, `PrivilegedExecutionBroker`, `AuditLedger`, `EvolutionGovernanceEngine`, or mandatory Observer hard-gate overrides.
5. **No secrets or sensitive data in Git:** Never commit API keys, `.env`, GGUF/model weights, user memory DBs, patient data, or rooted-device credentials.
6. **Commit `Cargo.lock`** for reproducible builds; keep dependency licenses compliant with `deny.toml`.
7. **Branch & commit conventions:** Keep `develop` and `main` as permanent branches. Start every change on the latest `develop`, including fixes, documentation and dependency updates. Target `develop` for any contributor PRs. Promote verified changes only through a `develop` → `main` pull request. Never delete or force-push either branch. Follow the synchronization steps in `CONTRIBUTING.md`. Use Conventional Commits (`feat:`, `fix:`, `docs:`, `ci:`, `chore:`, `test:`, `refactor:`) and Semantic Versioning.
8. **PR verification:** Automated AI PRs must never auto-approve or auto-merge without passing CI checks and independent verification.

## Required Verification Loop

Before marking any task complete:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
cargo run -p warkam-cli -- demo
```

On Windows hosts using `stable-x86_64-pc-windows-gnu` with Android NDK installed, see `docs/development/local-dev-guide.md` for `llvm-dlltool.exe` + `ld.lld` notes.

Update `IMPLEMENTATION_STATUS.md`, `CAPABILITY_MATRIX.md`, `BLOCKERS.md`, and `CHANGELOG.md` whenever subsystem status or blockers change.
