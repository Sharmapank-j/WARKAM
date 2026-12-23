# WARKAM Lab for Android

This is an isolated, out-of-track Android proof of concept, not the planned production Android app. Its mobile UI uses WARKAM's Obsidian, Graphite, periwinkle, and verified-green design tokens. The app bundles the Rust CLI and PocketNPU ARM64 CLI, and includes a model picker for three Qwen2.5 0.5B Instruct GGUF quantizations. Model downloads are user-triggered over HTTPS from file-specific pinned Hugging Face revisions and accepted only after exact size and SHA-256 verification. Selected-model inference runs locally through WARKAM's `pocketnpu` provider; it does not send prompts to a cloud service. The offline harness action remains available and does not enable workspace writes.

The app requests Android's normal `INTERNET` permission solely for explicit model downloads. It displays live available RAM and free device storage; model file size is not a runtime-memory estimate. Models and harness data stay under app-private storage and are removed when the app is uninstalled. This proof of concept does not provide JNI integration, background services, Android accessibility/device control, or production signing.

| Model choice | File revision | File size | SHA-256 |
| --- | --- | ---: | --- |
| Qwen2.5 0.5B Instruct Q4_K_M | `21ef23001f314d0895bd8439b08157c2d4cd9bb7` | 397,808,192 bytes | `6eb923e7d26e9cea28811e1a8e852009b21242fb157b26149d3b188f3a8c8653` |
| Qwen2.5 0.5B Instruct Q5_K_M | `19a87373cfb4aa963a46c57badb75f67082771c7` | 420,086,336 bytes | `a0a413dcbb4676f21d4c951b98a393324694edb1a20a4f9547d1de8d2919ff3b` |
| Qwen2.5 0.5B Instruct Q8_0 | `9a019c5233eea20db2c2cd48f9680fb0408e962d` | 531,068,480 bytes | `25130a98aa782284a7dabea0c23245b2fd371ed47244e79d78b8ec23245fdf96` |

The model files are Apache-2.0 licensed. The packaged PocketNPU CLI includes its Apache-2.0 and MIT license texts and notice under `assets/licenses/pocketnpu/`.

The Q4_K_M model path was smoke-tested through the packaged WARKAM CLI on a POCO X4 Pro and reported `pocketnpu` with the selected GGUF model. This verifies local CPU inference wiring, not performance or answer quality; hardware NPU acceleration remains unimplemented.

## Build on Windows

Requirements: JDK 17+, Android SDK platform 35, Android NDK `27.0.12077973`, and Rust `stable-x86_64-pc-windows-gnu` with the `aarch64-linux-android` target.

```powershell
$env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk"
$ndk = "$env:ANDROID_HOME\ndk\27.0.12077973"
.\gradlew.bat --no-daemon -PandroidNdkPath="$ndk" assembleDebug
```

Gradle builds the optimized Android ARM64 CLI from the repository and fetches the PocketNPU CLI release bundle if it is not already cached. Its archive SHA-256 is verified before packaging; the resulting debug-signed APK is `app\build\outputs\apk\debug\app-debug.apk`.

## Install

```powershell
adb install -r .\app\build\outputs\apk\debug\app-debug.apk
```

Open **WARKAM Lab** on the device. Choose a quantization, select **Download selected model**, then enter an objective and select **Run with selected model**. The first action fetches the model only after the user taps it. **Run locally (offline harness)** continues to use the deterministic offline path; **Run 7-scenario demo** runs the existing local verification suite. This debug APK is intended for sideloaded device testing only.
