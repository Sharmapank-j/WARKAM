import { create, createStore } from "zustand";
import { persist } from "zustand/middleware";
import type {
  IntelligenceDepth,
  NavId,
  OutputFormat,
  TaskOutcome,
  WorkspaceLayout,
} from "@/types/contracts";
import { DEFAULT_VOICE_SETTINGS, type VoiceSettings } from "../lib/voice.ts";
import type { ChatBrowserIntent } from "../lib/browserIntent.ts";

// A draft lives only in memory. Keep keystrokes out of the persisted session store.
const createDraft = () => createStore(() => ({ text: "" }));

export type ThemeMode = "dark" | "midnight" | "amoled" | "light" | "system";
export type AccentPreset = "periwinkle" | "mint" | "ice" | "amber" | "rose";
export type DensityMode = "compact" | "comfortable" | "spacious";
export type FontChoice = "inter" | "system" | "mono";
export type TextSize = "sm" | "md" | "lg";
export type RadiusPreset = "sharp" | "balanced" | "rounded";
export type ContentWidth = "focused" | "wide" | "full";

export interface StarterPrompt {
  id: string;
  title: string;
  sub: string;
  prompt: string;
}

export interface ChatTurn {
  id: string;
  role: "user" | "assistant";
  text: string;
  createdAt: string;
  pending?: boolean;
  runId?: string;
  error?: string;
  errorStatus?: number;
  steps?: Array<{
    sequence: number;
    kind: string;
    severity?: string;
    source?: string;
    message?: string;
    role?: string;
    model?: string;
    timestamp?: string;
  }>;
  outcome?: TaskOutcome;
  generatedImage?: {
    mime_type: string;
    image_base64: string;
    provider: string;
    model: string;
    latency_ms: number;
    revised_prompt?: string | null;
  };
  svgFallback?: boolean;
  browserApproval?: {
    status: "pending" | "approved" | "denied";
    intent: ChatBrowserIntent;
    commandText: string;
  };
  attachments?: Array<{ name: string; size: number; kind: string }>;
  meta?: {
    depth: IntelligenceDepth;
    provider: string;
    outputFormat: OutputFormat;
  };
}

export interface UserProject {
  id: string;
  name: string;
  description: string;
  instructions?: string;
  shareContext?: boolean;
  color: string;
  createdAt: string;
  updatedAt: string;
}

export interface SavedSession {
  id: string;
  title: string;
  customTitle?: boolean;
  projectId: string | null;
  createdAt: string;
  updatedAt: string;
  turns: ChatTurn[];
}

export interface LocalAttachment {
  id: string;
  name: string;
  size: number;
  kind: string;
  textContent?: string;
  detail?: string;
  image?: string;
}

export const ALL_NAV_IDS: NavId[] = [
  "chat",
  "projects",
  "history",
  "tasks",
  "observer",
  "agents",
  "knowledge",
  "research",
  "studio",
  "developer",
  "browser",
  "devices",
  "resources",
  "models",
  "capabilities",
  "automation",
  "evolution",
  "security",
  "settings",
];

const DEFAULT_PINNED_NAV: NavId[] = [
  "chat",
  "projects",
  "history",
  "models",
  "knowledge",
  "research",
  "studio",
  "settings",
];

export const DEFAULT_STARTERS: StarterPrompt[] = [];

interface WarkamState {
  // Navigation & layout
  activeView: NavId;
  sidebarCollapsed: boolean;
  mobileDrawerOpen: boolean;
  showAllNav: boolean;
  hiddenNavIds: NavId[];
  commandPaletteOpen: boolean;

  // Appearance & personalization tokens
  userDisplayName: string;
  theme: ThemeMode;
  accent: AccentPreset;
  customAccentHex: string | null;
  density: DensityMode;
  radiusPreset: RadiusPreset;
  contentWidth: ContentWidth;
  font: FontChoice;
  textSize: TextSize;
  showStarterCards: boolean;
  showShortcutsHints: boolean;
  showRecentHistory: boolean;
  reduceMotion: boolean;
  customStarters: StarterPrompt[];

