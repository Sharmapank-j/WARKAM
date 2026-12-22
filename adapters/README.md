# Adapters Directory

Extension points and adapter documentation for:

- **Inference adapters** (`warkam-inference`): `deterministic-local`, `ollama-local`, `openai-compat`, `pocketnpu` (interface-only), `llama-cpp-native` (interface-only), `mlc-llm` (interface-only), `distributed-node` (interface-only).
- **Hardware adapters** (`warkam-resources`): Windows CIM, Linux `/proc/meminfo`, `nvidia-smi`, NPU probe.
- **Platform adapters** (`warkam-environment`): Windows/Linux discovery, Android ADB probe, Accessibility/Intent/Shizuku/Termux contracts.
- **Storage adapters** (`warkam-state`, `warkam-core`): Atomic JSON/JSONL WAL (active), SQLite/PostgreSQL/LanceDB/Tantivy contracts.
- **Distributed adapters** (`warkam-environment`, `warkam-core`): `UltraLinkContract` interface-only stub.
