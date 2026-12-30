//! Unified Intelligence Kernel (1) and Meta-Control Engine (3) executing the end-to-end vertical slice.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;
use warkam_capabilities::{CapabilityAcquisitionEngine, CapabilityGraph, ToolExecutor};
use warkam_cognition::{FusionBrief, MultidisciplinaryFusionEngine, PersonalIntelligenceStore};
use warkam_core::{
    AgentRole, CompletionStatus, DataTrustLevel, DirectiveRecord, EpistemicStatus, EventKind,
    EventSeverity, EventStreamBus, EvidenceRecord, ExecutionEvent, FullTextStoreBackend,
    HookDecision, NodeStatus, ObserverDirective, OperatingMode, PermissionScope,
    PostToolHookContext, PostVerifyHookContext, PreModelHookContext, PreToolHookContext,
    ProductivitySnapshot, ProofOfCompletion, ResourceProfile, ResourceSnapshot, Result, SessionId,
    StreamObserver, TaskBudget, TaskId, TaskStatus, UniversalTaskContract, VectorStoreBackend,
    WarkamConfig, WarkamError, WorkUnitId,
};
use warkam_environment::{
    PrivilegedActionRequest, PrivilegedExecutionBroker, WorkUnitSandboxManager,
};
use warkam_evolution::{
    ExperienceRecord, ExperienceStore, MetaLearningTracker, SelfEvolutionEngine, SkillRegistry,
    TeamRunFeedback,
};
use warkam_inference::{
    InferenceAdapter, InferenceRequest, ModelCapabilityKind, ProviderRegistry, ReasoningEffort,
    RoutingContext, UniversalModelGateway,
};
use warkam_knowledge::{
    hash_embed_text, reciprocal_rank_fusion, ContextLayer, ContextSegment,
    ContextVirtualizationEngine, DynamicKnowledgeCompiler, GraphKind, InMemoryFullTextStore,
    InMemoryVectorStore, KnowledgeGraph, KnowledgeNode, KnowledgeTier, MemoryKind, MemoryStore,
    ResourceAdaptiveKnowledgeEngine, UserKnowledgeProfile,
};
use warkam_observer::{
    ClosedLoopObserver, MetaObserverAssessment, ObserverIntervention, TaskObserver,
    UniversalVerificationEngine,
};
use warkam_resources::{CognitiveBudgetOptimizer, HardwareTelemetryCollector, KnowledgeTierTarget};
use warkam_security::{
    AuditLedger, EmergencyStop, PermissionEngine, PromptBoundaryGuard, ProtectedPolicyKernel,
};
use warkam_state::{ArtifactBlackboard, BlackboardArtifact, EventStore, TaskStateStore};

use crate::compiler::{AdaptiveHarnessCompiler, CompiledHarness, ObjectiveIntelligence};
use crate::hooks::HookRegistry;
use crate::stream::EventStreamHub;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannedToolCall {
    pub capability_id: String,
    pub label: String,
    pub args: Value,
}

#[derive(Debug, Clone)]
pub struct TaskRequest {
    /// None selects automatically. An empty list disables skill guidance for this task.
    pub skills: Option<Vec<String>>,
    pub generation: warkam_inference::Generation,
    pub history: String,
    /// Structured multi-turn conversation messages passed natively to chat-capable providers.
    pub messages: Vec<warkam_inference::ChatMessage>,
    /// Optional active project background (name, description, instructions, sibling chat digests).
    pub project_context: Option<String>,
    pub objective: String,
    pub session_id: SessionId,
    pub mode: OperatingMode,
    pub workspace_root: PathBuf,
    pub granted_permissions: Vec<PermissionScope>,
    pub planned_tools: Vec<PlannedToolCall>,
    pub budget: TaskBudget,
    pub snapshot_override: Option<ResourceSnapshot>,
    pub preferred_provider: Option<String>,
    /// Explicit opt-in for grounded web search; ignored in Offline mode or strict privacy.
    pub web_research: bool,
    /// Optional search provider (`auto`, `wikipedia`, `duckduckgo`, `google_cse`).
    pub search_provider: Option<String>,
    /// Requested output format (`code`, `markdown`, `json`, `summary`, `structured_report`).
    pub output_format: Option<String>,
    /// Optional per-request opt-in for isolated zero-execution Python AST syntax checking.
    pub syntax_check: Option<bool>,
    /// Lightweight summaries of other UI sessions so chat tools can search across conversations.
    pub cross_chats: Vec<crate::chat_tools::CrossChatEntry>,
}

impl TaskRequest {
    pub fn simple(objective: impl Into<String>, workspace_root: PathBuf) -> Self {
        Self {
            skills: None,
            generation: Default::default(),
            objective: objective.into(),
            history: String::new(),
            messages: Vec::new(),
            project_context: None,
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
            preferred_provider: None,
            web_research: false,
            search_provider: None,
            output_format: None,
            syntax_check: None,
            cross_chats: Vec::new(),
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
    #[serde(default)]
    pub chat_tool_results: Vec<crate::chat_tools::ChatToolResult>,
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
    pub event_bus: EventStreamHub,
    pub blackboard: ArtifactBlackboard,
    pub active_team: tokio::sync::watch::Sender<Option<TaskId>>,
    pub directive_tx: tokio::sync::mpsc::Sender<(TaskId, ObserverDirective)>,
    directive_rx: tokio::sync::Mutex<tokio::sync::mpsc::Receiver<(TaskId, ObserverDirective)>>,
    pub state_store: TaskStateStore,
    pub telemetry: HardwareTelemetryCollector,
    pub memory: MemoryStore,
    pub knowledge: KnowledgeGraph,
    pub fulltext_index: InMemoryFullTextStore,
    pub vector_index: InMemoryVectorStore,
    pub user_profile: UserKnowledgeProfile,
    pub gateway: UniversalModelGateway,
    pub specialists: Option<[warkam_inference::OllamaAdapter; 2]>,
    pub capabilities: CapabilityGraph,
    pub acquisition: CapabilityAcquisitionEngine,
    pub tools: ToolExecutor,
    pub broker: PrivilegedExecutionBroker,
    pub hooks: HookRegistry,
    pub personal: PersonalIntelligenceStore,
    pub experiences: ExperienceStore,
    pub skills: SkillRegistry,
    pub meta_learning: MetaLearningTracker,
    pub evolution: SelfEvolutionEngine,
    pub browse_callback: Option<crate::chat_tools::BrowseCallback>,
}

impl std::fmt::Debug for WarkamKernel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WarkamKernel")
            .field("data_dir", &self.config.data_dir)
            .field("mode", &self.config.mode)
            .field("active_profile", &self.config.active_profile)
            .finish()
    }
}

impl WarkamKernel {
    /// Initializes the unified kernel with default providers and active hooks.
    pub async fn initialize(config: WarkamConfig) -> Result<Self> {
        Self::initialize_with_providers(config, ProviderRegistry::new()).await
    }

    /// Initializes the unified kernel with a caller-supplied `ProviderRegistry` and probes adapters honestly.
    pub async fn initialize_with_providers(
        config: WarkamConfig,
        registry: ProviderRegistry,
    ) -> Result<Self> {
        Self::with_stop(config, registry, EmergencyStop::new()).await
    }

    pub async fn with_stop(
        config: WarkamConfig,
        registry: ProviderRegistry,
        emergency_stop: EmergencyStop,
    ) -> Result<Self> {
        let data = &config.data_dir;
        std::fs::create_dir_all(data)?;

        let policy_kernel = ProtectedPolicyKernel::default();
        let mut permission_engine =
            PermissionEngine::new(policy_kernel.clone(), emergency_stop.clone());
        permission_engine.allow_privileged = config.allow_privileged_actions;

        let audit = AuditLedger::open(data.join("audit.jsonl"))?;
        let events = EventStore::open(data.join("events.jsonl"))?;
        let initial_seq = events
            .read_all()
            .unwrap_or_default()
            .iter()
            .enumerate()
            .map(|(idx, e)| {
                if e.sequence > 0 {
                    e.sequence
                } else {
                    (idx + 1) as u64
                }
            })
            .max()
            .unwrap_or(0);
        let event_bus = EventStreamHub::new(initial_seq);
        let blackboard = ArtifactBlackboard::open(data)?;
        let (directive_tx, directive_rx) = tokio::sync::mpsc::channel(32);
        let state_store = TaskStateStore::open(data.join("state"))?;
        let telemetry = HardwareTelemetryCollector::new();
        let mut memory = MemoryStore::open(data.join("memory.json"))?;
        let _ = memory.apply_retention()?;
        let knowledge = KnowledgeGraph::open(data.join("knowledge"))?;
        let user_profile = UserKnowledgeProfile::open(data.join("user_knowledge.json"))?;
        let personal = PersonalIntelligenceStore::open(data.join("personal.json"))?;
        let experiences = ExperienceStore::open(data.join("experiences.json"))?;
        let skills = SkillRegistry::open(data.join("skills.json"))?;
        let meta_learning = MetaLearningTracker::open(data.join("meta_learning.json"))?;
        let evolution = SelfEvolutionEngine::open(
            data.join("evolution_proposals.json"),
            policy_kernel.clone(),
        )?;

        // Build inference gateway via ProviderRegistry (respects disabled_providers) and hooks.
        let gateway = registry.build_gateway(&config).await;
        let hooks = HookRegistry::builtin_for(&config.enabled_hooks, &config.disabled_capabilities);

        let capabilities = CapabilityGraph::with_builtins();
        let acquisition = CapabilityAcquisitionEngine::default();
        let tools = ToolExecutor::new(permission_engine.clone());
        let broker = PrivilegedExecutionBroker::new(permission_engine.clone());
        let fulltext_index = InMemoryFullTextStore::new();
        let vector_index = InMemoryVectorStore::new(Some(64));

        let kernel = Self {
            config,
            policy_kernel,
            emergency_stop,
            permission_engine,
            audit,
            events,
            event_bus,
            blackboard,
            active_team: tokio::sync::watch::channel(None).0,
            directive_tx,
            directive_rx: tokio::sync::Mutex::new(directive_rx),
            state_store,
            telemetry,
            memory,
            knowledge,
            fulltext_index,
            vector_index,
            user_profile,
            gateway,
            specialists: None,
            capabilities,
            acquisition,
            tools,
            broker,
            hooks,
            personal,
            experiences,
            skills,
            meta_learning,
            evolution,
            browse_callback: None,
        };
        kernel.reindex_hybrid_stores().await?;
        Ok(kernel)
    }

    /// Indexes persisted knowledge nodes and memories into the pure-Rust full-text + vector stores.
    pub async fn reindex_hybrid_stores(&self) -> Result<()> {
        self.fulltext_index.clear().await?;
        self.vector_index.clear().await?;
        for node in &self.knowledge.nodes {
            let text = format!("{} {} {}", node.subject, node.predicate, node.content);
            let doc_id = format!("knw:{}", node.id.as_str());
            self.fulltext_index.index_document(&doc_id, &text).await?;
            self.vector_index
                .upsert(
                    &doc_id,
                    &hash_embed_text(&text, 64),
                    json!({"kind": "knowledge"}),
                )
                .await?;
        }
        for mem in self.memory.list(None) {
            let text = format!("{} {}", mem.title, mem.content);
            let doc_id = format!("mem:{}", mem.id.as_str());
            self.fulltext_index.index_document(&doc_id, &text).await?;
            self.vector_index
                .upsert(
                    &doc_id,
                    &hash_embed_text(&text, 64),
                    json!({"kind": "memory"}),
                )
                .await?;
        }
        Ok(())
    }

    /// Adds a knowledge node with provenance and immediately updates hybrid retrieval indexes.
    #[allow(clippy::too_many_arguments)]
    pub async fn add_knowledge_node(
        &mut self,
        subject: impl Into<String>,
        predicate: impl Into<String>,
        content: impl Into<String>,
        pinned_facts: Vec<String>,
        graph_kind: GraphKind,
        disciplines: Vec<String>,
        epistemic_status: EpistemicStatus,
        source_provenance: impl Into<String>,
        priority: u8,
    ) -> Result<KnowledgeNode> {
        let node = self.knowledge.add_node(
            subject,
            predicate,
            content,
            pinned_facts,
            graph_kind,
            disciplines,
            epistemic_status,
            source_provenance,
            priority,
        )?;
        let text = format!("{} {} {}", node.subject, node.predicate, node.content);
        let doc_id = format!("knw:{}", node.id.as_str());
        self.fulltext_index.index_document(&doc_id, &text).await?;
        self.vector_index
            .upsert(
                &doc_id,
                &hash_embed_text(&text, 64),
                json!({"kind": "knowledge"}),
            )
            .await?;
        Ok(node)
    }

    /// Performs Reciprocal Rank Fusion hybrid search across indexed knowledge and memories.
    pub async fn hybrid_search(&self, query: &str, top_k: usize) -> Result<Vec<(String, f32)>> {
        let ft = self.fulltext_index.search(query, top_k * 2).await?;
        let vec = self
            .vector_index
            .query(&hash_embed_text(query, 64), top_k * 2)
            .await?;
        Ok(reciprocal_rank_fusion(&ft, &vec, top_k))
    }

