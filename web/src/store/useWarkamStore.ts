import { project } from "@/lib/api";
import { create } from "zustand";
import { persist } from "zustand/middleware";
import type {
  IntelligenceDepth,
  NavId,
  OutputFormat,
  TaskOutcome,
  WorkspaceLayout,
} from "@/types/contracts";

export type ThemeMode = "dark" | "light" | "amoled" | "system";
export type AccentPreset = "periwinkle" | "mint" | "ice" | "amber" | "rose";
export type DensityMode = "compact" | "comfortable" | "spacious";
export type FontChoice = "inter" | "system" | "mono";
export type TextSize = "sm" | "md" | "lg";

export interface ChatTurn {
  id: string;
  role: "user" | "assistant";
  text: string;
  createdAt: string;
  pending?: boolean;
  error?: string;
  errorStatus?: number;
  outcome?: TaskOutcome;
  saved?: import("@/lib/api").SavedMessage;
  attachments?: Array<{ name: string; size: number; kind: string }>;
  meta?: {
    depth: IntelligenceDepth;
    provider: string;
    outputFormat: OutputFormat;
  };
}

export interface LocalAttachment {
  id: string;
  name: string;
  size: number;
  kind: string;
  textContent?: string;
}

export const ALL_NAV_IDS: NavId[] = [
  "chat",
  "projects",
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
  "tasks",
  "observer",
  "agents",
  "knowledge",
  "research",
  "studio",
  "models",
  "resources",
  "security",
  "settings",
];

interface WarkamState {
  // Navigation & layout
  activeView: NavId;
  sidebarCollapsed: boolean;
  mobileDrawerOpen: boolean;
  showAllNav: boolean;
  hiddenNavIds: NavId[];
  commandPaletteOpen: boolean;

  // Appearance tokens
  theme: ThemeMode;
  accent: AccentPreset;
  density: DensityMode;
  font: FontChoice;
  textSize: TextSize;

  // Adaptive workspace settings
  workspaceLayout: WorkspaceLayout;
  autoWorkspace: boolean;
  requireApprovalForWrite: boolean;

  // Composer state
  intelligenceDepth: IntelligenceDepth;
  preferredProvider: string;
  outputFormat: OutputFormat;
  webResearchRequested: boolean;
  deviceActionPreview: boolean;
  attachments: LocalAttachment[];

  // Active conversation & selection
  turns: ChatTurn[];
  recentChats: ChatTurn[][];
  sessionEpoch: number;
  resumeChat: (id: string) => void;
  forgetChat: (id: string) => void;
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

  setTheme: (t: ThemeMode) => void;
  setAccent: (a: AccentPreset) => void;
  setDensity: (d: DensityMode) => void;
  setFont: (f: FontChoice) => void;
  setTextSize: (s: TextSize) => void;

  setWorkspaceLayout: (l: WorkspaceLayout) => void;
  setAutoWorkspace: (v: boolean) => void;
  setRequireApprovalForWrite: (v: boolean) => void;

  setIntelligenceDepth: (d: IntelligenceDepth) => void;
  setPreferredProvider: (p: string) => void;
  setOutputFormat: (f: OutputFormat) => void;
  setWebResearchRequested: (v: boolean) => void;
  setDeviceActionPreview: (v: boolean) => void;
  addAttachment: (att: LocalAttachment) => void;
  removeAttachment: (id: string) => void;
  clearAttachments: () => void;

  addTurn: (turn: ChatTurn) => void;
  replaceTurn: (id: string, next: Partial<ChatTurn>) => void;
  setTurns: (turns: ChatTurn[]) => void;
  resetSession: () => void;
  setSelectedTaskId: (id: string | null) => void;
  setInspectorTurnId: (id: string | null) => void;
  setStudioCode: (code: string) => void;
  setStudioLanguage: (lang: string) => void;
  setStudioMarkdown: (md: string) => void;
  resetPreferences: () => void;
}

// Keep only a bounded set of conversations in this window. Never persist prompts in preferences.
function switchChat(state: WarkamState, id?: string): Partial<WarkamState> {
  if (state.turns.some(turn => turn.pending)) return {};
  const next = id ? state.recentChats.find(chat => chat[0]?.id === id) : [];
  if (!next) return {};
  const others = state.recentChats.filter(chat => chat !== next);
  return {
    recentChats: state.turns.length ? [state.turns, ...others].slice(0, 12) : others,
    turns: next,
    sessionEpoch: state.sessionEpoch + 1,
    attachments: [],
    selectedTaskId: next.slice().reverse().find(turn => turn.outcome)?.outcome?.task.id ?? null,
    inspectorTurnId: null,
    mobileDrawerOpen: false,
    activeView: "chat",
  };
}

const DEFAULT_HIDDEN = ALL_NAV_IDS.filter((id) => !DEFAULT_PINNED_NAV.includes(id));

