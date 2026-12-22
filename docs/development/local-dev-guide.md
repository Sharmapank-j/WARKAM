# Local Development Guide

## Target Hardware Baseline (Verified 2026-12-22)

- **CPU:** 13th Gen Intel Core i5-13450HX (10 cores / 16 logical)
- **GPU:** NVIDIA GeForce RTX 3050 6GB Laptop GPU (6144 MiB total VRAM, driver 616.64)
- **RAM:** 15.71 GB total (~4.5 GB free at baseline inspection)
- **Disk:** C: ~44 GB free
- **OS:** Windows 11 + WSL2 (`Ubuntu-24.04`)
- **Installed Tools:** Rust `1.100.1` (`stable-x86_64-pc-windows-gnu`, `x86_64-unknown-linux-musl`, `aarch64-linux-android`), Git `2.56.0`, Python `3.11.9`, Node `v24.22.1`, Ollama `0.40.25` (0 models pulled), `adb`, `sqlite3`

## Windows GNU `dlltool.exe` + `ld.lld.exe` Solution

When linking crates such as `windows-sys` or `getrandom` on `stable-x86_64-pc-windows-gnu`, `rust-mingw`'s bundled `dlltool.exe` fails without GNU `as.exe`, and GNU `ld.exe` 2.44 can corrupt `llvm-dlltool.exe` short import libraries (causing `0xc0000005` DEP violations at startup). Pair Android NDK `27.0.12077973`'s `llvm-dlltool.exe` with `ld.lld.exe`:

```powershell
# Use the included Python wrapper script pairing Android NDK ld.lld.exe with rust-mingw
# dllcrt2.o (for proc-macro DLLs) and crt2.o (for executables):
$ndkBin = "$env:LOCALAPPDATA\Android\Sdk\ndk\27.0.12077973\toolchains\llvm\prebuilt\windows-x86_64\bin"
$env:RUSTFLAGS = "-C dlltool=$ndkBin\llvm-dlltool.exe -C linker=$PWD\scripts\windows-gnu-ld-lld.cmd -C linker-flavor=ld.lld"
cargo +stable-x86_64-pc-windows-gnu test --workspace
cargo +stable-x86_64-pc-windows-gnu run -p warkam-cli -- demo
```

## Android Cross-Compilation Check

```powershell
cargo +stable-x86_64-pc-windows-gnu check --workspace --target aarch64-linux-android --locked
```

All 13 crates type-check cleanly for `aarch64-linux-android` (verified exit `0`).

*(Note: `rust-toolchain.toml` specifies `channel = "stable"`, which resolves to `stable-x86_64-pc-windows-msvc` on Windows unless `+stable-x86_64-pc-windows-gnu` is passed explicitly.)*

## Secondary Devices

- **POCO X4 Pro (rooted experimental lab):** Optional target for `v0.6` brokered experiments (Magisk/LSPosed/Termux/ADB/Shizuku). Never grant unrestricted root.
- **Realme P1 5G (standard Android):** Baseline non-rooted mobile compatibility target.
- **iPad:** Responsive web UI verification target against `warkam serve`.
