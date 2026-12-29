//! Versioning, product identity, implementation status taxonomy, and canonical 48-subsystem registry.

use serde::{Deserialize, Serialize};

pub const PRODUCT_NAME: &str = "WARKAM";
pub const PRODUCT_SLUG: &str = "warkam";
pub const GENERATION: &str = "V1";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const TARGET_MATURE_VERSION: &str = "1.0.0";
pub const TASK_CONTRACT_SCHEMA_VERSION: u32 = 1;
pub const EVENT_SCHEMA_VERSION: u32 = 1;
pub const CAPABILITY_MANIFEST_SCHEMA_VERSION: u32 = 1;

/// Honest lifecycle maturity classification for every subsystem and capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImplementationStatus {
    Unimplemented,
    InterfaceOnly,
    Experimental,
    Functional,
    Tested,
    Validated,
}

impl std::fmt::Display for ImplementationStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unimplemented => write!(f, "unimplemented"),
            Self::InterfaceOnly => write!(f, "interface-only"),
            Self::Experimental => write!(f, "experimental"),
            Self::Functional => write!(f, "functional"),
            Self::Tested => write!(f, "tested"),
            Self::Validated => write!(f, "validated"),
        }
    }
}

/// Canonical descriptor for one of the 48 consolidated architectural subsystems.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubsystemDescriptor {
    pub index: u8,
    pub name: &'static str,
    pub crate_name: &'static str,
    pub status: ImplementationStatus,
    pub summary: &'static str,
}

