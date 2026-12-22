---
name: warkam-milestone-check
description: Runs WARKAM formatting, linting, unit tests, 7-scenario vertical-slice demo, and audit-chain verification with honest status reporting.
---

# WARKAM Milestone Verification Skill

Use this skill after implementing or modifying any crate in the WARKAM workspace.

## Procedure

1. Verify `git status` contains no `.env`, `*.gguf`, `*.db`, or `.warkam/` runtime files.
2. Run `cargo fmt --all -- --check`.
3. Run `cargo clippy --workspace --all-targets`.
4. Run `cargo test --workspace` (on Windows GNU hosts needing `llvm-dlltool`, consult `docs/development/local-dev-guide.md`).
5. Run `cargo run -p warkam-cli -- demo` and confirm all 7 milestone scenarios report `passed: true` and `audit_chain_entries > 0`.
6. Update `IMPLEMENTATION_STATUS.md` and `BLOCKERS.md` honestly before summarizing results.
