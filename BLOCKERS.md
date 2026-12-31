# Blockers & Open Inputs (`BLOCKERS.md`)

## Source changes after beta.3

- BLOOD coordinates at most two local specialist reviews and a synthesis call. Model agreement is not independent verification. Measure correlated errors and disagreement rates on real models.
- Live preview is a browser iframe. Inline scripts can consume CPU and memory. Use trusted snippets and avoid sensitive input. A dedicated killable execution process remains open work.
- Coding checks are heuristics. Synthetic fixtures exercise orchestration and repair. Evaluate real models on unfamiliar projects before claiming a quality improvement rate.
- Selected video frames require a local image-capable model. Full video reasoning, audio transcription and device-specific projector validation remain separate work.
- Android artifacts remain debug builds. A persistent release identity and a physical upgrade test with existing projects and conversations are still required.

## v0.2.0-beta.3

Run the beta on a trusted device. The desktop ZIPs are unsigned and Android uses debug signing. A physical-device matrix, independent quality evaluation, production signing, provider billing reconciliation, iOS, role-based access and independently validated professional workflows remain open. A new CI signing key may prevent installing over an older APK. Export data before changing builds.

## Runtime foundations

Automatic skill selection uses English, Hindi and Hinglish phrases, action and subject combinations and image presence. Ambiguous phrasing, negation and non-English requests can still lead to missed or unwanted matches. The built-in guides need real-model quality evaluation. The selection trace does not verify that a model followed each step. External skill execution and automatic learned-skill activation remain unavailable.

A model’s own context limit and device memory can still restrict output. Window sizing uses a byte-based estimate. Synthetic GGUF checks establish execution and streaming only.

Vision supports compatible local Ollama models and experimental local CPU `llama.cpp` vision via `llama-mtmd-cli` paired with a matching `mmproj-*.gguf` projector (tested locally with `Ministral-3-3B-Instruct-2512-Q6_K.gguf` + `mmproj-Ministral-3-3B-Instruct-2512-F16.gguf`). PocketNPU remains text-only. Direct audio and video understanding and cross-turn image retention remain limited. Raster generation requires an external backend. Live text depends on provider flushing. High-risk tasks withhold draft text. The browser tests check data flow with fixtures and cannot establish visual accuracy.

Trace and SSE replay use task-specific indexed offsets. Storage failures, recovery after process termination, physical Android import and export tests, and independent verification of worker conclusions remain open. The host serializes local model generation even when hardware permits multiple workers. Queued control requests can miss the last worker. Inspect the task history for application.

## Integrated components

Open work includes runtime authentication, per-user access control, retention and erasure, reviewed skill activation, professional identity verification, signed native installers, real GGUF measurements and physical device tests. Named projects separate local storage within a trusted runtime. Any local client can select a project.


| ID | Area | Severity | Details | Resolution / Next Step |
| --- | --- | --- | --- | --- |
| B-001 | PocketNPU Integration | Resolved (Scope Note) | Inspected `https://github.com/Sharmapank-j/pocketnpu` (`v0.1.1`, commit `2954dbc`, `Apache-2.0 OR MIT`; **143 passed, 1 ignored** on Windows host) and implemented live `PocketNpuAdapter` HTTP (`/health` + `/v1/chat/completions`) and CLI (`--json`) support. **Important honesty note:** upstream Qualcomm Hexagon HTP/QNN, OpenCL, CUDA, ROCm, and Metal remain `HardwarePresentProbeOnly` with zero NPU execution kernels; verified execution is CPU (ARM64 DotProd / x86-64 AVX2+FMA) plus experimental Vulkan 1.1 prefill. See [pocketnpu-audit.md](docs/architecture/pocketnpu-audit.md). | Optional: compile/deploy PocketNPU ARM64 binary on POCO X4 Pro / Realme P1 5G for on-device ADB benchmarks. |
| B-002 | Native C/C++ Toolchain on Windows Host | Low | `cmake`, `gcc`, `clang` are not on `PATH` on the dev machine (`rustc` uses `stable-x86_64-pc-windows-gnu` + Android NDK `llvm-dlltool.exe` / `ld.lld`). This blocks native `rusqlite` bundled, `llama.cpp` FFI, `zstd-sys`, `tree-sitter`, and `wasmtime` until a C/C++ toolchain or WSL2 build is configured. | Pure-Rust `wasmi` (`2.0.6`) and `lopdf` (`0.48.0`) now cover WASM sandboxing and PDF text extraction with zero C deps; evaluate WSL2 builds or `msvc`/LLVM setup for `rusqlite`/`llama.cpp` FFI/`tree-sitter` in later releases. |
| B-003 | Local LLM Weights | Resolved (Scope Note) | Ollama `0.40.25` has `qwen2.5:1.5b` (`986 MB`, ID `65ec06548149`) pulled and live-benchmarked against `deterministic-local` and PocketNPU (`v0.1.1`). Local GGUF testing also verified `Ministral-3-3B-Instruct-2512-Q6_K.gguf` (`2.63 GB` + `mmproj`) via `WARKAM_LLAMA_NGL=99` Vulkan offload (syntax-clean `py_compile=0` on `logstats.py`, though small 3B models still exhibit logic bugs on complex multi-function code). See [BENCHMARKS.md](BENCHMARKS.md). | Use larger local quantized models (within 6 GB VRAM) or explicit opt-in cloud coding endpoints when bug-free multi-function code generation is needed. |
| B-004 | UltraLink Protocol Specification | Low | No public specification or repository URL for UltraLink was provided. | Defined `UltraLinkContract` interface-only trait; provide protocol spec or repo path to implement encrypted peer transport. |
| B-005 | Production Android Integration | Low | The out-of-track WARKAM Lab APK bundles the Rust CLI and PocketNPU ARM64 runtime, with a pinned model picker/downloader and local inference path; Q4_K_M CPU inference was smoke-tested on POCO X4 Pro. The standalone Kotlin/Compose APK in `android/` is debug-signed and experimental; production release signing and full OS integrations are pending. | Continue the production mobile app plan for `v0.6+`; keep the Lab and Compose APKs clearly experimental. |
| B-006 | HTTPS/TLS Client | Partially Resolved (Platform Scope) | Pure-Rust HTTP/1.1 client keeps zero bundled C/TLS crates; on desktop/server, `warkam-inference/src/http.rs` performs opt-in HTTPS requests via OS-native system `curl --config -` (stdin secrets, never argv or disk, `proto = "=https"`). Android / hosts without system `curl` still return an unavailable error (`https-tls-client`). | Add optional `rustls`/`native-tls` Cargo feature for Android and standalone portable TLS in a future release. |
| B-007 | Host Disk & Free RAM | Info | Dev host snapshot had constrained RAM (~4.5 GB free of 15.71 GB total at inspection) and RTX 3050 6 GB VRAM. Note that `.warkam/runtimes/llama-cpp/` CPU-only builds run slower; opt-in `WARKAM_LLAMA_NGL` accelerates Vulkan-enabled `llama.cpp` builds when available. | Keep model downloads compact, prefer sequential execution, and use `ResourceSaver` / `AutoAdaptive` profiles. |
| B-008 | Frontend Dependency Advisories | Resolved | Initial `npm audit` reported 1 critical, 1 high, and 2 moderate vulnerabilities. Upgraded Vite to `^8.4.5` (`web/package.json`), refreshed the lockfile, and verified `npm audit` reports zero vulnerabilities. | Re-run `npm ci`, `npm audit`, and the frontend build after dependency changes. |
