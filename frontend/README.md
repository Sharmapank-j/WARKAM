# WARKAM Frontend (`frontend/`)

This directory holds the decoupled **frontend web client** for WARKAM, completely separated from the Rust **backend** runtime under `crates/`.

## Files

- `index.html` — Semantic workspace markup (sticky top bar, KPI summary strip, preset chips, tabbed Observer & Proof / Backend Inspector / Hybrid Knowledge / Tasks & Memory workspace, and Hardware + PocketNPU sidebar).
- `styles.css` — Light/dark adaptive design tokens and responsive multi-breakpoint grid layout (`780px` workspace split, `720px` header wrap, `520px` mobile KPI stack).
- `app.js` — Strict vanilla ES client consuming `/api/*` with `localStorage`-persisted theme toggle, `Ctrl+Enter` objective execution, 7-dimension Observer grading bars, rich inspector tables, expandable raw JSON drawers, and dynamic PocketNPU audit status.

## Backend API Contract

Served by `warkam serve` (`crates/warkam-cli/src/api.rs`):

| Route | Layer | Description |
| --- | --- | --- |
| `GET /`, `/styles.css`, `/app.js`, `/logo.svg` | Frontend assets | Embedded into the single Rust binary via `include_str!` |
| `GET /api/status`, `/api/hardware`, `/api/capabilities` | Backend API | Health, live telemetry/elastic plan, typed manifests |
| `GET /api/audit`, `/api/events`, `/api/env` | Backend API | SHA-256 audit chain, event log, OS/ADB/ecosystem contracts |
| `GET /api/subsystems`, `/api/architecture` | Backend API | Canonical 48 subsystems & backend/frontend split map |
| `GET/POST /api/tasks`, `GET /api/tasks/{id}`, `POST /api/tasks/{id}/rollback`, `POST /api/tasks/{id}/cancel` | Backend API | Durable task execution, inspection, rollback & cancellation |
| `GET/POST /api/memory`, `DELETE /api/memory/{id}` | Backend API | User memory controls (triggers hybrid reindexing) |
| `GET /api/knowledge?q=...` | Backend API | Knowledge graph, integrity, contradictions & RRF hybrid search |
| `POST /api/demo` | Backend API | Executes the 7-scenario milestone verification in an isolated temp workspace |
| `GET/POST /api/security/emergency-stop` | Backend API | Live safety kill-switch inspection & toggle |
