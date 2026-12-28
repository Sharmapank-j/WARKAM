import type {
  AuditResponse,
  AutomationResponse,
  CapabilityManifest,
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
  if (res.ok && (
    (path === "/api/status" && !Array.isArray(body.providers)) ||
    (path === "/api/health" && typeof body.status !== "string") ||
    (path === "/api/tasks" && init?.method === "POST" &&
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

export const warkamApi = {
  projects: () => apiJson<{names: string[]}>("/api/projects"),
  createProject: (name: string) => apiJson<{name: string}>("/api/projects", post({name})),
  history: () => apiJson<{messages: SavedMessage[]}>("/api/conversations"),
  reviews: (id: string) => apiJson<{entries: Entry[]}>(`/api/tasks/${encodeURIComponent(id)}/reviews`),
  review: (id: string, body: unknown) => apiJson<Entry>(`/api/tasks/${encodeURIComponent(id)}/reviews`,post(body)),
  gguf: () => apiJson<{models: string[]; ready: boolean}>("/api/models/gguf"),
  loadGGUF: (name: string) => apiJson<{model: string}>("/api/models/gguf",post({name})),
  specialists: (models: string[]) => apiJson<{models: string[]}>("/api/models/specialists",post({models})),
  localModels: () => apiJson<{models: string[]}>("/api/models/local"),
  loadModel: (name: string) => apiJson<{model: string}>("/api/models/local", {
    method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify({name}),
  }),
  health: () => apiJson<{ status: string; version: string; ui_bundle: string }>("/api/health"),
  status: () => apiJson<StatusResponse>("/api/status"),
  hardware: () => apiJson<HardwareResponse>("/api/hardware"),
  capabilities: () => apiJson<CapabilityManifest[]>("/api/capabilities"),
  audit: () => apiJson<AuditResponse>("/api/audit"),
  trace: (id: string) => apiJson<{
    schema_version: 1;
    task_id: string;
    state: string;
    calls: number;
    limit: number;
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
  runTask: (payload: {
    objective: string;
    mode?: string;
    preferred_provider?: string;
    history?: string;
    session?: string;
    intelligence_depth?: IntelligenceDepth;
    max_inference_calls?: number;
    output_format?: OutputFormat;
  }) =>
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
  deleteMemory: (id: string) =>
    apiJson<{ deleted: boolean; id: string }>(`/api/memory/${encodeURIComponent(id)}`, {
      method: "DELETE",
    }),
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
