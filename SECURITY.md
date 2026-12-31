# Security Architecture (`SECURITY.md`)

## Sandbox version notice

Upgrade v0.2.0-beta.1 to v0.2.0-beta.2 before running WebAssembly. Beta.1 includes Wasmi 0.42.1, affected by [GHSA-g4v2-cjqp-rfmq](https://github.com/wasmi-labs/wasmi/security/advisories/GHSA-g4v2-cjqp-rfmq). Beta.2 uses Wasmi 0.47.2. CI and the release pipeline check the resolved dependency against the reviewed workspace version. The sandbox keeps fuel and memory limits and denies host imports and start sections.

WARKAM enforces security **independently of model-generated instructions**.

## Live preview

Chat and Studio render a separate iframe without same-origin access. Static mode removes script elements. Explicit execution allows inline scripts for the current source and accepts only bounded console text from the active frame. Preview messages never grant tools, change settings or approve browser actions.

The frame policy disables connection requests, external scripts, nested frames, workers and form submission. A browser iframe cannot guarantee network isolation or a CPU or memory quota. Review generated code before selecting **Run JS**. Do not enter credentials, personal records or project secrets. Keep the local API on loopback.

WebAssembly inspection and execution are separate from this browser preview. The inspection endpoint reads export types without calling them.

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
- The server accepts loopback binds. The API checks Host, Origin and browser fetch metadata and disables caching. Local processes can still call the default API. Use a trusted machine.
- To require login, set WARKAM_API_TOKEN to a long, random private value in the server environment before launch. Open the local workspace with username warkam and that token as password, or send an Authorization Bearer header from your API client. Use a dedicated browser profile. Restart with a new value to rotate. This shared credential has no role separation. Native clients without header support need the default local mode.
- Cloud model calls require explicit selection and a positive estimated per-task budget. The UI grant lasts one session. For a deliberate CLI opt-in set WARKAM_ALLOW_CLOUD and WARKAM_TASK_BUDGET_USD. Set spending limits at the provider too. Image pricing is user-supplied. Custom URLs use session keys. Environment variable keys only resolve against the matching built-in preset in the cloud and image panels.
- Explicit web research is separate from paid inference. It sends the current request without the attachment section or chat history. Avoid personal information in the query. Strict privacy disables research. Browser snapshots stay local. Model output never authorizes follow-up tool execution.
- Local history, project data and model files are sensitive. Protect the data directory and its backups with OS access controls. This beta has no multi-user isolation or clinical certification.
