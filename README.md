# WARKAM (`warkam`)

**Universal Adaptive Intelligence and Action Harness**

> *The Only AI Harness You Need. One Harness. Infinite Possibilities. Simple outside. Intelligent inside. Universality through adaptability.*

WARKAM is an independent, Rust-first, observer-governed, resource-adaptive, multidisciplinary, self-learning, and self-evolving intelligence and action runtime. It is **not** merely a chatbot, coding agent, personal assistant, multi-agent framework, or workflow tool — those are individual capabilities of one unified kernel.

- **Current Generation:** `V1`
- **Current Version:** `v0.1.0` (Foundational Architecture + Working End-to-End Vertical Slice)
- **Target Mature Release:** `v1.0.0` (same underlying architecture, progressively refined)
- **Architecture:** Pure-Rust modular monolith (13 crates, zero C/C++ toolchain requirement on `x86_64-pc-windows-gnu`, `x86_64-unknown-linux-musl`, `aarch64-linux-android`)
- **Deployment Default:** Local-first, offline-safe, zero paid cloud expenditure by default

## Quick Start

```powershell
# Inspect version and canonical 48 subsystems
cargo run -p warkam-cli -- version

# Inspect live host hardware telemetry (CPU, RAM, disk, GPU/VRAM, NPU probe) and elastic plan
cargo run -p warkam-cli -- hardware

# Inspect runtime status, inference providers, and PocketNPU audit
cargo run -p warkam-cli -- status

# Run all 7 mandatory v0.1 end-to-end milestone scenarios in an isolated workspace
cargo run -p warkam-cli -- demo

# Execute any objective end-to-end through the unified kernel
cargo run -p warkam-cli -- run "Calculate 12 * (8 + 4) deterministically" --tool compute.eval_math --args-json '{"expr":"12 * (8 + 4)"}'

# Verify tamper-evident SHA-256 audit chain
cargo run -p warkam-cli -- audit

# Start the local Axum HTTP API + minimalist WARKAM workspace UI
cargo run -p warkam-cli -- serve --bind 127.0.0.1:8787
```

## Documentation Index

| Document | Purpose |
| --- | --- |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Modular monolith design, crate DAG, and all 48 subsystems |
| [ROADMAP.md](ROADMAP.md) | Progressive refinement path from `v0.1` to `v1.0` |
| [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md) | Honest maturity classification for every subsystem |
| [CAPABILITY_MATRIX.md](CAPABILITY_MATRIX.md) | Tools, adapters, platforms, and ecosystem interoperability matrix |
| [SECURITY.md](SECURITY.md) | Protected Policy Kernel, least privilege, broker rules, audit integrity |
| [BENCHMARKS.md](BENCHMARKS.md) | Reproducible benchmarking methodology (no fabricated numbers) |
| [CHANGELOG.md](CHANGELOG.md) | Release and milestone history |
| [BLOCKERS.md](BLOCKERS.md) | Open technical blockers and external inputs needed (incl. PocketNPU) |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Engineering standards, verification loop, ADR conventions |
| [docs/adr/](docs/adr/) | Architecture Decision Records |
| [docs/architecture/pocketnpu-audit.md](docs/architecture/pocketnpu-audit.md) | Real PocketNPU repository & compatibility audit |
| [docs/architecture/master-85-component-matrix.md](docs/architecture/master-85-component-matrix.md) | Master spec coverage across all 85 logical responsibilities |
| [UI_DESIGN_SYSTEM.md](UI_DESIGN_SYSTEM.md) | Shared WARKAM design tokens, themes, typography, layouts & accessibility |
| [UI_IMPLEMENTATION_STATUS.md](UI_IMPLEMENTATION_STATUS.md) | Honest status matrix for all 18 UI views, desktop & mobile shells |
| [docs/development/mobile-ui-evaluation.md](docs/development/mobile-ui-evaluation.md) | Kotlin/Jetpack Compose & SwiftUI native mobile evaluation |
| [docs/architecture/ultralink-contract.md](docs/architecture/ultralink-contract.md) | UltraLink distributed mesh integration contract |
| [docs/development/local-dev-guide.md](docs/development/local-dev-guide.md) | Windows/WSL2/Android dev setup for Lenovo LOQ (RTX 3050 6 GB, 16 GB RAM) |

## Repository Layout

- `crates/` — **Backend** 13-crate acyclic Rust workspace consolidating all 48 subsystems (HTTP API isolated in `crates/warkam-cli/src/api.rs`, MCP stdio in `warkam-capabilities/src/mcp.rs`)
- `web/` — **Primary Frontend** (React 18 + TypeScript + Vite + Tailwind CSS + Radix/shadcn + Zustand + TanStack Query + Lucide + lazy Monaco & `xterm.js`), served automatically from `web/dist/` by `warkam serve`
- `desktop/` — Optional Tauri 2 desktop shell scaffold (`desktop/src-tauri/`)
- `frontend/` — Legacy embedded zero-bundler HTML/CSS/JS fallback (used only when `web/dist/` is absent)
- `scripts/` — Windows GNU `ld.lld` helper and dependency-free GitHub workflow validator
- `assets/` — Original minimalist WARKAM SVG brand mark
- `adapters/`, `plugins/`, `skills/`, `policies/`, `benchmarks/`, `examples/` — Extension & governance directories
- `docs/` — ADRs, architecture evaluations, and development guides

## Verification Honesty

WARKAM never claims an action succeeded without independent execution evidence and never presents a deterministic fallback engine as a neural LLM. In `v0.1.0`, the always-available `deterministic-local` engine handles offline execution without cloud spend; real HTTP/1.1 adapters for local `Ollama` and OpenAI-compatible servers are implemented and ready as soon as a local model is loaded. See [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md) and [BLOCKERS.md](BLOCKERS.md).
