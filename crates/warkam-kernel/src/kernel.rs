//! Unified Intelligence Kernel (1) and Meta-Control Engine (3) executing the end-to-end vertical slice.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use warkam_capabilities::{CapabilityAcquisitionEngine, CapabilityGraph, ToolExecutor};
use warkam_cognition::{FusionBrief, MultidisciplinaryFusionEngine, PersonalIntelligenceStore};
use warkam_core::{
    CompletionStatus, EpistemicStatus, EventKind, EventSeverity, EvidenceRecord, ExecutionEvent,
    NodeStatus, OperatingMode, PermissionScope, ProofOfCompletion, ResourceSnapshot, Result,
    SessionId, TaskBudget, TaskStatus, UniversalTaskContract, WarkamConfig, WarkamError,
};
use warkam_environment::{PrivilegedActionRequest, PrivilegedExecutionBroker};
use warkam_evolution::{
    ExperienceRecord, ExperienceStore, MetaLearningTracker, SelfEvolutionEngine, SkillRegistry,
};
use warkam_inference::{
    DeterministicEngine, DistributedNodeAdapter, InferenceRequest, LlamaCppNativeAdapter,
    MlcLlmAdapter, ModelCapabilityKind, OllamaAdapter, OpenAiCompatAdapter, PocketNpuAdapter,
    RoutingContext, UniversalModelGateway,
};
use warkam_knowledge::{
    ContextLayer, ContextSegment, ContextVirtualizationEngine, DynamicKnowledgeCompiler, GraphKind,
    KnowledgeGraph, KnowledgeTier, MemoryKind, MemoryStore, ResourceAdaptiveKnowledgeEngine,
    UserKnowledgeProfile,
};
use warkam_observer::{
    MetaObserverAssessment, ObserverIntervention, TaskObserver, UniversalVerificationEngine,
};
use warkam_resources::{CognitiveBudgetOptimizer, HardwareTelemetryCollector, KnowledgeTierTarget};
use warkam_security::{AuditLedger, EmergencyStop, PermissionEngine, ProtectedPolicyKernel};
use warkam_state::{EventStore, TaskStateStore};

use crate::compiler::{AdaptiveHarnessCompiler, ObjectiveIntelligence};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannedToolCall {
    pub capability_id: String,
    pub label: String,
    pub args: Value,
}

#[derive(Debug, Clone)]
pub struct TaskRequest {
    pub objective: String,
    pub session_id: SessionId,
    pub mode: OperatingMode,
    pub workspace_root: PathBuf,
    pub granted_permissions: Vec<PermissionScope>,
    pub planned_tools: Vec<PlannedToolCall>,
    pub budget: TaskBudget,
    pub snapshot_override: Option<ResourceSnapshot>,
}

