<p align="center">
  <img src="assets/warkam-logo.svg" alt="WARKAM logo" width="56" height="56" />
</p>

<h1 align="center">WARKAM (<code>warkam</code>)</h1>

<p align="center">
  <strong>Universal Adaptive Intelligence and Action Harness</strong><br />
  <em>One Harness. Infinite Possibilities. Simple outside. Intelligent inside. Universality through adaptability.</em>
</p>

<p align="center">
  <a href="https://github.com/Sharmapank-j/WARKAM/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Sharmapank-j/WARKAM/actions/workflows/ci.yml/badge.svg" /></a>
  <a href="https://github.com/Sharmapank-j/WARKAM/actions/workflows/security.yml"><img alt="Security" src="https://github.com/Sharmapank-j/WARKAM/actions/workflows/security.yml/badge.svg" /></a>
  <a href="https://github.com/Sharmapank-j/WARKAM/actions/workflows/docs.yml"><img alt="Docs" src="https://github.com/Sharmapank-j/WARKAM/actions/workflows/docs.yml/badge.svg" /></a>
  <a href="https://github.com/Sharmapank-j/WARKAM/actions/workflows/release.yml"><img alt="Release" src="https://github.com/Sharmapank-j/WARKAM/actions/workflows/release.yml/badge.svg" /></a>
  <img alt="Version" src="https://img.shields.io/badge/version-v0.2.0--beta.3-A5BAFF?style=flat" />
  <img alt="Rust" src="https://img.shields.io/badge/rust-1.88%2B-orange?style=flat" />
  <img alt="License" src="https://img.shields.io/badge/license-Apache--2.0-73CBA0?style=flat" />
</p>

---

WARKAM is an independent, Rust-first, observer-governed, resource-adaptive, multidisciplinary, self-learning, and controlled self-evolving intelligence and action runtime. It is **not** merely a chatbot, coding agent, personal assistant, multi-agent framework, or workflow automation tool — those emerge as capabilities of one unified kernel.

- **Generation / Version:** `V1` · currently **`v0.2.0-beta.3`** (target mature release: **`v1.0.0`**, same core architecture progressively refined)
- **Architecture:** 13-crate acyclic pure-Rust modular monolith (`unsafe_code = "forbid"`, zero C/C++ build dependencies in core crates)
- **Web Workspace:** React 18 + TypeScript + Vite + Tailwind CSS + Radix/shadcn + Zustand + TanStack Query + lazy Monaco & `xterm.js` (18 views, 3 adaptive layouts)
- **Deployment Default:** Local-first, offline-safe, `$0.00` paid cloud spend by default

---

## Start with v0.2.0-beta.3

On Android, tap **Load model file** to select a GGUF and confirm **Import GGUF**. Pick an available engine, then tap **Test & use**. The sliders button opens response settings. Back closes the active panel or returns to Chat. Workspace, Pulse and Device share the running session.

**Use beta.3 for new installations.** It retains the Wasmi sandbox fix from beta.2. See the [security notice](SECURITY.md) before using an earlier build.

Choose the [package for your platform](releases/v0.2.0-beta.3.md). Back up your local data first. Desktop ZIP files contain a portable launcher. For Android ARM64, choose the engines APK for built-in llama.cpp and PocketNPU. Both APKs are debug-signed. Model weights are separate.

In Chat, skills are automatic by default. To inspect what ran, select the skill names below a response. Use the Skills menu for manual selection or to switch guidance off. The [routing regression](BENCHMARKS.md) covers English, Hindi and Hinglish prompts.

## BLOOD and chat controls in the current source

Choose the sliders beside Send to set response depth, provider, output format, model calls and appearance. Web search, device preview and **BLOOD · Peer feedback** have separate switches. In chat, **More** reveals the actions for a specific reply.

BLOOD routes short, unverified specialist findings within one task. Deep or Max can use two eligible local reviews and one synthesis call when the task spans disciplines and the call and context budgets allow. A second reviewer can challenge the first finding. Turn peer feedback off to keep the reviews independent. Supervised reviews always stay independent. Reviewers still send their individual findings to synthesis. BLOOD starts no background workers and never increases the call limit.

