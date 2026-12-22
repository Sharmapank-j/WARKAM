# Benchmarks (`BENCHMARKS.md`)

WARKAM strictly forbids fabricating benchmark results or claiming superiority without reproducible evidence.

## Current Baseline Status (v0.1.0)

- **LLM Benchmark Runs (SWE-bench, GAIA, BFCL, WebArena, OSWorld, AndroidWorld, MedQA, MMLU-Pro, GPQA, MMMU):** *Not yet executed.* Local Ollama has `0` models pulled and cloud expenditure is disabled by default.
- **v0.1 Local Runtime Verification:** The 7-scenario functional vertical slice (`warkam demo` / `cargo test -p warkam-kernel`) validates correctness, multidisciplinary fusion, isolated filesystem execution, constrained-resource adaptation, bounded retry recovery, unauthorized denial, and experience reuse.

## Planned Reproducible Protocol

For every future benchmark entry:

1. Record exact hardware (CPU, GPU, VRAM, RAM, thermal state, OS).
2. Fix identical model weights, quantization, prompt budget, and seed/inputs across baseline vs WARKAM.
3. Run ablation toggles (Observer off vs on; Context Virtualization off vs on; Adaptive Knowledge off vs on; Experience Reuse off vs on).
4. Record raw JSONL artifacts, SHA-256 digests, median/p95 latency, peak RAM/VRAM, energy estimate, and verified success rate.
5. Publish both regressions and improvements honestly.