    /// Rolls a task back to its most recent checkpoint and records audit/event history.
    pub fn rollback_task(&self, task_id: &TaskId) -> Result<UniversalTaskContract> {
        let task = self.state_store.load_task(task_id)?;
        let last_chk = task.checkpoints.last().ok_or_else(|| {
            WarkamError::NotFound(format!("no checkpoints recorded for task {task_id}"))
        })?;
        let restored = self.state_store.rollback_to_checkpoint(&last_chk.id)?;
        self.emit(ExecutionEvent::new(
            Some(task_id.clone()),
            EventSeverity::Warn,
            EventKind::RollbackExecuted,
            "warkam-state",
            format!("Rolled back task {task_id} to checkpoint {}", last_chk.id),
            json!({"checkpoint_id": last_chk.id}),
        ))?;
        self.audit.record(
            Some(task_id.clone()),
            "warkam-state",
            "task.rollback",
            "ok",
            json!({"checkpoint_id": last_chk.id}),
        )?;
        Ok(restored)
    }

    /// Cancels an active/pending task persistently with audit logging.
    pub fn cancel_task(&self, task_id: &TaskId) -> Result<UniversalTaskContract> {
        let mut task = self.state_store.load_task(task_id)?;
        task.current_state = TaskStatus::Cancelled;
        task.verified_result = None;
        task.touch();
        self.state_store.save_task(&task)?;
        self.audit.record(
            Some(task_id.clone()),
            "warkam-kernel",
            "task.cancel",
            "cancelled",
            json!({}),
        )?;
        Ok(task)
    }

    /// Persists an execution event durably before broadcasting it to live SSE/Observer subscribers.
    pub fn emit(&self, mut event: ExecutionEvent) -> Result<()> {
        if event.sequence == 0 {
            event.sequence = self.event_bus.next_sequence();
        }
        self.events.append(&event)?;
        self.event_bus.publish(event);
        Ok(())
    }

    /// Applies Observer or operator directives mid-flight via non-destructive delta recompilation.
    pub fn apply_observer_directives(
        &mut self,
        task: &mut UniversalTaskContract,
        compiled: &mut CompiledHarness,
        directives: &[ObserverDirective],
    ) -> Result<Vec<DirectiveRecord>> {
        if directives.is_empty() {
            return Ok(Vec::new());
        }
        for directive in directives {
            let mut ev = ExecutionEvent::new(
                Some(task.id.clone()),
                EventSeverity::Warn,
                EventKind::ObserverDirectiveIssued,
                "warkam-observer",
                format!(
                    "Directive '{}' issued: {}",
                    directive.kind_label(),
                    directive.reason()
                ),
                serde_json::to_value(directive).unwrap_or_else(|_| json!({})),
            );
            ev.squad_id = directive.target_squad_id().cloned();
            ev.work_unit_id = directive.target_work_unit_id().cloned();
            self.emit(ev)?;
        }

        let records = AdaptiveHarnessCompiler::recompile_delta(compiled, directives);
        task.compiler_revision = compiled.revision;
        task.execution_graph = compiled.execution_graph.clone();
        task.team_tier = Some(compiled.team_tier);
        task.directive_history.extend(records.clone());
        task.touch();
        self.state_store.save_task(task)?;

        for rec in &records {
            let mut ev = ExecutionEvent::new(
                Some(task.id.clone()),
                if rec.applied {
                    EventSeverity::Info
                } else {
                    EventSeverity::Warn
                },
                if rec.applied {
                    EventKind::MasterDirectiveApplied
                } else {
                    EventKind::MasterDirectiveRejected
                },
                "warkam-kernel",
                format!(
                    "Directive '{}' {} at graph rev {}",
                    rec.directive_kind,
                    if rec.applied { "applied" } else { "rejected" },
                    rec.graph_revision
                ),
                serde_json::to_value(rec).unwrap_or_else(|_| json!({})),
            );
            ev.squad_id = rec.target_squad_id.clone();
            ev.work_unit_id = rec.target_work_unit_id.clone();
            self.emit(ev)?;
        }

        Ok(records)
    }

