# Contributing to WARKAM

## Engineering Principles

1. **Modular monolith first:** Do not split subsystems into separate services or processes without measured need.
2. **Zero `unsafe` Rust** unless justified via ADR and isolated behind audited safe wrappers.
3. **Honest status reporting:** Never label stubs or deterministic fallbacks as validated neural capabilities. Never fabricate benchmarks or test outputs.
4. **Protected boundaries:** Do not weaken `ProtectedPolicyKernel`, `PathGuard`, `AuditLedger`, or mandatory safety/verification gate overrides.
5. **Zero unintended cloud spend:** Keep tests offline-safe and deterministic by default.

## Verification Cycle

Before committing any change:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
cargo run -p warkam-cli -- demo
```

Document significant architectural choices as ADRs under `docs/adr/`.
