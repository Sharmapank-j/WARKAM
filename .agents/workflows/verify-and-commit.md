# Verify and Commit Workflow

1. Inspect `git status` and `git diff` to ensure no secrets, model weights, or `.warkam/` runtime files are staged.
2. Run `cargo fmt --all -- --check`.
3. Run `cargo clippy --workspace --all-targets`.
4. Run `cargo test --workspace`.
5. Run `cargo run -p warkam-cli -- demo` and verify `7/7` scenarios pass and audit chain verifies cleanly.
6. Update `IMPLEMENTATION_STATUS.md`, `CAPABILITY_MATRIX.md`, `BLOCKERS.md`, and `CHANGELOG.md` if applicable.
7. Commit on `develop` using Conventional Commits. Promote verified changes through a `develop` → `main` pull request and keep both branches. See `CONTRIBUTING.md` for synchronization after merging.
