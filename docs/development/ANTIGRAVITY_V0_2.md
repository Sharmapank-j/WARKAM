# WARKAM v0.2 implementation prompt for Antigravity

Work as the implementation and verification engineer in the existing WARKAM repository. Apply the changes directly in the local checkout, test them and produce reviewable diffs. Continue through implementation after planning. The goal is one dependable adaptive runtime that can combine roles, track progress, recover safely and show the user why a task ended as it did.

## Start from the correct work

1. Read AGENTS.md, ARCHITECTURE.md, IMPLEMENTATION_STATUS.md, CAPABILITY_MATRIX.md, SECURITY.md, BLOCKERS.md, ROADMAP.md and docs/development/workspace-preview.md. Check git status, the remote, branch and exact HEAD. Preserve all user edits. Do not switch a dirty worktree, reset, force-push or overwrite unrelated changes.
2. Confirm the checkout contains crates/warkam-observer/src/plan.rs and GET /api/tasks/{id}/trace. The foundation is in PR #15 on agent/v0.2-foundation. If already merged, use current main as the base of a short-lived topic branch. Otherwise use the latest PR head in a clean local worktree. If missing, fetch the approved repository ref first. Keep main the only long-lived branch. Do not commit directly to main, merge, publish, sign, deploy, request external reviews or delete branches.
3. Record the baseline commands, versions and failures. Inspect actual code for each feature. Classify it as tested, functional, experimental, interface-only, unimplemented or blocked, with paths and evidence. Distinguish tests added from tests run. Do not replace the redesigned History, Projects, Observer, profile hooks or existing CLI with a parallel implementation.
4. Keep the current release identifiers while developing. Avoid a version-only change. Track v0.2 acceptance in the roadmap. No claim of v0.2 release until the release gate is met.

## Existing foundation to preserve

The Rust modular monolith has 13 crates. Trace the request from web/src/views/ChatView.tsx and web/src/components/workspace/UniversalComposer.tsx through web/src/lib/api.ts, crates/warkam-cli/src/api.rs, crates/warkam-kernel/src/kernel.rs and crates/warkam-observer/src/plan.rs. The selected task is displayed in web/src/views/ObserverView.tsx.

The optional max_inference_calls field on POST /api/tasks can lower the runtime limit. With a local eligible Deep or Maximum request, sufficient context and two detected disciplines, budgets of 1, 2 and 3 allow 0, 1 and 2 optional reviews respectively before synthesis. Reviewers are sequential. A lower budget is never permission for additional calls. The trace schema exposes counts and event metadata only. The current task trace reads persisted events and is not live streaming. Preserve compatibility with old task records and absent plans.

## Implement in this order

### 1. Execution and Observer

- First write a failing regression test for each concrete defect. Work within the existing task contract, execution graph, provider registry, policy engine and event store.
- Give each planned role a stable per-task ID, discipline, objective, input references, dependencies, allowed capabilities, deadline, context allocation and acceptance checks. Expose the difference between a role and a model. Record when two roles share a model. Keep a direct path for simple requests.
- Validate the graph before executing. Reject cycles, missing dependencies and repeated node IDs. A failed required predecessor must prevent dependent work. Keep the existing sequential scheduler for this milestone. Leave parallel DAG execution for the next milestone.
- Apply preflight and post-step checks to every specialist, tool and synthesis step. Record task, node, attempt, start/end, verdict, evidence references, budget consumed and a short reason code. Track planned, running, passed, failed, skipped, blocked and cancelled explicitly. Record observable decisions only. Do not persist private chain of thought, model prompts, tokens, file contents or secrets in trace payloads.
- Make observer decisions operational. Allow one bounded repair for a recoverable failure if policy, time, context and remaining calls permit it. Re-evaluate the repaired result. Halt on repeated identical failures. Never retry a denial, cancellation, credential problem or irreversible side effect automatically. Preserve the final answer allowance and fail safely when no valid answer is possible.
- The final verdict requires all mandatory evidence and safety checks. Model agreement and self-evaluation are insufficient. Hold medical, legal, financial and physical-control decisions for appropriate human oversight. Keep advisory review separate from authorization. Refuse stale proof references. Never treat a self-entered reviewer name as verified credentials.

### 2. Reliability and local data

