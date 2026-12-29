# Blockers & Open Inputs (`BLOCKERS.md`)

## v0.2 foundation · Unreleased

Automatic skill selection uses English phrases, action and subject combinations and image presence. Ambiguous phrasing, negation and non-English requests can still lead to missed or unwanted matches. The built-in guides need real-model quality evaluation. The selection trace does not verify that a model followed each step. External skill execution and automatic learned-skill activation remain unavailable.

A model’s own context limit and device memory can still restrict output. Window sizing uses a byte-based estimate. Synthetic GGUF checks establish execution and streaming only.

Vision supports compatible local Ollama models and experimental local CPU `llama.cpp` vision via `llama-mtmd-cli` paired with a matching `mmproj-*.gguf` projector (tested locally with `Ministral-3-3B-Instruct-2512-Q6_K.gguf` + `mmproj-Ministral-3-3B-Instruct-2512-F16.gguf`). PocketNPU remains text-only. Direct audio and video understanding, image generation, and cross-turn image retention are outside this implementation. Live text depends on provider flushing. High-risk tasks withhold draft text. The browser tests check data flow with fixtures and cannot establish visual accuracy.

Trace and SSE replay use task-specific indexed offsets. Storage failures, recovery after process termination, physical Android import and export tests, and independent verification of worker conclusions remain open. The host serializes local model generation even when hardware permits multiple workers. Queued control requests can miss the last worker. Inspect the task history for application.

## Unreleased integration branch

Open work includes runtime authentication, per-user access control, retention and erasure, reviewed skill activation, professional identity verification, signed native installers, real GGUF measurements and physical device tests. Named projects separate local storage within a trusted runtime. Any local client can select a project.


| ID | Area | Severity | Details | Resolution / Next Step |
| --- | --- | --- | --- | --- |
| B-001 | PocketNPU Integration | Resolved (Scope Note) | Inspected `https://github.com/Sharmapank-j/pocketnpu` (`v0.1.1`, commit `2954dbc`, `Apache-2.0 OR MIT`; **143 passed, 1 ignored** on Windows host) and implemented live `PocketNpuAdapter` HTTP (`/health` + `/v1/chat/completions`) and CLI (`--json`) support. **Important honesty note:** upstream Qualcomm Hexagon HTP/QNN, OpenCL, CUDA, ROCm, and Metal remain `HardwarePresentProbeOnly` with zero NPU execution kernels; verified execution is CPU (ARM64 DotProd / x86-64 AVX2+FMA) plus experimental Vulkan 1.1 prefill. See [pocketnpu-audit.md](docs/architecture/pocketnpu-audit.md). | Optional: compile/deploy PocketNPU ARM64 binary on POCO X4 Pro / Realme P1 5G for on-device ADB benchmarks. |
| B-002 | Native C/C++ Toolchain on Windows Host | Low | `cmake`, `gcc`, `clang` are not on `PATH` on the dev machine (`rustc` uses `stable-x86_64-pc-windows-gnu` + Android NDK `llvm-dlltool.exe` / `ld.lld`). This blocks native `rusqlite` bundled, `llama.cpp` FFI, `zstd-sys`, `tree-sitter`, and `wasmtime` until a C/C++ toolchain or WSL2 build is configured. | Pure-Rust v0.1 stack avoids all C dependencies; evaluate WSL2 builds or `msvc`/LLVM setup for `v0.2`–`v0.4` native bindings. |
| B-003 | Local LLM Weights | Resolved | Ollama `0.40.25` has `qwen2.5:1.5b` (`986 MB`, ID `65ec06548149`) pulled and live-benchmarked against `deterministic-local` and PocketNPU (`v0.1.1`) using the same local GGUF weights; see [BENCHMARKS.md](BENCHMARKS.md). | Optional: pull a larger 3B–4B quantized model later for quality comparisons within 6 GB VRAM. |
| B-004 | UltraLink Protocol Specification | Low | No public specification or repository URL for UltraLink was provided. | Defined `UltraLinkContract` interface-only trait; provide protocol spec or repo path to implement encrypted peer transport. |
| B-005 | Production Android Integration | Low | The out-of-track WARKAM Lab APK bundles the Rust CLI and PocketNPU ARM64 runtime, with a pinned model picker/downloader and local inference path; Q4_K_M CPU inference was smoke-tested on POCO X4 Pro. The planned Kotlin/Compose + Rust JNI app, Android service integrations, and production signing are not implemented. | Continue the production mobile app plan for `v0.6+`; keep the Lab APK clearly experimental. |
| B-006 | HTTPS/TLS Client | Low | Pure-Rust HTTP/1.1 client intentionally omits `ring`/TLS in `v0.1` to keep zero C toolchain requirements. | Add optional `rustls`/`native-tls` Cargo feature in `v0.5` before enabling remote cloud endpoints. |
| B-007 | Host Disk & Free RAM | Info | Dev host snapshot had constrained RAM (~4.5 GB free of 15.71 GB total at inspection) and RTX 3050 6 GB VRAM. | Keep model downloads compact, prefer sequential execution, and use `ResourceSaver` / `AutoAdaptive` profiles. |
| B-008 | Frontend Dependency Advisories | Resolved | Initial `npm audit` reported 1 critical, 1 high, and 2 moderate vulnerabilities. Upgraded Vite to `^8.4.5` (`web/package.json`), refreshed the lockfile, and verified `npm audit` reports zero vulnerabilities. | Re-run `npm ci`, `npm audit`, and the frontend build after dependency changes. |
