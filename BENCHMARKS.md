# Benchmarks (`BENCHMARKS.md`)

WARKAM strictly forbids fabricating benchmark results or claiming superiority without reproducible evidence.

## Skill selector regression

Run `cargo test --locked -p warkam-kernel --lib multilingual_routing_regression -- --nocapture`. The [280 labelled requests](crates/warkam-kernel/tests/skill-routing.tsv) cover five examples for each of 50 guides plus 20 negative and 10 mixed cases. The test compares actual and expected labels across all rows. It requires at least 90% micro-precision, 85% micro-recall and zero activations on the negative cases. Separate tests cover device limits, manual overrides and images.

These curated examples include known trigger phrases. They measure regressions in selection only. Independent user prompts, model answer quality, languages beyond this fixture and resource use on physical devices still require evaluation.

## Live Local Inference Benchmark (2026-12-22)

- **Host:** Intel Core i5-13450HX (16 logical cores), 16 GB RAM, NVIDIA GeForce RTX 3050 6GB Laptop GPU (`6144 MiB` total, `3763 MiB` free after run, `66 °C`), Windows 11.
- **Model:** `qwen2.5:1.5b` (Ollama ID `65ec06548149`, `986 MB`, local `$0.00` cloud cost).
- **Objective (identical across runs):** `"Design an implantable medical telemetry sensor balancing battery thermal limits, clinical safety, and encryption cybersecurity"`.
- **Budget:** `max_tokens = 512`, `temperature = 0.2`, `offline_only = true`.

| Run | Mode | Provider | Model | Total CLI Wall Time (ms) | Output Chars | Profile | Proof Status | Cloud Cost |
| --- | --- | --- | --- | ---: | ---: | --- | --- | ---: |
| Baseline | `--mode quick` | `deterministic-local` | `warkam-deterministic-v0.1` | 3119 | 394 | `balanced` | `verified_complete` | `$0.00` |
| Ollama Run 1 | `--mode deep_intelligence` | `ollama-local` | `qwen2.5:1.5b` | 7909 | 2685 | `balanced` | `verified_complete` | `$0.00` |
| Ollama Run 2 | `--mode deep_intelligence` | `ollama-local` | `qwen2.5:1.5b` | 7111 | 2826 | `balanced` | `verified_complete` | `$0.00` |

*Measurement note:* Total CLI wall time includes process startup and the live Windows CIM + `nvidia-smi` hardware telemetry probe (~3 s). Subtracting the `deterministic-local` baseline gives an approximate ~4.0–4.8 s neural inference delta for ~2.7–2.8 KB of structured multidisciplinary text on the RTX 3050 6 GB. During an earlier `cargo test -p warkam-kernel --test milestone` run that included cold model loading, all 7 milestone scenarios passed in `101.13 s`.

*Honest scope note:* This confirms end-to-end live local neural routing and latency on one multidisciplinary prompt; it is **not** a quality benchmark across standard datasets.

## PocketNPU (`v0.1.1`) vs Local CPU / Vulkan Prefill Benchmark (2026-12-23)

- **Repository:** `https://github.com/Sharmapank-j/pocketnpu` (commit `2954dbc`, `Apache-2.0 OR MIT`), built cleanly with `cargo +stable-x86_64-pc-windows-gnu build --release -p pocketnpu-cli`.
- **Host:** Intel Core i5-13450HX (16 logical cores, `AVX2+FMA`), NVIDIA GeForce RTX 3050 6 GB (`Vulkan 1.4.341`), Windows 11.
- **Weights:** Same local `qwen2.5:1.5b` GGUF blob (`986,048,512` bytes, `338` tensors).
- **Prompt & Budget:** `"Explain three key principles for an implantable medical telemetry sensor balancing battery thermal limits and encryption cybersecurity."` (`39` prompt tokens, `max_tokens = 128`, `temperature = 0.2`, `context = 512`, `KV = Q8_0`, `$0.00` cloud cost).

| Engine / Backend | Wall Time (ms) | TTFT (ms) | Prefill (tok/s) | Decode (tok/s) | Generated Tokens | Upstream Backend Status |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `pocketnpu` (`cpu_x86_avx2`) | 5531 | 144.6 | 271.3 | 27.3 | 128 | `verified_execution` |
| `pocketnpu` (`--vulkan-prefill`) | 5559 | 132.9 | 295.7 | 27.9 | 128 | `vulkan_compute` prefill (`experimental` end-to-end); identical token IDs |
| `pocketnpu` (`Qualcomm QNN / NPU`, `CUDA`, `OpenCL`) | — | — | — | — | — | Probe-only (`hardware_present_probe_only` / `unsupported`) |

*Honest note:* On this Windows host, PocketNPU executes verified CPU `AVX2+FMA` inference (~27.3–27.9 tok/s decode) and faster Vulkan SPIR-V prefill (`295.7` vs `271.3` tok/s), while CUDA/OpenCL remain probe-only (compared with Ollama using GPU CUDA acceleration on the RTX 3050 for ~2.7 KB output in ~4.0–4.8 s delta above).

## Standard Benchmark Suites

- **SWE-bench, GAIA, BFCL, WebArena, OSWorld, AndroidWorld, MedQA, MMLU-Pro, GPQA, MMMU:** *Not yet executed.*

## Planned Reproducible Protocol

For every future benchmark entry:

1. Record exact hardware (CPU, GPU, VRAM, RAM, thermal state, OS).
2. Fix identical model weights, quantization, prompt budget, and seed/inputs across baseline vs WARKAM.
3. Run ablation toggles (Observer off vs on; Context Virtualization off vs on; Adaptive Knowledge off vs on; Experience Reuse off vs on).
4. Record raw JSONL artifacts, SHA-256 digests, median/p95 latency, peak RAM/VRAM, energy estimate, and verified success rate.
5. Publish both regressions and improvements honestly.