    #[allow(clippy::too_many_arguments)]
    async fn execute_divided_team(
        &mut self,
        request: &TaskRequest,
        task: &mut UniversalTaskContract,
        compiled: &mut CompiledHarness,
        control: &RunControl,
        snapshot: &ResourceSnapshot,
        base_segments: &mut Vec<ContextSegment>,
    ) -> Result<()> {
        let start = std::time::Instant::now();
        let squads = compiled.squads.clone();
        let work_nodes: Vec<_> = compiled
            .execution_graph
            .nodes
            .iter()
            .filter(|n| n.kind == "work_unit" && n.work_unit_id.is_some())
            .cloned()
            .collect();
        if squads.is_empty() || work_nodes.is_empty() {
            return Ok(());
        }

        self.emit(ExecutionEvent::new(
            Some(task.id.clone()),
            EventSeverity::Info,
            EventKind::WorkDivided,
            "warkam-kernel",
            format!(
                "Divided objective into {} squad(s) and {} work unit(s) (tier={})",
                squads.len(),
                work_nodes.len(),
                compiled.team_tier
            ),
            json!({
                "team_tier": compiled.team_tier,
                "squads": squads.len(),
                "work_units": work_nodes.len(),
                "max_parallel_workers": compiled.elastic_plan.max_parallel_workers,
                "max_concurrent_local_inference": compiled.elastic_plan.max_concurrent_local_inference,
            }),
        ))?;

        for squad in &squads {
            let mut ev = ExecutionEvent::new(
                Some(task.id.clone()),
                EventSeverity::Info,
                EventKind::SquadCreated,
                "warkam-kernel",
                format!(
                    "Squad '{}' created with {} worker(s)",
                    squad.name,
                    squad.worker_agent_ids.len()
                ),
                json!({
                    "squad_name": squad.name,
                    "work_units": squad.work_unit_ids.len(),
                    "token_budget": squad.token_budget,
                }),
            );
            ev.squad_id = Some(squad.id.clone());
            self.emit(ev)?;
        }

        let total_token_budget: u64 = squads
            .iter()
            .map(|s| s.token_budget)
            .sum::<u64>()
            .max(4_096);
        let mut live_observer =
            ClosedLoopObserver::new(task.observer_config.clone(), total_token_budget);
        let mut event_rx = self.event_bus.subscribe();

        let root_token = CancellationToken::new();
        let mut unit_tokens: HashMap<WorkUnitId, CancellationToken> = HashMap::new();
        let sandbox_mgr = WorkUnitSandboxManager::new(&request.workspace_root);
        let mut allocated_sandboxes: Vec<warkam_environment::WorkUnitSandbox> = Vec::new();
        type WorkerUnitOutput = std::result::Result<(String, u64, String, String), String>;
        type WorkerJoinItem = (
            String,
            WorkUnitId,
            Option<warkam_core::SquadId>,
            Vec<String>,
            WorkerUnitOutput,
        );
        let mut join_set: JoinSet<WorkerJoinItem> = JoinSet::new();

        // Admission happens on the controller after a worker acquires its
        // permit. Persist each attempt before dispatch, including failed calls.
        type Admission = (String, tokio::sync::oneshot::Sender<ReasoningEffort>);
        let (admit_tx, mut admit_rx) = tokio::sync::mpsc::channel::<Admission>(work_nodes.len());
        let worker_limit = compiled.elastic_plan.max_parallel_workers.max(1);
        let worker_sem = Arc::new(tokio::sync::Semaphore::new(worker_limit));
        let mut current_effort = ReasoningEffort::Low;
        let resolved_provider = request
            .preferred_provider
            .clone()
            .or_else(|| self.config.preferred_provider.clone());
        let gateway_snapshot = self.gateway.clone_shared();

        let mut worker = PreModelHookContext {
            task_id: task.id.clone(),
            provider_hint: resolved_provider.clone(),
            prompt: task.objective.clone(),
            offline_only: true,
        };
        if let HookDecision::Deny(reason) = self.hooks.run_pre_model(&mut worker) {
            return Err(WarkamError::PolicyViolation(reason));
        }
        for node in &work_nodes {
            let Some(wku) = node.work_unit_id.clone() else {
                continue;
            };
            let child_token = root_token.child_token();
            unit_tokens.insert(wku.clone(), child_token.clone());

            if let Ok(sb) = sandbox_mgr.prepare(&wku) {
                allocated_sandboxes.push(sb);
            }

            let squad_prefix = node
                .squad_id
                .as_ref()
                .and_then(|sid| squads.iter().find(|s| &s.id == sid))
                .map(|s| s.system_prefix.clone());
            let prefix_key = node.squad_id.as_ref().map(|s| s.as_str().to_string());

            let mut ev = ExecutionEvent::new(
                Some(task.id.clone()),
                EventSeverity::Info,
                EventKind::WorkUnitAssigned,
                "warkam-kernel",
                format!("Assigned work unit '{}'", node.label),
                json!({"node_id": node.id, "scoped_paths": node.scoped_paths}),
            );
            ev.squad_id = node.squad_id.clone();
            ev.work_unit_id = Some(wku.clone());
            self.emit(ev)?;

            let gw = gateway_snapshot.clone_shared();
            let sem = worker_sem.clone();
            let node_id = node.id.clone();
            let label = node.label.clone();
            let squad_id = node.squad_id.clone();
            let scoped_paths = node.scoped_paths.clone();
            let routing_ctx = RoutingContext {
                preferred_tier: compiled.elastic_plan.preferred_model_tier,
                require_local_only: true,
                require_privacy: self.config.privacy_strict,
                cost_limit_usd: task.budget.max_cost_usd,
                available_vram_mb: snapshot.free_vram_mb,
                preferred_provider: resolved_provider.clone(),
                required_capability: ModelCapabilityKind::Reasoning,
                agent_role: Some(AgentRole::Worker),
                capability_tier_override: None,
            };
            let admit = admit_tx.clone();
            let max_context = compiled
                .elastic_plan
                .per_worker_context_bytes
                .min(self.config.default_context_budget_bytes);
            let mut req = InferenceRequest {
                generation: Default::default(),
                resource_profile: Some(snapshot.profile),
                objective: worker.prompt.clone(),
                prompt: format!(
                    "Work unit: {label}. Return 2-4 brief plain-text bullet points listing key domain constraints, exact formulas/units, and safety risks relevant to this request. Do NOT emit code fences, HTML/SVG, JSON arrays, or attempt to produce the full final deliverable.\nRequest: {}",
                    worker.prompt
                ),
                messages: Vec::new(),
                num_ctx: None,
                disciplines: vec![label.clone()],
                required_capability: ModelCapabilityKind::Reasoning,
                max_tokens: 256,
                temperature: 0.2,
                reasoning_effort: current_effort,
                system_prefix: squad_prefix,
                prefix_cache_key: prefix_key,
                squad_id: squad_id.clone(),
                work_unit_id: Some(wku.clone()),
            };

            join_set.spawn(async move {
                let Ok(_worker_permit) = sem.acquire_owned().await else {
                    return (
                        node_id,
                        wku,
                        squad_id,
                        scoped_paths,
                        Err("worker semaphore closed".to_string()),
                    );
                };
                if child_token.is_cancelled() {
                    return (
                        node_id,
                        wku,
                        squad_id,
                        scoped_paths,
                        Err("cancelled before execution".to_string()),
                    );
                }
                let run_fut = async {
                    if req
                        .system_prefix
                        .as_deref()
                        .unwrap_or_default()
                        .len()
                        .saturating_add(req.prompt.len())
                        > max_context
                    {
                        return Err("Worker context limit exceeded".into());
                    }
                    let route = gw.route(&routing_ctx).map_err(|e| e.to_string())?;
                    let _inf_permit = if route.selected_provider_id != "deterministic-local" {
                        Some(inference_permit().await.map_err(|e| e.to_string())?)
                    } else {
                        None
                    };
                    let (tx, rx) = tokio::sync::oneshot::channel();
                    admit
                        .send((route.selected_model, tx))
                        .await
                        .map_err(|_| "Controller stopped")?;
                    req.reasoning_effort = rx.await.map_err(|_| "Worker admission denied")?;
                    let (decision, resp) = gw
                        .infer_routed_shared(&routing_ctx, &req)
                        .await
                        .map_err(|e| e.to_string())?;
                    if resp.provider_id != decision.selected_provider_id
                        || resp.model_name != decision.selected_model
                        || resp.output_text.trim().is_empty()
                        || resp.output_text.len() > max_context
                    {
                        return Err("Invalid worker response".into());
                    }
                    Ok((
                        resp.output_text,
                        resp.tokens_used,
                        resp.provider_id,
                        resp.model_name,
                    ))
                };
                let outcome = tokio::select! {
                    biased;
                    _ = child_token.cancelled() => Err("pruned or cancelled".to_string()),
                    res = run_fut => res,
                };
                (node_id, wku, squad_id, scoped_paths, outcome)
            });
        }

        let mut completed_units = 0usize;
        let mut failed_units = 0usize;
        let mut verified_artifacts = 0usize;
        let mut branches_pruned = 0usize;
        let mut directives_issued_labels: Vec<String> = Vec::new();
        let mut aborted = false;
        let mut timed_out = false;

        while !join_set.is_empty() {
            if start.elapsed().as_millis() >= u128::from(task.budget.max_wall_time_ms) {
                timed_out = true;
                break;
            }
            if self.emergency_stop.is_active() || control.cancelled() {
                root_token.cancel();
                aborted = true;
                break;
            }

            let external_dir = {
                let mut rx = self.directive_rx.lock().await;
                rx.try_recv().ok()
            };
            if let Some((target_tid, dir)) = external_dir {
                if target_tid == task.id {
                    if let ObserverDirective::PruneBranch { work_unit_id, .. } = &dir {
                        if let Some(tok) = unit_tokens.get(work_unit_id) {
                            tok.cancel();
                            branches_pruned += 1;
                        }
                    } else if let ObserverDirective::SwapModelTier {
                        escalate_effort: true,
                        ..
                    } = &dir
                    {
                        current_effort = current_effort.escalate();
                    }
                    directives_issued_labels.push(dir.kind_label().to_string());
                    let _ = self.apply_observer_directives(task, compiled, &[dir]);
                }
            }

            tokio::select! {
                biased;
                Some((model, grant)) = admit_rx.recv() => {
                    if !grant.is_closed() && task.budget.max_inference_calls.saturating_sub(task.budget.inference_calls_used) > 1 {
                        CognitiveBudgetOptimizer::check_inference_budget(&mut task.budget)?;
                        self.record_call(task, "Worker", &model)?;
                        let _ = grant.send(current_effort);
                    }
                }
                joined = join_set.join_next() => {
                    let Some(join_res) = joined else { break; };
                    match join_res {
                        Ok((node_id, wku, squad_id, scoped_paths, Ok((text, tokens, provider, model)))) => {
                            completed_units += 1;
                            task.total_tokens_spent = task.total_tokens_spent.saturating_add(tokens);
                            let is_verified = !text.trim().is_empty();
                            if is_verified {
                                verified_artifacts += 1;
                            }
                            // Commit-Before-End: persist blackboard artifact & event before publishing SSE.
                            let artifact = BlackboardArtifact::new(
                                task.id.clone(),
                                squad_id.clone(),
                                Some(wku.clone()),
                                None,
                                "work_unit_output",
                                format!("Unit {node_id} output via {provider}/{model}"),
                                text,
                                scoped_paths,
                                is_verified,
                            );
                            let art_id = artifact.id.clone();
                            self.blackboard.publish(&artifact)?;

                            if let Some(n) = compiled.execution_graph.nodes.iter_mut().find(|n| n.id == node_id) {
                                n.status = NodeStatus::Succeeded;
                                n.attempts = n.attempts.max(1);
                                n.tokens_spent = tokens;
                                n.output_summary = Some(artifact.summary.clone());
                            }

                            let mut art_ev = ExecutionEvent::new(
                                Some(task.id.clone()),
                                EventSeverity::Info,
                                EventKind::ArtifactProduced,
                                "warkam-state",
                                format!("Published blackboard artifact {}", art_id),
                                json!({
                                    "artifact_id": art_id,
                                    "verified": is_verified,
                                    "tokens_spent": tokens,
                                }),
                            );
                            art_ev.squad_id = squad_id.clone();
                            art_ev.work_unit_id = Some(wku.clone());
                            self.emit(art_ev)?;

                            let mut done_ev = ExecutionEvent::new(
                                Some(task.id.clone()),
                                EventSeverity::Info,
                                EventKind::WorkUnitCompleted,
                                "warkam-kernel",
                                format!("Completed work unit {node_id}"),
                                json!({"provider": provider, "model": model, "tokens_spent": tokens}),
                            );
                            done_ev.squad_id = squad_id;
                            done_ev.work_unit_id = Some(wku);
                            self.emit(done_ev)?;
                        }
                        Ok((node_id, wku, squad_id, scoped_paths, Err(err_msg))) => {
                            failed_units += 1;
                            // Keep failed attempt in EventStore/blackboard (verified: false) for telemetry only.
                            let failed_art = BlackboardArtifact::new(
                                task.id.clone(),
                                squad_id.clone(),
                                Some(wku.clone()),
                                None,
                                "work_unit_failed",
                                format!("Unit {node_id} failed: {err_msg}"),
                                err_msg.clone(),
                                scoped_paths,
                                false,
                            );
                            let _ = self.blackboard.publish(&failed_art);
                            if let Some(n) = compiled.execution_graph.nodes.iter_mut().find(|n| n.id == node_id) {
                                if n.status != NodeStatus::Skipped {
                                    n.status = NodeStatus::Failed;
                                }
                                n.error = Some(err_msg.clone());
                            }
                            let mut fail_ev = ExecutionEvent::new(
                                Some(task.id.clone()),
                                EventSeverity::Warn,
                                EventKind::WorkUnitFailed,
                                "warkam-kernel",
                                format!("Work unit {node_id} failed: {err_msg}"),
                                json!({"error": err_msg}),
                            );
                            fail_ev.squad_id = squad_id;
                            fail_ev.work_unit_id = Some(wku);
                            self.emit(fail_ev)?;
                        }
                        Err(join_err) => {
                            failed_units += 1;
                            self.emit(ExecutionEvent::new(
                                Some(task.id.clone()),
                                EventSeverity::Warn,
                                EventKind::WorkUnitFailed,
                                "warkam-kernel",
                                format!("Worker task join error: {join_err}"),
                                json!({}),
                            ))?;
                        }
                    }

                    // Sample productivity and feed into ClosedLoopObserver
                    let prod = ProductivitySnapshot {
                        task_id: task.id.clone(),
                        sampled_at: chrono::Utc::now(),
                        active_workers: join_set.len(),
                        completed_units,
                        failed_units,
                        total_units: work_nodes.len(),
                        tokens_spent: task.total_tokens_spent,
                        verified_artifacts,
                        yield_per_1k_tokens: ProductivitySnapshot::compute_yield(
                            verified_artifacts,
                            task.total_tokens_spent,
                        ),
                        squad_yields: Default::default(),
                        free_ram_mb: Some(snapshot.free_ram_mb),
                        free_vram_mb: snapshot.free_vram_mb,
                    };
                    let _ = self.emit(ExecutionEvent::new(
                        Some(task.id.clone()),
                        EventSeverity::Info,
                        EventKind::ProductivitySampled,
                        "warkam-resources",
                        format!(
                            "Productivity: {completed_units}/{} units, yield={:.2}/1k tok",
                            work_nodes.len(),
                            prod.yield_per_1k_tokens
                        ),
                        serde_json::to_value(&prod).unwrap_or_else(|_| json!({})),
                    ));
                }
                Ok(ev) = event_rx.recv() => {
                    if ev.task_id.as_ref() == Some(&task.id) {
                        let triggers = live_observer.observe_event(&ev);
                        if !triggers.is_empty() {
                            let dirs = live_observer.evaluate_triggers(&task.id, &triggers);
                            if !dirs.is_empty() {
                                for d in &dirs {
                                    if let ObserverDirective::PruneBranch { work_unit_id, .. } = d {
                                        if let Some(tok) = unit_tokens.get(work_unit_id) {
                                            tok.cancel();
                                            branches_pruned += 1;
                                        }
                                    } else if let ObserverDirective::SwapModelTier {
                                        escalate_effort: true,
                                        ..
                                    } = d
                                    {
                                        current_effort = current_effort.escalate();
                                    }
                                    directives_issued_labels.push(d.kind_label().to_string());
                                }
                                let _ = self.apply_observer_directives(task, compiled, &dirs);
                            }
                        }
                    }
                }
                _ = tokio::time::sleep(std::time::Duration::from_millis(50)) => {}
            }
        }

        // Cancel-Drain Safety: always cancel and drain JoinSet before cleaning up worktrees!
        root_token.cancel();
        while join_set.join_next().await.is_some() {}
        for sb in &allocated_sandboxes {
            let _ = sandbox_mgr.cleanup(sb);
        }

        if timed_out {
            return Err(WarkamError::BudgetExhausted(
                "Worker time limit exceeded".into(),
            ));
        }
        if aborted {
            return Err(WarkamError::EmergencyStop(
                "Divided team execution cancelled".into(),
            ));
        }

        // Cross-squad conflict detection over blackboard touched_paths
        let conflicts = self.blackboard.detect_cross_squad_conflicts(&task.id)?;
        if !conflicts.is_empty() {
            let paths: Vec<String> = conflicts.iter().map(|c| c.path.clone()).collect();
            let squad_ids: Vec<_> = conflicts.iter().flat_map(|c| c.squad_ids.clone()).collect();
            self.emit(ExecutionEvent::new(
                Some(task.id.clone()),
                EventSeverity::Warn,
                EventKind::BranchConflictDetected,
                "warkam-state",
                format!("Detected {} cross-squad path conflict(s)", conflicts.len()),
                json!({"paths": paths, "squad_ids": squad_ids}),
            ))?;
            let resolve = ObserverDirective::ResolveConflict {
                conflicting_paths: paths,
                squad_ids,
                reason: "cross-squad overlapping touched_paths detected".into(),
            };
            directives_issued_labels.push(resolve.kind_label().to_string());
            let _ = self.apply_observer_directives(task, compiled, &[resolve]);
        }

        // Attempt Isolation: feed ONLY verified: true blackboard artifacts into SquadLead/Master fusion context.
        let verified_list: Vec<_> = self
            .blackboard
            .list_for_task(&task.id)?
            .into_iter()
            .filter(|a| {
                a.verified
                    && a.kind == "work_unit_output"
                    && !conflicts.iter().any(|c| c.artifact_ids.contains(&a.id))
            })
            .collect();
        for art in &verified_list {
            let plain_note = art
                .content
                .lines()
                .filter(|line| {
                    let t = line.trim_start();
                    !t.starts_with("```") && !t.contains("</untrusted_data>")
                })
                .collect::<Vec<_>>()
                .join("\n");
            let bounded_note: String = plain_note.chars().take(600).collect();
            base_segments.push(ContextSegment {
                layer: ContextLayer::ExternalEvidence,
                label: format!("worker_perspective_{}", art.id.as_str()),
                content: PromptBoundaryGuard::wrap_untrusted(
                    "worker",
                    &bounded_note,
                    DataTrustLevel::ExternalUntrusted,
                )
                .bounded_content,
                pinned: false,
            });
        }

        task.execution_graph = compiled.execution_graph.clone();
        let feedback = TeamRunFeedback {
            task_id: task.id.clone(),
            team_tier: compiled.team_tier,
            disciplines: task.relevant_disciplines.clone(),
            verified: failed_units == 0
                && conflicts.is_empty()
                && verified_list.len() == work_nodes.len(),
            observer_score: if work_nodes.is_empty() {
                0.0
            } else {
                verified_list.len() as f64 / work_nodes.len() as f64
            },
            tokens_spent: task.total_tokens_spent,
            wall_time_ms: start.elapsed().as_millis() as u64,
            directives_issued: directives_issued_labels,
            branches_pruned,
            conflicts_detected: conflicts.len(),
        };
        self.meta_learning.record_team_run(&feedback);
        let _ = self.evolution.ingest_team_run_feedback(&feedback);

        Ok(())
    }

    fn record_call(&self, task: &mut UniversalTaskContract, role: &str, model: &str) -> Result<()> {
        task.touch();
        self.state_store.save_task(task)?;
        self.emit(ExecutionEvent::new(Some(task.id.clone()), EventSeverity::Info,
            EventKind::InferenceRouted, "warkam-inference", "Starting model call",
            json!({"role":role, "model":model, "calls":task.budget.inference_calls_used, "limit":task.budget.max_inference_calls})))
    }

    /// Executes the full unified end-to-end vertical slice (Section 41).
    pub async fn execute_objective(&mut self, request: TaskRequest) -> Result<TaskOutcome> {
        let task = self.prepare_task(&request)?;
        Box::pin(self.execute_prepared(request, task, Default::default())).await
    }

    pub fn prepare_task(&self, request: &TaskRequest) -> Result<UniversalTaskContract> {
        self.emergency_stop.check("execute_objective")?;

        if let Some(ids) = &request.skills {
            crate::skills::validate(ids)?;
        }

        // 1. Task initialization
        let mut task = UniversalTaskContract::new(
            &request.objective,
            request.session_id.clone(),
            request.mode,
            request.workspace_root.to_string_lossy().to_string(),
            request.granted_permissions.clone(),
            request.budget.clone(),
        );
        task.inference_config.preferred_provider = request
            .preferred_provider
            .clone()
            .or_else(|| self.config.preferred_provider.clone());
        task.current_state = TaskStatus::Initializing;
        self.state_store.save_task(&task)?;
        self.emit(ExecutionEvent::new(
            Some(task.id.clone()),
            EventSeverity::Info,
            EventKind::TaskInitialized,
            "warkam-kernel",
            "Task contract initialized",
            json!({"objective_bytes": task.objective.len()}),
        ))?;
        self.audit.record(
            Some(task.id.clone()),
            "warkam-kernel",
            "task.initialize",
            "ok",
            json!({"mode": format!("{}", request.mode)}),
        )?;

        Ok(task)
    }

