import { Suspense, lazy, useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { warkamApi } from "@/lib/api";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Sidebar } from "@/components/layout/Sidebar";
import { TopBar } from "@/components/layout/TopBar";
import { CommandPalette } from "@/components/layout/CommandPalette";
import { LoadingState, OfflineBanner } from "@/components/shared/StateBlocks";
import { TooltipProvider } from "@/components/ui/controls";
import { ChatView } from "@/views/ChatView";

// Lazy-load secondary views so the initial Conversational home bundle stays fast & lightweight.
const ProjectsView = lazy(() => import("@/views/ProjectsView").then((m) => ({ default: m.ProjectsView })));
const HistoryView = lazy(() => import("@/views/HistoryView").then((m) => ({ default: m.HistoryView })));
const TasksView = lazy(() => import("@/views/TasksView").then((m) => ({ default: m.TasksView })));
const ObserverView = lazy(() => import("@/views/ObserverView").then((m) => ({ default: m.ObserverView })));
const AgentsView = lazy(() => import("@/views/AgentsView").then((m) => ({ default: m.AgentsView })));
const KnowledgeView = lazy(() => import("@/views/KnowledgeView").then((m) => ({ default: m.KnowledgeView })));
const ResearchView = lazy(() => import("@/views/ResearchView").then((m) => ({ default: m.ResearchView })));
const StudioView = lazy(() => import("@/views/StudioView").then((m) => ({ default: m.StudioView })));
const DeveloperView = lazy(() => import("@/views/DeveloperView").then((m) => ({ default: m.DeveloperView })));
const BrowserView = lazy(() => import("@/views/BrowserView").then((m) => ({ default: m.BrowserView })));
const DevicesView = lazy(() => import("@/views/DevicesView").then((m) => ({ default: m.DevicesView })));
const ResourcesView = lazy(() => import("@/views/ResourcesView").then((m) => ({ default: m.ResourcesView })));
const ModelsView = lazy(() => import("@/views/ModelsView").then((m) => ({ default: m.ModelsView })));
const CapabilitiesView = lazy(() => import("@/views/CapabilitiesView").then((m) => ({ default: m.CapabilitiesView })));
const AutomationView = lazy(() => import("@/views/AutomationView").then((m) => ({ default: m.AutomationView })));
const EvolutionView = lazy(() => import("@/views/EvolutionView").then((m) => ({ default: m.EvolutionView })));
const SecurityView = lazy(() => import("@/views/SecurityView").then((m) => ({ default: m.SecurityView })));
const SettingsView = lazy(() => import("@/views/SettingsView").then((m) => ({ default: m.SettingsView })));