  // Adaptive workspace settings
  workspaceLayout: WorkspaceLayout;
  autoWorkspace: boolean;
  requireApprovalForWrite: boolean;
  peerFeedback: boolean;
  setPeerFeedback: (enabled: boolean) => void;
  pythonSyntaxCheck: boolean;
  voiceSettings: VoiceSettings;
  browserPanelOpen: boolean;
  browserSessionAllowed: boolean;

  callLimit: number;
  setCallLimit: (value: number) => void;

  // Composer state
  intelligenceDepth: IntelligenceDepth;
  preferredProvider: string;
  outputFormat: OutputFormat;
  webResearchRequested: boolean;
  searchProvider: "auto" | "wikipedia" | "duckduckgo" | "google_cse";
  deviceActionPreview: boolean;
  draft: ReturnType<typeof createDraft>;
  attachments: LocalAttachment[];

  // Active conversation, user projects, saved local history & selection
  turns: ChatTurn[];
  activeSessionId: string | null;
  activeProjectId: string | null;
  homeRefreshSeed: number;
  projects: UserProject[];
  selectedProjectId: string | null;
  savedSessions: SavedSession[];
  selectedTaskId: string | null;
  inspectorTurnId: string | null;
  studioCode: string;
  studioLanguage: string;
  studioMarkdown: string;

  // Actions
  setActiveView: (view: NavId) => void;
  setSidebarCollapsed: (v: boolean) => void;
  setMobileDrawerOpen: (v: boolean) => void;
  setShowAllNav: (v: boolean) => void;
  toggleNavVisibility: (id: NavId) => void;
  setCommandPaletteOpen: (v: boolean) => void;

  setUserDisplayName: (name: string) => void;
  setTheme: (t: ThemeMode) => void;
  setAccent: (a: AccentPreset) => void;
  setCustomAccentHex: (hex: string | null) => void;
  setDensity: (d: DensityMode) => void;
  setRadiusPreset: (r: RadiusPreset) => void;
  setContentWidth: (w: ContentWidth) => void;
  setFont: (f: FontChoice) => void;
  setTextSize: (s: TextSize) => void;
  setShowStarterCards: (v: boolean) => void;
  setShowShortcutsHints: (v: boolean) => void;
  setShowRecentHistory: (v: boolean) => void;
  setReduceMotion: (v: boolean) => void;
  addStarter: (s: Omit<StarterPrompt, "id">) => void;
  removeStarter: (id: string) => void;
  resetStarters: () => void;

  setWorkspaceLayout: (l: WorkspaceLayout) => void;
  setAutoWorkspace: (v: boolean) => void;
  setRequireApprovalForWrite: (v: boolean) => void;
  setPythonSyntaxCheck: (v: boolean) => void;
  updateVoiceSettings: (patch: Partial<VoiceSettings>) => void;
  setBrowserPanelOpen: (v: boolean) => void;
  setBrowserSessionAllowed: (v: boolean) => void;

  setIntelligenceDepth: (d: IntelligenceDepth) => void;
  setPreferredProvider: (p: string) => void;
  setOutputFormat: (f: OutputFormat) => void;
  setWebResearchRequested: (v: boolean) => void;
  setSearchProvider: (p: "auto" | "wikipedia" | "duckduckgo" | "google_cse") => void;
  setDeviceActionPreview: (v: boolean) => void;
  addAttachment: (att: LocalAttachment) => void;
  removeAttachment: (id: string) => void;
  clearAttachments: () => void;

  addTurn: (turn: ChatTurn) => void;
  replaceTurn: (id: string, next: Partial<ChatTurn>) => void;
  setTurns: (turns: ChatTurn[]) => void;
  resetSession: () => void;
  startNewChatInProject: (projectId: string | null) => void;
  bumpHomeRefreshSeed: () => void;
  loadSession: (id: string) => void;
  renameSession: (id: string, title: string) => void;
  assignSessionProject: (sessionId: string, projectId: string | null) => void;
  deleteSavedSession: (id: string) => void;
  clearSavedSessions: () => void;
  createProject: (input: {
    name: string;
    description?: string;
    instructions?: string;
    shareContext?: boolean;
    color?: string;
  }) => string;
  updateProject: (
    id: string,
    patch: {
      name?: string;
      description?: string;
      instructions?: string;
      shareContext?: boolean;
      color?: string;
    }
  ) => void;
  deleteProject: (id: string, deleteChats?: boolean) => void;
  setSelectedProjectId: (id: string | null) => void;
  setSelectedTaskId: (id: string | null) => void;
  setInspectorTurnId: (id: string | null) => void;
  setStudioCode: (code: string) => void;
  setStudioLanguage: (lang: string) => void;
  setStudioMarkdown: (md: string) => void;
  importPreferences: (raw: Record<string, unknown>) => number;
  resetPreferences: () => void;
}

