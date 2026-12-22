# ADR-001: Rust-First Modular Monolith

- **Status:** Accepted
- **Date:** 2026-12-22

## Context
WARKAM encompasses 48 architectural subsystems. Running separate microservices or processes per engine would introduce IPC overhead, operational fragility, and excess memory consumption on the target development rig (Intel i5-13450HX, 16 GB RAM, RTX 3050 6 GB VRAM, ~4.5 GB free RAM during baseline inspection).

## Decision
Consolidate all 48 subsystems into a single **13-crate acyclic Rust workspace** orchestrated by `warkam-kernel`. Every subsystem shares one `UniversalTaskContract`, one `ProtectedPolicyKernel`, one `AuditLedger`, one `EventStore`, one `KnowledgeGraph`, and one `HardwareTelemetryCollector`.

## Consequences
- Single binary (`warkam`) with fast compile times and low idle RAM footprint.
- Clean crate boundaries allow future extraction of adapters or remote services only if justified by benchmarks.
- Strict acyclic dependency DAG prevents circular architectural coupling.