/// Returns the canonical registry of all 48 WARKAM architectural subsystems.
pub fn canonical_subsystems() -> Vec<SubsystemDescriptor> {
    use ImplementationStatus::{Experimental, InterfaceOnly, Tested};
    vec![
        SubsystemDescriptor { index: 1, name: "Unified Intelligence Kernel", crate_name: "warkam-kernel", status: Tested, summary: "Central orchestration loop coordinating all subsystems under one contract" },
        SubsystemDescriptor { index: 2, name: "Universal Observer Engine", crate_name: "warkam-observer", status: Tested, summary: "Task-specific observer, hierarchical sub-observers, 7-dimension grading, loop detection, interventions" },
        SubsystemDescriptor { index: 3, name: "Meta-Control Engine", crate_name: "warkam-kernel", status: Tested, summary: "Executive control loop reconciling observer signals, budget, risk, and escalation" },
        SubsystemDescriptor { index: 4, name: "Adaptive Harness Compiler", crate_name: "warkam-kernel", status: Tested, summary: "Compiles and live-recompiles per-objective harness configurations" },
        SubsystemDescriptor { index: 5, name: "Objective and Expectation Intelligence", crate_name: "warkam-kernel", status: Tested, summary: "Extracts explicit/implicit requirements, constraints, disciplines, and acceptance criteria" },
        SubsystemDescriptor { index: 6, name: "Dynamic Agent Factory", crate_name: "warkam-cognition", status: Tested, summary: "Creates, merges, suspends, resumes, replaces, and retires dynamic agents" },
        SubsystemDescriptor { index: 7, name: "Dynamic Role Synthesis", crate_name: "warkam-cognition", status: Tested, summary: "Single, 2-in-1, N-in-1, and emergent cross-disciplinary role composition" },
        SubsystemDescriptor { index: 8, name: "Multidisciplinary Fusion", crate_name: "warkam-cognition", status: Tested, summary: "Integrates constraints, methods, and evidence across arbitrary disciplines" },
        SubsystemDescriptor { index: 9, name: "Intelligent Reasoning Router", crate_name: "warkam-cognition", status: Tested, summary: "Selects across 14 reasoning strategies using complexity, uncertainty, risk, and resources" },
        SubsystemDescriptor { index: 10, name: "Adaptive Execution Graph", crate_name: "warkam-cognition", status: Tested, summary: "DAG execution planner with dependencies, retries, and dynamic recompilation" },
        SubsystemDescriptor { index: 11, name: "Universal Model Gateway", crate_name: "warkam-inference", status: Tested, summary: "Provider-independent gateway with deterministic, Ollama, PocketNPU (HTTP/CLI), and OpenAI-compatible adapters" },
        SubsystemDescriptor { index: 12, name: "Intelligent Inference Router", crate_name: "warkam-inference", status: Tested, summary: "Multi-factor routing across accuracy, latency, memory, energy, privacy, cost, and hardware" },
        SubsystemDescriptor { index: 13, name: "Universal Capability Graph", crate_name: "warkam-capabilities", status: Tested, summary: "Typed, versioned capability manifests with dependency and provenance metadata" },
        SubsystemDescriptor { index: 14, name: "Capability Acquisition Engine", crate_name: "warkam-capabilities", status: Experimental, summary: "10-stage gap-detection, isolation test, validation, registration, and reuse lifecycle" },
        SubsystemDescriptor { index: 15, name: "Universal Tool Engine", crate_name: "warkam-capabilities", status: Tested, summary: "Sandboxed native tools for filesystem, hashing, JSON inspection, and computation" },
        SubsystemDescriptor { index: 16, name: "Programmatic Execution Engine", crate_name: "warkam-capabilities", status: Tested, summary: "Compiles deterministic tool sequences into validated pipelines to reduce inference calls" },
        SubsystemDescriptor { index: 17, name: "Context Virtualization Engine", crate_name: "warkam-knowledge", status: Tested, summary: "8-layer context hierarchy with strict budgeting, compaction, and deduplication" },
        SubsystemDescriptor { index: 18, name: "Hierarchical Memory Engine", crate_name: "warkam-knowledge", status: Tested, summary: "11 memory classes with inspection, correction, deletion, export, and retention controls" },
        SubsystemDescriptor { index: 19, name: "Knowledge Intelligence Engine", crate_name: "warkam-knowledge", status: Tested, summary: "Provenance-tracked graph/evidence store with contradiction detection and versioning" },
        SubsystemDescriptor { index: 20, name: "Resource-Adaptive Knowledge Engine", crate_name: "warkam-knowledge", status: Tested, summary: "Hot/warm/cold/distributed tiers, lossy-flagged semantic compression, paging, integrity checks" },
        SubsystemDescriptor { index: 21, name: "Dynamic Knowledge Compiler", crate_name: "warkam-knowledge", status: Tested, summary: "Compiles task-specific minimal knowledge views without loading the full store" },
        SubsystemDescriptor { index: 22, name: "Elastic Intelligence Engine", crate_name: "warkam-resources", status: Tested, summary: "Expands/contracts agents, observer depth, model tier, context, and verification by pressure" },
        SubsystemDescriptor { index: 23, name: "User Knowledge Intelligence", crate_name: "warkam-knowledge", status: Tested, summary: "Separates beliefs, assumptions, preferences, hypotheses, and verified facts" },
        SubsystemDescriptor { index: 24, name: "Creative Intelligence Engine", crate_name: "warkam-cognition", status: Experimental, summary: "Cross-domain recombination, novelty/feasibility scoring, design-space ideation" },
        SubsystemDescriptor { index: 25, name: "Scientific Research Engine", crate_name: "warkam-cognition", status: Experimental, summary: "10-stage scientific workflow enforcing epistemic separation" },
        SubsystemDescriptor { index: 26, name: "Hypothesis Generation Engine", crate_name: "warkam-cognition", status: Experimental, summary: "Competing hypotheses and falsifiable experiment specs tagged as hypothesis" },
        SubsystemDescriptor { index: 27, name: "Synthetic Cognition Engine", crate_name: "warkam-cognition", status: Experimental, summary: "Simulated thought experiments explicitly segregated from factual evidence" },
        SubsystemDescriptor { index: 28, name: "Universal Multimodal Engine", crate_name: "warkam-cognition", status: Experimental, summary: "Typed modality envelopes, pure-Rust PDF text extraction (lopdf), WAV/FLAC/MP3/OGG/MP4/WebM/image headers, and local PNG/JPEG vision (no bundled ASR/video decoder)" },
        SubsystemDescriptor { index: 29, name: "Persistent Personal Intelligence", crate_name: "warkam-cognition", status: Experimental, summary: "Persistent identity, long-term objectives, scheduled and event-driven task registry" },
        SubsystemDescriptor { index: 30, name: "Universal Environment Engine", crate_name: "warkam-environment", status: Tested, summary: "Dynamic OS/runtime discovery and preferred interaction hierarchy selection" },
        SubsystemDescriptor { index: 31, name: "Universal Device Interaction Engine", crate_name: "warkam-environment", status: Experimental, summary: "Windows/Linux/Android adapter contracts, ADB probe, verified action receipts" },
        SubsystemDescriptor { index: 32, name: "Privileged Execution Broker", crate_name: "warkam-environment", status: Tested, summary: "Strict allowlisted elevation gate; denies unrestricted root access unconditionally" },
        SubsystemDescriptor { index: 33, name: "Environment Capability Evolution", crate_name: "warkam-environment", status: InterfaceOnly, summary: "Interfaces for discovering and validating new environment adapters" },
        SubsystemDescriptor { index: 34, name: "Distributed Intelligence Engine", crate_name: "warkam-environment", status: InterfaceOnly, summary: "Device discovery, auth, workload partitioning, and UltraLink integration contract" },
        SubsystemDescriptor { index: 35, name: "Durable Execution Engine", crate_name: "warkam-state", status: Tested, summary: "Checkpoints, idempotency keys, bounded retries, cancellation, session branching, recovery" },
        SubsystemDescriptor { index: 36, name: "Transactional State Engine", crate_name: "warkam-state", status: Tested, summary: "Append-only event-sourced WAL and atomic JSON snapshots with rollback support" },
        SubsystemDescriptor { index: 37, name: "Universal Verification Engine", crate_name: "warkam-observer", status: Tested, summary: "Independent evidence checks and domain-specific verification policies" },
        SubsystemDescriptor { index: 38, name: "Proof-of-Completion Engine", crate_name: "warkam-observer", status: Tested, summary: "Cryptographic completion attestations distinguishing all 6 completion states" },
        SubsystemDescriptor { index: 39, name: "Risk and Safety Engine", crate_name: "warkam-security", status: Tested, summary: "Risk classification, domain safety escalations, emergency stop control" },
        SubsystemDescriptor { index: 40, name: "Security and Permission Engine", crate_name: "warkam-security", status: Tested, summary: "Least-privilege typed permissions, protected policy kernel, prompt-injection boundaries" },
        SubsystemDescriptor { index: 41, name: "Cognitive Budget Optimizer", crate_name: "warkam-resources", status: Tested, summary: "Marginal-value estimation, deterministic-first bias, thermal-aware scheduling" },
        SubsystemDescriptor { index: 42, name: "Hardware Resource Engine", crate_name: "warkam-resources", status: Tested, summary: "Real CPU, RAM, disk, and GPU/VRAM (nvidia-smi) telemetry plus NPU discovery probe" },
        SubsystemDescriptor { index: 43, name: "Self-Learning Engine", crate_name: "warkam-evolution", status: Tested, summary: "Persistent experience records, failure memory, validated experience reuse" },
        SubsystemDescriptor { index: 44, name: "Meta-Learning Engine", crate_name: "warkam-evolution", status: Experimental, summary: "Tracks strategy/provider effectiveness across historical task executions" },
        SubsystemDescriptor { index: 45, name: "Verified Skill Evolution", crate_name: "warkam-evolution", status: Tested, summary: "Promotes verified experiences into typed, versioned, reusable skills" },
        SubsystemDescriptor { index: 46, name: "Controlled Self-Evolution Engine", crate_name: "warkam-evolution", status: Experimental, summary: "11-stage improvement proposal lifecycle with isolated candidate checks and rollback" },
        SubsystemDescriptor { index: 47, name: "Evolution Governance Engine", crate_name: "warkam-evolution", status: Tested, summary: "Blocks autonomous modification of protected policies, permissions, and verifiers" },
        SubsystemDescriptor { index: 48, name: "Observability and Audit Engine", crate_name: "warkam-security", status: Tested, summary: "Tracing instrumentation and SHA-256 hash-chained tamper-evident audit ledger" },
    ]
}
