# Security Architecture (`SECURITY.md`)

WARKAM enforces security **independently of model-generated instructions**.

## Core Security Guarantees in v0.1.0

1. **Zero `unsafe` Rust:** Workspace-wide `[workspace.lints.rust] unsafe_code = "forbid"`.
2. **Protected Policy Kernel (`warkam-security`):** Immutable flags prevent unrestricted root, disabling mandatory safety or verification gates, or autonomous modification of security/permission/verifier modules (`crates/warkam-security`, `crates/warkam-observer/src/verifier.rs`, `crates/warkam-evolution/src/governance.rs`, `policies/`).
3. **Least-Privilege Permissions & `PathGuard`:** Every filesystem action normalizes paths, checks component-wise workspace containment (case-insensitive on Windows, case-sensitive on Unix), and canonicalizes the deepest existing ancestor so symlinks cannot escape even when creating new files.
4. **Prompt-Injection Boundary:** Retrieved memory and knowledge items in `WarkamKernel::execute_objective` pass through `PromptBoundaryGuard::wrap_untrusted`, neutralizing tag-closing spoofing, flagging known override patterns in the event log, and isolating untrusted content from system instructions.
5. **Restricted Privileged Execution Broker:** Agents **never** receive unrestricted `root`/`su` authority. Only allowlisted read-only diagnostic actions can be proposed, and they still require typed permission grants, explicit human approval, and audit logging.
6. **Tamper-Evident Audit Ledger:** Append-only SHA-256 hash-chained `audit.jsonl`. Running `warkam audit` or `AuditLedger::verify_chain()` recomputes every link from genesis and detects modified, inserted, reordered, or deleted entries.
7. **Offline-First & Zero Unexpected Spend:** `offline_only = true` blocks non-localhost HTTP requests; `default_cost_limit_usd = 0.0` blocks paid inference adapters unless explicitly raised.
8. **Emergency Stop:** Thread-safe `EmergencyStop` atomic switch halts all actions immediately when triggered.
9. **Epistemic Hygiene:** Self-generated ideas (`SyntheticOutput`), hypotheses (`Hypothesis`), user beliefs (`UserBelief`), and verified tool facts (`VerifiedFact`) are segregated so synthetic output cannot masquerade as independent evidence.

## Known v0.1 Limitations

- Plugin sandboxing via Wasmtime/WASI is planned for `v0.2` (not yet integrated in `v0.1` to keep builds pure Rust without heavy toolchain requirements).
- TLS (`https://`) client support in `warkam-inference` is explicitly returned as `NotImplemented` until a TLS feature flag is added; API keys must never be sent over plaintext HTTP to remote hosts.
- Local Axum API binds `127.0.0.1:8787` by default with no auth layer — do **not** bind to `0.0.0.0` on untrusted networks.
