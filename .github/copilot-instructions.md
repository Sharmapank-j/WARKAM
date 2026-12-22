# GitHub Copilot Instructions — WARKAM

Follow `AGENTS.md` as the single source of truth for all WARKAM coding standards, crate boundaries, security rules, and verification requirements.

Key rules:
- Rust-first modular monolith (`unsafe_code = "forbid"`).
- Do not modify `crates/warkam-security`, `crates/warkam-observer/src/verifier.rs`, `crates/warkam-evolution/src/governance.rs`, or `policies/` without explicit human authorization.
- Keep zero paid cloud calls in default tests/execution.
- Do not fabricate benchmark numbers or claim `interface-only` adapters (e.g., `PocketNpuAdapter`, `UltraLink`) are implemented.
- Use Conventional Commits and Semantic Versioning.
