/* Versioned v1 REST API contracts mirroring WARKAM Rust backend structs verbatim. */

export const CONTRACT_VERSION = "v1";

export type ImplementationStatus =
  | "unimplemented"
  | "interface_only"
  | "experimental"
  | "functional"
  | "tested"
  | "validated";

export type CompletionStatus =
  | "verified_complete"
  | "partially_complete"
  | "failed"
  | "blocked"
  | "awaiting_authorization"
  | "unverified";

export type IntelligenceDepth = "instant" | "quick" | "adaptive" | "deep" | "maximum";
export type OutputFormat = "auto" | "markdown" | "json" | "code" | "summary" | "structured_report";
export type WorkspaceLayout = "conversational" | "professional" | "advanced";

export type NavId =
  | "chat"
  | "projects"
  | "history"
  | "tasks"
  | "observer"
  | "agents"
  | "knowledge"
  | "research"
  | "studio"
  | "developer"
  | "browser"
  | "devices"
  | "resources"
  | "models"
  | "capabilities"
  | "automation"
  | "evolution"
  | "security"
  | "settings";

export interface ProviderDescriptor {
  id: string;
  display_name: string;
  status: ImplementationStatus;
  local: boolean;
  requires_network: boolean;
  privacy_preserving: boolean;
  cost_per_1k_tokens_usd: number;
  estimated_vram_mb: number;
  estimated_latency_ms: number;
  relative_accuracy: number;
  energy_score: number;
  supported_capabilities: string[];
  model_name: string;
  available: boolean;
  notes: string;
}

export interface PocketNpuAuditStatus {
  public_repo_verified: boolean;
  gguf_support_verified: boolean;
  android_support_verified: boolean;
  cpu_backend_verified: boolean;
  gpu_backend_verified: boolean;
  npu_backend_verified: boolean;
  streaming_verified: boolean;
  embedding_verified: boolean;
  license_verified: boolean;
  notes: string;
}

export interface StatusResponse {
  product: string;
  generation: string;
  version: string;
  contract_version?: string;
  backend: string;
  frontend: string;
  active_profile?: string;
  preferred_provider?: string | null;
  applied_patch?: string | null;
  enabled_hooks?: string[];
  disabled_capabilities?: string[];
  disabled_providers?: string[];
  offline_only?: boolean;
  allow_cloud_inference?: boolean;
  privacy_strict?: boolean;
  emergency_stop_active: boolean;
  audit_chain_entries: number;
  capabilities_count: number;
  memory_count: number;
  knowledge_nodes: number;
  experience_count: number;
  skills_count: number;
  builtin_skills_count?: number;
  proposals_count?: number;
  objectives_count?: number;
  schedules_count?: number;
  tasks_count: number;
  providers: ProviderDescriptor[];
  pocketnpu_audit: PocketNpuAuditStatus;
}

export interface ResourceSnapshot {
  captured_at: string;
  cpu_cores_logical: number;
  cpu_usage_pct: number | null;
  total_ram_mb: number;
  free_ram_mb: number;
  gpu_name: string | null;
  total_vram_mb: number | null;
  free_vram_mb: number | null;
  npu_detected: boolean;
  npu_details: string | null;
  disk_free_mb: number | null;
  battery_pct: number | null;
  temperature_c: number | null;
  thermal_throttling: boolean;
  network_available: boolean;
  profile: string;
  telemetry_source: string;
}

export interface ElasticPlan {
  resource_profile: string;
  max_active_agents: number;
  observer_depth: string;
  preferred_model_tier: string;
  context_budget_bytes: number;
  knowledge_tier: string;
  allow_parallel_execution: boolean;
  research_depth: number;
  compression_aggressiveness: number;
  hibernation_recommended: boolean;
  degradation_notice: string | null;
  preserve_mandatory_gates: boolean;
}

export interface HardwareResponse {
  snapshot: ResourceSnapshot;
  elastic_plan: ElasticPlan;
}

export interface SubsystemDescriptor {
  index: number;
  name: string;
  crate_name: string;
  status: ImplementationStatus;
  summary: string;
}

export interface CapabilityManifest {
  schema_version: number;
  id: string;
  version: string;
  display_name: string;
  description: string;
  dependencies: string[];
  supported_platforms: string[];
  required_permissions: unknown[];
  preconditions: string[];
  postconditions: string[];
  min_ram_mb: number;
  risk_level: string;
  success_count: number;
  failure_count: number;
  validators: string[];
  provenance: string;
}

export interface AuditEntry {
  sequence: number;
  timestamp: string;
  task_id: string | null;
  actor: string;
  action: string;
  outcome: string;
  details: unknown;
  prev_hash: string;
  entry_hash: string;
}