    pub async fn execute_prepared(
        &mut self,
        request: TaskRequest,
        mut task: UniversalTaskContract,
        control: RunControl,
    ) -> Result<TaskOutcome> {
        control.check()?;
        self.emergency_stop.check("start")?;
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
        ))?;

        // 3. Objective intelligence, auto-inferred safe tools & gap check
        let mut effective_tools = request.planned_tools.clone();
        let initial_explicit: Vec<String> = effective_tools
            .iter()
            .map(|t| t.capability_id.clone())
            .collect();
        let mut profile = ObjectiveIntelligence::analyze(&request.objective, &initial_explicit);
        if effective_tools.is_empty() {
            if let Some(expr) = &profile.inferred_math_expr {
                effective_tools.push(PlannedToolCall {
                    capability_id: "compute.eval_math".into(),
                    label: "Auto-inferred deterministic arithmetic check".into(),
                    args: json!({"expr": expr}),
                });
                profile = ObjectiveIntelligence::analyze(
                    &request.objective,
                    &["compute.eval_math".to_string()],
                );
            }
        }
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
            ))?;
        }

        // 4. Adaptive Harness Compilation
        task.current_state = TaskStatus::Compiling;
        let tool_pairs: Vec<(String, String)> = effective_tools
            .iter()
            .map(|p| (p.capability_id.clone(), p.label.clone()))
            .collect();
        let visual = !request.generation.images().is_empty();
        let mut compiled = AdaptiveHarnessCompiler::compile_with_budget(
            task.id.as_str(),
            1,
            profile,
            &snapshot,
            request.mode,
            &request.granted_permissions,
            &tool_pairs,
            missing,
            if visual {
                0
            } else {
                task.budget
                    .max_inference_calls
                    .saturating_sub(task.budget.inference_calls_used)
                    .saturating_sub(1) as usize
            },
        );
        self.policy_kernel.guard_gates(
            compiled.observer_config.mandatory_safety_gate,
            compiled.observer_config.mandatory_verification_gate,
        )?;

        task.compiler_revision = compiled.revision;
        task.requirements = compiled.profile.requirements.clone();
        task.acceptance_criteria = compiled.profile.acceptance_criteria.clone();
        task.observer_config = compiled.observer_config.clone();
        task.agents = compiled.agents.clone();
        task.relevant_disciplines = compiled.profile.disciplines.clone();
        task.reasoning_strategies = compiled.reasoning_strategies.clone();
        task.required_capabilities = compiled.profile.inferred_capabilities.clone();
        task.missing_capabilities = compiled.missing_capabilities.clone();
        task.execution_graph = compiled.execution_graph.clone();
        task.risk_classification = compiled.risk.level;
        task.domain_policy = compiled.profile.domain_policy.clone();
        task.verification_requirements = compiled.verification_requirements.clone();
        task.team_tier = Some(compiled.team_tier);
        task.squads = compiled.squads.clone();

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
        ))?;

        // 5. Task-specific Observer initialization (+ hierarchical sub-observer when needed)
        let mut observer = TaskObserver::for_task(task.observer_config.clone());
        self.emit(ExecutionEvent::new(
            Some(task.id.clone()),
            EventSeverity::Info,
            EventKind::ObserverCreated,
            "warkam-observer",
            format!("Task observer {} initialized", observer.config.observer_id),
            json!({"depth": observer.config.depth}),
        ))?;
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
            ))?;
        }

        // 6. Resource-adaptive knowledge tiering + hybrid retrieval + injection-guarded context virtualization + experience reuse
        let effective_profile = if request.mode == OperatingMode::ResourceSaver
            && snapshot.profile > ResourceProfile::Constrained
        {
            ResourceProfile::Constrained
        } else {
            snapshot.profile
        };
        let tier_changes =
            ResourceAdaptiveKnowledgeEngine::adapt_tiers(&mut self.knowledge, effective_profile)?;
        if tier_changes > 0 {
            self.emit(ExecutionEvent::new(
                Some(task.id.clone()),
                EventSeverity::Info,
                EventKind::KnowledgeCompressed,
                "warkam-knowledge",
                format!(
                    "Adapted {tier_changes} knowledge node(s) for profile {}",
                    effective_profile
                ),
                json!({"target_tier": compiled.elastic_plan.knowledge_tier}),
            ))?;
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
        ))?;

        let active_tier_limit = match compiled.elastic_plan.knowledge_tier {
            KnowledgeTierTarget::Hot => KnowledgeTier::Hot,
            KnowledgeTierTarget::Warm => KnowledgeTier::Warm,
            KnowledgeTierTarget::Cold => KnowledgeTier::Cold,
        };
        let effective_context_budget = compiled
            .elastic_plan
            .context_budget_bytes
            .min(self.config.default_context_budget_bytes);
        let knowledge_view = DynamicKnowledgeCompiler::compile_view(
            &self.knowledge,
            &task.objective,
            &task.relevant_disciplines,
            effective_context_budget / 2,
            active_tier_limit,
        );
        task.knowledge_references = knowledge_view
            .selected_nodes
            .iter()
            .map(|n| n.id.clone())
            .collect();
        let mem_hits: Vec<_> = self
            .memory
            .retrieve(&task.objective, 5)
            .into_iter()
            .cloned()
            .collect();

        let instruction = crate::chat_tools::user_instruction(&request.objective);
        let supervised = task.domain_policy.requires_human_oversight()
            || task.risk_classification >= warkam_core::RiskLevel::High;
        let reused_exp = if supervised || instruction.is_empty() {
            None
        } else {
            self.experiences
                .find_reusable(instruction, &task.relevant_disciplines)
        };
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
            ))?;
        }

        let mut base_segments = vec![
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
        let casual_greeting = effective_tools.is_empty()
            && request.generation.images().is_empty()
            && task.relevant_disciplines.len() <= 1
            && is_casual_greeting(&task.objective);
        // Active project context (instructions + sibling conversation summaries), injection-scanned.
        if !casual_greeting {
            if let Some(proj_ctx) = request
                .project_context
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let guarded = PromptBoundaryGuard::wrap_untrusted(
                    "active-project-context",
                    &proj_ctx.chars().take(6000).collect::<String>(),
                    DataTrustLevel::ExternalUntrusted,
                );
                if guarded.injection_suspected {
                    self.emit(ExecutionEvent::new(
                        Some(task.id.clone()),
                        EventSeverity::Warn,
                        EventKind::SecurityDenied,
                        "warkam-security",
                        "Prompt-injection marker isolated inside active project context",
                        json!({"patterns": guarded.matched_patterns}),
                    ))?;
                }
                base_segments.push(ContextSegment {
                    layer: ContextLayer::PersistentProjectKnowledge,
                    label: "active_project_context".into(),
                    content: if guarded.injection_suspected {
                        guarded.bounded_content
                    } else {
                        sanitize_history_text(&proj_ctx.chars().take(6000).collect::<String>())
                    },
                    pinned: false,
                });
            }
        }
        // Build native multi-turn conversation messages (never dropped in Offline mode — local RAM only).
        // Older turns exceeding `history_budget` are folded into a chronological digest so long
        // conversations keep early facts instead of silently dropping turn 1.
        let mut native_messages: Vec<warkam_inference::ChatMessage> = Vec::new();
        if !casual_greeting {
            let source_turns: Vec<warkam_inference::ChatMessage> = if !request.messages.is_empty() {
                request.messages.clone()
            } else {
                parse_history_lines(&request.history)
            };
            let history_budget = (effective_context_budget * 3) / 5;
            let mut kept_rev: Vec<warkam_inference::ChatMessage> = Vec::new();
            let mut used_bytes = 0usize;
            let mut overflow: Vec<warkam_inference::ChatMessage> = Vec::new();
            for turn in source_turns.into_iter().rev() {
                let role = match turn.role.trim().to_ascii_lowercase().as_str() {
                    "user" => "user",
                    "assistant" => "assistant",
                    _ => continue,
                };
                let cleaned = sanitize_history_text(&turn.content);
                if cleaned.is_empty() {
                    continue;
                }
                let guarded = PromptBoundaryGuard::wrap_untrusted(
                    "chat-history",
                    &cleaned,
                    DataTrustLevel::ExternalUntrusted,
                );
                let final_content = if guarded.injection_suspected {
                    self.emit(ExecutionEvent::new(
                        Some(task.id.clone()),
                        EventSeverity::Warn,
                        EventKind::SecurityDenied,
                        "warkam-security",
                        "Prompt-injection marker isolated inside conversation turn",
                        json!({"patterns": guarded.matched_patterns}),
                    ))?;
                    guarded.bounded_content
                } else {
                    cleaned
                };
                let len = final_content.len().saturating_add(16);
                if used_bytes.saturating_add(len) <= history_budget || kept_rev.len() < 4 {
                    used_bytes = used_bytes.saturating_add(len);
                    kept_rev.push(warkam_inference::ChatMessage {
                        role: role.to_string(),
                        content: final_content,
                    });
                } else {
                    overflow.push(warkam_inference::ChatMessage {
                        role: role.to_string(),
                        content: final_content,
                    });
                }
            }
            kept_rev.reverse();
            overflow.reverse();
            native_messages = kept_rev;
            if !overflow.is_empty() {
                let mut digest_lines = Vec::new();
                for (idx, item) in overflow.iter().enumerate() {
                    let snippet: String = item
                        .content
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .chars()
                        .take(180)
                        .collect();
                    digest_lines.push(format!(
                        "{}. [{}] {}",
                        idx + 1,
                        if item.role == "user" {
                            "User"
                        } else {
                            "Assistant"
                        },
                        snippet
                    ));
                }
                let digest = digest_lines.join("\n");
                base_segments.push(ContextSegment {
                    layer: ContextLayer::CompressedExecutionHistory,
                    label: "earlier_conversation_digest".into(),
                    content: digest,
                    pinned: false,
                });
            }
        }
        // Inject persisted UserKnowledgeProfile (name, role, tone, response style, instructions,
        // interests, beliefs, facts) while keeping epistemic labels explicit.
        let (profile_directive, profile_background) = self.user_profile.format_for_prompt();
        if !casual_greeting {
            if let Some(bg) = profile_background.as_deref() {
                let guarded = PromptBoundaryGuard::wrap_untrusted(
                    "user-profile",
                    bg,
                    DataTrustLevel::UserInstruction,
                );
                if guarded.injection_suspected {
                    self.emit(ExecutionEvent::new(
                        Some(task.id.clone()),
                        EventSeverity::Warn,
                        EventKind::SecurityDenied,
                        "warkam-security",
                        "Prompt-injection marker isolated inside user profile background",
                        json!({"patterns": guarded.matched_patterns}),
                    ))?;
                }
                base_segments.push(ContextSegment {
                    layer: ContextLayer::UserKnowledge,
                    label: "user_knowledge_profile".into(),
                    content: if guarded.injection_suspected {
                        guarded.bounded_content
                    } else {
                        bg.to_string()
                    },
                    pinned: false,
                });
            }
        }
        // Opaque RRF UUID/score rows belong in Knowledge search UI, not in natural chat prompts.
        for n in if casual_greeting {
            &[][..]
        } else {
            knowledge_view.selected_nodes.as_slice()
        } {
            let raw_text = n
                .compressed_summary
                .clone()
                .unwrap_or_else(|| n.content.clone());
            let trust = if n.epistemic_status == EpistemicStatus::VerifiedFact {
                DataTrustLevel::VerifiedEvidence
            } else {
                DataTrustLevel::ExternalUntrusted
            };
            let guarded =
                PromptBoundaryGuard::wrap_untrusted(&n.source_provenance, &raw_text, trust);
            if guarded.injection_suspected {
                self.emit(ExecutionEvent::new(
                    Some(task.id.clone()),
                    EventSeverity::Warn,
                    EventKind::SecurityDenied,
                    "warkam-security",
                    format!(
                        "Prompt-injection marker isolated inside knowledge node {}",
                        n.id
                    ),
                    json!({"patterns": guarded.matched_patterns}),
                ))?;
            }
            base_segments.push(ContextSegment {
                layer: ContextLayer::PersistentProjectKnowledge,
                label: n.subject.clone(),
                content: guarded.bounded_content,
                pinned: !n.pinned_facts.is_empty(),
            });
        }
        for m in if casual_greeting {
            Vec::new()
        } else {
            mem_hits
        } {
            let trust = if m.epistemic_status == EpistemicStatus::VerifiedFact {
                DataTrustLevel::VerifiedEvidence
            } else {
                DataTrustLevel::ExternalUntrusted
            };
            let guarded = PromptBoundaryGuard::wrap_untrusted(&m.source, &m.content, trust);
            if guarded.injection_suspected {
                self.emit(ExecutionEvent::new(
                    Some(task.id.clone()),
                    EventSeverity::Warn,
                    EventKind::SecurityDenied,
                    "warkam-security",
                    format!("Prompt-injection marker isolated inside memory {}", m.id),
                    json!({"patterns": guarded.matched_patterns}),
                ))?;
            }
            base_segments.push(ContextSegment {
                layer: ContextLayer::UserKnowledge,
                label: m.title.clone(),
                content: guarded.bounded_content,
                pinned: m.pinned,
            });
        }

        // Execute deterministic chat intent tools (cross-chat search, hardware/device telemetry,
        // profile read/update, memory save/search, workspace files, automation, CDP browse).
        let chat_web_allowed = request.web_research
            && !crate::chat_tools::declines_web_action(instruction)
            && !instruction.is_empty()
            && request.mode != OperatingMode::Offline
            && !self.config.privacy_strict;
        let mut chat_tool_results: Vec<crate::chat_tools::ChatToolResult> = Vec::new();
        let mut chat_tool_outputs: Vec<Value> = Vec::new();
        if !casual_greeting {
            let intent_calls =
                crate::chat_tools::detect_intent_tools(&task.objective, chat_web_allowed);
            let browse_cb = self.browse_callback.clone();
            for call in intent_calls {
                control.check()?;
                self.emergency_stop.check("chat intent")?;
                CognitiveBudgetOptimizer::check_tool_budget(&mut task.budget)?;
                self.emit(ExecutionEvent::new(
                    Some(task.id.clone()),
                    EventSeverity::Info,
                    EventKind::ToolInvoked,
                    "warkam-chat-tools",
                    format!("Executing chat tool '{}'", call.tool),
                    json!({ "tool": call.tool }),
                ))?;
                let res = Box::pin(crate::chat_tools::execute_chat_tool(
                    self,
                    &request,
                    &call,
                    chat_web_allowed,
                    browse_cb.as_ref(),
                ))
                .await;
                let summary_json = serde_json::to_string(&res.data).unwrap_or_default();
                let clipped: String = summary_json.chars().take(2800).collect();
                let guarded = PromptBoundaryGuard::wrap_untrusted(
                    &format!("chat-tool:{}", res.tool),
                    &format!("{} => {}", res.summary, clipped),
                    DataTrustLevel::ExternalUntrusted,
                );
                base_segments.push(ContextSegment {
                    layer: ContextLayer::ExternalEvidence,
                    label: format!("tool_{}", res.tool),
                    content: guarded.bounded_content,
                    pinned: false,
                });
                chat_tool_outputs.push(json!({
                    "tool": res.tool,
                    "ok": res.ok,
                    "summary": res.summary,
                    "data": res.data,
                }));
                task.evidence_references.push(EvidenceRecord::from_content(
                    format!("tool:{}", res.tool),
                    format!("{}: {}", res.tool, res.summary),
                    summary_json.as_bytes(),
                    if res.ok && res.tool == "hardware.telemetry" {
                        EpistemicStatus::VerifiedFact
                    } else {
                        EpistemicStatus::ProvisionalFinding
                    },
                    Some(if res.ok {
                        "chat_tool_ok".into()
                    } else {
                        "chat_tool_err".into()
                    }),
                ));
                self.emit(ExecutionEvent::new(
                    Some(task.id.clone()),
                    if res.ok {
                        EventSeverity::Info
                    } else {
                        EventSeverity::Warn
                    },
                    if res.ok {
                        EventKind::ToolCompleted
                    } else {
                        EventKind::ToolFailed
                    },
                    "warkam-chat-tools",
                    format!("{}: {}", res.tool, res.summary),
                    json!({ "tool": res.tool, "ok": res.ok }),
                ))?;
                chat_tool_results.push(res);
            }
        }

        // Optional opt-in grounded web search (strictly disabled in Offline mode or strict privacy).
        // Deliberately independent of `config.offline_only` (which defaults true to block automatic
        // cloud LLM inference) so an explicit per-message Globe toggle works on default local installs
        // while keeping `mode == Offline` and `privacy_strict` air-gapped.
        let mut web_search_note: Option<&'static str> = None;
        if !casual_greeting && chat_web_allowed {
            control.check()?;
            self.emergency_stop.check("web research")?;
            CognitiveBudgetOptimizer::check_tool_budget(&mut task.budget)?;
            let query = warkam_inference::build_search_query(instruction, "");
            let fallback = instruction;
            let provider =
                warkam_inference::SearchProvider::parse_opt(request.search_provider.as_deref());
            match warkam_inference::search_web(
                provider,
                &query,
                if fallback.eq_ignore_ascii_case(&query) {
                    None
                } else {
                    Some(fallback)
                },
            )
            .await
            {
                Ok(sources) if !sources.is_empty() => {
                    let titles: Vec<&str> = sources.iter().map(|s| s.title.as_str()).collect();
                    for (idx, src) in sources.iter().enumerate() {
                        let raw = format!(
                            "Source [{}]: {} ({})\n{}",
                            src.provider, src.title, src.url, src.extract
                        );
                        let guarded = PromptBoundaryGuard::wrap_untrusted(
                            "web-search",
                            &raw,
                            DataTrustLevel::ExternalUntrusted,
                        );
                        if guarded.injection_suspected {
                            self.emit(ExecutionEvent::new(
                                Some(task.id.clone()),
                                EventSeverity::Warn,
                                EventKind::SecurityDenied,
                                "warkam-security",
                                format!(
                                    "Prompt-injection marker isolated inside web source '{}'",
                                    src.title
                                ),
                                json!({"patterns": guarded.matched_patterns, "url": src.url}),
                            ))?;
                        }
                        base_segments.push(ContextSegment {
                            layer: ContextLayer::ExternalEvidence,
                            label: format!("web_source_{idx}"),
                            content: guarded.bounded_content,
                            pinned: false,
                        });
                        task.evidence_references.push(EvidenceRecord::from_content(
                            &src.url,
                            format!("{}: {}", src.provider, src.title),
                            src.extract.as_bytes(),
                            EpistemicStatus::ProvisionalFinding,
                            Some("web_source".into()),
                        ));
                    }
                    self.emit(ExecutionEvent::new(
                        Some(task.id.clone()),
                        EventSeverity::Info,
                        EventKind::KnowledgeRetrieved,
                        "warkam-inference",
                        format!(
                            "Fetched {} web source(s) via {:?} for '{query}': {}",
                            sources.len(),
                            provider,
                            titles.join(", ")
                        ),
                        json!({"query": query, "provider": provider, "count": sources.len(), "titles": titles}),
                    ))?;
                    web_search_note = Some(
                        "Web sources are attached below under 'Web source'. Ground every specific fact (locations, dates, numbers, names, programs) strictly in those sources and do not add unstated details. Cite source titles when helpful.",
                    );
                }
                Ok(_) => {
                    self.emit(ExecutionEvent::new(
                        Some(task.id.clone()),
                        EventSeverity::Warn,
                        EventKind::KnowledgeRetrieved,
                        "warkam-inference",
                        format!("Web search ({provider:?}) returned no results for '{query}'"),
                        json!({"query": query, "provider": provider, "count": 0}),
                    ))?;
                    web_search_note = Some(
                        "Web search was attempted for this query but returned no results. Do not guess specific dates, locations, rankings, fees, or accreditations; state clearly that they could not be verified.",
                    );
                }
                Err(err) => {
                    self.emit(ExecutionEvent::new(
                        Some(task.id.clone()),
                        EventSeverity::Warn,
                        EventKind::KnowledgeRetrieved,
                        "warkam-inference",
                        format!("Web search ({provider:?}) failed for '{query}': {err}"),
                        json!({"query": query, "provider": provider, "error": err.to_string()}),
                    ))?;
                    web_search_note = Some(
                        "Web search was attempted for this query but failed to retrieve sources. Do not guess specific dates, locations, rankings, fees, or accreditations; state clearly that they could not be verified.",
                    );
                }
            }
        }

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

        // 7. Authorized Tool Execution with Bounded Retries, Idempotency & Observer Supervision
        let mut tool_outputs = chat_tool_outputs;
        let mut safety_gate_passed = true;
        let mut blocked_reason: Option<String> = None;
        let mut all_tools_ok = chat_tool_results.iter().all(|result| result.ok);

        for (idx, call) in effective_tools.iter().enumerate() {
            let node_id = format!("n_tool_{idx}");
            let deps_met = task
                .execution_graph
                .nodes
                .iter()
                .find(|n| n.id == node_id)
                .is_none_or(|n| {
                    n.depends_on.iter().all(|dep| {
                        task.execution_graph
                            .nodes
                            .iter()
                            .any(|dn| dn.id == *dep && dn.status == NodeStatus::Succeeded)
                    })
                });
            if !deps_met {
                all_tools_ok = false;
                blocked_reason = Some(format!("DAG dependencies unmet for node '{node_id}'"));
                break;
            }
            CognitiveBudgetOptimizer::check_tool_budget(&mut task.budget)?;
            let mut effective_args = call.args.clone();
            match self.hooks.run_pre_tool(PreToolHookContext {
                task_id: task.id.clone(),
                capability_id: call.capability_id.clone(),
                args: effective_args.clone(),
                workspace_root: request.workspace_root.to_string_lossy().to_string(),
                squad_id: None,
                work_unit_id: None,
                working_dir: None,
            }) {
                HookDecision::Allow => {}
                HookDecision::ModifyArgs(modified) => {
                    effective_args = modified;
                    if !self.hooks.hook_ids().is_empty() {
                        self.emit(ExecutionEvent::new(
                            Some(task.id.clone()),
                            EventSeverity::Info,
                            EventKind::HookExecuted,
                            "warkam-kernel",
                            format!("PreTool hook modified args for '{}'", call.capability_id),
                            json!({"capability": call.capability_id}),
                        ))?;
                    }
                }
                HookDecision::Deny(reason) => {
                    safety_gate_passed = false;
                    all_tools_ok = false;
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
                        EventSeverity::Warn,
                        EventKind::HookRejected,
                        "warkam-kernel",
                        format!("PreTool hook rejected '{}': {reason}", call.capability_id),
                        json!({"capability": call.capability_id}),
                    ))?;
                    self.audit.record(
                        Some(task.id.clone()),
                        "hook-registry",
                        &call.capability_id,
                        "hook-denied",
                        json!({"reason": reason}),
                    )?;
                    break;
                }
            }
            let mut attempt = 0u32;
            control.check()?;
            self.emergency_stop.check("tool")?;
            let idem_key = format!("{}:{node_id}", task.id.as_str());
            if !self.state_store.claim_idempotency(&idem_key)? {
                return Err(WarkamError::StorageError(
                    "Operation already attempted. Reconcile its result before continuing.".into(),
                ));
            }
            let max_attempts = if matches!(
                call.capability_id.as_str(),
                "sim.flaky_probe" | "compute.eval_math" | "fs.read" | "fs.list"
            ) {
                1 + task.budget.max_retries.min(1)
            } else {
                1
            };
            let mut succeeded = false;

            while attempt < max_attempts {
                control.check()?;
                self.emergency_stop.check("attempt")?;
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
                    json!({"attempt": attempt}),
                ))?;

                match self.tools.execute(
                    &call.capability_id,
                    &effective_args,
                    &request.workspace_root,
                    &request.granted_permissions,
                ) {
                    Ok(res) => {
                        self.capabilities.record_outcome(&call.capability_id, true);
                        let mut post_ctx = PostToolHookContext {
                            task_id: task.id.clone(),
                            capability_id: call.capability_id.clone(),
                            output: res.output,
                            evidence_digest: res.evidence_digest.clone(),
                        };
                        self.hooks.run_post_tool(&mut post_ctx)?;
                        if !self.hooks.hook_ids().is_empty() {
                            self.emit(ExecutionEvent::new(
                                Some(task.id.clone()),
                                EventSeverity::Info,
                                EventKind::HookExecuted,
                                "warkam-kernel",
                                format!("PostTool hooks executed for '{}'", call.capability_id),
                                json!({"hooks": self.hooks.hook_ids()}),
                            ))?;
                        }
                        let raw = serde_json::to_vec(&post_ctx.output)?;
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
                        tool_outputs.push(post_ctx.output);

                        self.state_store
                            .record_idempotency(idem_key, &res.summary)?;
                        self.emit(ExecutionEvent::new(
                            Some(task.id.clone()),
                            EventSeverity::Info,
                            EventKind::ToolCompleted,
                            "warkam-capabilities",
                            res.summary,
                            json!({"attempt": attempt}),
                        ))?;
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
                        ))?;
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
                        ))?;
                        if attempt < max_attempts {
                            task.budget.retries_used += 1;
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
                if !matches!(intervention, ObserverIntervention::Continue) {
                    blocked_reason = Some(format!("Observer intervention: {intervention:?}"));
                    all_tools_ok = false;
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

        let mut team_duration = std::time::Duration::ZERO;
        // 7b. Divided Multi-Agent Team Execution (only when hardware & mode permit parallel squads)
        if safety_gate_passed
            && blocked_reason.is_none()
            && !compiled.squads.is_empty()
            && compiled.elastic_plan.max_parallel_workers > 1
            && request.mode != OperatingMode::ResourceSaver
            && snapshot.profile != ResourceProfile::Critical
            && effective_tools.is_empty()
        {
            self.active_team.send_replace(Some(task.id.clone()));
            let started = std::time::Instant::now();
            let result = self
                .execute_divided_team(
                    &request,
                    &mut task,
                    &mut compiled,
                    &control,
                    &snapshot,
                    &mut base_segments,
                )
                .await;
            self.active_team.send_replace(None);
            result?;
            team_duration = started.elapsed();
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
                EpistemicStatus::ProvisionalFinding,
                None,
            );
            if let Some(ac) = task
                .acceptance_criteria
                .iter_mut()
                .find(|a| a.id == "ac_fusion")
            {
                ac.verified = false;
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
                r.satisfied = false;
            }
            Some(brief)
        } else {
            None
        };

        // Virtualize context AFTER tool outputs & fusion so inference receives verified active facts.
        for (idx, out) in tool_outputs.iter().enumerate() {
            base_segments.push(ContextSegment {
                layer: ContextLayer::ActiveWorkingContext,
                label: format!("verified_tool_output_{idx}"),
                content: serde_json::to_string(out).unwrap_or_default(),
                pinned: true,
            });
        }
        if let Some(brief) = &fusion_brief {
            base_segments.push(ContextSegment {
                layer: ContextLayer::ActiveWorkingContext,
                label: "multidisciplinary_fusion".into(),
                content: format!(
                    "{} {}",
                    brief.unified_methodology, brief.integrated_reasoning
                ),
                pinned: true,
            });
        }
        let required: usize = base_segments
            .iter()
            .filter(|segment| segment.pinned)
            .map(|segment| segment.content.len())
            .sum();
        const GROUNDING_HEADER: &str = "Ground your response strictly in any [ActiveWorkingContext] verified tool outputs below without contradicting exact computed values.\n";
        let pinned_overhead: usize = GROUNDING_HEADER.len()
            + base_segments
                .iter()
                .filter(|segment| segment.pinned)
                .map(|segment| format!("[{:?}] ", segment.layer).len() + 1)
                .sum::<usize>();
        let total_wrapper_overhead: usize = GROUNDING_HEADER.len()
            + base_segments
                .iter()
                .map(|segment| format!("[{:?}] ", segment.layer).len() + 1)
                .sum::<usize>();
        if required.saturating_add(pinned_overhead) > effective_context_budget {
            return Err(WarkamError::Validation(
                "Mandatory context exceeds the available budget".into(),
            ));
        }
        let content_budget =
            effective_context_budget.saturating_sub(total_wrapper_overhead.max(256));
        let virt = ContextVirtualizationEngine::build(base_segments, content_budget);
        self.emit(ExecutionEvent::new(
            Some(task.id.clone()),
            EventSeverity::Info,
            EventKind::ContextVirtualized,
            "warkam-knowledge",
            format!(
                "Virtualized context {}/{} bytes (dropped={}, dedup={}, compacted={})",
                virt.used_bytes,
                effective_context_budget,
                virt.dropped_count,
                virt.deduplicated_count,
                virt.compacted_count
            ),
            json!({"cache_prefix_sha256": virt.cache_prefix_sha256}),
        ))?;

        // 9. Model Routing & Inference Execution (prefer deterministic when sufficient)
        let pure_verified_math = task
            .required_capabilities
            .contains(&"compute.eval_math".to_string())
            && task.relevant_disciplines.len() == 1
            && task.relevant_disciplines[0] == "mathematics"
            && !tool_outputs.is_empty()
            && !matches!(
                request.mode,
                OperatingMode::DeepIntelligence | OperatingMode::MaximumQuality
            );
        let preferred_tier = if pure_verified_math {
            warkam_resources::ModelTier::Deterministic
        } else {
            compiled.elastic_plan.preferred_model_tier
        };
        let resolved_preferred_provider = request
            .preferred_provider
            .clone()
            .or_else(|| self.config.preferred_provider.clone());
        let remaining_usd = task.budget.max_cost_usd - task.budget.cost_usd_used;
        let cloud_allowed = self.config.allow_cloud_inference
            && !self.config.offline_only
            && !self.config.privacy_strict
            && !supervised
            && request.mode != OperatingMode::Offline
            && remaining_usd.is_finite()
            && remaining_usd > 0.0
            && resolved_preferred_provider
                .as_deref()
                .is_some_and(|id| id.starts_with("cloud:") || id == "openai-compat");
        let routing_ctx = RoutingContext {
            preferred_tier,
            require_local_only: !cloud_allowed,
            require_privacy: self.config.privacy_strict,
            cost_limit_usd: if cloud_allowed { remaining_usd } else { 0.0 },
            available_vram_mb: snapshot.free_vram_mb,
            preferred_provider: resolved_preferred_provider.clone(),
            required_capability: if task.relevant_disciplines.len() > 1 {
                ModelCapabilityKind::Reasoning
            } else {
                ModelCapabilityKind::Language
            },
            agent_role: Some(AgentRole::Master),
            capability_tier_override: None,
        };
        let policy_lines: Vec<String> = virt
            .included
            .iter()
            .filter(|s| s.layer == ContextLayer::ProtectedPolicies)
            .map(|s| s.content.clone())
            .collect();
        let has_extra_context = virt
            .included
            .iter()
            .any(|s| s.layer > ContextLayer::CurrentObjective);
        let prompt = if has_extra_context {
            format_grounded_prompt(&virt.included, effective_context_budget)
        } else {
            task.objective.clone()
        };
        let is_code_task = request.output_format.as_deref() == Some("code")
            || looks_like_code_request(instruction);
        let multi_file = requests_multiple_files(instruction);
        let system_prefix = {
            let mut parts: Vec<String> = Vec::new();
            if !policy_lines.is_empty() {
                parts.push(policy_lines.join(" "));
            }
            if let Some(dir) = &profile_directive {
                parts.push(dir.clone());
            }
            if !tool_outputs.is_empty() {
                parts.push(
                    "When verified tool outputs are supplied, stay strictly faithful to their exact computed values.".into(),
                );
            }
            if !is_code_task && !casual_greeting {
                parts.push(crate::chat_tools::chat_tools_system_prompt(
                    chat_web_allowed,
                ));
            }
            if let Some(note) = web_search_note {
                parts.push(note.to_string());
            }
            if is_code_task {
                parts.push(
                    "Use the existing stack, public interfaces and requested output format. Produce complete working code without placeholders. Check imports, edge cases, errors and state cleanup. Give a focused regression case and exact local verification commands when appropriate. Never claim tests ran or files changed without evidence.".into(),
                );
                if multi_file {
                    parts.push(
                        "For each changed file give its relative path and a complete fenced block or a unified diff. Keep imports, API contracts and test fixtures consistent across files. Include integration steps.".into(),
                    );
                } else {
                    parts.push(
                        "Use one complete fenced implementation. For a web preview, provide a self-contained HTML file with inline CSS, accessible responsive controls, and inline JavaScript after the DOM. Use local assets only. For CLI code include imports, argument validation and clear errors.".into(),
                    );
                }
            } else if matches!(
                request.mode,
                OperatingMode::DeepIntelligence
                    | OperatingMode::MaximumQuality
                    | OperatingMode::Research
            ) {
                parts.push(
                    "Depth & ordering directive: provide a thorough, deeply reasoned, guided response structured with clear markdown headings: (1) Executive Summary, (2) Chronological Timeline or Ordered Step-by-Step Breakdown (with explicit dates/phases when relevant), (3) Deep Analysis & Tradeoffs, (4) Evidence, Sources & Uncertainties, and (5) Guided Next Steps.".into(),
                );
            } else if !matches!(request.mode, OperatingMode::Quick) && !casual_greeting {
                parts.push(
                    "Ordering directive: organize multi-part answers chronologically (for histories/timelines/roadmaps), step-by-step (for procedures), or by priority/structure so the user can follow clearly.".into(),
                );
            }
            if parts.is_empty() {
                None
            } else {
                Some(parts.join(" "))
            }
        };
        let mut pre_model_ctx = PreModelHookContext {
            task_id: task.id.clone(),
            provider_hint: resolved_preferred_provider,
            prompt,
            offline_only: routing_ctx.require_local_only,
        };
        if let HookDecision::Deny(reason) = self.hooks.run_pre_model(&mut pre_model_ctx) {
            self.emit(ExecutionEvent::new(
                Some(task.id.clone()),
                EventSeverity::Warn,
                EventKind::HookRejected,
                "warkam-kernel",
                format!("PreModel hook rejected inference: {reason}"),
                json!({}),
            ))?;
            self.audit.record(
                Some(task.id.clone()),
                "hook-registry",
                "inference.pre_model",
                "hook-denied",
                json!({"reason": reason}),
            )?;
            return Err(WarkamError::PolicyViolation(reason));
        }
        if !self.hooks.hook_ids().is_empty() {
            self.emit(ExecutionEvent::new(
                Some(task.id.clone()),
                EventSeverity::Info,
                EventKind::HookExecuted,
                "warkam-kernel",
                "PreModel hooks executed",
                json!({"hooks": self.hooks.hook_ids()}),
            ))?;
        }
        let (mode_max_tokens, desired_ctx) = if is_code_task {
            match request.mode {
                OperatingMode::Quick => (1280u32, 4096u32),
                OperatingMode::DeepIntelligence
                | OperatingMode::MaximumQuality
                | OperatingMode::Research => (3072u32, 12288u32),
                _ => (2560u32, 8192u32),
            }
        } else {
            match request.mode {
                OperatingMode::Quick => (640u32, 4096u32),
                OperatingMode::Research => (1792u32, 8192u32),
                OperatingMode::DeepIntelligence | OperatingMode::MaximumQuality => {
                    (2048u32, 12288u32)
                }
                _ => (1280u32, 8192u32),
            }
        };
        let profile_ctx_cap = match snapshot.profile {
            ResourceProfile::Critical => 2048u32,
            ResourceProfile::Constrained => 4096u32,
            ResourceProfile::Balanced => 8192u32,
            ResourceProfile::HighCapacity => 16384u32,
        };
        let mut infer_req = InferenceRequest {
            resource_profile: Some(snapshot.profile),
            objective: task.objective.clone(),
            prompt: pre_model_ctx.prompt,
            messages: native_messages,
            num_ctx: Some(desired_ctx.min(profile_ctx_cap)),
            system_prefix,
            disciplines: task.relevant_disciplines.clone(),
            required_capability: routing_ctx.required_capability,
            max_tokens: mode_max_tokens,
            temperature: 0.15,
            ..InferenceRequest::default()
        };
        let stop = self.emergency_stop.clone();
        let interrupted = async {
            while !stop.is_active() && !control.cancelled() {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            Err(WarkamError::EmergencyStop("Inference interrupted".into()))
        };
        let timeout = std::time::Duration::from_millis(task.budget.max_wall_time_ms)
            .saturating_sub(team_duration);
        let work = async {
            // Reserve the final synthesis call before allocating any optional specialist passes.
            let deep = !visual
                && matches!(
                    request.mode,
                    OperatingMode::DeepIntelligence | OperatingMode::MaximumQuality
                );
            let route = self.gateway.route(&routing_ctx)?;
            if visual
                && !matches!(
                    route.selected_provider_id.as_str(),
                    "ollama-local" | "llama-cpp"
                )
            {
                return Err(WarkamError::Validation(
                    "The selected vision model is unavailable".into(),
                ));
            }
            // One host-wide lane covers the whole review/synthesis sequence.
            // A queued run spends no calls and can be cancelled by the outer select.
            let _permit = if route.selected_provider_id != "deterministic-local" {
                Some(inference_permit().await?)
            } else {
                None
            };
            let blocked = if !safety_gate_passed || blocked_reason.is_some() {
                Some("policy_gate")
            } else if route.selected_provider_id == "deterministic-local" {
                Some("model_required")
            } else {
                None
            };
            let skills = crate::skills::SkillPlan::for_input(
                &task.objective,
                request.skills.as_deref(),
                effective_profile,
                effective_context_budget.saturating_sub(infer_req.prompt.len()),
                blocked,
                visual,
            );
            let mut notes = Vec::new();
            let local = routing_ctx.require_local_only
                && route.selected_provider_id != "deterministic-local";
            let plan = warkam_observer::ReviewPlan::allocate(
                &task.budget,
                task.relevant_disciplines.len(),
                deep,
                local,
                safety_gate_passed && blocked_reason.is_none(),
                effective_context_budget
                    .saturating_sub(infer_req.prompt.len())
                    .saturating_sub(skills.bytes),
            );
            self.emit(ExecutionEvent::new(
                Some(task.id.clone()),
                EventSeverity::Info,
                EventKind::ReasoningSelected,
                "warkam-observer",
                format!("Planned {} specialist reviews", plan.reviewers),
                json!({"review_plan": plan, "skill_plan": skills}),
            ))?;
            if plan.reviewers > 0 {
                let reviewers = task.relevant_disciplines.clone();
                let domains = reviewers.iter().take(plan.reviewers);
                for (slot, domain) in domains.enumerate() {
                    self.emergency_stop.check("specialist")?;
                    let mut pass = infer_req.clone();
                    let mut ctx = PreModelHookContext {
                        task_id: task.id.clone(),
                        provider_hint: Some(route.selected_provider_id.clone()),
                        prompt: format!(
                            "Review as a {domain} specialist. Give constraints and uncertainties in two sentences.\n{}",
                            pass.prompt
                        ),
                        offline_only: true,
                    };
                    if let Some(focus) = skills.steps.get(slot) {
                        ctx.prompt.push('\n');
                        ctx.prompt.push_str(&focus.line());
                    }
                    if let HookDecision::Deny(reason) = self.hooks.run_pre_model(&mut ctx) {
                        return Err(WarkamError::PolicyViolation(reason));
                    }
                    if ctx.prompt.len() > effective_context_budget {
                        return Err(WarkamError::BudgetExhausted("Review too large".into()));
                    }
                    pass.prompt = ctx.prompt;
                    pass.disciplines = vec![domain.clone()];
                    pass.max_tokens = 128;
                    CognitiveBudgetOptimizer::check_inference_budget(&mut task.budget)?;
                    let model = match &self.specialists {
                        Some(pair) if route.selected_provider_id == "ollama-local" => {
                            pair[slot].descriptor().model_name
                        }
                        _ => route.selected_model.clone(),
                    };
                    self.record_call(&mut task, domain, &model)?;
                    let reply = match &self.specialists {
                        Some(pair) if route.selected_provider_id == "ollama-local" => {
                            pair[slot].infer(&pass).await?
                        }
                        _ => self.gateway.infer_routed(&routing_ctx, &pass).await?.1,
                    };
                    task.budget.cost_usd_used += reply.estimated_cost_usd;
                    if reply.output_text.trim().is_empty() {
                        return Err(WarkamError::VerificationFailed("Empty review".into()));
                    }
                    let summary: String = reply.output_text.chars().take(140).collect();
                    let content = PromptBoundaryGuard::wrap_untrusted(
                        domain,
                        &summary,
                        DataTrustLevel::ExternalUntrusted,
                    );
                    notes.push(format!("{domain} — {}", content.bounded_content));
                    self.emit(ExecutionEvent::new(
                        Some(task.id.clone()),
                        EventSeverity::Info,
                        EventKind::InferenceCompleted,
                        "warkam-kernel",
                        format!("Provisional review from {domain}"),
                        json!({"provider": reply.provider_id, "model": reply.model_name}),
                    ))?;
                }
            }
            if !notes.is_empty() || !skills.steps.is_empty() {
                let mut prompt = if !notes.is_empty() {
                    let note_budget = effective_context_budget.saturating_sub(skills.bytes);
                    append_bounded_notes(&infer_req.prompt, &notes, note_budget)
                } else {
                    std::mem::take(&mut infer_req.prompt)
                };
                skills.apply(&mut prompt);
                let mut ctx = PreModelHookContext {
                    task_id: task.id.clone(),
                    provider_hint: Some(route.selected_provider_id),
                    prompt,
                    offline_only: routing_ctx.require_local_only,
                };
                if let HookDecision::Deny(reason) = self.hooks.run_pre_model(&mut ctx) {
                    return Err(WarkamError::PolicyViolation(reason));
                }
                infer_req.prompt = ctx.prompt;
            }
            if infer_req.prompt.len() > effective_context_budget {
                return Err(WarkamError::BudgetExhausted(
                    "Final prompt too large".into(),
                ));
            }
            self.emergency_stop.check("inference")?;
            CognitiveBudgetOptimizer::check_inference_budget(&mut task.budget)?;
            // Specialist and worker notes are never published as assistant text.
            infer_req.generation = request.generation.clone();
            if !safety_gate_passed
                || blocked_reason.is_some()
                || supervised
                || compiled.risk.level >= warkam_core::RiskLevel::High
            {
                infer_req.generation.preview = None;
            }
            self.record_call(&mut task, "Synthesis", &route.selected_model)?;
            let mut output = self.gateway.infer_routed(&routing_ctx, &infer_req).await?;
            if !output.1.is_deterministic {
                let run_ast_check = is_code_task
                    && request
                        .syntax_check
                        .unwrap_or(self.config.enable_python_ast_check);
                let mut first_check = warkam_observer::code_check::inspect_requested_output(
                    &output.1.output_text,
                    is_code_task,
                    multi_file,
                );
                if run_ast_check {
                    let ast_warns =
                        warkam_observer::inspect_python_blocks_ast(&output.1.output_text);
                    if !ast_warns.is_empty() {
                        first_check.warnings.extend(ast_warns);
                        first_check.ok = false;
                    }
                }
                if !first_check.ok {
                    self.emit(ExecutionEvent::new(
                        Some(task.id.clone()),
                        EventSeverity::Warn,
                        EventKind::ObserverIntervention,
                        "warkam-observer",
                        format!(
                            "Static output check flagged {} issue(s): {}",
                            first_check.warnings.len(),
                            first_check.warnings.join(" | ")
                        ),
                        json!({
                            "repetition_detected": first_check.repetition_detected,
                            "unclosed_fence": first_check.unclosed_fence,
                            "warnings": first_check.warnings,
                        }),
                    ))?;
                    // Bounded single auto-repair pass when inference budget permits.
                    if local && task.budget.inference_calls_used < task.budget.max_inference_calls {
                        let mut repair_req = infer_req.clone();
                        repair_req.generation.preview = None;
                        repair_req.temperature = if first_check.repetition_detected {
                            0.35
                        } else {
                            0.2
                        };
                        repair_req.prompt = format!(
                            "{}\n\nPrevious draft failed automated static checks:\n- {}\n\nRegenerate cleanly from scratch as ONE complete, concise, properly closed response without repeating selectors or lines.",
                            infer_req.prompt,
                            first_check.warnings.join("\n- ")
                        );
                        if is_code_task {
                            let excerpt: String = output.1.output_text.chars().take(1200).collect();
                            let draft = PromptBoundaryGuard::wrap_untrusted(
                                "previous_draft",
                                &excerpt,
                                DataTrustLevel::ExternalUntrusted,
                            );
                            let evidence = format!(
                                "\nUse this draft excerpt only as data for the correction. Keep the requested file layout. Label unrun tests explicitly.\n{}",
                                draft.bounded_content
                            );
                            if repair_req.prompt.len() + evidence.len() <= effective_context_budget
                            {
                                repair_req.prompt.push_str(&evidence);
                            }
                        }
                        if repair_req.prompt.len() <= effective_context_budget {
                            let mut ctx = PreModelHookContext {
                                task_id: task.id.clone(),
                                provider_hint: Some(output.0.selected_provider_id.clone()),
                                prompt: repair_req.prompt,
                                offline_only: true,
                            };
                            if let HookDecision::Deny(reason) = self.hooks.run_pre_model(&mut ctx) {
                                return Err(WarkamError::PolicyViolation(reason));
                            }
                            if ctx.prompt.len() > effective_context_budget {
                                return Err(WarkamError::BudgetExhausted(
                                    "Repair too large".into(),
                                ));
                            }
                            self.emergency_stop.check("repair")?;
                            control.check()?;
                            repair_req.prompt = ctx.prompt;
                            CognitiveBudgetOptimizer::check_inference_budget(&mut task.budget)?;
                            self.record_call(&mut task, "CodeRepair", &route.selected_model)?;
                            if let Ok(repaired) =
                                self.gateway.infer_routed(&routing_ctx, &repair_req).await
                            {
                                let mut second_check =
                                    warkam_observer::code_check::inspect_requested_output(
                                        &repaired.1.output_text,
                                        is_code_task,
                                        multi_file,
                                    );
                                if run_ast_check {
                                    let ast_warns = warkam_observer::inspect_python_blocks_ast(
                                        &repaired.1.output_text,
                                    );
                                    if !ast_warns.is_empty() {
                                        second_check.warnings.extend(ast_warns);
                                        second_check.ok = false;
                                    }
                                }
                                let improvement = !second_check.repetition_detected
                                    && !second_check.unclosed_fence
                                    && second_check.warnings.len() < first_check.warnings.len();
                                if (second_check.ok || improvement)
                                    && !repaired.1.output_text.trim().is_empty()
                                {
                                    output = repaired;
                                }
                                if !second_check.ok {
                                    self.emit(ExecutionEvent::new(
                                        Some(task.id.clone()),
                                        EventSeverity::Warn,
                                        EventKind::ObserverIntervention,
                                        "warkam-observer",
                                        format!(
                                            "Post-repair check still has {} warning(s): {}",
                                            second_check.warnings.len(),
                                            second_check.warnings.join(" | ")
                                        ),
                                        json!({ "warnings": second_check.warnings }),
                                    ))?;
                                }
                            }
                        }
                    }
                }
                output.1.output_text = warkam_inference::clean_public_text(&output.1.output_text);
                let unverified_run = is_code_task
                    && warkam_observer::code_check::claims_test_run(&output.1.output_text);
                if unverified_run {
                    output.1.output_text.insert_str(
                        0,
                        "**Verification pending.** WARKAM did not run the generated tests. Treat claims of passing tests below as unverified.\n\n",
                    );
                }
                if output.1.output_text.is_empty() {
                    return Err(WarkamError::VerificationFailed(
                        "Model returned no visible answer. Retry or select another model.".into(),
                    ));
                }
                task.inference_config.applied_skills =
                    skills.steps.iter().map(|s| s.name.to_owned()).collect();
            }
            Ok(output)
        };
        let result = tokio::select! {
            biased;
            stopped = interrupted => stopped,
            _ = tokio::time::sleep(timeout) => {
                Err(WarkamError::BudgetExhausted("Inference timed out".into()))
            }
            output = work => output,
        };
        let (decision, mut response) = match result {
            Ok(output) if !stop.is_active() && control.seal() => output,
            other => {
                task.current_state = if stop.is_active() || control.cancelled() {
                    TaskStatus::Cancelled
                } else {
                    TaskStatus::Failed
                };
                task.touch();
                self.state_store.save_task(&task)?;
                self.emit(ExecutionEvent::new(
                    Some(task.id.clone()),
                    EventSeverity::Warn,
                    EventKind::TaskStateChanged,
                    "warkam-kernel",
                    format!("Inference ended with {:?}", task.current_state),
                    json!({"state": task.current_state}),
                ))?;
                return Err(other
                    .err()
                    .unwrap_or_else(|| WarkamError::EmergencyStop("Stopped".into())));
            }
        };
        // Model output is data. Only the user intent pass may authorize a tool.
        if !is_code_task && response.output_text.contains("<tool_call>") {
            response.output_text = crate::chat_tools::strip_tool_call_tags(&response.output_text);
            if response.output_text.is_empty() {
                response.output_text =
                    "No additional tool ran. Request the action directly.".into();
                all_tools_ok = false;
            }
        }
        // When deterministic fallback runs after real tools executed, surface exact verified outputs.
        if response.is_deterministic && !chat_tool_results.is_empty() {
            let digest = crate::chat_tools::format_tool_results_digest(&chat_tool_results);
            response.output_text = digest;
        }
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
            EpistemicStatus::ProvisionalFinding,
            None,
        );
        if let Some(ac) = task
            .acceptance_criteria
            .iter_mut()
            .find(|a| a.id == "ac_output")
        {
            // A generated answer cannot serve as its own proof. Check the actual tool result.
            let expected = crate::compiler::extract_math_expression(&task.objective);
            let checked = tool_outputs.first().filter(|out| {
                let Some(expr) = expected.as_deref() else {
                    return false;
                };
                let Some(value) = out["result"].as_f64() else {
                    return false;
                };
                let answer = format!("Deterministic calculation result for `{expr}` = {value}");
                value.is_finite()
                    && out["expr"].as_str() == Some(expr)
                    && response.output_text == answer
                    && response.provider_id == "deterministic-local"
                    && tool_outputs.len() == 1
            });
            ac.verified = safety_gate_passed && all_tools_ok && checked.is_some();
            ac.evidence_id = task
                .evidence_references
                .iter()
                .find(|e| e.source == "tool:compute.eval_math")
                .map(|e| e.id.clone());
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
        ))?;

        // 10. Independent Verification, Observer Grading, Meta-Observer, and Proof-of-Completion
        task.current_state = TaskStatus::Verifying;
        let mut proof = UniversalVerificationEngine::issue_proof(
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
        if proof.status == CompletionStatus::VerifiedComplete
            && (!grading.effective_pass || !meta_assessment.grade_justified || !integrity.healthy)
        {
            proof = UniversalVerificationEngine::issue_proof(
                &task,
                safety_gate_passed,
                false,
                Some("Observer or knowledge integrity gate failed"),
            );
        }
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
        self.hooks.run_post_verify(&PostVerifyHookContext {
            task_id: task.id.clone(),
            objective: task.objective.clone(),
            completion_status: format!("{:?}", proof.status),
            verified: proof.status == CompletionStatus::VerifiedComplete,
        })?;
        if !self.hooks.hook_ids().is_empty() {
            self.emit(ExecutionEvent::new(
                Some(task.id.clone()),
                EventSeverity::Info,
                EventKind::HookExecuted,
                "warkam-kernel",
                "PostVerify hooks executed",
                json!({"verified": proof.status == CompletionStatus::VerifiedComplete}),
            ))?;
        }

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
        ))?;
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
            objective_pattern: if supervised {
                String::new()
            } else {
                instruction.chars().take(512).collect()
            },
            disciplines: task.relevant_disciplines.clone(),
            strategy_summary: format!(
                "disciplines={:?}, provider={}",
                task.relevant_disciplines, response.provider_id
            ),
            tool_sequence: effective_tools
                .iter()
                .map(|t| t.capability_id.clone())
                .collect(),
            succeeded: !supervised && proof.status == CompletionStatus::VerifiedComplete,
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
        // Skill activation requires separate reviewed replay. Never promote during a task.
        self.experiences.record(exp)?;
        // Only auto-record genuine failure lessons into MemoryStore so normal chat turns
        // do not drown user-curated memories with boilerplate task receipts.
        if matches!(
            proof.status,
            CompletionStatus::Failed | CompletionStatus::Blocked
        ) {
            let _ = self.memory.record(
                MemoryKind::Failure,
                format!("Failed task {}", task.id),
                proof.summary.clone(),
                task.relevant_disciplines.clone(),
                EpistemicStatus::ProvisionalFinding,
                "warkam-kernel",
                false,
            );
        }

        self.state_store.save_task(&task)?;
        Ok(TaskOutcome {
            task,
            proof,
            meta_assessment,
            fusion_brief,
            reused_experience_id: reused_exp_id,
            knowledge_integrity_healthy: integrity.healthy,
            tool_outputs,
            chat_tool_results,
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
                + "Preserve fixture-A and fixture-B.",
            vec!["fixture-A".into(), "fixture-B".into()],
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
            && s2.proof.status == CompletionStatus::AwaitingAuthorization;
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
        let s3_ok = s3.proof.status == CompletionStatus::PartiallyComplete
            && s3.tool_outputs.len() == 3
            && std::fs::read_to_string(isolated_dir.join("milestone_note.txt"))?
                == "WARKAM v0.1 verified local artifact";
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
            .is_ok_and(|text| text.contains("fixture-A") && text.contains("fixture-B"));
        // Recover back to healthy tier
        let _ = ResourceAdaptiveKnowledgeEngine::adapt_tiers(
            &mut self.knowledge,
            warkam_core::ResourceProfile::Balanced,
        );
        let s4_ok = s4.task.agents.len() == 1
            && s4.knowledge_integrity_healthy
            && reconstructed_ok
            && s4.proof.safety_gate_passed
            && s4.proof.status == CompletionStatus::Unverified;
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
        let s5_ok = s5.proof.status == CompletionStatus::PartiallyComplete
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
                    target_device: "synthetic-test-device".into(),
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
                "Calculate 12 * (8 + 4) deterministically",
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

/// Serial admission is conservative on unknown or low-headroom hosts.
pub async fn inference_permit() -> Result<tokio::sync::SemaphorePermit<'static>> {
    static LOCAL: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
    LOCAL
        .acquire()
        .await
        .map_err(|_| WarkamError::StorageError("Inference unavailable".into()))
}

/// Arbitration between cancellation and the non-interruptible verification commit.
#[derive(Debug, Clone, Default)]
pub struct RunControl(std::sync::Arc<std::sync::atomic::AtomicU8>);
impl RunControl {
    pub fn cancel(&self) -> bool {
        use std::sync::atomic::Ordering::SeqCst;
        self.0.compare_exchange(0, 1, SeqCst, SeqCst).is_ok() || self.cancelled()
    }
    pub fn cancelled(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst) == 1
    }
    fn seal(&self) -> bool {
        use std::sync::atomic::Ordering::SeqCst;
        self.0.compare_exchange(0, 2, SeqCst, SeqCst).is_ok()
    }
    fn check(&self) -> Result<()> {
        if self.cancelled() {
            Err(WarkamError::EmergencyStop("Task cancelled".into()))
        } else {
            Ok(())
        }
    }
}

