# Reference Architecture Study Notes

Per Section 34, WARKAM studies mechanisms from existing harnesses and runtimes to extract strong architectural principles while preserving independent WARKAM branding and zero unnecessary dependencies:

| Reference System | Principles Adapted into WARKAM |
| --- | --- |
| Claude Code / Agent SDK | Explicit tool permission gates, structured lifecycle hooks, workspace isolation |
| OpenAI Codex / Agents SDK | Sandboxed execution, typed task handoffs, structured tracing |
| DeepSeek Harness / Pi / OpenCode / Goose | Lean modular harness, provider-independent inference adapters, MCP interoperability |
| Pydantic AI | Strongly typed versioned task & tool contracts (`UniversalTaskContract`, `CapabilityManifest`) |
| Hermes Agent / OpenClaw (inspiration only) | Persistent personal memory, long-term objectives, scheduled/event-driven tasks — **zero** OpenClaw branding or dependency |
| Google Antigravity | Observer-supervised execution, explicit verification evidence, adaptive planning |
| OpenHands / Aider / Cline / Cursor | Isolated workspace editing, deterministic diffs/hashes, bounded retry recovery |
| LangGraph / Deep Agents | Stateful execution DAGs, checkpoints, session branching, dynamic recompilation |
| Temporal | Durable event sourcing, idempotency keys, crash recovery, rollback/compensation |
| LlamaIndex | Hybrid retrieval, hierarchical indexing, context virtualization |
| n8n / Open Interpreter | Compiled programmatic deterministic pipelines reducing LLM calls |
| Home Assistant | Local-first device discovery, capability abstraction, ecosystem isolation |

*Note:* Individual external repository source audits are planned as ongoing research tasks during `v0.2`–`v0.4` refinements.