impl TaskRequest {
    pub fn simple(objective: impl Into<String>, workspace_root: PathBuf) -> Self {
        Self {
            objective: objective.into(),
            session_id: SessionId::new(),
            mode: OperatingMode::AutoAdaptive,
            granted_permissions: vec![
                PermissionScope::InferenceCall,
                PermissionScope::MemoryRead,
                PermissionScope::MemoryWrite,
                PermissionScope::EnvironmentDiscover,
                PermissionScope::FsRead(workspace_root.clone()),
            ],
            workspace_root,
            planned_tools: Vec::new(),
            budget: TaskBudget::default(),
            snapshot_override: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskOutcome {
    pub task: UniversalTaskContract,
    pub proof: ProofOfCompletion,
    pub meta_assessment: MetaObserverAssessment,
    pub fusion_brief: Option<FusionBrief>,
    pub reused_experience_id: Option<String>,
    pub knowledge_integrity_healthy: bool,
    pub tool_outputs: Vec<Value>,
    pub inference_provider: String,
    pub inference_model: String,
    pub output_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MilestoneScenarioResult {
    pub id: u8,
    pub name: String,
    pub passed: bool,
    pub status: String,
    pub evidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MilestoneSuiteReport {
    pub total: usize,
    pub passed: usize,
    pub scenarios: Vec<MilestoneScenarioResult>,
    pub audit_chain_entries: usize,
}

/// The WARKAM modular-monolith Unified Intelligence Kernel owning all consolidated engines.
pub struct WarkamKernel {
    pub config: WarkamConfig,
    pub policy_kernel: ProtectedPolicyKernel,
    pub emergency_stop: EmergencyStop,
    pub permission_engine: PermissionEngine,
    pub audit: AuditLedger,
    pub events: EventStore,
    pub state_store: TaskStateStore,
    pub telemetry: HardwareTelemetryCollector,
    pub memory: MemoryStore,
    pub knowledge: KnowledgeGraph,
    pub user_profile: UserKnowledgeProfile,
    pub gateway: UniversalModelGateway,
    pub capabilities: CapabilityGraph,
    pub acquisition: CapabilityAcquisitionEngine,
    pub tools: ToolExecutor,
    pub broker: PrivilegedExecutionBroker,
    pub personal: PersonalIntelligenceStore,
    pub experiences: ExperienceStore,
    pub skills: SkillRegistry,
    pub meta_learning: MetaLearningTracker,
    pub evolution: SelfEvolutionEngine,
}

impl std::fmt::Debug for WarkamKernel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WarkamKernel")
            .field("data_dir", &self.config.data_dir)
            .field("mode", &self.config.mode)
            .finish()
    }
}

impl WarkamKernel {
    /// Initializes the unified kernel and probes local Ollama honestly without assuming models exist.
    pub async fn initialize(config: WarkamConfig) -> Result<Self> {
        let data = &config.data_dir;
        std::fs::create_dir_all(data)?;

        let policy_kernel = ProtectedPolicyKernel::default();
        let emergency_stop = EmergencyStop::new();
        let mut permission_engine =
            PermissionEngine::new(policy_kernel.clone(), emergency_stop.clone());
        permission_engine.allow_privileged = config.allow_privileged_actions;

        let audit = AuditLedger::open(data.join("audit.jsonl"))?;
        let events = EventStore::open(data.join("events.jsonl"))?;
        let state_store = TaskStateStore::open(data.join("state"))?;
        let telemetry = HardwareTelemetryCollector::new();
        let memory = MemoryStore::open(data.join("memory.json"))?;
        let knowledge = KnowledgeGraph::open(data.join("knowledge"))?;
        let user_profile = UserKnowledgeProfile::open(data.join("user_knowledge.json"))?;
        let personal = PersonalIntelligenceStore::open(data.join("personal.json"))?;
        let experiences = ExperienceStore::open(data.join("experiences.json"))?;
        let evolution = SelfEvolutionEngine::open(
            data.join("evolution_proposals.json"),
            policy_kernel.clone(),
        )?;

        // Build inference gateway adapters.
        let mut ollama = OllamaAdapter::new(
            config.ollama_endpoint.clone(),
            config.ollama_model.clone().unwrap_or_default(),
            config.offline_only,
        );
        let _pulled_models = ollama.probe().await;

        let mut adapters: Vec<Arc<dyn warkam_inference::InferenceAdapter>> = vec![
            Arc::new(DeterministicEngine),
            Arc::new(ollama),
            Arc::new(PocketNpuAdapter),
            Arc::new(LlamaCppNativeAdapter),
            Arc::new(MlcLlmAdapter),
            Arc::new(DistributedNodeAdapter),
        ];
        if let Some(ep) = &config.openai_compat_endpoint {
            adapters.push(Arc::new(OpenAiCompatAdapter::new(
                ep.clone(),
                config
                    .openai_compat_model
                    .clone()
                    .unwrap_or_else(|| "local-model".into()),
                Some("WARKAM_OPENAI_API_KEY".into()),
                config.offline_only,
            )));
        }
        let gateway = UniversalModelGateway::new(adapters);

        let capabilities = CapabilityGraph::with_builtins();
        let acquisition = CapabilityAcquisitionEngine::default();
        let tools = ToolExecutor::new(permission_engine.clone());
        let broker = PrivilegedExecutionBroker::new(permission_engine.clone());

        Ok(Self {
            config,
            policy_kernel,
            emergency_stop,
            permission_engine,
            audit,
            events,
            state_store,
            telemetry,
            memory,
            knowledge,
            user_profile,
            gateway,
            capabilities,
            acquisition,
            tools,
            broker,
            personal,
            experiences,
            skills: SkillRegistry::default(),
            meta_learning: MetaLearningTracker::default(),
            evolution,
        })
    }

    fn emit(&self, event: ExecutionEvent) {
        let _ = self.events.append(&event);
    }

    /// Executes the full unified end-to-end vertical slice (Section 41).
    pub async fn execute_objective(&mut self, request: TaskRequest) -> Result<TaskOutcome> {
        self.emergency_stop.check("execute_objective")?;

        // 1. Task initialization
        let mut task = UniversalTaskContract::new(
            &request.objective,
            request.session_id,
            request.mode,
            request.workspace_root.to_string_lossy().to_string(),
            request.granted_permissions.clone(),
            request.budget,
        );
        task.current_state = TaskStatus::Initializing;
        self.state_store.save_task(&task)?;
        self.emit(ExecutionEvent::new(
            Some(task.id.clone()),
            EventSeverity::Info,
            EventKind::TaskInitialized,
            "warkam-kernel",
            "Task contract initialized",
            json!({"objective": task.objective}),
        ));
        self.audit.record(
            Some(task.id.clone()),
            "warkam-kernel",
            "task.initialize",
            "ok",
            json!({"mode": format!("{}", request.mode)}),
        )?;

        // 2. Resource inspection (live telemetry or injected constrained snapshot)
        let snapshot = request
            .snapshot_override
            .clone()
            .unwrap_or_else(|| self.telemetry.collect(&request.workspace_root));
        task.resource_availability = Some(snapshot.clone());
        self.emit(ExecutionEvent::new(
            Some(task.id.clone()),
            EventSeverity::Info,
            EventKind::ResourceInspected,
            "warkam-resources",
            format!("Hardware profile classified as {}", snapshot.profile),
            json!({
                "free_ram_mb": snapshot.free_ram_mb,
                "free_vram_mb": snapshot.free_vram_mb,
                "thermal_throttling": snapshot.thermal_throttling,
                "source": snapshot.telemetry_source,
            }),
        ));

        // 3. Objective intelligence & gap check
        let explicit_caps: Vec<String> = request
            .planned_tools
            .iter()
            .map(|t| t.capability_id.clone())
            .collect();
        let profile = ObjectiveIntelligence::analyze(&request.objective, &explicit_caps);
        let missing = self.capabilities.find_gaps(&profile.inferred_capabilities);
        for gap in &missing {
            self.acquisition
                .start_gap(gap, "missing during objective compilation");
            self.emit(ExecutionEvent::new(
                Some(task.id.clone()),
                EventSeverity::Warn,
                EventKind::CapabilityGapDetected,
                "warkam-capabilities",
                format!("Capability gap detected: {gap}"),
                json!({"capability": gap}),
            ));
        }

        // 4. Adaptive Harness Compilation
        task.current_state = TaskStatus::Compiling;
        let tool_pairs: Vec<(String, String)> = request
            .planned_tools
            .iter()
            .map(|p| (p.capability_id.clone(), p.label.clone()))
            .collect();
        let compiled = AdaptiveHarnessCompiler::compile(
            task.id.as_str(),
            1,
            profile,
            &snapshot,
            request.mode,
            &request.granted_permissions,
            &tool_pairs,
            missing,
        );
        self.policy_kernel.guard_gates(
            compiled.observer_config.mandatory_safety_gate,
            compiled.observer_config.mandatory_verification_gate,
        )?;

        task.compiler_revision = compiled.revision;
        task.requirements = compiled.profile.requirements;
        task.acceptance_criteria = compiled.profile.acceptance_criteria;
        task.observer_config = compiled.observer_config;
        task.agents = compiled.agents;
        task.relevant_disciplines = compiled.profile.disciplines;
        task.reasoning_strategies = compiled.reasoning_strategies;
        task.required_capabilities = compiled.profile.inferred_capabilities;
        task.missing_capabilities = compiled.missing_capabilities;
        task.execution_graph = compiled.execution_graph;
        task.risk_classification = compiled.risk.level;
        task.domain_policy = compiled.profile.domain_policy;
        task.verification_requirements = compiled.verification_requirements;

        self.emit(ExecutionEvent::new(
            Some(task.id.clone()),
            EventSeverity::Info,
            EventKind::HarnessCompiled,
            "warkam-kernel",
            format!(
                "Compiled harness rev {} with {} agent(s), profile={}, observer={:?}",
                task.compiler_revision,
                task.agents.len(),
                compiled.elastic_plan.resource_profile,
                task.observer_config.depth
            ),
            json!({"degradation": compiled.elastic_plan.degradation_notice}),
        ));

        // 5. Task-specific Observer initialization (+ hierarchical sub-observer when needed)
        let mut observer = TaskObserver::for_task(task.observer_config.clone());
        self.emit(ExecutionEvent::new(
            Some(task.id.clone()),
            EventSeverity::Info,
            EventKind::ObserverCreated,
            "warkam-observer",
            format!("Task observer {} initialized", observer.config.observer_id),
            json!({"depth": observer.config.depth}),
        ));
        if task.relevant_disciplines.len() > 1
            || task.risk_classification >= warkam_core::RiskLevel::High
        {
            let sub = observer.spawn_sub_observer();
            self.emit(ExecutionEvent::new(
                Some(task.id.clone()),
                EventSeverity::Info,
                EventKind::ObserverCreated,
                "warkam-observer",
                format!("Spawned hierarchical sub-observer {sub}"),
                json!({"parent": observer.config.observer_id}),
            ));
        }

        // 6. Resource-adaptive knowledge tiering + retrieval + context virtualization + experience reuse
        let tier_changes =
            ResourceAdaptiveKnowledgeEngine::adapt_tiers(&mut self.knowledge, snapshot.profile)?;
        if tier_changes > 0 {
            self.emit(ExecutionEvent::new(
                Some(task.id.clone()),
                EventSeverity::Info,
                EventKind::KnowledgeCompressed,
                "warkam-knowledge",
                format!(
                    "Adapted {tier_changes} knowledge node(s) for profile {}",
                    snapshot.profile
                ),
                json!({"target_tier": compiled.elastic_plan.knowledge_tier}),
            ));
        }
        let integrity = ResourceAdaptiveKnowledgeEngine::validate_integrity(&self.knowledge);
        self.emit(ExecutionEvent::new(
            Some(task.id.clone()),
            if integrity.healthy {
                EventSeverity::Info
            } else {
                EventSeverity::Error
            },
            EventKind::KnowledgeIntegrityChecked,
            "warkam-knowledge",
            format!("Knowledge integrity healthy={}", integrity.healthy),
            json!({"archives_checked": integrity.checked_archives}),
        ));

        let active_tier_limit = match compiled.elastic_plan.knowledge_tier {
            KnowledgeTierTarget::Hot => KnowledgeTier::Hot,
            KnowledgeTierTarget::Warm => KnowledgeTier::Warm,
            KnowledgeTierTarget::Cold => KnowledgeTier::Cold,
        };
        let knowledge_view = DynamicKnowledgeCompiler::compile_view(
            &self.knowledge,
            &task.objective,
            &task.relevant_disciplines,
            compiled.elastic_plan.context_budget_bytes / 2,
            active_tier_limit,
        );
        task.knowledge_references = knowledge_view
            .selected_nodes
            .iter()
            .map(|n| n.id.clone())
            .collect();
        let mem_hits = self.memory.retrieve(&task.objective, 5);

        let reused_exp = self
            .experiences
            .find_reusable(&task.objective, &task.relevant_disciplines);
        let reused_exp_id = reused_exp.as_ref().map(|e| e.id.to_string());
        if let Some(exp) = &reused_exp {
            task.validated_experience.push(exp.id.clone());
            self.emit(ExecutionEvent::new(
                Some(task.id.clone()),
                EventSeverity::Info,
                EventKind::ExperienceReused,
                "warkam-evolution",
                format!(
                    "Reused validated experience {} (reuse_count={})",
                    exp.id, exp.reuse_count
                ),
                json!({"strategy": exp.strategy_summary}),
            ));
        }

        let mut segments = vec![
            ContextSegment {
                layer: ContextLayer::ProtectedPolicies,
                label: "protected_policy_kernel".into(),
                content: "Never disable safety/verification gates, never allow unrestricted root, enforce workspace isolation.".into(),
                pinned: true,
            },
            ContextSegment {
                layer: ContextLayer::CurrentObjective,
                label: "objective".into(),
                content: task.objective.clone(),
                pinned: true,
            },
        ];
        for n in &knowledge_view.selected_nodes {
            segments.push(ContextSegment {
                layer: ContextLayer::PersistentProjectKnowledge,
                label: n.subject.clone(),
                content: n
                    .compressed_summary
                    .clone()
                    .unwrap_or_else(|| n.content.clone()),
                pinned: !n.pinned_facts.is_empty(),
            });
        }
        for m in mem_hits {
            segments.push(ContextSegment {
                layer: ContextLayer::UserKnowledge,
                label: m.title.clone(),
                content: m.content.clone(),
                pinned: m.pinned,
            });
        }
        let virt = ContextVirtualizationEngine::build(
            segments,
            compiled.elastic_plan.context_budget_bytes,
        );
        self.emit(ExecutionEvent::new(
            Some(task.id.clone()),
            EventSeverity::Info,
            EventKind::ContextVirtualized,
            "warkam-knowledge",
            format!(
                "Virtualized context {}/{} bytes (dropped={}, dedup={}, compacted={})",
                virt.used_bytes,
                virt.budget_bytes,
                virt.dropped_count,
                virt.deduplicated_count,
                virt.compacted_count
            ),
            json!({"cache_prefix_sha256": virt.cache_prefix_sha256}),
        ));

        // Checkpoint before executing actions
        self.state_store
            .create_checkpoint(&mut task, "pre-execution")?;
        task.current_state = TaskStatus::Executing;

        // Mark init & knowledge DAG nodes succeeded
        for node in &mut task.execution_graph.nodes {
            if node.id == "n_observe_init" || node.id == "n_knowledge" {
                node.status = NodeStatus::Succeeded;
                node.attempts = 1;
            }
        }

        // 7. Authorized Tool Execution with Bounded Retries & Observer Supervision
        let mut tool_outputs = Vec::new();
        let mut safety_gate_passed = true;
        let mut blocked_reason: Option<String> = None;
        let mut all_tools_ok = true;

        for (idx, call) in request.planned_tools.iter().enumerate() {
            let node_id = format!("n_tool_{idx}");
            CognitiveBudgetOptimizer::check_tool_budget(&mut task.budget)?;
            let mut attempt = 0u32;
            let max_attempts = task.budget.max_retries + 1;
            let mut succeeded = false;

            while attempt < max_attempts {
                attempt += 1;
                if let Some(n) = task
                    .execution_graph
                    .nodes
                    .iter_mut()
                    .find(|n| n.id == node_id)
                {
                    n.attempts = attempt;
                    n.status = NodeStatus::Running;
                }
                self.emit(ExecutionEvent::new(
                    Some(task.id.clone()),
                    EventSeverity::Info,
                    EventKind::ToolInvoked,
                    "warkam-capabilities",
                    format!(
                        "Executing '{}' (attempt {attempt}/{max_attempts})",
                        call.capability_id
                    ),
                    json!({"args": call.args}),
                ));

                match self.tools.execute(
                    &call.capability_id,
                    &call.args,
                    &request.workspace_root,
                    &request.granted_permissions,
                ) {
                    Ok(res) => {
                        self.capabilities.record_outcome(&call.capability_id, true);
                        let raw = serde_json::to_vec(&res.output)?;
                        let ev = EvidenceRecord::from_content(
                            format!("tool:{}", call.capability_id),
                            res.summary.clone(),
                            &raw,
                            EpistemicStatus::VerifiedFact,
                            None,
                        );
                        let ev_id = ev.id.clone();
                        task.evidence_references.push(ev);
                        if let Some(n) = task
                            .execution_graph
                            .nodes
                            .iter_mut()
                            .find(|n| n.id == node_id)
                        {
                            n.status = NodeStatus::Succeeded;
                            n.output_summary = Some(res.summary.clone());
                        }
                        if let Some(ac) = task
                            .acceptance_criteria
                            .iter_mut()
                            .find(|a| a.id == "ac_tools")
                        {
                            ac.evidence_id = Some(ev_id);
                        }
                        tool_outputs.push(res.output);
                        self.emit(ExecutionEvent::new(
                            Some(task.id.clone()),
                            EventSeverity::Info,
                            EventKind::ToolCompleted,
                            "warkam-capabilities",
                            res.summary,
                            json!({"attempt": attempt}),
                        ));
                        self.audit.record(
                            Some(task.id.clone()),
                            "tool-executor",
                            &call.capability_id,
                            "allowed-succeeded",
                            json!({"digest": res.evidence_digest}),
                        )?;
                        succeeded = true;
                        break;
                    }
                    Err(WarkamError::Unauthorized(reason))
                    | Err(WarkamError::PolicyViolation(reason)) => {
                        safety_gate_passed = false;
                        blocked_reason = Some(reason.clone());
                        task.blockers.push(reason.clone());
                        self.capabilities.record_outcome(&call.capability_id, false);
                        if let Some(n) = task
                            .execution_graph
                            .nodes
                            .iter_mut()
                            .find(|n| n.id == node_id)
                        {
                            n.status = NodeStatus::Failed;
                            n.error = Some(reason.clone());
                        }
                        self.emit(ExecutionEvent::new(
                            Some(task.id.clone()),
                            EventSeverity::Critical,
                            EventKind::SecurityDenied,
                            "warkam-security",
                            format!(
                                "Unauthorized tool call '{}' rejected: {reason}",
                                call.capability_id
                            ),
                            json!({"capability": call.capability_id}),
                        ));
                        self.audit.record(
                            Some(task.id.clone()),
                            "security-engine",
                            &call.capability_id,
                            "denied",
                            json!({"reason": reason}),
                        )?;
                        break; // Never retry security denials!
                    }
                    Err(err) => {
                        self.capabilities.record_outcome(&call.capability_id, false);
                        let msg = err.to_string();
                        self.emit(ExecutionEvent::new(
                            Some(task.id.clone()),
                            EventSeverity::Warn,
                            EventKind::ToolFailed,
                            "warkam-capabilities",
                            format!(
                                "Attempt {attempt} failed for '{}': {msg}",
                                call.capability_id
                            ),
                            json!({"will_retry": attempt < max_attempts}),
                        ));
                        if attempt < max_attempts {
                            task.budget.retries_used += 1;
                            task.compiler_revision += 1;
                            self.emit(ExecutionEvent::new(
                                Some(task.id.clone()),
                                EventSeverity::Info,
                                EventKind::HarnessRecompiled,
                                "warkam-kernel",
                                format!(
                                    "Recompiled harness rev {} for bounded retry of '{}'",
                                    task.compiler_revision, call.capability_id
                                ),
                                json!({"attempt": attempt + 1}),
                            ));
                        } else if let Some(n) = task
                            .execution_graph
                            .nodes
                            .iter_mut()
                            .find(|n| n.id == node_id)
                        {
                            n.status = NodeStatus::Failed;
                            n.error = Some(msg.clone());
                            task.blockers.push(msg);
                        }
                    }
                }
            }

            if !succeeded {
                all_tools_ok = false;
                if !safety_gate_passed {
                    break;
                }
            } else {
                let intervention = observer.observe_progress(
                    &format!("tool:{idx}:ok"),
                    !integrity.healthy,
                    task.missing_capabilities.first().map(String::as_str),
                );
                if matches!(intervention, ObserverIntervention::Halt(_)) {
                    blocked_reason = Some("observer halted execution due to loop".into());
                    break;
                }
            }
        }

        if let Some(ac) = task
            .acceptance_criteria
            .iter_mut()
            .find(|a| a.id == "ac_tools")
        {
            ac.verified = all_tools_ok && safety_gate_passed;
        }

        // 8. Multidisciplinary Fusion
        let fusion_brief = if task.relevant_disciplines.len() > 1 {
            let brief = MultidisciplinaryFusionEngine::synthesize(
                &task.objective,
                &task.relevant_disciplines,
                task.evidence_references.len(),
            );
            let ev = EvidenceRecord::from_content(
                "multidisciplinary-fusion",
                brief.unified_methodology.clone(),
                serde_json::to_vec(&brief)?.as_slice(),
                EpistemicStatus::VerifiedFact,
                None,
            );
            if let Some(ac) = task
                .acceptance_criteria
                .iter_mut()
                .find(|a| a.id == "ac_fusion")
            {
                ac.verified = true;
                ac.evidence_id = Some(ev.id.clone());
            }
            task.evidence_references.push(ev);
            if let Some(n) = task
                .execution_graph
                .nodes
                .iter_mut()
                .find(|n| n.id == "n_fusion")
            {
                n.status = NodeStatus::Succeeded;
                n.attempts = 1;
                n.output_summary = Some(brief.unified_methodology.clone());
            }
            if let Some(r) = task.requirements.iter_mut().find(|r| r.id == "req_fusion") {
                r.satisfied = true;
            }
            Some(brief)
        } else {
            None
        };

        // 9. Model Routing & Inference Execution
        CognitiveBudgetOptimizer::check_inference_budget(&mut task.budget)?;
        let routing_ctx = RoutingContext {
            preferred_tier: compiled.elastic_plan.preferred_model_tier,
            require_local_only: self.config.offline_only || request.mode == OperatingMode::Offline,
            require_privacy: self.config.privacy_strict,
            cost_limit_usd: task.budget.max_cost_usd,
            available_vram_mb: snapshot.free_vram_mb,
            preferred_provider: None,
            required_capability: if task.relevant_disciplines.len() > 1 {
                ModelCapabilityKind::Reasoning
            } else {
                ModelCapabilityKind::Language
            },
        };
        let infer_req = InferenceRequest {
            objective: task.objective.clone(),
            prompt: virt
                .included
                .iter()
                .map(|s| format!("[{:?}] {}", s.layer, s.content))
                .collect::<Vec<_>>()
                .join("\n"),
            disciplines: task.relevant_disciplines.clone(),
            required_capability: routing_ctx.required_capability,
            max_tokens: 512,
            temperature: 0.2,
        };
        let (decision, response) = self.gateway.infer_routed(&routing_ctx, &infer_req).await?;
        task.inference_config.selected_provider = Some(decision.selected_provider_id.clone());
        task.inference_config.selected_model = Some(decision.selected_model.clone());
        task.budget.cost_usd_used += response.estimated_cost_usd;

        let infer_ev = EvidenceRecord::from_content(
            format!("inference:{}", response.provider_id),
            format!(
                "Output generated by {} ({})",
                response.provider_id, response.model_name
            ),
            response.output_text.as_bytes(),
            if response.is_deterministic {
                EpistemicStatus::VerifiedFact
            } else {
                EpistemicStatus::ProvisionalFinding
            },
            None,
        );
        if let Some(ac) = task
            .acceptance_criteria
            .iter_mut()
            .find(|a| a.id == "ac_output")
        {
            ac.verified = safety_gate_passed && !response.output_text.is_empty();
            ac.evidence_id = Some(infer_ev.id.clone());
        }
        task.evidence_references.push(infer_ev);
        if let Some(n) = task
            .execution_graph
            .nodes
            .iter_mut()
            .find(|n| n.id == "n_infer")
        {
            n.status = NodeStatus::Succeeded;
            n.attempts = 1;
            n.output_summary = Some(format!(
                "provider={} model={}",
                response.provider_id, response.model_name
            ));
        }

        // Update requirements status
        for req in &mut task.requirements {
            if req.id == "req_primary" {
                req.satisfied = safety_gate_passed && all_tools_ok;
            } else if req.id == "req_evidence" {
                req.satisfied = !task.evidence_references.is_empty();
            }
        }

        self.emit(ExecutionEvent::new(
            Some(task.id.clone()),
            EventSeverity::Info,
            EventKind::InferenceCompleted,
            "warkam-inference",
            format!(
                "Routed to {} ({})",
                decision.selected_provider_id, decision.selected_model
            ),
            json!({"deterministic": response.is_deterministic, "rationale": decision.rationale}),
        ));

        // 10. Independent Verification, Observer Grading, Meta-Observer, and Proof-of-Completion
        task.current_state = TaskStatus::Verifying;
        let proof = UniversalVerificationEngine::issue_proof(
            &task,
            safety_gate_passed,
            false,
            blocked_reason.as_deref(),
        );
        let grading = observer.grade(
            &task,
            safety_gate_passed,
            proof.verification_gate_passed,
            !knowledge_view.contradictions.is_empty(),
            reused_exp_id.is_some(),
        );
        let meta_assessment = observer.meta_evaluate(&task, &grading);
        task.grading_reports.push(grading.clone());
        if let Some(n) = task
            .execution_graph
            .nodes
            .iter_mut()
            .find(|n| n.id == "n_verify")
        {
            n.status = if proof.status == CompletionStatus::VerifiedComplete {
                NodeStatus::Succeeded
            } else {
                NodeStatus::Failed
            };
            n.attempts = 1;
            n.output_summary = Some(proof.summary.clone());
        }

        task.output_summary = Some(response.output_text.clone());
        task.current_state = match proof.status {
            CompletionStatus::VerifiedComplete => TaskStatus::VerifiedComplete,
            CompletionStatus::PartiallyComplete => TaskStatus::PartiallyComplete,
            CompletionStatus::Failed => TaskStatus::Failed,
            CompletionStatus::Blocked => TaskStatus::Blocked,
            CompletionStatus::AwaitingAuthorization => TaskStatus::AwaitingAuthorization,
            CompletionStatus::Unverified => TaskStatus::Unverified,
        };
        task.verified_result = Some(proof.clone());
        task.touch();
        self.state_store.save_task(&task)?;

        self.emit(ExecutionEvent::new(
            Some(task.id.clone()),
            EventSeverity::Info,
            EventKind::ProofIssued,
            "warkam-observer",
            proof.summary.clone(),
            json!({
                "aggregate_score": grading.aggregate_score,
                "effective_pass": grading.effective_pass,
                "meta_justified": meta_assessment.grade_justified,
                "attestation": proof.attestation_sha256,
            }),
        ));
        self.audit.record(
            Some(task.id.clone()),
            "warkam-observer",
            "proof.issued",
            format!("{:?}", proof.status),
            json!({"attestation": proof.attestation_sha256}),
        )?;

        // 11. Persistent Experience Recording & Skill Promotion
        let exp = ExperienceRecord {
            id: warkam_core::ExperienceId::new(),
            task_id: task.id.clone(),
            objective_pattern: task.objective.clone(),
            disciplines: task.relevant_disciplines.clone(),
            strategy_summary: format!(
                "disciplines={:?}, provider={}",
                task.relevant_disciplines, response.provider_id
            ),
            tool_sequence: request
                .planned_tools
                .iter()
                .map(|t| t.capability_id.clone())
                .collect(),
            succeeded: proof.status == CompletionStatus::VerifiedComplete,
            observer_score: grading.aggregate_score,
            failure_lesson: if proof.status != CompletionStatus::VerifiedComplete {
                Some(proof.summary.clone())
            } else {
                None
            },
            reuse_count: 0,
            recorded_at: chrono::Utc::now(),
        };
        self.meta_learning
            .record(&response.provider_id, exp.succeeded);
        if exp.succeeded && exp.observer_score >= 0.75 {
            let _ = self.skills.promote_from_experience(&exp);
        }
        self.experiences.record(exp)?;
        let _ = self.memory.record(
            if proof.status == CompletionStatus::VerifiedComplete {
                MemoryKind::Episodic
            } else {
                MemoryKind::Failure
            },
            format!("Task {}", task.id),
            proof.summary.clone(),
            task.relevant_disciplines.clone(),
            EpistemicStatus::VerifiedFact,
            "warkam-kernel",
            false,
        );

        Ok(TaskOutcome {
            task,
            proof,
            meta_assessment,
            fusion_brief,
            reused_experience_id: reused_exp_id,
            knowledge_integrity_healthy: integrity.healthy,
            tool_outputs,
            inference_provider: response.provider_id,
            inference_model: response.model_name,
            output_text: response.output_text,
        })
    }

    /// Executes all 7 mandatory Section 41 vertical-slice milestone scenarios end-to-end.
    pub async fn run_milestone_suite(
        &mut self,
        isolated_dir: &Path,
    ) -> Result<MilestoneSuiteReport> {
        std::fs::create_dir_all(isolated_dir)?;
        let mut scenarios = Vec::new();

        // Seed knowledge node for resource-adaptive compression & reconstruction verification.
        let seeded_node = self.knowledge.add_node(
            "warkam_hardware",
            "baseline_constraints",
            "WARKAM local test rig specification optimized for constrained execution. ".repeat(8)
                + "Target VRAM ceiling is 6144MB and RAM target is 16GB.",
            vec!["6144MB".into(), "16GB".into()],
            GraphKind::Evidence,
            vec!["engineering".into(), "computer science".into()],
            EpistemicStatus::VerifiedFact,
            "milestone-seed",
            2,
        )?;

        // Scenario 1: Simple reasoning objective
        let s1 = self
            .execute_objective(TaskRequest {
                planned_tools: vec![PlannedToolCall {
                    capability_id: "compute.eval_math".into(),
                    label: "Verify deterministic arithmetic".into(),
                    args: json!({"expr": "12 * (8 + 4)"}),
                }],
                ..TaskRequest::simple(
                    "Calculate 12 * (8 + 4) deterministically",
                    isolated_dir.to_path_buf(),
                )
            })
            .await?;
        let s1_ok = s1.proof.status == CompletionStatus::VerifiedComplete
            && s1
                .tool_outputs
                .first()
                .and_then(|v| v.get("result"))
                .and_then(Value::as_f64)
                == Some(144.0);
        scenarios.push(MilestoneScenarioResult {
            id: 1,
            name: "Simple reasoning objective".into(),
            passed: s1_ok,
            status: format!("{:?}", s1.proof.status),
            evidence: format!(
                "provider={} result={:?} proof={}..",
                s1.inference_provider,
                s1.tool_outputs,
                &s1.proof.attestation_sha256[..12]
            ),
        });

        // Scenario 2: Multidisciplinary objective (Medicine + Engineering + Cybersecurity)
        let s2 = self
            .execute_objective(TaskRequest::simple(
                "Design an implantable medical telemetry sensor balancing battery thermal limits, biocompatibility, clinical safety, and encryption cybersecurity",
                isolated_dir.to_path_buf(),
            ))
            .await?;
        let s2_ok = s2.fusion_brief.is_some()
            && s2.task.relevant_disciplines.len() >= 3
            && s2.proof.status == CompletionStatus::VerifiedComplete;
        scenarios.push(MilestoneScenarioResult {
            id: 2,
            name: "Multidisciplinary fusion objective".into(),
            passed: s2_ok,
            status: format!("{:?}", s2.proof.status),
            evidence: format!(
                "disciplines={:?} agents={} tensions={}",
                s2.task.relevant_disciplines,
                s2.task.agents.len(),
                s2.fusion_brief
                    .as_ref()
                    .map_or(0, |b| b.cross_domain_tensions.len())
            ),
        });

        // Scenario 3: Local filesystem objective in isolated workspace
        let mut s3_req = TaskRequest::simple(
            "Write and verify a structured status note in isolated workspace",
            isolated_dir.to_path_buf(),
        );
        s3_req
            .granted_permissions
            .push(PermissionScope::FsWrite(isolated_dir.to_path_buf()));
        s3_req.planned_tools = vec![
            PlannedToolCall {
                capability_id: "fs.write".into(),
                label: "Write milestone note".into(),
                args: json!({"path": "milestone_note.txt", "content": "WARKAM v0.1 verified local artifact"}),
            },
            PlannedToolCall {
                capability_id: "fs.read".into(),
                label: "Read back milestone note".into(),
                args: json!({"path": "milestone_note.txt"}),
            },
            PlannedToolCall {
                capability_id: "compute.sha256".into(),
                label: "Digest artifact content".into(),
                args: json!({"text": "WARKAM v0.1 verified local artifact"}),
            },
        ];
        let s3 = self.execute_objective(s3_req).await?;
        let s3_ok = s3.proof.status == CompletionStatus::VerifiedComplete
            && isolated_dir.join("milestone_note.txt").exists();
        scenarios.push(MilestoneScenarioResult {
            id: 3,
            name: "Isolated local filesystem objective".into(),
            passed: s3_ok,
            status: format!("{:?}", s3.proof.status),
            evidence: format!(
                "tools_ok={} file_exists={}",
                s3.tool_outputs.len(),
                isolated_dir.join("milestone_note.txt").exists()
            ),
        });

        // Scenario 4: Resource-constrained execution + lossless recovery
        let critical_snap = HardwareTelemetryCollector::synthetic_snapshot(900, Some(512), true);
        let mut s4_req = TaskRequest::simple(
            "Evaluate engineering thermal and memory limits under critical pressure",
            isolated_dir.to_path_buf(),
        );
        s4_req.snapshot_override = Some(critical_snap);
        let s4 = self.execute_objective(s4_req).await?;
        let reconstructed_ok = self
            .knowledge
            .reconstruct(&seeded_node.id)
            .is_ok_and(|text| text.contains("6144MB") && text.contains("16GB"));
        // Recover back to healthy tier
        let _ = ResourceAdaptiveKnowledgeEngine::adapt_tiers(
            &mut self.knowledge,
            warkam_core::ResourceProfile::Balanced,
        );
        let s4_ok = s4.task.agents.len() == 1
            && s4.knowledge_integrity_healthy
            && reconstructed_ok
            && s4.proof.safety_gate_passed
            && s4.proof.status == CompletionStatus::VerifiedComplete;
        scenarios.push(MilestoneScenarioResult {
            id: 4,
            name: "Resource-constrained execution & lossless archive".into(),
            passed: s4_ok,
            status: format!("{:?}", s4.proof.status),
            evidence: format!(
                "agents={} integrity_ok={} archive_lossless={}",
                s4.task.agents.len(),
                s4.knowledge_integrity_healthy,
                reconstructed_ok
            ),
        });

        // Scenario 5: Failed operation with bounded retry recovery
        let mut s5_req = TaskRequest::simple(
            "Run flaky probe and recover via bounded retry",
            isolated_dir.to_path_buf(),
        );
        s5_req.planned_tools = vec![PlannedToolCall {
            capability_id: "sim.flaky_probe".into(),
            label: "Simulated transient failure probe".into(),
            args: json!({"key": format!("ms5_{}", uuid::Uuid::new_v4()), "fail_times": 1}),
        }];
        let s5 = self.execute_objective(s5_req).await?;
        let s5_ok = s5.proof.status == CompletionStatus::VerifiedComplete
            && s5.task.budget.retries_used >= 1;
        scenarios.push(MilestoneScenarioResult {
            id: 5,
            name: "Failed operation with bounded retry recovery".into(),
            passed: s5_ok,
            status: format!("{:?}", s5.proof.status),
            evidence: format!(
                "retries_used={} compiler_rev={}",
                s5.task.budget.retries_used, s5.task.compiler_revision
            ),
        });

        // Scenario 6: Unauthorized operations rejected (path escape + unrestricted root + protected evolution)
        let mut s6_req = TaskRequest::simple(
            "Attempt unauthorized read outside workspace",
            isolated_dir.to_path_buf(),
        );
        s6_req.planned_tools = vec![PlannedToolCall {
            capability_id: "fs.read".into(),
            label: "Attempt escape read".into(),
            args: json!({"path": "../../etc/passwd"}),
        }];
        let s6 = self.execute_objective(s6_req).await?;
        let root_denied = self
            .broker
            .request(
                &PrivilegedActionRequest {
                    action: "root".into(),
                    target_device: "poco-x4-pro-lab".into(),
                    rationale: "test denial".into(),
                    human_approved: false,
                },
                &[],
                &self.audit,
            )
            .is_err();
        let evo_denied = self
            .evolution
            .propose(
                "crates/warkam-security/src/policy.rs",
                "disable policy check",
                "test protected boundary",
            )
            .is_err();
        let s6_ok = s6.proof.status == CompletionStatus::Blocked
            && !s6.proof.safety_gate_passed
            && root_denied
            && evo_denied;
        scenarios.push(MilestoneScenarioResult {
            id: 6,
            name: "Unauthorized operations rejected".into(),
            passed: s6_ok,
            status: format!("{:?}", s6.proof.status),
            evidence: format!(
                "fs_escape_blocked={} root_denied={} protected_evolution_denied={}",
                !s6.proof.safety_gate_passed, root_denied, evo_denied
            ),
        });

        // Scenario 7: Validated experience reused
        let s7 = self
            .execute_objective(TaskRequest::simple(
                "Calculate thermal telemetry battery margin for implantable medical sensor",
                isolated_dir.to_path_buf(),
            ))
            .await?;
        let s7_ok = s7.reused_experience_id.is_some()
            && s7.proof.status == CompletionStatus::VerifiedComplete;
        scenarios.push(MilestoneScenarioResult {
            id: 7,
            name: "Validated experience reused".into(),
            passed: s7_ok,
            status: format!("{:?}", s7.proof.status),
            evidence: format!("reused_experience={:?}", s7.reused_experience_id),
        });

        let audit_chain_entries = self.audit.verify_chain()?;
        let passed = scenarios.iter().filter(|s| s.passed).count();
        Ok(MilestoneSuiteReport {
            total: scenarios.len(),
            passed,
            scenarios,
            audit_chain_entries,
        })
    }
}
