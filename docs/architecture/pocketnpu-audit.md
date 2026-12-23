# PocketNPU Repository & Compatibility Audit

**Audit Date:** 2026-12-23  
**Inspected Repository:** `https://github.com/Sharmapank-j/pocketnpu` (tag `v0.1.1`, audited commit `2954dbc`)  
**Requirement:** Section 14 — inspect actual repository and documentation before integration; do not assume its name guarantees hardware NPU acceleration.

## Repository Architecture

PocketNPU is a pure-Rust workspace (5 crates) with optional Android JNI/Java SDK and experimental Vulkan 1.1 SPIR-V GPU prefill compute:

- `pocketnpu-hw`: Cross-platform hardware discovery (`CPU` topology & ARM/x86/RISC-V ISA flags, RAM/swap, storage mounts, thermal state, Vulkan/OpenCL/CUDA/ROCm/Metal/OpenVINO/Qualcomm QNN/DSP probing). Explicitly distinguishes hardware presence from verified execution.
- `pocketnpu-core`: Quantized CPU kernels (ARM64 NEON/DotProd, x86-64 AVX2/FMA, scalar fallback), GGUF v2/v3 mmap loader, tokenizer, KV cache (`F16`/`Q8_0`), dense `TransformerModel`, experimental hybrid MoE (`qwen4moe`/`qwen4exp`), out-of-core stores (`.pnpu-pack`, `.pnpu-exp`), vision projector (`mmproj`), MTP speculative drafting, and backend capability registry.
- `pocketnpu-vulkan`: Dynamic loader for `vulkan-1.dll` / `libvulkan.so` with embedded SPIR-V compute shaders (`gemm_f32`, `gemm_q8_0`, `rmsnorm`) for `M >= 8` prefill offloading plus OpenCL device probing (`opencl.rs`).
- `pocketnpu-cli`: Standalone CLI binary (`hw-report`, `backends`, `plan`, `bench`, `inspect`, `run`, `embed`, `image`, `serve`, `version`) and OpenAI-compatible HTTP/1.1 + SSE server (`GET /health`, `GET /v1/models`, `POST /v1/chat/completions`, `POST /v1/completions`, `POST /v1/embeddings` with optional Bearer authentication).
- `pocketnpu-jni`: C ABI (`include/pocketnpu.h`) and Android JNI native library (`pocketnpu_jni`), paired with pure-Java SDK `android/engine` (`pocketnpu-engine.jar`), Android chat APK, and `python/pocketnpu.py` ctypes bindings.

## Verification Checklist (Observed Source + Host Execution)

| Verification Check | Verified? | Evidence / Finding |
| --- | --- | --- |
| Public repository | **Yes** | `https://github.com/Sharmapank-j/pocketnpu` (`v0.1.1`, commit `2954dbc`). Built & tested on dev host (`cargo +stable-x86_64-pc-windows-gnu test --workspace`: **143 passed, 0 failed, 1 ignored** across `pocketnpu-cli` 10, `pocketnpu-core` 115, `pocketnpu-hw` 6, `pocketnpu-jni` 8, `pocketnpu-vulkan` 4). |
| Supported architectures & formats | **Yes** | **Executable GGUF (`v2`/`v3`) dense LLMs:** `llama`, `qwen2`, `qwen3`, `mistral3`. **Experimental out-of-core bundle:** `qwen4moe` / `qwen4exp`, paired `mmproj` (`clip`) vision projector, and `mtp`. **Inspection-only (not executable):** `SafeTensors`, `ONNX`. Fail-fast rejects unsupported architectures such as `gemma3`. |
| Android integration | **Yes** | Native `pocketnpu-jni` (`cdylib`/`rlib`), Android Java engine SDK (`android/engine`), signed sideload ARM64 APK + AAR, and ARM64 Termux/ADB CLI binary verified in upstream CI and POCO X4 Pro (`SM6375`) reports. |
| CPU backend | **Yes** | `BackendSupportLevel::VerifiedExecution`: ARM64 NEON/DotProd (`Q4_0`, `Q5_0/Q5_1`, `Q8_0`, `Q2_K..Q6_K`, `IQ4_NL/XS`), x86-64 AVX2+FMA (`F32`, `Q4_0`, `Q8_0`, `Q4_K`, `Q5_K`, `Q6_K`), and scalar fallback. |
| GPU backend | **Experimental / Partial** | `Vulkan 1.1` compute prefill (`gemm_f32`, `gemm_q8_0`, `rmsnorm`) compiles zero-dep SPIR-V and passes host parity unit tests on RTX 3050 (`1.4.341`), but decode stays on CPU and PocketNPU disables Vulkan by default on `SM6375` Adreno 619 (slower than CPU). **OpenCL, CUDA, ROCm, and Metal are `HardwarePresentProbeOnly`** — no native execution kernels. Upstream `CURRENT_STATUS.md` marks GPU/NPU/multi-device as *"Experimental, no verified end-to-end acceleration"*. |
| NPU backend | **No (Probe-only)** | Confirmed in `crates/pocketnpu-core/src/backend.rs`: **Qualcomm Hexagon HTP / QNN is `HardwarePresentProbeOnly`** (checks `/dev/cdsprpc-smd` and library presence only). Despite the name *PocketNPU*, **zero hardware NPU inference kernels exist yet**. |
| Streaming & embeddings | **Yes** | Verified C ABI streaming (`pocketnpu_session_generate_stream` + cancellation), CLI stdout token streaming, HTTP SSE `text/event-stream`, and L2-normalized embeddings via `pocketnpu embed`, `pocketnpu_session_embed_json`, and `POST /v1/embeddings`. |
| Licensing | **Yes** | Dual-licensed **`Apache-2.0 OR MIT`** (`Cargo.toml`, `LICENSE-APACHE`, `LICENSE-MIT`), compatible with WARKAM's `deny.toml`. |

## Integration Architecture in WARKAM

To preserve WARKAM's zero-C-toolchain core build, optional clean separation, and honest status reporting:

1. `crates/warkam-inference/src/adapters.rs` implements `PocketNpuAdapter` (`status: ImplementationStatus::Experimental`, `cost_per_1k_tokens_usd = 0.0`) with **two real offline-first transports**:
   - **HTTP Server mode:** Automatically probes `WARKAM_POCKETNPU_ENDPOINT` (default `http://127.0.0.1:8080`) via `GET /health` (checking PocketNPU's `hybrid_moe` + `thermal_regime` signature so unrelated services on `:8080` are ignored) and executes `POST /v1/chat/completions` with optional `WARKAM_POCKETNPU_AUTH_TOKEN` Bearer auth.
   - **CLI Subprocess mode:** When `WARKAM_POCKETNPU_BIN` and `WARKAM_POCKETNPU_MODEL` point to valid local files, executes `pocketnpu run --model ... --prompt ... --max-tokens ... --temp ... --json` bounded by a 120 s timeout.
2. `pocketnpu_audit_report()` surfaces the verified booleans and explicit probe-only NPU warning in `warkam status`, `/api/status`, and the WARKAM web workspace.
