# WARKAM UI Implementation Status (`UI_IMPLEMENTATION_STATUS.md`)

## Source changes after beta.3

The chat settings panel includes five depth choices, keyboard-accessible toggles and a theme selector. **BLOOD · Peer feedback** can be switched off independently. Observer shows counts for eligible reviews. Chat keeps extra reply transformations in **More**.

Use **Open in Studio editor** on a chat block to continue with Code, Split or Preview. Edit the source to stop an interactive preview. Check results apply only to the exact source, language and Python syntax option checked. Review, fix and test actions prepare an editable chat draft with a removable source snapshot. An existing draft or attachment is preserved.

**Add to chat** separates images, documents, video frames and file details. The video player uses a temporary local URL. Android handles multiple selections and mixed MIME types through its system picker. Browser capture options depend on the host.

## v0.2.0-beta.3

Android now keeps one workspace WebView while switching to Pulse or Device. A connection change creates a new WebView. Draft text survives a visit to Models in the current process. Starting another conversation clears the draft and its attachments. Use the file button in the top bar to select a GGUF, then confirm the import in Models.

Phone checks in scripts/check_chat.py cover the toolbar, short viewports, Back handling and unsent text. They use Chrome against a loopback fixture. Validate IME, system gestures, the document picker and native tab transitions on Android hardware before production signing.

Models shows a per-task USD estimate before session cloud opt-in. Chat and Studio request a price confirmation before sending to a configured remote image backend. Chat presents the review status and links to the evidence inspector. Android allows in-app navigation only to the workspace origin and no longer logs page content.

## Integrated components

Chat applies relevant skills automatically and displays their names below the reply. The names link to Observer. Chat → Skills offers Auto, Off, search, individual selection and three combinations for one message. Observer shows the selected stages, synthesis guidance bytes and selection reason. The embedded fallback uses automatic routing only.

Live drafts render as plain text until the saved answer is ready. Image previews are transient. The React composer accepts JPEG, PNG and WebP (processed sequentially to enforce the 3-image cap), resizes to at most 1600 pixels on the longest side, and routes to local Ollama vision or llama.cpp (`llama-mtmd-cli` + auto-paired `mmproj-*.gguf`). It sends JPEG data with the current message and clears upload alerts on removal. Text files over 6,000 characters prompt for an excerpt. The embedded fallback supports a single PNG or JPEG.

The model library labels `mmproj-*.gguf` files as vision projectors (disabled for standalone load), shows auto-paired projector info for `llama.cpp`, and supports Download copy. Android uses the system save dialog. Operator controls appear during a live task, and team controls only appear while workers run.

Open Models to refresh the local Ollama list, then load and test an installed model. Chat sends up to eight recent non-attachment turns as optional context in offline mode. New chat clears the conversation display. Persisted task records remain separate. Stop is runtime-wide and requires reset in Security.


Taxonomy: `unimplemented` · `interface-only` · `experimental` · `functional` · `tested` · `validated`.  
Primary web app lives in `web/` (React 18, TypeScript, Vite, Tailwind CSS, Radix UI / shadcn primitives, Zustand, TanStack Query, Lucide, bundled `@fontsource/inter` & `@fontsource/jetbrains-mono`, lazy Monaco Editor, lazy `xterm.js`).  
Legacy zero-bundler fallback remains in `frontend/` and is served automatically only when `web/dist/` has not been built.

## 1. Core Navigation Views (19 Views, Customizable & Collapsible)