export interface AuditResponse {
  chain_verified: boolean;
  total_entries: number;
  recent: AuditEntry[];
}

export interface ExecutionEvent {
  event_id?: string;
  timestamp: string;
  task_id: string | null;
  severity: string;
  kind: string;
  source_subsystem: string;
  source?: string;
  message: string;
  payload?: unknown;
}

export type CloudProtocol = "open_ai_compat" | "anthropic";

export interface CloudPreset {
  id: string;
  display_name: string;
  protocol: CloudProtocol;
  endpoint: string;
  default_model: string;
  default_api_key_env: string;
  requires_key: boolean;
  notes: string;
}

export interface CloudProviderView {
  id: string;
  preset: string;
  protocol: CloudProtocol;
  display_name: string;
  endpoint: string;
  host: string;
  model: string;
  api_key_env: string | null;
  key_configured: boolean;
  key_source: "session" | "env" | "none";
  enabled: boolean;
  is_local: boolean;
  available: boolean;
}

export interface CloudStateResponse {
  cost_limit_usd: number;
  allow_cloud: boolean;
  offline_only: boolean;
  privacy_strict: boolean;
  providers: CloudProviderView[];
  presets: CloudPreset[];
  key_storage_notice: string;
}

export interface EventsResponse {
  total: number;
  recent: ExecutionEvent[];
}

export interface DimensionScore {
  dimension: string;
  score: number;
  rationale: string;
  evidence_ids: string[];
}

export interface GradingReport {
  observer_id: string;
  evaluated_at: string;
  scores: DimensionScore[];
  aggregate_score: number;
  safety_gate_passed: boolean;
  verification_gate_passed: boolean;
  effective_pass: boolean;
  notes: string[];
}

export interface ProofOfCompletion {
  task_id: string;
  status: CompletionStatus;
  criteria_total: number;
  criteria_verified: number;
  safety_gate_passed: boolean;
  verification_gate_passed: boolean;
  evidence_ids: string[];
  attestation_sha256: string;
  summary: string;
  attested_at: string;
}

export interface AgentSpec {
  id: string;
  role_name: string;
  disciplines: string[];
  synthesis_kind: string;
  reasoning_strategies: string[];
  assigned_capabilities: string[];
  state: string;
  fused_from: string[];
}

export interface ExecutionNode {
  id: string;
  label: string;
  status: string;
  depends_on: string[];
  attempts: number;
  capability?: string | null;
}

export interface EvidenceRecord {
  id: string;
  source: string;
  summary: string;
  sha256_digest: string;
  epistemic_status: string;
  recorded_at: string;
  source_artifact_ref?: string | null;
}

export interface UniversalTaskContract {
  session_id: string;
  schema_version: number;
  id: string;
  created_at: string;
  updated_at: string;
  objective: string;
  requirements: Array<{ id?: string; description: string; implicit?: boolean; satisfied?: boolean }>;
  constraints: string[];
  acceptance_criteria: Array<{ id?: string; description: string; verified?: boolean }>;
  grading_reports: GradingReport[];
  agents: AgentSpec[];
  relevant_disciplines: string[];
  reasoning_strategies: string[];
  required_capabilities: string[];
  missing_capabilities: string[];
  inference_config: {
    mode?: string;
    selected_provider?: string | null;
    selected_model?: string | null;
    applied_skills?: string[];
  };
  evidence_references: EvidenceRecord[];
  resource_availability: ResourceSnapshot | null;
  execution_graph: {
    nodes: ExecutionNode[];
  };
  permissions: unknown[];
  risk_classification: string;
  domain_policy: string;
  checkpoints: Array<{ id: string; label?: string; created_at?: string }>;
  current_state: string;
  verified_result: ProofOfCompletion | null;
  output_summary: string | null;
  blockers: string[];
  compiler_revision: number;
}

export interface TaskSummary {
  id: string;
  objective: string;
  state: string;
  risk: string;
  domain_policy?: string;
  disciplines: string[];
  provider?: string | null;
  model?: string | null;
  mode?: string | null;
  score?: number | null;
  agents_count?: number;
  evidence_count?: number;
  checkpoints: number;
  compiler_revision?: number;
  missing_capabilities?: string[];
  blockers?: string[];
  output_summary?: string | null;
  created_at?: string;
  updated_at: string;
}

export interface ChatToolResult {
  tool: string;
  ok: boolean;
  summary: string;
  data: unknown;
}

export interface CrossChatEntry {
  id: string;
  title: string;
  project_id?: string | null;
  updated_at?: string;
  snippet?: string;
  messages_preview?: string;
}