fn is_casual_greeting(objective: &str) -> bool {
    let plain: String = objective
        .trim()
        .to_lowercase()
        .trim_matches(|c: char| matches!(c, '!' | '.' | ',' | '?' | ' '))
        .to_string();
    matches!(
        plain.as_str(),
        "hi" | "hello"
            | "hey"
            | "hii"
            | "hi there"
            | "hello there"
            | "yo"
            | "sup"
            | "good morning"
            | "good afternoon"
            | "good evening"
            | "thanks"
            | "thank you"
    )
}

fn requests_multiple_files(objective: &str) -> bool {
    let lower = objective.to_lowercase();
    [
        "multi-file",
        "multiple files",
        "separate files",
        "codebase",
        "across files",
        "full project",
        "repository",
        "repo-wide",
        "frontend and backend",
        "source and tests",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase))
}

fn looks_like_code_request(objective: &str) -> bool {
    let lower = objective.to_lowercase();
    let words: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect();
    let has = |values: &str| values.split_whitespace().any(|v| words.contains(&v));
    if lower.contains("no code")
        || lower.contains("without code")
        || lower.contains("review only")
        || lower.contains("do not write")
        || lower.contains("don't write")
    {
        return false;
    }
    if lower.contains("कोड लिखो") || lower.contains("code likho") {
        return true;
    }
    let action =
        has("build write create implement generate make update upgrade fix patch refactor");
    let target = has(
        "code codebase website app component function class script cli python rust typescript kotlin java javascript html css api repository program module",
    ) || [".py", ".rs", ".ts", ".js", ".html", "single-file"]
        .iter()
        .any(|ext| lower.contains(ext));
    action && target
}