| View | Route / Nav ID | Backend Contract | Status | Honest Scope Note |
| --- | --- | --- | --- | --- |
| Chat | `chat` | `POST /api/tasks`, `POST /api/tasks/{id}/rollback`, `GET /api/status`, `GET /api/user-profile`, `GET /api/tasks/{id}/stream`, `POST /api/code/check`, `POST /api/sandbox/wasm` | functional | 3 adaptive layouts (`conversational`, `professional`, `advanced`), Universal Composer + free Web Speech voice setup, native multi-turn & project context, permission-governed chat tools & side-by-side browser, progressive `#1..#N` live steps, numbered Error Cards, Desktop/`768px`/`390px` & `Tall`/`Compact` HTML/SVG previews (`Strict Static` & `Isolated JS Only` CSP badges), inline `Check` Observer/AST validator, inline `Run WASM` (`wasmi`) runner on `wat` blocks, inline JSON `Slides` preview, SVG Mindmap/Flowchart/Timeline/Checklist renderers, and instant SVG / raster image routing |
| Projects | `projects` | Client-side Zustand (`warkam_ui_v01`, v4) | functional | User-created projects (create/edit/recolor/delete with keep-or-delete chats), unlimited conversations per project, move/rename/delete chats |
| History | `history` | Client-side Zustand (`warkam_ui_v01`, v4) | functional | Dedicated searchable chat history across titles & message contents, project filter, open/resume, move to project, inline rename, delete, clear history |
| Tasks | `tasks` | `GET /api/tasks`, `POST /api/tasks/{id}/{rollback,cancel}`, `POST /api/demo` | functional | Filterable durable queue, checkpoint rollback, cancel, live 7-scenario milestone runner |
| Observer | `observer` | `GET /api/tasks`, `GET /api/tasks/{id}`, `GET /api/events` | functional | Displays real 7 grading dimensions, criteria, safety/verify gates, Meta-Observer check, evidence & SHA-256 attestation (zero fabricated scores) |
| Agents | `agents` | `GET /api/tasks/{id}` | functional | Dynamic agent roles + interactive SVG DAG execution graph with clickable node inspection |
| Knowledge | `knowledge` | `GET/POST /api/knowledge`, `DELETE /api/knowledge/{id}`, `GET/POST /api/memory`, `PATCH/DELETE /api/memory/{id}`, `GET /api/memory/export`, `GET /api/context/preview` | functional | Hybrid RRF search (`knw:`/`mem:` resolution), 11-class memory CRUD with pin/edit/retention/export, node deletion, live context preview, SVG knowledge graph, provenance & contradiction badges |
| Research | `research` | `POST /api/research/draft` | experimental | Competing hypotheses (`hypothesis`) + creative recombinations (`synthetic_output`); external literature APIs unavailable offline |
| Studio | `studio` | Local client-side + `/api/code/check` + `/api/multimodal/ingest` + `/api/images/generate` | functional | Offline-bundled lazy Monaco code editor (5 local workers, zero CDN), `Check Code` Observer static/AST validator, `xml / svg` & `html` static (`sandbox=""`) + opt-in `Run Interactive` CSP preview, Desktop/Tablet/Mobile viewport switcher, starter templates, proper extension export, side-by-side Markdown doc + `SafeProse` preview, editable spreadsheet CSV export, slide deck JSON export, backend PDF text/container metadata inspector, and honest raster image-generation panel |
| Developer | `developer` | `GET /api/events`, `GET /api/architecture`, `GET /api/subsystems`, `POST /api/sandbox/wasm` | functional | Lazy `xterm.js` read-only event console (renders `source_subsystem` with mount-race flush), air-gapped `wasmi` WASM sandbox runner with 5 verification presets (fuel-metered, 16 MiB cap, zero host/WASI/start imports), filterable 48-subsystem table, MCP stdio docs, raw architecture map (no unrestricted shell) |
| Browser | `browser` | `POST /api/browser/{start,stop,navigate,action,agent-step}` | experimental | Localhost headless Chrome/Edge CDP browser automation (surf, scroll, click/type actions, agent steps) plus loopback sandbox preview; Playwright not bundled |
| Devices | `devices` | `GET /api/env` | functional | Live OS/WSL2/Ollama/ADB discovery + populated Android eval matrix (`mechanism`/`requires_root`/`security_notes`/`status`) + UltraLink `interface-only` stub notice |
| Resources | `resources` | `GET /api/hardware` | functional | Real CPU/RAM/GPU/VRAM/disk telemetry + RAKE elastic plan; battery/temperature/network show `unavailable` when host lacks sensor |
| Models | `models` | `GET /api/status`, `/api/models/gguf`, `/api/models/local`, `/api/models/cloud*` | functional | Provider-agnostic routing across local engines (Deterministic, Ollama, PocketNPU, llama.cpp + auto-paired `mmproj`, MLC LLM, Distributed) plus explicit opt-in **Cloud Models & APIs** (9 presets, OpenAI-compat + Anthropic, RAM/env keys only, `allow_cloud` toggle OFF by default); filter pills (`All`, `Ready`, `Local`, `Cloud / Remote`, `Not connected`) |
| Capabilities | `capabilities` | `GET /api/capabilities` | functional | 10 typed manifests with risk, platforms, reliability counts, validators |
| Automation | `automation` | `GET/POST /api/automation*` | experimental | Persists objectives & schedules; background cron daemon pending `v0.8` |
| Evolution | `evolution` | `GET /api/evolution`, `POST /api/evolution/proposals` | experimental | Experiences, promoted skills, proposals; protected security targets return `403` live |
| Security | `security` | `GET/POST /api/security/emergency-stop`, `GET /api/audit` | functional | Live Emergency Stop toggle, offline-only badge, client approval preference, SHA-256 audit ledger |
| Settings | `settings` | Local persisted Zustand (`warkam_ui_v01`) + `/api/user-profile`, `GET /api/user-profile/export` | functional | `dark` (Obsidian), `midnight`, `amoled`, `light`, `system`; 5 accents + custom hex; density, radius & width; font/scale; About You local profile + response style + JSON export/import; opt-in isolated Python AST check toggle; adaptive layout; pinned-nav customization |

