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
  const { activeView, setActiveView, theme, accent, density, font, textSize } = useWarkamStore();
  const [browserOnline, setBrowserOnline] = useState(
    typeof navigator !== "undefined" ? navigator.onLine : true
  );

  // Sync design tokens onto <html> root.
  useEffect(() => {
    const root = document.documentElement;
    const resolvedTheme =
      theme === "system"
        ? window.matchMedia("(prefers-color-scheme: dark)").matches
          ? "dark"
          : "light"
        : theme;
    root.dataset.theme = resolvedTheme;
    root.dataset.accent = accent;
    root.dataset.density = density;
    root.dataset.font = font;
    root.dataset.textSize = textSize;
  }, [theme, accent, density, font, textSize]);

  // Keyboard shortcuts: Alt+1..8 for core views.
  useEffect(() => {
    const onOnline = () => setBrowserOnline(true);
    const onOffline = () => setBrowserOnline(false);
    window.addEventListener("online", onOnline);
    window.addEventListener("offline", onOffline);

    const onKey = (e: KeyboardEvent) => {
      if (e.altKey && !e.ctrlKey && !e.metaKey) {
        const map: Record<string, typeof activeView> = {
          "1": "chat",
          "2": "projects",
          "3": "tasks",
          "4": "observer",
          "5": "agents",
          "6": "knowledge",
          "7": "research",
          "8": "studio",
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
      window.removeEventListener("online", onOnline);
      window.removeEventListener("offline", onOffline);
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

  const online = browserOnline && !statusQuery.isError;

  const renderView = () => {
    switch (activeView) {
      case "chat":
        return <ChatView status={statusQuery.data} online={online} />;
      case "projects":
        return <ProjectsView />;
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
      <div className="flex h-screen w-screen overflow-hidden bg-bg text-text">
        <Sidebar status={statusQuery.data} />
        <div className="flex min-w-0 flex-1 flex-col">
          <TopBar status={statusQuery.data} online={online} />
          {!online && (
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