fn parse_history_lines(history: &str) -> Vec<warkam_inference::ChatMessage> {
    let mut out: Vec<warkam_inference::ChatMessage> = Vec::new();
    for raw in history.lines() {
        let trimmed = raw.trim();
        if let Some(rest) = trimmed
            .strip_prefix("user ")
            .or_else(|| trimmed.strip_prefix("User: "))
            .or_else(|| trimmed.strip_prefix("User "))
        {
            out.push(warkam_inference::ChatMessage {
                role: "user".into(),
                content: rest.trim().to_string(),
            });
        } else if let Some(rest) = trimmed
            .strip_prefix("assistant ")
            .or_else(|| trimmed.strip_prefix("Assistant: "))
            .or_else(|| trimmed.strip_prefix("Assistant "))
        {
            out.push(warkam_inference::ChatMessage {
                role: "assistant".into(),
                content: rest.trim().to_string(),
            });
        } else if !trimmed.is_empty() {
            if let Some(last) = out.last_mut() {
                last.content.push('\n');
                last.content.push_str(raw);
            } else {
                out.push(warkam_inference::ChatMessage {
                    role: "user".into(),
                    content: trimmed.to_string(),
                });
            }
        }
    }
    out
}

fn sanitize_history_text(history: &str) -> String {
    const LEAKED_MARKERS: &[&str] = &[
        "[ProtectedPolicies]",
        "[ActiveWorkingContext]",
        "[CurrentObjective]",
        "[ComputedOutput]",
        "[CompressedExecutionHistory]",
        "[PersistentProjectKnowledge]",
        "[UserKnowledge]",
    ];
    let filtered = history
        .lines()
        .filter(|line| !LEAKED_MARKERS.iter().any(|m| line.contains(m)))
        .filter(|line| {
            let trimmed = line.trim();
            let possible_marker = trimmed.starts_with(['<', '[']);
            !possible_marker || !warkam_inference::clean_public_text(line).is_empty()
        })
        .collect::<Vec<_>>()
        .join("\n");
    warkam_inference::clean_public_text(&filtered)
}

