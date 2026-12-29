<!-- Target develop for contributions. Only this repository’s develop branch may open a promotion PR to main. Keep both branches after merging. -->
## Summary
<!-- Describe what changed and why. Use Conventional Commits format for the PR title. -->

## Affected Subsystem(s)
<!-- e.g., #1 Unified Intelligence Kernel, #40 Security & Permission Engine -->

## Status Honesty Check
- [ ] All claims match actual implemented & tested behavior (`unimplemented` / `interface-only` / `experimental` / `functional` / `tested` / `validated`).
- [ ] No deterministic fallback is represented as a neural LLM.
- [ ] No fabricated benchmark results or terminal outputs.

## Security & Governance Checklist
- [ ] No API keys, `.env`, model weights (`*.gguf`), user memory DBs, patient data, or rooted-device credentials included.
- [ ] Protected paths (`crates/warkam-security`, `crates/warkam-observer/src/verifier.rs`, `crates/warkam-evolution/src/governance.rs`, `policies/`) unchanged — OR explicitly flagged for human review.
- [ ] `unsafe_code = "forbid"` preserved.
- [ ] Paid cloud calls remain disabled by default.

## Verification Evidence
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets`
- [ ] `cargo test --workspace`
- [ ] `cargo run -p warkam-cli -- demo`
- [ ] Updated `IMPLEMENTATION_STATUS.md` / `CAPABILITY_MATRIX.md` / `BLOCKERS.md` / `CHANGELOG.md` as applicable.

## AI-Generated PR Notice
If generated or substantially assisted by an AI coding agent (Antigravity, Codex, etc.), specify the agent and ensure independent verification passed before merging. Auto-approval is disabled.