export default function App() {
  const qc = useQueryClient();
  const {
    activeView,
    setActiveView,
    theme,
    accent,
    customAccentHex,
    density,
    radiusPreset,
    font,
    textSize,
    reduceMotion,
  } = useWarkamStore();
  const [systemDark, setSystemDark] = useState(() => matchMedia("(prefers-color-scheme: dark)").matches);
  useEffect(() => {
    const media = matchMedia("(prefers-color-scheme: dark)");
    const update = () => setSystemDark(media.matches);
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, []);

  // Sync design tokens and live system theme onto <html> root.
  useEffect(() => {
    const root = document.documentElement;
    const resolvedTheme =
      theme === "system"
        ? systemDark
          ? "dark"
          : "light"
        : theme;
    root.dataset.theme = resolvedTheme;
    root.dataset.accent = accent;
    root.dataset.density = density;
    root.dataset.radius = radiusPreset;
    root.dataset.font = font;
    root.dataset.textSize = textSize;
    root.dataset.reduceMotion = reduceMotion ? "true" : "false";

    if (customAccentHex && /^#[0-9a-fA-F]{6}$/.test(customAccentHex)) {
      const ri = parseInt(customAccentHex.slice(1, 3), 16);
      const gi = parseInt(customAccentHex.slice(3, 5), 16);
      const bi = parseInt(customAccentHex.slice(5, 7), 16);
      const lum = (0.2126 * ri + 0.7152 * gi + 0.0722 * bi) / 255;
      root.style.setProperty("--wk-accent", customAccentHex);
      root.style.setProperty("--wk-accent-rgb", `${ri} ${gi} ${bi}`);
      root.style.setProperty("--wk-accent-ink", lum > 0.56 ? "#0E0F12" : "#FFFFFF");
      root.style.setProperty("--wk-accent-ink-rgb", lum > 0.56 ? "14 15 18" : "255 255 255");
    } else {
      root.style.removeProperty("--wk-accent");
      root.style.removeProperty("--wk-accent-rgb");
      root.style.removeProperty("--wk-accent-ink");
      root.style.removeProperty("--wk-accent-ink-rgb");
    }
  }, [theme, accent, customAccentHex, density, radiusPreset, font, textSize, reduceMotion, systemDark]);

  // Android asks the page to unwind its own UI before leaving the workspace.
  useEffect(() => {
    const back = (event: Event) => {
      const ui = useWarkamStore.getState();
      const dialogs = document.querySelectorAll<HTMLElement>('[role="dialog"][data-state="open"]');
      const modal = dialogs[dialogs.length - 1];
      if (modal) {
        const close = modal.querySelector<HTMLButtonElement>('[aria-label="Close dialog"], [aria-label="Close navigation"]');
        if (close) close.click();
        else document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
      } else if (ui.commandPaletteOpen) ui.setCommandPaletteOpen(false);
      else if (ui.mobileDrawerOpen) ui.setMobileDrawerOpen(false);
      else if (ui.activeView !== "chat") ui.setActiveView("chat");
      else if (ui.inspectorTurnId) ui.setInspectorTurnId(null);
      else return;
      event.preventDefault();
    };
    window.addEventListener("warkam:back", back);
    return () => window.removeEventListener("warkam:back", back);
  }, []);

  // Keyboard shortcuts: Alt+1..8 for core views.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.altKey && !e.ctrlKey && !e.metaKey) {
        const map: Record<string, typeof activeView> = {
          "1": "chat",
          "2": "projects",
          "3": "history",
          "4": "tasks",
          "5": "observer",
          "6": "agents",
          "7": "knowledge",
          "8": "research",
        };
        const target = map[e.key];
        if (target) {
          e.preventDefault();
          setActiveView(target);
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [setActiveView]);

  const statusQuery = useQuery({
    queryKey: ["status"],
    queryFn: warkamApi.status,
    refetchInterval: 15000,
    retry: 1,
  });

  const estopMut = useMutation({
    mutationFn: () => warkamApi.setEmergencyStop(!(statusQuery.data?.emergency_stop_active ?? false)),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["status"] });
      qc.invalidateQueries({ queryKey: ["audit"] });
    },
  });

  const online = statusQuery.isSuccess;

  const renderView = () => {
    switch (activeView) {
      case "chat":
        return <ChatView status={statusQuery.data} online={online} />;
      case "projects":
        return <ProjectsView />;
      case "history":
        return <HistoryView />;
      case "tasks":
        return <TasksView />;
      case "observer":
        return <ObserverView />;
      case "agents":
        return <AgentsView />;
      case "knowledge":
        return <KnowledgeView />;
      case "research":
        return <ResearchView />;
      case "studio":
        return <StudioView />;
      case "developer":
        return <DeveloperView />;
      case "browser":
        return <BrowserView />;
      case "devices":
        return <DevicesView />;
      case "resources":
        return <ResourcesView />;
      case "models":
        return <ModelsView />;
      case "capabilities":
        return <CapabilitiesView />;
      case "automation":
        return <AutomationView />;
      case "evolution":
        return <EvolutionView />;
      case "security":
        return <SecurityView />;
      case "settings":
        return <SettingsView />;
    }
  };

  return (
    <TooltipProvider delayDuration={300}>
      <div className="wk-window flex h-screen w-full overflow-hidden bg-bg text-text">
        <Sidebar status={statusQuery.data} />
        <div className="flex min-w-0 flex-1 flex-col">
          <TopBar status={statusQuery.data} online={online} />
          {statusQuery.isError && (
            <OfflineBanner onRetry={() => statusQuery.refetch()} />
          )}
          <main className="min-h-0 flex-1 overflow-y-auto">
            <Suspense fallback={<div className="p-6"><LoadingState label="Loading module…" /></div>}>
              {renderView()}
            </Suspense>
          </main>
        </div>
        <CommandPalette onToggleEstop={() => estopMut.mutate()} />
      </div>
    </TooltipProvider>
  );
}