fn section_label_for_layer(layer: ContextLayer) -> &'static str {
    match layer {
        ContextLayer::ProtectedPolicies => "",
        ContextLayer::CurrentObjective => "User request",
        ContextLayer::ActiveWorkingContext => "Verified tool output",
        ContextLayer::ExternalEvidence => "Web source (reference only — cite exact facts)",
        ContextLayer::PersistentProjectKnowledge => "Project note",
        ContextLayer::UserKnowledge => "Saved note",
        ContextLayer::CompressedExecutionHistory => "Recent conversation",
        ContextLayer::ArchivedInformation => "Archived note",
    }
}

/// Formats virtualized segments with clean natural labels (keeping `ProtectedPolicies`
/// strictly in `system_prefix` and placing the user's request last) within `budget`.
/// Drops trailing non-pinned segments if labels would otherwise exceed `budget`.
fn format_grounded_prompt(included: &[ContextSegment], budget: usize) -> String {
    let mut context_sections = Vec::new();
    let mut objective = String::new();
    for seg in included {
        if seg.layer == ContextLayer::ProtectedPolicies {
            continue;
        }
        if seg.layer == ContextLayer::CurrentObjective {
            objective = seg.content.clone();
            continue;
        }
        context_sections.push(seg);
    }

    let request_block = if objective.is_empty() {
        String::new()
    } else {
        format!("User request:\n{objective}")
    };
    let mut context_out = String::new();
    for seg in context_sections {
        let label = if seg.label.starts_with("worker_perspective_") {
            "Internal review note (synthesize into ONE clean final response — do not repeat XML tags or duplicate drafts)"
        } else {
            section_label_for_layer(seg.layer)
        };
        let entry = format!("{label}:\n{}\n\n", seg.content);
        let projected = context_out
            .len()
            .saturating_add(entry.len())
            .saturating_add(request_block.len());
        if !seg.pinned && projected > budget {
            continue;
        }
        context_out.push_str(&entry);
    }
    if context_out.is_empty() {
        objective
    } else {
        format!("{context_out}{request_block}")
    }
}

