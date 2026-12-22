---
trigger: always_on
---

# WARKAM Architecture Rules

- Preserve the 13-crate acyclic Rust modular monolith under `crates/`.
- Keep the shared `UniversalTaskContract` (`warkam-core`) as the sole task contract across all engines.
- Route all 48 subsystems through the canonical registry in `warkam-core::version::canonical_subsystems()`.
- Prefer pure-Rust, zero-C-dependency crates in core builds; isolate heavy native bindings behind optional Cargo features and trait boundaries.
- Commit `Cargo.lock` and keep `deny.toml` license/advisory checks green.
