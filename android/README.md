# WARKAM Android App (`android/`)

Native **Kotlin + Jetpack Compose** shell bundling the pure-Rust `aarch64-linux-android` WARKAM runtime (`libwarkam_server.so`) and the built React/TS workspace UI (`web/dist/`).

## Architecture

- **Standalone offline mode (`127.0.0.1:18787`, default):** `WarkamRuntimeService` (foreground service) runs `libwarkam_server.so` from `applicationInfo.nativeLibraryDir` (`packaging.jniLibs.useLegacyPackaging = true`), extracts `assets/web/` into `filesDir/web/dist/`, and serves the full 18-view React/TS SPA + Axum REST API purely on loopback with zero cloud traffic.
- **PC Bridge mode (`127.0.0.1:8787`):** Connects over USB to a desktop `warkam serve` instance using `adb reverse tcp:8787 tcp:8787`.
- **Native Compose Tabs:**
  - **Workspace:** Hardened loopback-only `WebView` with file picker, scoped audio permission prompt, back-button navigation, and Share-Sheet text insertion.
  - **Pulse:** Live backend health/audit/task metrics, native Android `BatteryManager` / `PowerManager` thermal / `ActivityManager` RAM sensors, and Emergency Stop toggle.
  - **Device:** Connection mode toggle, device ABI/Android info, informational-only `su` presence check (never invokes `su`), OS integration status, and embedded runtime log tail.
- **OS Integrations:** Share Sheet (`ACTION_SEND` `text/plain`), Quick Settings Tile (`WarkamTileService`), Home-Screen Widget (`WarkamWidgetProvider`), persistent notification with `Stop` action.
- **Security:** `network_security_config.xml` forbids global cleartext HTTP and permits cleartext only to `127.0.0.1` and `localhost`. Cloud auto-backup of `warkam_data/` and shared prefs is disabled via `data_extraction_rules.xml`.

## Build Locally

1. Build the React/TS frontend:
   ```powershell
   cd web && npm ci && npm run build && cd ..
   ```
2. Cross-compile `warkam` for `aarch64-linux-android` (NDK `27.0.12077973`):
   ```powershell
   $ndkBin = "$env:LOCALAPPDATA\Android\Sdk\ndk\27.0.12077973\toolchains\llvm\prebuilt\windows-x86_64\bin"
   $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = "$ndkBin\aarch64-linux-android26-clang.cmd"
   $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_AR = "$ndkBin\llvm-ar.exe"
   cargo build -p warkam-cli --release --target aarch64-linux-android --locked
   ```
3. Stage artifacts (gitignored) into `android/app/src/main/`:
   - `target/aarch64-linux-android/release/warkam` → `android/app/src/main/jniLibs/arm64-v8a/libwarkam_server.so`
   - `web/dist/*` → `android/app/src/main/assets/web/`
4. Build the debug APK:
   ```powershell
   cd android && gradle assembleDebug
   ```
5. Install on a connected ARM64 device:
   ```powershell
   adb install -r android/app/build/outputs/apk/debug/app-debug.apk
   ```

## Status (`v0.1.0`)

- Pure-Rust ARM64 binary compiles and links with zero C/C++ build dependencies.
- Debug APK is unsigned-debug (release signing keystore is never committed to Git).
- Optional on-device local neural inference (e.g., PocketNPU ARM64 / Termux Ollama) runs over loopback as a separate process; WARKAM remains model- and engine-agnostic.
