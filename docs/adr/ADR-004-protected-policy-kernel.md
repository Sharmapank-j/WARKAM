# ADR-004: Immutable Protected Policy Kernel & Restricted Broker

- **Status:** Accepted
- **Date:** 2026-12-22

## Context
Self-evolving AI harnesses and rooted Android experimentation create a high risk of autonomous privilege escalation, safety-gate erosion, or policy tampering.

## Decision
- Isolate policy invariants in `ProtectedPolicyKernel` (`warkam-security`) outside autonomous evolution authority.
- Reject unrestricted `root`/`su` actions unconditionally in both `PermissionEngine` and `PrivilegedExecutionBroker`.
- Reject autonomous evolution proposals targeting `crates/warkam-security`, `crates/warkam-observer/src/verifier.rs`, `crates/warkam-evolution/src/governance.rs`, and `policies/`.
- Record every allow/deny decision in the SHA-256 hash-chained `AuditLedger`.

## Consequences
- Safe experimentation on rooted Android devices (e.g., POCO X4 Pro lab) without granting agents unrestricted root.
- Evolution proposals can improve workflows, context strategies, and skills while protected boundaries remain intact.