const DEFAULT_HIDDEN = ALL_NAV_IDS.filter((id) => !DEFAULT_PINNED_NAV.includes(id));

function deriveSessionTitle(turns: ChatTurn[]): string {
  const firstUser = turns.find((t) => t.role === "user");
  const text = firstUser?.text.trim() || "Untitled session";
  return text.length > 42 ? `${text.slice(0, 40)}…` : text;
}

function snapshotSessions(
  existing: SavedSession[],
  activeSessionId: string | null,
  activeProjectId: string | null,
  turns: ChatTurn[]
): SavedSession[] {
  const clean = turns;
  if (!clean.length) return existing;
  const now = new Date().toISOString();
  const id = activeSessionId ?? `ses_${Date.now()}`;
  const prev = existing.find((s) => s.id === id);
  const entry: SavedSession = {
    id,
    title: prev?.customTitle ? prev.title : deriveSessionTitle(clean),
    customTitle: prev?.customTitle,
    projectId: activeProjectId ?? prev?.projectId ?? null,
    createdAt: prev?.createdAt ?? now,
    updatedAt: now,
    turns: clean,
  };
  const rest = existing.filter((s) => s.id !== id);
  return [entry, ...rest];
}

const VALID_THEMES = new Set<ThemeMode>(["dark", "midnight", "amoled", "light", "system"]);
const VALID_ACCENTS = new Set<AccentPreset>(["periwinkle", "mint", "ice", "amber", "rose"]);
const VALID_DENSITIES = new Set<DensityMode>(["compact", "comfortable", "spacious"]);
const VALID_RADIUS = new Set<RadiusPreset>(["sharp", "balanced", "rounded"]);
const VALID_WIDTHS = new Set<ContentWidth>(["focused", "wide", "full"]);
const VALID_FONTS = new Set<FontChoice>(["inter", "system", "mono"]);
const VALID_TEXT_SIZES = new Set<TextSize>(["sm", "md", "lg"]);
const VALID_LAYOUTS = new Set<WorkspaceLayout>(["conversational", "professional", "advanced"]);