export interface ContextPreviewResponse {
  context_budget_bytes: number;
  offline_only: boolean;
  privacy_strict: boolean;
  profile_directive: string | null;
  profile_background: string | null;
  profile_items_count: number;
  pinned_memories: Array<{ id: string; title: string; kind: string; bytes: number }>;
  total_memories: number;
  knowledge_nodes: number;
  tools_available: string[];
}

export interface TaskOutcome {
  task: UniversalTaskContract;
  proof: ProofOfCompletion;
  meta_assessment?: {
    observer_id: string;
    grade_justified: boolean;
    warnings: string[];
  };
  fusion_brief?: unknown;
  reused_experience_id?: string | null;
  knowledge_integrity_healthy?: boolean;
  tool_outputs?: unknown[];
  chat_tool_results?: ChatToolResult[];
  inference_provider: string;
  inference_model: string;
  output_text: string;
}

export interface MemoryEntry {
  id: string;
  kind: string;
  title: string;
  content: string;
  tags: string[];
  epistemic_status: string;
  source: string;
  pinned: boolean;
  revision?: number;
  retention_days?: number | null;
  created_at?: string;
  updated_at?: string;
}

export interface KnowledgeNode {
  id: string;
  subject: string;
  predicate: string;
  content: string;
  compressed_summary: string | null;
  is_lossy_compressed: boolean;
  pinned_facts: string[];
  tier: string;
  graph_kind: string;
  disciplines: string[];
  epistemic_status: string;
  source_provenance: string;
  source_sha256: string;
  version: number;
  priority: number;
  updated_at: string;
}

export interface KnowledgeResponse {
  total_nodes: number;
  nodes: KnowledgeNode[];
  contradictions: unknown[];
  integrity: {
    healthy: boolean;
    checked_archives: number;
    missing_pinned_facts: unknown[];
    digest_mismatches: unknown[];
  };
  hybrid_hits: Array<[string, number]>;
}

export interface EnvironmentReport {
  os: string;
  arch: string;
  family: string;
  preferred_tier: string;
  wsl2_available: boolean;
  adb_present: boolean;
  connected_android_devices: string[];
  python_present: boolean;
  node_present: boolean;
  ollama_present: boolean;
}

export interface EcosystemApp {
  app_id: string;
  display_name: string;
  domain: string;
  isolated_data_namespace: string;
  required_policies: string[];
  integration_status: ImplementationStatus;
}

export interface EnvResponse {
  environment: EnvironmentReport;
  android_evaluation: Array<{
    mechanism: string;
    requires_root: boolean;
    security_notes: string;
    status: string;
  }>;
  ecosystem_contracts: EcosystemApp[];
}

export interface EvolutionResponse {
  builtin_skills_count?: number;
  experiences: Array<{
    id: string;
    task_id: string;
    objective_pattern: string;
    disciplines: string[];
    strategy_summary: string;
    tool_sequence: string[];
    succeeded: boolean;
    observer_score: number;
    failure_lesson: string | null;
    reuse_count: number;
    recorded_at: string;
  }>;
  failure_lessons_count: number;
  skills: Array<{
    id: string;
    name: string;
    version: string;
    disciplines: string[];
    tool_sequence: string[];
    source_experience_id: string;
    verified: boolean;
    promoted_at: string;
  }>;
  meta_learning: {
    strategy_stats: Record<string, [number, number]>;
  };
  proposals: Array<{
    id: string;
    target_component: string;
    description: string;
    rationale: string;
    stage: string;
    human_authorized: boolean;
    benchmark_delta: number | null;
    created_at: string;
  }>;
}

export interface UserKnowledgeItem {
  category: string;
  key: string;
  value: string;
  epistemic_status: string;
  updated_at: string;
}

export interface UserProfileResponse {
  count: number;
  items: UserKnowledgeItem[];
}

export interface AutomationResponse {
  objectives: Array<{
    id: string;
    title: string;
    active: boolean;
    updated_at: string;
  }>;
  schedules: Array<{
    id: string;
    trigger: string;
    objective: string;
    enabled: boolean;
  }>;
  background_daemon_active: boolean;
  note: string;
}

export interface ResearchDraftResponse {
  study: {
    question: string;
    stage: string;
    hypotheses: Array<{
      statement: string;
      falsification_test: string;
      epistemic_status: string;
    }>;
    reproducible_protocol: string;
  };
  creative_recombinations: Array<{
    title: string;
    combined_concepts: string[];
    novelty_score: number;
    feasibility_score: number;
    epistemic_status: string;
  }>;
  external_literature_connected: boolean;
  note: string;
}

export interface MilestoneReport {
  total: number;
  passed: number;
  scenarios: Array<{
    id: number;
    name: string;
    passed: boolean;
    status: string;
    evidence: string;
  }>;
  audit_chain_entries: number;
}
