# WARKAM Lab for Android

This is an isolated, out-of-track Android proof of concept, not the planned production Android app. Its mobile UI uses WARKAM's Obsidian, Graphite, periwinkle, and verified-green design tokens. It runs offline objectives, runtime status, and the seven-scenario demo through the Rust CLI bundled in the APK's ARM64 native-library directory. Objective execution uses offline mode and does not enable workspace writes.

The app requests no Android permissions and makes no network calls. It does not provide JNI integration, background services, Android accessibility/device control, or production signing. Its data and demo workspace stay under the app's private storage and are removed when the app is uninstalled.

## Build on Windows

Requirements: JDK 17+, Android SDK platform 35, Android NDK `27.0.12077973`, and Rust `stable-x86_64-pc-windows-gnu` with the `aarch64-linux-android` target.

```powershell
$env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk"
$ndk = "$env:ANDROID_HOME\ndk\27.0.12077973"
.\gradlew.bat --no-daemon -PandroidNdkPath="$ndk" assembleDebug
```

The Gradle task builds the optimized Android ARM64 CLI from the repository and packages it into the APK. The resulting debug-signed APK is `app\build\outputs\apk\debug\app-debug.apk`.

## Install

```powershell
adb install -r .\app\build\outputs\apk\debug\app-debug.apk
```

Open **WARKAM Lab** on the device. It checks local runtime status on launch; the second action runs the seven-scenario demo. This debug APK is intended for sideloaded device testing only.
