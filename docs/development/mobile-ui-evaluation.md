# Mobile Native UI Evaluation (Android & iOS/iPadOS)

**Status:** Native Android Kotlin/Jetpack Compose shell implemented in [`android/`](../../android/README.md) (`experimental`, debug-signed ARM64 APK bundling pure-Rust `libwarkam_server.so` + `web/dist/`); out-of-track Java lab PoC preserved in [`android/experimental/`](../../android/experimental/README.md); iOS/iPadOS remains responsive web (`unimplemented` native SwiftUI).

## Android — Kotlin & Jetpack Compose (Recommended for POCO X4 Pro / Realme P1 5G)

- **Why Native Compose + Rust Core (`aarch64-linux-android`):**
  - All 13 WARKAM Rust crates already type-check for `aarch64-linux-android` (`exit 0`).
  - PocketNPU (`Sharmapank-j/pocketnpu` v0.1.1) ships an Android AAR/JNI engine (`pocketnpu-jni` + `android/engine`) with ARM64 DotProd CPU kernels verified on POCO X4 Pro (`SM6375`).
  - Required OS integrations impossible in a webview alone: home-screen widgets, Quick Settings tiles, Share-sheet intents, foreground services, Android Accessibility/Intents, Shizuku/ADB/brokered Magisk lab hooks, and battery/thermal-aware local execution.
- **Boundary:** Reuse WARKAM's versioned `v1` JSON contracts over JNI/loopback HTTP; keep zero intelligence logic duplicated in Kotlin.

## iOS / iPadOS — Swift & SwiftUI

- **Approach:** Start with the responsive `web/` PWA on iPad for interface compatibility testing.
- **When Native SwiftUI is Justified:** App Intents / Shortcuts, share extension, widgets, background URLSession sync, and on-device CoreML/Metal bridge once the shared Rust C ABI stabilizes.