## 2. Desktop & Mobile Foundations

| Target | Path | Status | Notes |
| --- | --- | --- | --- |
| Tauri 2 Desktop | `desktop/src-tauri/` | interface-only | Valid config pointing to `../../web/dist` with loopback CSP; excluded from root Cargo workspace so pure-Rust/Android builds stay clean |
| Responsive Mobile Web | `web/` | functional | Collapsible slide-over drawer, responsive grids, voice-first button (where Web Speech exists), tested across desktop/tablet/mobile viewports |
| Native Android (Kotlin/Compose) | `android/` | experimental | Standalone ARM64 APK bundling `libwarkam_server.so` + `web/dist/` inside loopback-only `WebView` + native Compose `Pulse` (Battery/Thermal/RAM + E-Stop) & `Device` tabs, Share Sheet, Quick Settings Tile, Home Widget, and foreground service; debug-signed (no release keystore yet); out-of-track Java lab PoC remains in `android/experimental/` |
| Native iOS/iPadOS (SwiftUI) | `docs/development/mobile-ui-evaluation.md` | unimplemented | Evaluation documented; responsive web validated for iPad compatibility first |

## 3. Not Production-Ready Yet

This UI is **`v0.1.0`**. Do not claim production readiness before: real server-side auth/RBAC, bundled Playwright regression tests, background scheduler daemon, Tauri sidecar lifecycle, signed Android/iOS native releases, and full end-to-end visual verification are validated.

## Multi-Agent, Tooling & Visual Controls (v0.2 upgrade)
- `web/src/lib/stream.ts`: `?project=` + `after_sequence` + `Last-Event-ID` monotonic SSE streaming with safe non-worker `message` labels.
- `web/src/lib/api.ts` & `web/src/views/ObserverView.tsx`: live `POST /api/tasks/{id}/directives` (`Throttle Workers`, `Increase worker effort`), `GET /api/tasks/{id}/blackboard`, and `Cancel Run` controls (verified with `tsc -b && vite build` under Node v22.14.0, Vite v8.4.5).
- `frontend/app.js`: `?project=`-aware `EventSource` registry with clean teardown and inline Observer drawer team/directive controls.
- `web/src/components/shared/StateBlocks.tsx` & `VisualBlocks.tsx`: `SafeProse` code blocks provide `Copy`, `Open in Studio`, `Save`, static `Preview / Code` toggle (`iframe sandbox=""` + CSP), and opt-in `Run Interactive` HTML preview; `<ol>` numbering resets fixed; offline React/SVG `MindmapBlock`, `FlowchartBlock`, `TimelineBlock`, and interactive `ActionChecklistBlock` added.