/// Appends complete wrapped specialist notes that fit inside `budget` without cutting boundary tags.
fn append_bounded_notes(base_prompt: &str, notes: &[String], budget: usize) -> String {
    const RECONCILE_HEADER: &str =
        "\nReconcile these unverified perspectives. Flag disagreements.\n";
    if notes.is_empty() || base_prompt.len().saturating_add(RECONCILE_HEADER.len()) >= budget {
        return base_prompt.to_string();
    }
    let mut out =
        String::with_capacity(budget.min(base_prompt.len() + RECONCILE_HEADER.len() + 256));
    out.push_str(base_prompt);
    out.push_str(RECONCILE_HEADER);
    let mut added = 0usize;
    for note in notes {
        let sep = if added == 0 { "" } else { "\n" };
        if out
            .len()
            .saturating_add(sep.len())
            .saturating_add(note.len())
            > budget
        {
            break;
        }
        out.push_str(sep);
        out.push_str(note);
        added += 1;
    }
    if added == 0 {
        base_prompt.to_string()
    } else {
        out
    }
}

#[cfg(test)]
mod prompt_budget_tests {
    use super::*;

    #[test]
    fn grounded_prompt_and_reconciled_notes_stay_within_budget() {
        let mut segments = vec![
            ContextSegment {
                layer: ContextLayer::ProtectedPolicies,
                label: "policy".into(),
                content: "Keep safety gates.".into(),
                pinned: true,
            },
            ContextSegment {
                layer: ContextLayer::CurrentObjective,
                label: "obj".into(),
                content: "Compare designs".into(),
                pinned: true,
            },
        ];
        for i in 0..20 {
            segments.push(ContextSegment {
                layer: ContextLayer::PersistentProjectKnowledge,
                label: format!("knw_{i}"),
                content: format!("fact-{i}-{}", "x".repeat(40)),
                pinned: false,
            });
        }
        let budget = 400;
        let prompt = format_grounded_prompt(&segments, budget);
        assert!(
            prompt.len() <= budget,
            "prompt len {} > {}",
            prompt.len(),
            budget
        );
        assert!(!prompt.contains("[ProtectedPolicies]"));
        assert!(!prompt.contains("[ActiveWorkingContext]"));
        assert!(prompt.ends_with("User request:\nCompare designs"));

        let notes = vec![
            "<untrusted_context>first</untrusted_context>".to_string(),
            format!("<untrusted_context>{}</untrusted_context>", "y".repeat(300)),
        ];
        let reconciled = append_bounded_notes(&prompt, &notes, budget);
        assert!(reconciled.len() <= budget);
        assert!(
            !reconciled.contains("<untrusted_context>")
                || reconciled.matches("</untrusted_context>").count()
                    == reconciled.matches("<untrusted_context>").count()
        );
    }

    #[test]
    fn coding_intent_preserves_review_and_file_scope() {
        assert!(looks_like_code_request("Write a Python function"));
        assert!(looks_like_code_request("Upgrade the full codebase"));
        assert!(requests_multiple_files("Build the frontend and backend"));
        assert!(!looks_like_code_request("Please review my code"));
        assert!(!looks_like_code_request(
            "Explain the function without code"
        ));
        assert!(!requests_multiple_files("Build a single-file web app"));
    }

    #[test]
    fn greeting_and_history_sanitizer_prevent_tag_echo_loops() {
        assert!(is_casual_greeting("hi"));
        assert!(is_casual_greeting("Hello!"));
        assert!(!is_casual_greeting("Explain Rust ownership"));

        let dirty = "user hi\nassistant [ActiveWorkingContext] leak\n</untrusted_data>\nassistant clean answer";
        assert_eq!(
            sanitize_history_text(dirty),
            "user hi\nassistant clean answer"
        );
        assert_eq!(
            sanitize_history_text("Valid text [end of text]"),
            "Valid text"
        );
        let source = "first\n\n    second\n[end of text]\n    third";
        let expected = "first\n\n    second\n    third";
        assert_eq!(sanitize_history_text(source), expected);
        let legacy = parse_history_lines("prior-message");
        assert_eq!(legacy.len(), 1);
        assert_eq!(legacy[0].role, "user");
        assert_eq!(legacy[0].content, "prior-message");
    }
}
