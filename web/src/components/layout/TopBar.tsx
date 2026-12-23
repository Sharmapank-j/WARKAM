import {
  Command,
  LayoutGrid,
  Menu,
  MessageSquare,
  Moon,
  ShieldAlert,
  SlidersHorizontal,
  Sun,
} from "lucide-react";
import { navItemById } from "@/lib/navigation";
import { useWarkamStore, type ThemeMode } from "@/store/useWarkamStore";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/utils";
import type { StatusResponse, WorkspaceLayout } from "@/types/contracts";

const THEME_CYCLE: ThemeMode[] = ["dark", "amoled", "light", "system"];

export function TopBar({
  status,
  online,
}: {
  status?: StatusResponse;
  online: boolean;
}) {
  const {
    activeView,
    setActiveView,
    workspaceLayout,
    setWorkspaceLayout,
    setMobileDrawerOpen,
    setCommandPaletteOpen,
    theme,
    setTheme,
  } = useWarkamStore();

  const current = navItemById(activeView);
  const nextTheme = THEME_CYCLE[(THEME_CYCLE.indexOf(theme) + 1) % THEME_CYCLE.length];

  const layouts: Array<{ id: WorkspaceLayout; label: string; icon: typeof MessageSquare }> = [
    { id: "conversational", label: "Chat", icon: MessageSquare },
    { id: "professional", label: "Pro", icon: LayoutGrid },
    { id: "advanced", label: "Control", icon: SlidersHorizontal },
  ];

  return (
    <header className="flex h-12 shrink-0 items-center justify-between gap-2 border-b border-border bg-surface px-3">
      <div className="flex min-w-0 items-center gap-2">
        <Button
          variant="ghost"
          size="icon"
          className="md:hidden"
          aria-label="Open navigation menu"
          onClick={() => setMobileDrawerOpen(true)}
        >
          <Menu className="h-4 w-4" />
        </Button>
        <div className="flex min-w-0 items-center gap-2">
          <span className="truncate text-sm font-semibold text-text">{current.label}</span>
          <span className="hidden truncate text-xs text-muted lg:inline">
            {current.description}
          </span>
        </div>
        {status?.emergency_stop_active ? (
          <Button variant="danger" size="sm" onClick={() => setActiveView("security")}>
            <ShieldAlert className="h-3.5 w-3.5" /> E-Stop Active
          </Button>
        ) : null}
      </div>

      <div className="flex shrink-0 items-center gap-1.5">
        {/* Adaptive Workspace Switcher */}
        <div
          role="group"
          aria-label="Adaptive workspace layout"
          className="hidden items-center rounded-control border border-border bg-bg p-0.5 sm:flex"
        >
          {layouts.map((l) => {
            const Icon = l.icon;
            const active = workspaceLayout === l.id;
            return (
              <button
                key={l.id}
                type="button"
                onClick={() => {
                  setWorkspaceLayout(l.id);
                  if (activeView !== "chat") setActiveView("chat");
                }}
                className={cn(
                  "flex items-center gap-1 rounded-md px-2 py-1 text-xs font-medium transition-colors",
                  active ? "bg-elevated text-text" : "text-muted hover:text-text"
                )}
              >
                <Icon className="h-3 w-3" />
                <span>{l.label}</span>
              </button>
            );
          })}
        </div>

        {/* Command Palette Trigger */}
        <Button
          variant="secondary"
          size="sm"
          onClick={() => setCommandPaletteOpen(true)}
          aria-label="Open command palette"
          className="hidden sm:inline-flex"
        >
          <Command className="h-3.5 w-3.5 text-muted" />
          <span className="text-xs text-muted">Jump</span>
          <kbd className="rounded border border-border bg-bg px-1 font-mono text-[10px] text-muted">
            Ctrl+K
          </kbd>
        </Button>

        {/* Quiet Connection Status Pill */}
        <Badge
          variant={online ? "verified" : "warn"}
          className="hidden sm:inline-flex"
          title={online ? "Connected to local Rust kernel" : "Backend unreachable"}
        >
          <span
            className={cn(
              "h-1.5 w-1.5 rounded-full",
              online ? "bg-verified" : "bg-warn"
            )}
          />
          {online ? "Local" : "Offline"}
        </Badge>

        {/* Quick Theme Cycle */}
        <Button
          variant="ghost"
          size="icon"
          onClick={() => setTheme(nextTheme)}
          aria-label={`Switch theme (current: ${theme})`}
          title={`Theme: ${theme} (click for ${nextTheme})`}
        >
          {theme === "light" ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
        </Button>
      </div>
    </header>
  );
}