export const useWarkamStore = create<WarkamState>()(
  persist(
    (set) => ({
      activeView: "chat",
      sidebarCollapsed: false,
      mobileDrawerOpen: false,
      showAllNav: false,
      hiddenNavIds: DEFAULT_HIDDEN,
      commandPaletteOpen: false,

      theme: "dark",
      accent: "periwinkle",
      density: "comfortable",
      font: "inter",
      textSize: "md",

      workspaceLayout: "conversational",
      autoWorkspace: false,
      requireApprovalForWrite: true,

      intelligenceDepth: "adaptive",
      preferredProvider: "auto",
      outputFormat: "auto",
      webResearchRequested: false,
      deviceActionPreview: false,
      attachments: [],

      turns: [],
      recentChats: [],
      sessionEpoch: 0,
      selectedTaskId: null,
      inspectorTurnId: null,
      studioCode: `// warkam Studio Artifact\nexport function computeThermalBudget(powerMw: number, resistanceCPerW: number): number {\n  return Number((powerMw * 0.001 * resistanceCPerW).toFixed(3));\n}\n`,
      studioLanguage: "typescript",
      studioMarkdown: `# Working Artifact\n\nUse this space to draft specifications, research syntheses, and structured deliverables alongside warkam.\n\n- Verified facts remain separate from hypotheses.\n- Export anytime as Markdown, code, or JSON.\n`,

      setActiveView: (activeView) => set({ activeView, mobileDrawerOpen: false }),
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

      setTheme: (theme) => set({ theme }),
      setAccent: (accent) => set({ accent }),
      setDensity: (density) => set({ density }),
      setFont: (font) => set({ font }),
      setTextSize: (textSize) => set({ textSize }),

      setWorkspaceLayout: (workspaceLayout) => set({ workspaceLayout }),
      setAutoWorkspace: (autoWorkspace) => set({ autoWorkspace }),
      setRequireApprovalForWrite: (requireApprovalForWrite) => set({ requireApprovalForWrite }),

      setIntelligenceDepth: (intelligenceDepth) => set({ intelligenceDepth }),
      setPreferredProvider: (preferredProvider) => set({ preferredProvider }),
      setOutputFormat: (outputFormat) => set({ outputFormat }),
      setWebResearchRequested: (webResearchRequested) => set({ webResearchRequested }),
      setDeviceActionPreview: (deviceActionPreview) => set({ deviceActionPreview }),
      addAttachment: (att) => set((s) => ({ attachments: [...s.attachments, att] })),
      removeAttachment: (id) => set((s) => ({ attachments: s.attachments.filter((a) => a.id !== id) })),
      clearAttachments: () => set({ attachments: [] }),

      addTurn: (turn) => set((s) => ({ turns: [...s.turns, turn] })),
      replaceTurn: (id, next) =>
        set((s) => ({
          turns: s.turns.map((t) => (t.id === id ? { ...t, ...next } : t)),
        })),
      setTurns: (turns) => set({ turns }),
      resetSession: () => set((s) => switchChat(s)),
      resumeChat: (id) => set((s) => switchChat(s, id)),
      forgetChat: (id) => set((s) => ({
        recentChats: s.recentChats.filter(chat => chat[0]?.id !== id),
      })),
      setSelectedTaskId: (selectedTaskId) => set({ selectedTaskId }),
      setInspectorTurnId: (inspectorTurnId) => set({ inspectorTurnId }),
      setStudioCode: (studioCode) => set({ studioCode }),
      setStudioLanguage: (studioLanguage) => set({ studioLanguage }),
      setStudioMarkdown: (studioMarkdown) => set({ studioMarkdown }),
      resetPreferences: () =>
        set({
          theme: "dark",
          accent: "periwinkle",
          density: "comfortable",
          font: "inter",
          textSize: "md",
          workspaceLayout: "conversational",
          autoWorkspace: false,
          hiddenNavIds: DEFAULT_HIDDEN,
          showAllNav: false,
          sidebarCollapsed: false,
        }),
    }),
    {
      name: project === "default" ? "warkam_ui_v01" : "warkam_ui_v01_" + project,
      partialize: (s) => ({
        theme: s.theme,
        accent: s.accent,
        density: s.density,
        font: s.font,
        textSize: s.textSize,
        workspaceLayout: s.workspaceLayout,
        autoWorkspace: s.autoWorkspace,
        hiddenNavIds: s.hiddenNavIds,
        showAllNav: s.showAllNav,
        sidebarCollapsed: s.sidebarCollapsed,
        requireApprovalForWrite: s.requireApprovalForWrite,
        intelligenceDepth: s.intelligenceDepth,
        preferredProvider: s.preferredProvider,
        outputFormat: s.outputFormat,

        studioLanguage: s.studioLanguage,

      }),
    }
  )
);