Open **Observer → Execution trace** to inspect the route, counts, bytes and per-review token allowance. The counters omit reviewer text. In the task API set `peer_feedback` to `false` for independent reviews.

## Live preview and coding in the current source

1. Ask for a self-contained HTML page. Watch the static preview as the response streams. Choose **Code** to inspect it, then **Run JS** to enable inline JavaScript for this revision. **Stop JS** restores the static preview.
2. Use **Open in Studio editor** for side-by-side editing. Try the **Responsive Landing** starter, switch between Fit, Tablet and Phone, and inspect console output. Editing the source stops scripts. Use trusted code and keep secrets out of previews.
3. **Check Code** runs static checks. **Review code**, **Fix issues** and **Write tests** open an editable chat draft with a copy of up to 6,000 characters. Review the attachment and provider before sending. WARKAM does not execute generated project tests.
4. Leave **Skills** on Auto for task-specific combinations. See the [coding workflows](skills/README.md#coding-workflows) and [preview limits](SECURITY.md#live-preview).

## Live answers and images

The current source adds **Choose video frames** to the attachment menu. Scrub the local clip, choose **Add frame** and select **Done**. Review the stills before sending. The vision provider receives only the selected images. **Audio or video details** reads metadata. For spoken content, attach a transcript or subtitle file.

For llama.cpp vision, install a compatible local vision runner and import the matching projector GGUF. In Models, select a text model and its projector or choose **Text only**. Ambiguous automatic pairing needs an explicit choice.

In **Models**, choose an installed local Ollama model and select **Load and test**. Check for **Text + images**. In Chat, attach or paste up to three images, or use **Attach frame** on a supported camera or screen preview. Review the thumbnails before sending. The app resizes images and sends them to the local model for this turn. Reattach an image to ask about it again. Text and answers can remain in project history.

Chat shows draft text as local Ollama, llama.cpp or the PocketNPU CLI produces it. High-risk requests wait for the final result. **Load model file** imports a text GGUF. **Download copy** saves a project file before deletion.

## Releases & App Packages

An intentional prerelease promotion or matching version tag triggers [`.github/workflows/release.yml`](.github/workflows/release.yml) to validate and publish packages with checksums to [GitHub Releases](https://github.com/Sharmapank-j/WARKAM/releases):

| Platform / Package | Artifact | Contents | Status |
| --- | --- | --- | --- |
| **Linux (x86_64)** | `warkam-<tag>-x86_64-unknown-linux-gnu.zip` | `warkam` CLI + Axum HTTP server + built React/TS SPA (`web/dist/`) | Automated |
| **Windows (x86_64)** | `warkam-<tag>-x86_64-pc-windows-msvc.zip` | `warkam.exe` CLI + Axum HTTP server + built React/TS SPA (`web/dist/`) | Automated |
| **macOS (Apple Silicon)** | `warkam-<tag>-aarch64-apple-darwin.zip` | `warkam` CLI + Axum HTTP server + built React/TS SPA (`web/dist/`) | Automated |
| **Web SPA Bundle Only** | `warkam-<tag>-web-dist.tar.gz` | Static `web/dist/` bundle | Automated |
| **Checksums** | `SHA256SUMS.txt` | SHA-256 digests for all release archives | Automated |
| **Desktop Shell (Tauri 2)** | `desktop/src-tauri/` | Config scaffold pointing to `../../web/dist` (excluded from root workspace) | `interface-only` (no installers yet) |
| **Android App (ARM64 APK)** | `warkam-<tag>-android-arm64-debug.apk` | Kotlin/Compose app ([`android/`](android/README.md)) + embedded `libwarkam_server.so` + `web/dist/` | `experimental` (debug-signed, automated in CI) |
| **Android + engines** | `warkam-<tag>-android-arm64-engines-debug.apk` | Pinned llama.cpp and PocketNPU runners | Experimental |
| **Android Binary (Termux/ADB)** | `warkam-<tag>-aarch64-linux-android.tar.gz` | Standalone ARM64 CLI + Axum server + `web/dist/` | Automated |
| **Android Lab PoC** | [`android/experimental/`](android/experimental/README.md) | Out-of-track WARKAM Lab Java testbed (user-triggered Qwen2.5 0.5B GGUF + PocketNPU CLI) | `experimental` |
| **iOS / iPadOS App** | [mobile-ui-evaluation.md](docs/development/mobile-ui-evaluation.md) | Responsive `web/` PWA compatibility; native SwiftUI planned later | `unimplemented` |

### Run from a Release Archive

Extract the entire archive. Open Start.cmd on Windows, Start.command on macOS or Start.sh on Linux. To launch manually from the extracted WARKAM directory, use the matching command below.

```bash
# Start local backend API + full React/TS workspace UI on http://127.0.0.1:8787
./warkam serve --bind 127.0.0.1:8787 --web-dir web
```

```powershell
# Windows PowerShell
.\warkam.exe serve --bind 127.0.0.1:8787 --web-dir web
```

Verify archive integrity before running:

```bash
sha256sum -c SHA256SUMS.txt
```

---

## Quick Start (Build from Source)

**Requirements:** Rust `1.88+` (`Cargo.lock` committed) and Node.js `22+` (optional, for the primary `web/` UI; legacy embedded `frontend/` serves automatically if `web/dist/` is absent).

```powershell
# 1. Build the React/TS workspace UI
cd web
npm ci
npm run build
cd ..

# 2. Inspect version, hardware telemetry, and inference engines
cargo run -p warkam-cli -- version
cargo run -p warkam-cli -- hardware
cargo run -p warkam-cli -- status

# 3. Run all 7 mandatory v0.1 end-to-end milestone scenarios
cargo run -p warkam-cli -- demo

# 4. Execute an objective through the unified kernel
cargo run -p warkam-cli -- run "Calculate 12 * (8 + 4) deterministically" --tool compute.eval_math --args-json '{"expr":"12 * (8 + 4)"}'

# 5. Verify tamper-evident SHA-256 audit ledger
cargo run -p warkam-cli -- audit

# 6. Start Axum API + React/TS workspace UI
cargo run -p warkam-cli -- serve --bind 127.0.0.1:8787
```

On Windows hosts using `stable-x86_64-pc-windows-gnu` with Android NDK installed, see [docs/development/local-dev-guide.md](docs/development/local-dev-guide.md) for `llvm-dlltool.exe` + `ld.lld` linking flags.

---

## Inference Engine Independence

WARKAM is a **model- and engine-agnostic harness**. Routing automatically chooses the best eligible engine per objective based on capability, accuracy, VRAM, latency, privacy, and cost, or lets you pin any connected engine from the **Models** panel or composer.

| Engine / Adapter | ID | Status | How to Connect |
| --- | --- | --- | --- |
| WARKAM Deterministic Local | `deterministic-local` | `tested` | Always available offline (`$0.00`, zero VRAM; never misrepresented as a neural LLM) |
| Ollama Local Server | `ollama-local` | `functional` | Auto-probes `WARKAM_OLLAMA_ENDPOINT` (default `http://127.0.0.1:11434`); optional `WARKAM_OLLAMA_MODEL` |
| OpenAI-Compatible Server (vLLM, `llama-server`, LM Studio, APIs) | `openai-compat` | `functional` | Set `WARKAM_OPENAI_COMPAT_ENDPOINT`, `WARKAM_OPENAI_COMPAT_MODEL`, optional `WARKAM_OPENAI_API_KEY` |
| PocketNPU Local Server | `pocketnpu` | `experimental` | Run `pocketnpu serve` (`WARKAM_POCKETNPU_ENDPOINT`, default `http://127.0.0.1:8080`) or set `WARKAM_POCKETNPU_BIN` + `WARKAM_POCKETNPU_MODEL` (CPU backend; NPU probe-only) |
| `llama.cpp` Native FFI | `llama-cpp-native` | `interface-only` | Use `openai-compat` against `llama-server` today; native FFI requires C/C++ toolchain |
| MLC LLM | `mlc-llm` | `interface-only` | Planned mobile/GPU compilation adapter |
| Distributed Node (UltraLink) | `distributed-node` | `interface-only` | Pending authenticated peer discovery & protocol spec |

Default `offline_only = true` permits loopback endpoints (`127.0.0.1` / `localhost`) and blocks external network egress unless explicitly enabled.

---

## Architecture Overview

- **13 acyclic Rust crates (`crates/`):** `warkam-core`, `warkam-security`, `warkam-state`, `warkam-resources`, `warkam-knowledge`, `warkam-inference`, `warkam-capabilities`, `warkam-environment`, `warkam-cognition`, `warkam-observer`, `warkam-evolution`, `warkam-kernel`, `warkam-cli`.
- **Canonical 48 subsystems & 85 logical responsibilities:** Mapped honestly in [master-85-component-matrix.md](docs/architecture/master-85-component-matrix.md) (`56 tested`, `19 experimental`, `7 interface-only`, `3 unimplemented` as of `v0.1.0`).
- **Observer-governed execution:** Every objective initializes a task-specific observer with 7 configurable grading dimensions, mandatory safety/verification hard-gate overrides, loop detection, meta-observer assurance, and SHA-256 `ProofOfCompletion`.
- **Adaptive Workspace UI (`web/`):** Clean conversational home screen (`Chat`), resizable artifact workspace (`Pro` with Monaco + Markdown + `xterm.js`), and intelligence telemetry layout (`Control`), plus 18 lazy-loaded navigation views across `dark` (Obsidian), `amoled`, `light`, and `system` themes.

## Security & Governance

- Zero `unsafe` Rust (`[workspace.lints.rust] unsafe_code = "forbid"`).
- Immutable `ProtectedPolicyKernel` rejecting autonomous modification of security, permission, verifier, audit, and evolution-governance components (case-insensitive normalized matching; HTTP `403` enforced on `/api/evolution/proposals`).
- `PermissionEngine`, `PathGuard` (traversal + symlink ancestor containment), `PromptBoundaryGuard`, `PrivilegedExecutionBroker` (unconditional unrestricted `root`/`su` ban), `EmergencyStop`, and SHA-256 hash-chained `AuditLedger`.
- No API keys, `.env`, model weights (`*.gguf`), user memory stores, patient data, or rooted-device credentials in Git.
- See [SECURITY.md](SECURITY.md) for full details.

---

## GitHub Actions Workflows

All external GitHub Actions are pinned to 40-character commit SHAs with least-privilege `permissions: contents: read` at workflow level (write access is granted only to the final release-publishing job).

| Workflow | Trigger | Purpose |
| --- | --- | --- |
| [`ci.yml`](.github/workflows/ci.yml) | PR & push (`develop`, `main`) | Rust `fmt`, `clippy -D warnings`, locked build/test + `web/` typecheck & Vite build |
| [`security.yml`](.github/workflows/security.yml) | PR, push, weekly cron | `rustsec/audit-check` + `cargo-deny` advisory/license/ban/source policy |
| [`integration.yml`](.github/workflows/integration.yml) | PR & push (`develop`, `main`) | 7-scenario vertical slice test + CLI `demo` + SHA-256 `audit` verification |
| [`desktop.yml`](.github/workflows/desktop.yml) | `main` push & manual | Ubuntu / Windows / macOS Rust tests + Tauri config JSON + `web/` build check |
| [`android.yml`](.github/workflows/android.yml) | Android/core/web PRs & manual | Cross-compiles `aarch64-linux-android` binary, builds Kotlin/Compose debug APK & uploads artifact |
| [`release.yml`](.github/workflows/release.yml) | Explicit promotion, version tags and build-only dispatch | Multi-OS CLI+Server+Web SPA packaging, `SHA256SUMS.txt`, GitHub Release publishing |
| [`observer-validation.yml`](.github/workflows/observer-validation.yml) | Observer/security PRs | Observer hard-gate, loop-detection & security tests |
| [`resource-validation.yml`](.github/workflows/resource-validation.yml) | Resource/knowledge PRs | Elastic adaptation & lossless archive integrity tests |
| [`evolution-validation.yml`](.github/workflows/evolution-validation.yml) | Evolution/policy PRs | Self-evolution governance & milestone regression tests |
| [`docs.yml`](.github/workflows/docs.yml) | Docs/workflow PRs & push | Mandatory documentation check + `scripts/validate_workflows.py` |
| [`benchmark.yml`](.github/workflows/benchmark.yml) | Manual dispatch | Placeholder gate pending reproducible CI model-weight setup |

---

## Documentation Index

| Document | Purpose |
| --- | --- |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Modular monolith design, crate DAG, and all 48 subsystems |
| [docs/architecture/master-85-component-matrix.md](docs/architecture/master-85-component-matrix.md) | Master spec coverage across all 85 logical responsibilities |
| [docs/architecture/harness-synthesis-and-roadmap.md](docs/architecture/harness-synthesis-and-roadmap.md) | 23-harness synthesis (incl. DeepSeek Harness) & capability-first 8-slice roadmap |
| [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md) | Honest maturity classification for every backend subsystem |
| [UI_IMPLEMENTATION_STATUS.md](UI_IMPLEMENTATION_STATUS.md) | Honest status matrix for all 18 UI views, desktop & mobile shells |
| [UI_DESIGN_SYSTEM.md](UI_DESIGN_SYSTEM.md) | Design tokens, themes, typography, layouts & accessibility |
| [CAPABILITY_MATRIX.md](CAPABILITY_MATRIX.md) | Tools, adapters, platforms & ecosystem interoperability matrix |
| [SECURITY.md](SECURITY.md) | Protected Policy Kernel, least privilege, broker rules & audit integrity |
| [BENCHMARKS.md](BENCHMARKS.md) | Reproducible benchmarking methodology (no fabricated numbers) |
| [ROADMAP.md](ROADMAP.md) | Progressive refinement path from `v0.1` to `v1.0` |
| [CHANGELOG.md](CHANGELOG.md) | Release and milestone history |
| [BLOCKERS.md](BLOCKERS.md) | Open technical blockers and external inputs |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Engineering standards, verification loop, ADR conventions |
| [docs/adr/](docs/adr/) | Architecture Decision Records |
| [docs/architecture/pocketnpu-audit.md](docs/architecture/pocketnpu-audit.md) | Technical compatibility audit for the optional PocketNPU adapter |
| [docs/architecture/ultralink-contract.md](docs/architecture/ultralink-contract.md) | UltraLink distributed mesh integration contract |
| [docs/development/local-dev-guide.md](docs/development/local-dev-guide.md) | Windows / WSL2 / Android development setup guide |
| [docs/development/mobile-ui-evaluation.md](docs/development/mobile-ui-evaluation.md) | Native Kotlin/Compose & SwiftUI evaluation |

## Repository Layout

```text
warkam/
├── crates/           # 13-crate acyclic pure-Rust backend + Axum HTTP API + MCP stdio
├── web/              # Primary React 18 + TS + Vite + Tailwind + Radix UI workspace
├── desktop/          # Optional Tauri 2 desktop shell scaffold (interface-only)
├── android/          # Native Kotlin/Compose app (android/app/) + WARKAM Lab PoC (android/experimental/)
├── frontend/         # Legacy zero-bundler fallback (served only when web/dist/ is absent)
├── assets/           # Original minimalist WARKAM SVG brand mark
├── scripts/          # Windows GNU ld.lld helper & GitHub workflow validator
├── adapters/ plugins/ skills/ policies/ benchmarks/ examples/
├── docs/             # ADRs, architecture audits & development guides
└── .github/          # 11 SHA-pinned workflows, CODEOWNERS, Dependabot & templates
```

## Status & License

- **Beta status** · Local-first runtime with experimental Android and portable desktop packages. See [remaining validation and platform gaps](BLOCKERS.md).
- **License:** Apache-2.0 (see `[workspace.package]` in [Cargo.toml](Cargo.toml)).