export const useWarkamStore = create<WarkamState>()(
  persist(
    (set) => ({
      activeView: "chat",
      sidebarCollapsed: false,
      mobileDrawerOpen: false,
      showAllNav: false,
      hiddenNavIds: DEFAULT_HIDDEN,
      commandPaletteOpen: false,

      userDisplayName: "",
      theme: "dark",
      accent: "periwinkle",
      customAccentHex: null,
      density: "comfortable",
      radiusPreset: "balanced",
      contentWidth: "focused",
      font: "inter",
      textSize: "md",
      showStarterCards: true,
      showShortcutsHints: true,
      showRecentHistory: false,
      reduceMotion: false,
      customStarters: DEFAULT_STARTERS,

      workspaceLayout: "conversational",
      autoWorkspace: true,
      requireApprovalForWrite: true,
      peerFeedback: true,
      setPeerFeedback: (peerFeedback) => set({peerFeedback}),
      pythonSyntaxCheck: false,
      voiceSettings: DEFAULT_VOICE_SETTINGS,
      browserPanelOpen: false,
      browserSessionAllowed: false,

      callLimit: 0,
      setCallLimit: (callLimit) => set({ callLimit }),
      intelligenceDepth: "adaptive",
      preferredProvider: "auto",
      outputFormat: "auto",
      webResearchRequested: false,
      searchProvider: "auto",
      deviceActionPreview: false,
      draft: createDraft(),
      attachments: [],

      turns: [],
      activeSessionId: null,
      activeProjectId: null,
      homeRefreshSeed: 1,
      projects: [],
      selectedProjectId: null,
      savedSessions: [],
      selectedTaskId: null,
      inspectorTurnId: null,
      studioCode: `// warkam Studio Artifact\nexport function computeThermalBudget(powerMw: number, resistanceCPerW: number): number {\n  return Number((powerMw * 0.001 * resistanceCPerW).toFixed(3));\n}\n`,
      studioLanguage: "typescript",
      studioMarkdown: `# Working Artifact\n\nUse this space to draft specifications, research syntheses, and structured deliverables alongside warkam.\n\n- Verified facts remain separate from hypotheses.\n- Export anytime as Markdown, code, or JSON.\n`,

      setActiveView: (activeView) =>
        set((s) => ({
          activeView,
          mobileDrawerOpen: false,
          homeRefreshSeed:
            activeView === "chat" && s.activeView !== "chat" && s.turns.length === 0
              ? s.homeRefreshSeed + 1
              : s.homeRefreshSeed,
        })),
      setSidebarCollapsed: (sidebarCollapsed) => set({ sidebarCollapsed }),
      setMobileDrawerOpen: (mobileDrawerOpen) => set({ mobileDrawerOpen }),
      setShowAllNav: (showAllNav) => set({ showAllNav }),
      toggleNavVisibility: (id) =>
        set((s) => {
          if (id === "chat" || id === "settings") return s;
          const hidden = s.hiddenNavIds.includes(id)
            ? s.hiddenNavIds.filter((x) => x !== id)
            : [...s.hiddenNavIds, id];
          return { hiddenNavIds: hidden };
        }),
      setCommandPaletteOpen: (commandPaletteOpen) => set({ commandPaletteOpen }),

      setUserDisplayName: (userDisplayName) => set({ userDisplayName: userDisplayName.slice(0, 48) }),
      setTheme: (theme) => set({ theme }),
      setAccent: (accent) => set({ accent, customAccentHex: null }),
      setCustomAccentHex: (hex) =>
        set({
          customAccentHex: hex && /^#[0-9a-fA-F]{6}$/.test(hex) ? hex.toUpperCase() : null,
        }),
      setDensity: (density) => set({ density }),
      setRadiusPreset: (radiusPreset) => set({ radiusPreset }),
      setContentWidth: (contentWidth) => set({ contentWidth }),
      setFont: (font) => set({ font }),
      setTextSize: (textSize) => set({ textSize }),
      setShowStarterCards: (showStarterCards) => set({ showStarterCards }),
      setShowShortcutsHints: (showShortcutsHints) => set({ showShortcutsHints }),
      setShowRecentHistory: (showRecentHistory) => set({ showRecentHistory }),
      setReduceMotion: (reduceMotion) => set({ reduceMotion }),
      addStarter: (starter) =>
        set((s) => ({
          customStarters: [
            ...s.customStarters,
            {
              id: `st_${Date.now()}`,
              title: starter.title.trim().slice(0, 48),
              sub: starter.sub.trim().slice(0, 120),
              prompt: starter.prompt.trim().slice(0, 500),
            },
          ].slice(0, 8),
        })),
      removeStarter: (id) =>
        set((s) => ({
          customStarters: s.customStarters.filter((x) => x.id !== id),
        })),
      resetStarters: () => set({ customStarters: DEFAULT_STARTERS }),

      setWorkspaceLayout: (workspaceLayout) => set({ workspaceLayout }),
      setAutoWorkspace: (autoWorkspace) => set({ autoWorkspace }),
      setRequireApprovalForWrite: (requireApprovalForWrite) => set({ requireApprovalForWrite }),
      setPythonSyntaxCheck: (pythonSyntaxCheck) => set({ pythonSyntaxCheck }),
      updateVoiceSettings: (patch) =>
        set((s) => ({ voiceSettings: { ...s.voiceSettings, ...patch } })),
      setBrowserPanelOpen: (browserPanelOpen) => set(s => ({
        browserPanelOpen, browserSessionAllowed: browserPanelOpen && s.browserSessionAllowed,
      })),
      setBrowserSessionAllowed: (browserSessionAllowed) => set({ browserSessionAllowed }),

      setIntelligenceDepth: (intelligenceDepth) => set({ intelligenceDepth }),
      setPreferredProvider: (preferredProvider) => set({ preferredProvider }),
      setOutputFormat: (outputFormat) => set({ outputFormat }),
      setWebResearchRequested: (webResearchRequested) => set({ webResearchRequested }),
      setSearchProvider: (searchProvider) => set({ searchProvider }),
      setDeviceActionPreview: (deviceActionPreview) => set({ deviceActionPreview }),
      addAttachment: (att) => set((s) => ({ attachments: [...s.attachments, att] })),
      removeAttachment: (id) =>
        set((s) => ({ attachments: s.attachments.filter((a) => a.id !== id) })),
      clearAttachments: () => set({ attachments: [] }),

      addTurn: (turn) =>
        set((s) => {
          const nextTurns = [...s.turns, turn];
          const nextSessionId = s.activeSessionId ?? `ses_${Date.now()}`;
          return {
            turns: nextTurns,
            activeSessionId: nextSessionId,
            savedSessions: snapshotSessions(s.savedSessions, nextSessionId, s.activeProjectId, nextTurns),
          };
        }),
      replaceTurn: (id, next) =>
        set((s) => {
          if (!s.turns.some(t => t.id === id)) {
            return {savedSessions:s.savedSessions.map(session => ({
              ...session, turns:session.turns.map(t => t.id === id ? {...t,...next} : t)
            }))};
          }
          const nextTurns = s.turns.map((t) => (t.id === id ? { ...t, ...next } : t));
          return {
            turns: nextTurns,
            savedSessions: snapshotSessions(
              s.savedSessions,
              s.activeSessionId,
              s.activeProjectId,
              nextTurns
            ),
          };
        }),
      setTurns: (turns) => set({ turns }),
      resetSession: () =>
        set((s) => ({
          savedSessions: snapshotSessions(
            s.savedSessions,
            s.activeSessionId,
            s.activeProjectId,
            s.turns
          ),
          turns: [],
          activeSessionId: null,
          browserSessionAllowed: false, browserPanelOpen: false,
          activeProjectId: null,
          homeRefreshSeed: s.homeRefreshSeed + 1,
          inspectorTurnId: null,
          attachments: [],
          draft: createDraft(),
          activeView: "chat",
          mobileDrawerOpen: false,
        })),
      startNewChatInProject: (projectId) =>
        set((s) => ({
          savedSessions: snapshotSessions(
            s.savedSessions,
            s.activeSessionId,
            s.activeProjectId,
            s.turns
          ),
          turns: [],
          activeSessionId: null,
          browserSessionAllowed: false, browserPanelOpen: false,
          activeProjectId: projectId,
          homeRefreshSeed: s.homeRefreshSeed + 1,
          inspectorTurnId: null,
          attachments: [],
          draft: createDraft(),
          activeView: "chat",
          mobileDrawerOpen: false,
        })),
      bumpHomeRefreshSeed: () =>
        set((s) => ({ homeRefreshSeed: s.homeRefreshSeed + 1 })),
      loadSession: (id) =>
        set((s) => {
          const target = s.savedSessions.find((x) => x.id === id);
          if (!target) return s;
          return {
            savedSessions: snapshotSessions(
              s.savedSessions,
              s.activeSessionId,
              s.activeProjectId,
              s.turns
            ),
            turns: target.turns,
            attachments: [],
            draft: createDraft(),
            activeSessionId: target.id,
            browserSessionAllowed: false, browserPanelOpen: false,
            activeProjectId: target.projectId ?? null,
            inspectorTurnId: null,
            activeView: "chat",
            mobileDrawerOpen: false,
          };
        }),
      renameSession: (id, title) =>
        set((s) => {
          const clean = title.trim().slice(0, 80);
          if (!clean) return s;
          return {
            savedSessions: s.savedSessions.map((ses) =>
              ses.id === id
                ? { ...ses, title: clean, customTitle: true, updatedAt: new Date().toISOString() }
                : ses
            ),
          };
        }),
      assignSessionProject: (sessionId, projectId) =>
        set((s) => ({
          savedSessions: s.savedSessions.map((ses) =>
            ses.id === sessionId
              ? { ...ses, projectId, updatedAt: new Date().toISOString() }
              : ses
          ),
          activeProjectId: s.activeSessionId === sessionId ? projectId : s.activeProjectId,
        })),
      deleteSavedSession: (id) =>
        set((s) => ({
          savedSessions: s.savedSessions.filter((x) => x.id !== id),
          activeSessionId: s.activeSessionId === id ? null : s.activeSessionId,
          activeProjectId: s.activeSessionId === id ? null : s.activeProjectId,
          turns: s.activeSessionId === id ? [] : s.turns,
          inspectorTurnId: s.activeSessionId === id ? null : s.inspectorTurnId,
          draft: s.activeSessionId === id ? createDraft() : s.draft,
          attachments: s.activeSessionId === id ? [] : s.attachments,
        })),
      clearSavedSessions: () =>
        set({
          savedSessions: [],
          activeSessionId: null,
          browserSessionAllowed: false, browserPanelOpen: false,
          activeProjectId: null,
          inspectorTurnId: null,
          turns: [],
          draft: createDraft(),
          attachments: [],
        }),
      createProject: (input) => {
        const id = `prj_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`;
        const now = new Date().toISOString();
        const project: UserProject = {
          id,
          name: input.name.trim().slice(0, 60),
          description: (input.description ?? "").trim().slice(0, 240),
          instructions: (input.instructions ?? "").trim().slice(0, 4000),
          shareContext: input.shareContext ?? true,
          color: input.color ?? "#A5BAFF",
          createdAt: now,
          updatedAt: now,
        };
        set((s) => ({
          projects: [project, ...s.projects],
          selectedProjectId: id,
        }));
        return id;
      },
      updateProject: (id, patch) =>
        set((s) => ({
          projects: s.projects.map((p) =>
            p.id === id
              ? {
                  ...p,
                  name: patch.name !== undefined ? patch.name.trim().slice(0, 60) : p.name,
                  description:
                    patch.description !== undefined
                      ? patch.description.trim().slice(0, 240)
                      : p.description,
                  instructions:
                    patch.instructions !== undefined
                      ? patch.instructions.trim().slice(0, 4000)
                      : p.instructions,
                  shareContext:
                    patch.shareContext !== undefined ? patch.shareContext : p.shareContext,
                  color: patch.color ?? p.color,
                  updatedAt: new Date().toISOString(),
                }
              : p
          ),
        })),
      deleteProject: (id, deleteChats = false) =>
        set((s) => {
          const nextProjects = s.projects.filter((p) => p.id !== id);
          const nextSessions = deleteChats
            ? s.savedSessions.filter((ses) => ses.projectId !== id)
            : s.savedSessions.map((ses) =>
                ses.projectId === id ? { ...ses, projectId: null } : ses
              );
          const clearActive = s.activeProjectId === id;
          return {
            projects: nextProjects,
            savedSessions: nextSessions,
            selectedProjectId:
              s.selectedProjectId === id ? (nextProjects[0]?.id ?? null) : s.selectedProjectId,
            activeProjectId: clearActive ? null : s.activeProjectId,
            activeSessionId: deleteChats && clearActive ? null : s.activeSessionId,
            turns: deleteChats && clearActive ? [] : s.turns,
            draft: deleteChats && clearActive ? createDraft() : s.draft,
            attachments: deleteChats && clearActive ? [] : s.attachments,
            inspectorTurnId: deleteChats && clearActive ? null : s.inspectorTurnId,
          };
        }),
      setSelectedProjectId: (selectedProjectId) => set({ selectedProjectId }),
      setSelectedTaskId: (selectedTaskId) => set({ selectedTaskId }),
      setInspectorTurnId: (inspectorTurnId) => set({ inspectorTurnId }),
      setStudioCode: (studioCode) => set({ studioCode }),
      setStudioLanguage: (studioLanguage) => set({ studioLanguage }),
      setStudioMarkdown: (studioMarkdown) => set({ studioMarkdown }),
      importPreferences: (raw) => {
        const patch: Partial<WarkamState> = {};
        let applied = 0;
        if (typeof raw.userDisplayName === "string") {
          patch.userDisplayName = raw.userDisplayName.slice(0, 48);
          applied += 1;
        }
        if (typeof raw.theme === "string" && VALID_THEMES.has(raw.theme as ThemeMode)) {
          patch.theme = raw.theme as ThemeMode;
          applied += 1;
        }
        if (typeof raw.accent === "string" && VALID_ACCENTS.has(raw.accent as AccentPreset)) {
          patch.accent = raw.accent as AccentPreset;
          applied += 1;
        }
        if (
          raw.customAccentHex === null ||
          (typeof raw.customAccentHex === "string" && /^#[0-9a-fA-F]{6}$/.test(raw.customAccentHex))
        ) {
          patch.customAccentHex =
            typeof raw.customAccentHex === "string" ? raw.customAccentHex.toUpperCase() : null;
          applied += 1;
        }
        if (typeof raw.density === "string" && VALID_DENSITIES.has(raw.density as DensityMode)) {
          patch.density = raw.density as DensityMode;
          applied += 1;
        }
        if (
          typeof raw.radiusPreset === "string" &&
          VALID_RADIUS.has(raw.radiusPreset as RadiusPreset)
        ) {
          patch.radiusPreset = raw.radiusPreset as RadiusPreset;
          applied += 1;
        }
        if (
          typeof raw.contentWidth === "string" &&
          VALID_WIDTHS.has(raw.contentWidth as ContentWidth)
        ) {
          patch.contentWidth = raw.contentWidth as ContentWidth;
          applied += 1;
        }
        if (typeof raw.font === "string" && VALID_FONTS.has(raw.font as FontChoice)) {
          patch.font = raw.font as FontChoice;
          applied += 1;
        }
        if (typeof raw.textSize === "string" && VALID_TEXT_SIZES.has(raw.textSize as TextSize)) {
          patch.textSize = raw.textSize as TextSize;
          applied += 1;
        }
        if (
          typeof raw.workspaceLayout === "string" &&
          VALID_LAYOUTS.has(raw.workspaceLayout as WorkspaceLayout)
        ) {
          patch.workspaceLayout = raw.workspaceLayout as WorkspaceLayout;
          applied += 1;
        }
        if (typeof raw.autoWorkspace === "boolean") {
          patch.autoWorkspace = raw.autoWorkspace;
          applied += 1;
        }
        if (typeof raw.showStarterCards === "boolean") {
          patch.showStarterCards = raw.showStarterCards;
          applied += 1;
        }
        if (typeof raw.showShortcutsHints === "boolean") {
          patch.showShortcutsHints = raw.showShortcutsHints;
          applied += 1;
        }
        if (typeof raw.reduceMotion === "boolean") {
          patch.reduceMotion = raw.reduceMotion;
          applied += 1;
        }
        if (Array.isArray(raw.hiddenNavIds)) {
          patch.hiddenNavIds = raw.hiddenNavIds.filter(
            (id): id is NavId =>
              typeof id === "string" &&
              id !== "chat" &&
              id !== "settings" &&
              ALL_NAV_IDS.includes(id as NavId)
          );
          applied += 1;
        }
        if (Array.isArray(raw.customStarters)) {
          const valid = raw.customStarters
            .filter(
              (s): s is StarterPrompt =>
                Boolean(s) &&
                typeof s === "object" &&
                typeof (s as StarterPrompt).title === "string" &&
                typeof (s as StarterPrompt).prompt === "string"
            )
            .slice(0, 8)
            .map((s, idx) => ({
              id: typeof s.id === "string" && s.id ? s.id : `st_imp_${idx}`,
              title: s.title.slice(0, 48),
              sub: typeof s.sub === "string" ? s.sub.slice(0, 120) : "",
              prompt: s.prompt.slice(0, 500),
            }));
          if (valid.length > 0) {
            patch.customStarters = valid;
            applied += 1;
          }
        }
        if (applied > 0) set(patch);
        return applied;
      },
      resetPreferences: () =>
        set({
          userDisplayName: "",
          theme: "dark",
          accent: "periwinkle",
          customAccentHex: null,
          density: "comfortable",
          radiusPreset: "balanced",
          contentWidth: "focused",
          font: "inter",
          textSize: "md",
          showStarterCards: true,
          showShortcutsHints: true,
          showRecentHistory: false,
          reduceMotion: false,
          customStarters: DEFAULT_STARTERS,
          workspaceLayout: "conversational",
          autoWorkspace: true,
          hiddenNavIds: DEFAULT_HIDDEN,
          showAllNav: false,
          sidebarCollapsed: false,
        }),
    }),
    {
      name: new URLSearchParams(location.search).get("project") && new URLSearchParams(location.search).get("project") !== "default"
        ? "warkam_ui_v01_" + new URLSearchParams(location.search).get("project")
        : "warkam_ui_v01",
      version: 5,
      migrate: (persisted, version) => {
        if (persisted && typeof persisted === "object") {
          const p = persisted as Partial<WarkamState>;
          if (version < 2) {
            const legacyDemoIds = new Set([
              "st_synthesis",
              "st_math",
              "st_safety",
              "st_hardware",
            ]);
            if (Array.isArray(p.customStarters)) {
              p.customStarters = p.customStarters.filter((s) => !legacyDemoIds.has(s.id));
            }
          }
          if (version < 3) {
            p.showRecentHistory = false;
          }
          if (version < 4) {
            if (!Array.isArray(p.projects)) p.projects = [];
            if (Array.isArray(p.savedSessions)) {
              p.savedSessions = p.savedSessions.map((ses) => ({
                ...ses,
                projectId: ses.projectId ?? null,
                createdAt: ses.createdAt ?? ses.updatedAt ?? new Date().toISOString(),
              }));
            }
            if (Array.isArray(p.hiddenNavIds)) {
              p.hiddenNavIds = p.hiddenNavIds.filter((id) => id !== "history");
            }
          }
          if (version < 5) {
            p.hiddenNavIds = DEFAULT_HIDDEN;
            p.showAllNav = false;
          }
          return p;
        }
        return persisted;
      },
      partialize: (s) => ({
        ...(s.turns.some(t => t.pending && t.runId) ? {
          activeSessionId:s.activeSessionId,activeProjectId:s.activeProjectId,turns:s.turns,
        } : {}),
        userDisplayName: s.userDisplayName,
        theme: s.theme,
        accent: s.accent,
        customAccentHex: s.customAccentHex,
        density: s.density,
        radiusPreset: s.radiusPreset,
        contentWidth: s.contentWidth,
        font: s.font,
        textSize: s.textSize,
        showStarterCards: s.showStarterCards,
        showShortcutsHints: s.showShortcutsHints,
        showRecentHistory: s.showRecentHistory,
        reduceMotion: s.reduceMotion,
        customStarters: s.customStarters,
        workspaceLayout: s.workspaceLayout,
        autoWorkspace: s.autoWorkspace,
        hiddenNavIds: s.hiddenNavIds,
        showAllNav: s.showAllNav,
        sidebarCollapsed: s.sidebarCollapsed,
        requireApprovalForWrite: s.requireApprovalForWrite,
        peerFeedback: s.peerFeedback,
        pythonSyntaxCheck: s.pythonSyntaxCheck,
        voiceSettings: s.voiceSettings,
        intelligenceDepth: s.intelligenceDepth,
        preferredProvider: s.preferredProvider,
        outputFormat: s.outputFormat,
        projects: s.projects,
        selectedProjectId: s.selectedProjectId,
        savedSessions: s.savedSessions.map(session => ({
          ...session,
          turns: session.turns
            .filter(t => !t.pending || !!t.runId)
            .map(t => t.generatedImage ? { ...t, generatedImage: undefined, text: t.text || "[Generated raster image — transient, not persisted in browser storage]" } : t),
        })),
        studioCode: s.studioCode,
        studioLanguage: s.studioLanguage,
        studioMarkdown: s.studioMarkdown,
      }),
    }
  )
);