- Implement cancellation scoped to one task separately from the existing global emergency stop. Ensure status reads, stop, and cancellation remain responsive during slow inference without holding the project-wide lock across network or subprocess waits. Clean up child processes and prevent late replies from reviving cancelled work.
- Persist state transitions with explicit ordering, idempotency keys and checkpoint references. On restart, resume only safe read-only actions. Mark uncertain side effects for manual reconciliation. Add crash recovery tests before enabling replay.
- Preserve project scoping for tasks, traces, sessions, files, knowledge and audit records. Check every read and mutation using two independent projects. Add bounded cursor pagination to trace retrieval and avoid scanning the entire journal per request. Keep old records readable. Do not claim authentication or encrypted storage without implementing and testing them.
- Address v0.2 storage and plugin work behind opt-in feature flags. Start with a storage interface and fixture parity for the current file backend. Add SQLite and Tantivy independently only with migration, backup, rollback and deletion tests. Keep the default build portable. Exercise existing MCP stdio initialization, discovery and authorized execution. For Wasmtime/WASI plugins deny ambient filesystem, environment and network access, enforce limits and fail closed. Report unavailable optional dependencies honestly.

### 3. Model and resource adaptation

- Probe CPU, memory, storage, accelerator availability, thermal state and power only through supported platform APIs. Use unknown states explicitly. Never hardcode a personal machine, path, model, GPU, location or credential. Detect capability and availability separately.
- Test Ollama model discovery, selection, failure and fallback. Keep local GGUF selection scoped to the project and the configured PocketNPU executable. Validate compatibility, show memory estimates with uncertainty and retain the prior selection on failure. Never download weights, invoke paid endpoints or transmit prompts without explicit authorization.
- Apply resource decisions to the actual call count and context allocation. Preserve the user's objective, protected policy, evidence and unresolved blockers during compaction. Keep approved local-only routing intact. Do not silently substitute a different provider.
- Keep preference learning opt-in, visible, per project and reversible. Convert repeated errors into reviewable proposals with provenance and evaluation results. No self-modifying production code, unreviewed skill promotion or training on personal conversations.

### 4. Workspace and usability

Preserve the current WARKAM identity and original clean conversational design. Keep chat primary, with model selection, saved history, projects and one obvious send or stop action. Keep advanced controls progressively disclosed. In Observer, show the task timeline, role and model assignments, planned versus actual calls, resource limits, evidence, interventions and actionable recovery. Distinguish failed, partial, unverified and verified results in plain language. Handle loading, offline, empty, malformed, permission-denied, stale and interrupted states. Hide or explain unavailable actions. Keep keyboard navigation, touch targets, screen-reader labels, contrast, safe areas, reduced motion, rotation and narrow layouts usable.

### 5. Tests and evidence

Run the following from the repository root in an isolated test environment. Use the existing toolchain and lockfiles. Run the equivalent shell syntax on the current OS. Never point test state at a real user profile.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build -p warkam-cli --locked
npm --prefix web ci
npm --prefix web run typecheck
npm --prefix web run build
```

Use the temporary data directory pattern from .github/workflows/integration.yml for the seven-scenario CLI demo and audit. On Linux, create ci-artifacts and run CHECK_CHAT=1 python3 scripts/check_local_runtime.py with Chrome and ChromeDriver available. On other hosts use the supported CI job for the Linux fixtures. Also run the relevant Windows, macOS, Linux and Android build jobs when available. Run scripts/check_android_device.py only on an authorized connected ARM64 device with the app running.

Required cases include single-domain direct execution, two-domain synthesis with 1/2/3 calls, invalid zero or over-limit budgets, low memory, missing telemetry, oversized context, empty specialist output, wrong model identity, provider timeout, denied action, dependency failure, stalled repair, emergency stop, isolated cancellation, restart, stale reviews, project isolation, traces older than 80 unrelated events and historical records without a plan. Exercise mobile and desktop browser flows. Report fixture results separately from real model and physical-device results.

Save a concise benchmark table using fixed synthetic cases and a reproducible environment. Measure correct task outcomes, false verified completions, blocked actions, recovery rate, model calls, latency and peak memory where measurable. Compare against the recorded baseline. Any false verification, unauthorized action, cross-project disclosure or loss of user data blocks release. Do not invent performance improvements or suppress failures.

## Completion

Update IMPLEMENTATION_STATUS.md, CAPABILITY_MATRIX.md, BLOCKERS.md, CHANGELOG.md and ROADMAP.md with what actually shipped in the working tree. Keep changes reviewable by milestone. Return changed paths, acceptance results, exact failed commands, skipped checks with reasons, remaining work and rollback steps. Continue independent tasks when a device, credential or optional toolchain is unavailable. Preserve failing evidence and never mark the full version complete on the strength of a UI build alone.
