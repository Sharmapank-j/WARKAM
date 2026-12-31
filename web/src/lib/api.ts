import type {
  AuditResponse,
  AutomationResponse,
  CapabilityManifest,
  CloudProtocol,
  CloudStateResponse,
  ContextPreviewResponse,
  CrossChatEntry,
  EnvResponse,
  EventsResponse,
  EvolutionResponse,
  HardwareResponse,
  IntelligenceDepth,
  KnowledgeResponse,
  MemoryEntry,
  MilestoneReport,
  OutputFormat,
  ResearchDraftResponse,
  StatusResponse,
  SubsystemDescriptor,
  TaskOutcome,
  TaskSummary,
  UniversalTaskContract,
  UserProfileResponse,
} from "@/types/contracts";

export class ApiError extends Error {
  status: number;
  constructor(message: string, status: number) {
    super(message);
    this.name = "ApiError";
    this.status = status;
  }
}

async function apiJson<T>(path: string, init?: RequestInit): Promise<T> {
  const headers = new Headers(init?.headers);
  headers.set("X-Warkam-Project", project);
  const res = await fetch(path, {...init, headers, cache: "no-store"});
  const json = res.headers.get("content-type")?.toLowerCase().includes("application/json");
  const body = json ? await res.json().catch(() => null) : null;
  if (!body || typeof body !== "object") {
    throw new ApiError("Invalid server response. Check the WARKAM runtime and retry.", res.status);
  }
  const accepted = res.status === 202 && /^tsk_[a-f0-9-]+$/.test(body.task_id);
  if (res.ok && (
    (path === "/api/status" && !Array.isArray(body.providers)) ||
    (path === "/api/health" && typeof body.status !== "string") ||
    (path === "/api/tasks" && init?.method === "POST" && !accepted &&
      (!body.task?.id || !body.proof?.status || typeof body.output_text !== "string"))
  )) throw new ApiError("Incompatible runtime response. Check the server version.", res.status);
  if (!res.ok) {
    const msg =
      typeof (body as { error?: string }).error === "string"
        ? (body as { error: string }).error
        : `HTTP ${res.status} on ${path}`;
    throw new ApiError(msg, res.status);
  }
  return body as T;
}

export const project = new URLSearchParams(location.search).get("project") || "default";
export type SavedMessage = {session: string; id: string; objective: string; answer: string; created: string; state: string};
type Entry = {sequence: number; timestamp: string; outcome: string; details: {proof: string; reviewer: string; basis: string}};
const post = (body: unknown) => ({method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify(body)});

export type EngineId = "llama-cpp" | "pocketnpu";
export type Engine = {
  id: EngineId; ready: boolean; installed: boolean; disabled: boolean; active: string | null;
  vision?: boolean; mtmd_ready?: boolean;
  package: { url: string; sha256: string; size: number } | null;
};
type ModelLibrary = {
  platform: string; models: string[]; projectors?: string[]; projector_pairs?: Record<string, string>;
  mtmd_ready?: boolean; ready: boolean; engines: Engine[]; sizes: Record<string, number>;
};

export function transferResource(file: File, engine: EngineId | undefined, progress: (n: number) => void) {
  const xhr = new XMLHttpRequest();
  const done = new Promise<void>((resolve, reject) => {
    const kind = engine ? "runtimes" : "models";
    xhr.open("POST", "/api/resources/" + kind + "?name=" + encodeURIComponent(engine ?? file.name));
    xhr.setRequestHeader("X-Warkam-Project", project);
    xhr.setRequestHeader("Content-Type", "application/octet-stream");
    xhr.responseType = "json";
    xhr.upload.onprogress = e => progress(Math.round(e.loaded / Math.max(1, file.size) * 100));
    xhr.onload = () => xhr.status === 201 ? resolve() : reject(new Error(xhr.response?.error ?? "Import failed. Check free disk space."));
    xhr.onerror = () => reject(new Error("Transfer interrupted. Check the local runtime and retry."));
    xhr.onabort = () => reject(new Error("Transfer stopped. Refresh the library to check its status."));
    xhr.send(file);
  });
  return { done, cancel: () => xhr.abort() };
}

