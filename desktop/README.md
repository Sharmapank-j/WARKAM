# WARKAM Desktop Shell (Tauri 2)

Status: **`interface-only` / build scaffold** (intentionally excluded from the root 13-crate pure-Rust `Cargo.toml` workspace so `cargo test --workspace` and `aarch64-linux-android` builds remain fast and free of WebView2/GTK dependencies).

## Integration Strategy

- `frontendDist` points to `../../web/dist` (built via `npm --prefix web run build`).
- Default CSP restricts `connect-src` to `'self'` and loopback `http://127.0.0.1:8787` / `http://localhost:8787` (`warkam serve`).
- Planned native desktop enhancements (`v0.6`–`v0.9`):
  - Spawn/manage the local `warkam serve` sidecar with health polling and clean shutdown.
  - Native OS tray icon, global hotkey (`Ctrl+Shift+W`), file dialogs, and hardware telemetry IPC.
  - Windows WebView2 + Linux WebKitGTK packaging CI workflow.

## Prerequisite to Build

Requires WebView2 SDK (Windows) or `libwebkit2gtk-4.1-dev` (Linux) and `cargo install tauri-cli`.
