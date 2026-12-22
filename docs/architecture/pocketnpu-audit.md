# PocketNPU Repository & Compatibility Audit

**Audit Date:** 2026-12-22  
**Requirement:** Section 14 — inspect actual repository and documentation before integration; do not assume its name guarantees hardware NPU acceleration.

## Audit Results

Searches were run across GitHub, crates.io, PyPI, and Hugging Face for `"PocketNPU"` / `"pocket-npu"` in the context of GGUF and Android NPU inference.

| Verification Check | Verified? | Evidence / Finding |
| --- | --- | --- |
| Public repository | **No** | No mainstream or publicly indexed open-source repository named `PocketNPU` for Android GGUF inference was located. Closest unrelated matches: `taroz/PocketSDR-NPU` (GNSS receiver) and generic "Pocket NPU" hardware references. |
| GGUF compatibility | **No** | Cannot inspect without repository access. |
| Android integration | **No** | Cannot inspect without repository access. |
| CPU / GPU / NPU backends | **No** | Cannot verify real hardware NPU acceleration without source/benchmarks. |
| Streaming & embeddings | **No** | Cannot inspect without repository access. |
| Licensing | **No** | Cannot verify without repository LICENSE file. |

## Related Public Alternatives Found

- **Qualcomm GenieX (`qualcomm/GenieX`)** — on-device runtime running GGUF / pre-compiled assets across NPU, GPU, and CPU on supported Snapdragon SoCs.
- **Android `llama.cpp` JNI wrappers** (e.g., `ljcamargo/kotlinllamacpp`, `its-hazratbilal/android-ai-kit`) — GGUF CPU/Vulkan execution on Android.
- **Google LiteRT** — hardware-accelerated mobile inference using flatbuffer (`.tflite`) format.

## Integration Status in WARKAM v0.1.0

`PocketNpuAdapter` is registered in `warkam-inference` as **`interface-only`** (`available = false`), returning an honest `WarkamError::NotImplemented` if invoked directly, and `pocketnpu_audit_report()` is exposed via `warkam status` and `/api/status`.

## Next Step (Tracked as Blocker B-001)

Once a local or private PocketNPU repository path/URL is provided, inspect its source, build system, backends, and license, then benchmark it against Ollama and `llama.cpp` on the Realme P1 5G and POCO X4 Pro devices.
