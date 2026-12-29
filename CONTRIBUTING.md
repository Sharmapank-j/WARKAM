# Contributing to WARKAM

## Engineering Principles

1. **Modular monolith first:** Do not split subsystems into separate services or processes without measured need.
2. **Zero `unsafe` Rust** unless justified via ADR and isolated behind audited safe wrappers.
3. **Honest status reporting:** Never label stubs or deterministic fallbacks as validated neural capabilities. Never fabricate benchmarks or test outputs.
4. **Protected boundaries:** Do not weaken `ProtectedPolicyKernel`, `PathGuard`, `AuditLedger`, or mandatory safety/verification gate overrides.
5. **Zero unintended cloud spend:** Keep tests offline-safe and deterministic by default.

## Branch workflow

1. Start every update on the latest `develop`. Contributors who need a pull request should target `develop`.
2. Run the verification cycle below. Open a pull request from this repository’s `develop` into `main` and check the complete diff.
3. Merge after the checks and independent verification pass. Keep both branches protected and retain `develop` after the merge.
4. After a squash merge, fetch both branches and merge `origin/main` back into `develop` before starting the next update. Verify the resulting files match `main` if no new work landed. Preserve any concurrent updates and resolve conflicts before pushing. Never reset or force-push either branch.

## Verification Cycle

Before committing any change:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
cargo run -p warkam-cli -- demo
```

Document significant architectural choices as ADRs under `docs/adr/`.

## Publishing a prerelease

Prepare the version, release notes and releases/prerelease.txt on develop. Run python3 scripts/verify_release.py, then promote the tested tree through a pull request. To authorize publication, use the exact squash title `chore: release WARKAM vX.Y.Z-beta.N` with the matching version. Other squash titles do not publish. The release job waits for checks on the same main commit, verifies assets and refuses to replace existing tags. Manual dispatch only builds artifacts. A matching tag push also runs the release pipeline.