export type Skill = { id: string; name: string; stage: string };
type RunInput = {
    skills?: string[];
    images?: string[];
    objective: string;
    mode?: string;
    preferred_provider?: string;
    history?: string;
    messages?: Array<{ role: "user" | "assistant"; content: string }>;
    project_context?: string;
    cross_chats?: CrossChatEntry[];
    session?: string;
    intelligence_depth?: IntelligenceDepth;
    max_inference_calls?: number;
    output_format?: OutputFormat;
    syntax_check?: boolean;
    peer_feedback?: boolean;
    web_research?: boolean;
    search_provider?: string;
};

export interface SearchProviderInfo {
  id: "auto" | "wikipedia" | "duckduckgo" | "google_cse";
  display_name: string;
  available: boolean;
  requires_key: boolean;
  free_tier: boolean;
  notes: string;
}

export interface BrowserElement {
  ref: number;
  tag: string;
  role: string;
  text: string;
  href?: string | null;
  input_type?: string | null;
  placeholder?: string | null;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface BrowserSnapshot {
  running: boolean;
  browser_binary: string | null;
  url: string;
  title: string;
  scroll_x: number;
  scroll_y: number;
  scroll_height: number;
  inner_height: number;
  viewport_width: number;
  viewport_height: number;
  cursor_x?: number;
  cursor_y?: number;
  last_action?: string | null;
  cursor_seq?: number;
  text_excerpt: string;
  elements: BrowserElement[];
  screenshot_png_base64: string | null;
  captcha_detected: boolean;
  captcha_reason: string | null;
}

export const warkamApi = {
  projects: () => apiJson<{names: string[]}>("/api/projects"),
  createProject: (name: string) => apiJson<{name: string}>("/api/projects", post({name})),
  history: () => apiJson<{messages: SavedMessage[]}>("/api/conversations"),
  reviews: (id: string) => apiJson<{entries: Entry[]}>(`/api/tasks/${encodeURIComponent(id)}/reviews`),
  review: (id: string, body: unknown) => apiJson<Entry>(`/api/tasks/${encodeURIComponent(id)}/reviews`,post(body)),
  gguf: () => apiJson<ModelLibrary>("/api/models/gguf"),
  loadGGUF: (name: string, engine: EngineId, mmproj?: string, textOnly = false) =>
    apiJson<{model: string; mmproj?: string | null; vision?: boolean}>("/api/models/gguf", post({name, engine, mmproj, text_only:textOnly})),
  remove: (kind: "models" | "runtimes" | "active", name: string) =>
    apiJson<{removed: string}>("/api/resources/" + kind, {...post({name}), method: "DELETE"}),
  specialists: (models: string[]) => apiJson<{models: string[]}>("/api/models/specialists",post({models})),
  vision: (provider?: string) =>
    apiJson<{model: string; provider?: string; vision: boolean}>(
      `/api/models/vision${provider && provider !== "auto" ? `?provider=${encodeURIComponent(provider)}` : ""}`
    ),
  localModels: () => apiJson<{models: string[]}>("/api/models/local"),
  loadModel: (name: string) => apiJson<{model: string}>("/api/models/local", {
    method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify({name}),
  }),
  cloudModels: () => apiJson<CloudStateResponse>("/api/models/cloud"),
  setCloudPolicy: (allow_cloud: boolean, cost_limit_usd: number) =>
    apiJson<CloudStateResponse>("/api/models/cloud/policy", post({ allow_cloud, cost_limit_usd })),
  saveCloudModel: (payload: {
    id?: string;
    preset: string;
    protocol: CloudProtocol;
    display_name: string;
    endpoint: string;
    model: string;
    api_key_env?: string;
    api_key?: string;
    enabled: boolean;
  }) => apiJson<{ id: string; state: CloudStateResponse }>("/api/models/cloud", post(payload)),
  testCloudModel: (payload: {
    id?: string;
    preset?: string;
    protocol?: CloudProtocol;
    endpoint?: string;
    model?: string;
    api_key_env?: string;
    api_key?: string;
  }) =>
    apiJson<{ ok: boolean; model: string; latency_ms: number; tokens_used: number; reply: string }>(
      "/api/models/cloud/test",
      post(payload)
    ),
  fetchCloudRemoteModels: (payload: {
    id?: string;
    preset?: string;
    protocol?: CloudProtocol;
    endpoint?: string;
    api_key_env?: string;
    api_key?: string;
  }) => apiJson<{ models: string[] }>("/api/models/cloud/list-models", post(payload)),
  removeCloudModel: (id: string) =>
    apiJson<CloudStateResponse>(`/api/models/cloud/${encodeURIComponent(id)}`, {
      method: "DELETE",
    }),
  clearCloudKey: (id: string) =>
    apiJson<CloudStateResponse>(`/api/models/cloud/${encodeURIComponent(id)}/clear-key`, {
      method: "POST",
    }),
  inspectWat: (wat: string) =>
    apiJson<{exports: {name: string; params: string[]; results: string[]}[]}>(
      "/api/sandbox/wasm/inspect", post({wat})
    ),
  runWasmSandbox: (payload: {
    module_base64?: string;
    wat?: string;
    export: string;
    args?: number[];
    fuel_limit?: number;
  }) =>
    apiJson<{
      module_sha256: string;
      export: string;
      results: Array<number | null>;
      fuel_limit: number;
      fuel_consumed: number;
      duration_ms: number;
    }>("/api/sandbox/wasm", post(payload)),
  checkCode: (payload: { code: string; language: string; python_ast?: boolean }) =>
    apiJson<{
      ok: boolean;
      language: string;
      repetition_detected: boolean;
      unclosed_fence: boolean;
      ast_checked: boolean;
      warnings: string[];
    }>("/api/code/check", post(payload)),
  ingestMultimodal: (payload: { filename: string; mime_type?: string; data_base64: string }) =>
    apiJson<{
      artifact: {
        id: string;
        modality: string;
        mime_type: string;
        source_ref: string;
        sha256_digest: string;
        byte_len: number;
        metadata: Record<string, unknown>;
        preview_text: string | null;
      };
      extracted_text: string | null;
      truncated: boolean;
      notes: string[];
      capabilities_missing: string[];
    }>("/api/multimodal/ingest", post(payload)),
  imageConfig: () =>
    apiJson<{
      allow_cloud: boolean;
      backend: {
        preset: string;
        display_name: string;
        endpoint: string;
        model: string;
        api_key_env: string | null;
        is_local: boolean;
        key_configured: boolean;
        key_source: "session" | "env" | "none";
        available: boolean;
      } | null;
      presets: Array<{
        id: string;
        display_name: string;
        endpoint: string;
        default_model: string;
        default_api_key_env: string;
        is_local: boolean;
        notes: string;
      }>;
      allowed_sizes: string[];
    }>("/api/images/config"),
  saveImageConfig: (payload: {
    preset: string;
    display_name: string;
    endpoint: string;
    model: string;
    api_key_env?: string;
    api_key?: string;
  }) => apiJson<ReturnType<typeof warkamApi.imageConfig> extends Promise<infer T> ? T : never>("/api/images/config", post(payload)),
  removeImageConfig: () =>
    apiJson<ReturnType<typeof warkamApi.imageConfig> extends Promise<infer T> ? T : never>("/api/images/config", { method: "DELETE" }),
  clearImageKey: () =>
    apiJson<ReturnType<typeof warkamApi.imageConfig> extends Promise<infer T> ? T : never>("/api/images/config/clear-key", { method: "POST" }),
  generateImage: (payload: { prompt: string; size?: string; confirmed_endpoint?: string; estimated_usd?: number }) =>
    apiJson<{
      mime_type: string;
      image_base64: string;
      provider: string;
      model: string;
      latency_ms: number;
      revised_prompt?: string | null;
    }>("/api/images/generate", post(payload)),
  searchProviders: () =>
    apiJson<{ providers: SearchProviderInfo[] }>("/api/search/providers"),
  browserState: () =>
    apiJson<{ available: boolean; privacy_strict: boolean; state: BrowserSnapshot }>(
      "/api/browser/state"
    ),
  browserStart: () => apiJson<BrowserSnapshot>("/api/browser/start", post({})),
  browserStop: () => apiJson<{ running: boolean }>("/api/browser/stop", post({})),
  browserNavigate: (url: string) =>
    apiJson<BrowserSnapshot>("/api/browser/navigate", post({ url })),
  browserAction: (payload: {
    action:
      | "navigate"
      | "scroll"
      | "click"
      | "double_click"
      | "right_click"
      | "move"
      | "hover"
      | "drag"
      | "type"
      | "key"
      | "back"
      | "forward"
      | "reload"
      | "screenshot";
    direction?: "up" | "down" | "left" | "right" | "top" | "bottom";
    amount?: number;
    ref?: number;
    x?: number;
    y?: number;
    to_x?: number;
    to_y?: number;
    delta_x?: number;
    delta_y?: number;
    text?: string;
    submit?: boolean;
    key?: string;
    url?: string;
  }) => apiJson<{ summary: string; state: BrowserSnapshot }>("/api/browser/action", post(payload)),
  browserAgentStep: (payload: { goal: string; provider?: string }) =>
    apiJson<{
      done: boolean;
      paused_for_captcha?: boolean;
      action_taken: string;
      provider?: string;
      reason: string;
      state: BrowserSnapshot;
    }>("/api/browser/agent-step", post(payload)),
  health: () => apiJson<{ status: string; version: string; ui_bundle: string }>("/api/health"),
  status: () => apiJson<StatusResponse>("/api/status"),
  hardware: () => apiJson<HardwareResponse>("/api/hardware"),
  skills: () => apiJson<{ skills: Skill[]; limit: number }>("/api/skills"),
  capabilities: () => apiJson<CapabilityManifest[]>("/api/capabilities"),
  audit: () => apiJson<AuditResponse>("/api/audit"),
  trace: (id: string) => apiJson<{
    schema_version: 1;
    running: boolean;
    team_active: boolean;
    task_id: string;
    state: string;
    calls: number;
    limit: number;
    skills?: { mode: string; reason: string; steps: Skill[]; bytes: number } | null;
    blood?: {
      mode: "idle" | "independent" | "synthesis_only" | "peer_review";
      review_tokens: number;
      received: number;
      withheld: number;
      peer_transfers: number;
      synthesis_notes: number;
      bytes: number;
    } | null;
    plan: { reviewers: number; reason: string } | null;
    total: number;
    steps: Array<{ sequence: number; source: string; kind: string; severity: string; timestamp: string }>;
  }>(`/api/tasks/${encodeURIComponent(id)}/trace`),
  events: () => apiJson<EventsResponse>("/api/events"),
  subsystems: () => apiJson<SubsystemDescriptor[]>("/api/subsystems"),
  architecture: () => apiJson<Record<string, unknown>>("/api/architecture"),
  env: () => apiJson<EnvResponse>("/api/env"),
  tasks: () => apiJson<{ total: number; tasks: TaskSummary[] }>("/api/tasks"),
  task: (id: string) => apiJson<UniversalTaskContract>(`/api/tasks/${encodeURIComponent(id)}`),
  startTask: (payload: RunInput) =>
    apiJson<TaskOutcome | {task_id:string}>("/api/tasks",post({...payload,async_run:true,preview:true})),
  runTask: (payload: RunInput) =>
    apiJson<TaskOutcome>("/api/tasks", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    }),
  rollbackTask: (id: string) =>
    apiJson<UniversalTaskContract>(`/api/tasks/${encodeURIComponent(id)}/rollback`, {
      method: "POST",
    }),
  cancelTask: (id: string) =>
    apiJson<UniversalTaskContract>(`/api/tasks/${encodeURIComponent(id)}/cancel`, {
      method: "POST",
    }),
  sendDirective: (id: string, directive: Record<string, unknown>) =>
    apiJson<{ accepted: boolean; task_id: string; directive_kind: string }>(
      `/api/tasks/${encodeURIComponent(id)}/directives`,
      post(directive)
    ),
  blackboard: (id: string) =>
    apiJson<{ task_id: string; artifacts: Array<Record<string, unknown>>; conflicts: Array<Record<string, unknown>> }>(
      `/api/tasks/${encodeURIComponent(id)}/blackboard`
    ),
  memory: (q?: string) =>
    apiJson<{ count: number; entries: MemoryEntry[] }>(
      `/api/memory${q ? `?q=${encodeURIComponent(q)}` : ""}`
    ),
  addMemory: (payload: {
    title: string;
    content: string;
    kind: string;
    pinned?: boolean;
    epistemic_status?: string;
  }) =>
    apiJson<MemoryEntry>("/api/memory", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    }),
  updateMemory: (
    id: string,
    payload: {
      title?: string;
      content?: string;
      kind?: string;
      pinned?: boolean;
      epistemic_status?: string;
      retention_days?: number | null;
    }
  ) =>
    apiJson<MemoryEntry>(`/api/memory/${encodeURIComponent(id)}`, {
      method: "PATCH",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    }),
  exportMemory: () =>
    apiJson<{ schema: string; entries: MemoryEntry[] }>("/api/memory/export"),
  deleteMemory: (id: string) =>
    apiJson<{ deleted: boolean; id: string }>(`/api/memory/${encodeURIComponent(id)}`, {
      method: "DELETE",
    }),
  deleteKnowledge: (id: string) =>
    apiJson<{ deleted: boolean; id: string }>(`/api/knowledge/${encodeURIComponent(id)}`, {
      method: "DELETE",
    }),
  contextPreview: () => apiJson<ContextPreviewResponse>("/api/context/preview"),
  exportUserProfile: () =>
    apiJson<{ schema: string; items: UserProfileResponse["items"] }>("/api/user-profile/export"),
  knowledge: (q?: string) =>
    apiJson<KnowledgeResponse>(`/api/knowledge${q ? `?q=${encodeURIComponent(q)}` : ""}`),
  addKnowledge: (payload: {
    subject: string;
    predicate: string;
    content: string;
    source?: string;
    epistemic_status?: string;
  }) =>
    apiJson<Record<string, unknown>>("/api/knowledge", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    }),
  evolution: () => apiJson<EvolutionResponse>("/api/evolution"),
  proposeEvolution: (payload: {
    target_component: string;
    description: string;
    rationale: string;
  }) =>
    apiJson<Record<string, unknown>>("/api/evolution/proposals", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    }),
  automation: () => apiJson<AutomationResponse>("/api/automation"),
  userProfile: () => apiJson<UserProfileResponse>("/api/user-profile"),
  upsertUserProfile: (payload: {
    category: string;
    key: string;
    value: string;
    epistemic_status?: string;
  }) =>
    apiJson<UserProfileResponse>("/api/user-profile", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    }),
  deleteUserProfile: (category: string, key: string) =>
    apiJson<UserProfileResponse & { deleted: boolean }>(
      `/api/user-profile/${encodeURIComponent(category)}/${encodeURIComponent(key)}`,
      { method: "DELETE" }
    ),
  addObjective: (title: string) =>
    apiJson<Record<string, unknown>>("/api/automation/objectives", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ title }),
    }),
  addSchedule: (trigger: string, objective: string) =>
    apiJson<Record<string, unknown>>("/api/automation/schedules", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ trigger, objective }),
    }),
  draftResearch: (question: string, concepts: string[] = []) =>
    apiJson<ResearchDraftResponse>("/api/research/draft", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ question, concepts }),
    }),
  runDemo: () => apiJson<MilestoneReport>("/api/demo", { method: "POST" }),
  setEmergencyStop: (active: boolean) =>
    apiJson<{ active: boolean }>("/api/security/emergency-stop", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ active }),
    }),
};
