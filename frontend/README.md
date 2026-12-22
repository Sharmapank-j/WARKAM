# WARKAM Frontend (`frontend/`)

This directory holds the decoupled **frontend web client** for WARKAM, completely separated from the Rust **backend** runtime under `crates/`.

## Files

- `index.html` — Semantic workspace markup (header, architecture split strip, workspace, inspector panels).
- `styles.css` — Light/dark adaptive design tokens and responsive grid layout.
- `app.js` — Strict vanilla ES client consuming the backend's JSON REST API (`/api/*`) with zero npm/bundler build overhead.

## Backend API Contract

Served by `warkam serve` (`crates/warkam-cli/src/api.rs`):

| Route | Layer | Description |
| --- | --- | --- |
| `GET /`, `GET /styles.css`, `GET /app.js` | Frontend static assets | Embedded into the single Rust binary via `include_str!` |
| `GET /api/status` | Backend API | Version, audit-chain count, capabilities, memories, experiences, inference providers, PocketNPU audit |
| `GET /api/hardware` | Backend API | Live CPU/RAM/GPU/VRAM/disk/NPU telemetry and `ElasticPlan` |
| `GET /api/capabilities` | Backend API | Registered typed capability manifests |
| `GET /api/audit` | Backend API | SHA-256 tamper-evident audit chain verification & recent entries |
| `GET /api/subsystems` | Backend API | Canonical registry of all 48 subsystems |
| `GET /api/architecture` | Backend API | Structured backend vs frontend layer map |
| `POST /api/tasks` | Backend API | Executes an objective through `WarkamKernel` |

Future React/TypeScript/Tauri desktop and mobile UIs can consume the exact same `/api/*` contract without modifying core kernel logic.
