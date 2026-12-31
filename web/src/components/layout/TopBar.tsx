import { ModelPicker } from "@/views/ModelLibrary";
import {
  Command,
  LayoutGrid,
  Menu,
  MessageSquare,
  Moon,
  ShieldAlert,
  SlidersHorizontal,
  Search,
  SquarePen,
  ArrowLeft,
  Sun,
} from "lucide-react";
import { navItemById } from "@/lib/navigation";
import { useWarkamStore, type ThemeMode } from "@/store/useWarkamStore";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/utils";
import type { StatusResponse, WorkspaceLayout } from "@/types/contracts";

const THEME_CYCLE: ThemeMode[] = ["dark", "midnight", "amoled", "light", "system"];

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
    userDisplayName,
    resetSession,
    turns,
  } = useWarkamStore();
  const userInitial = userDisplayName.trim().slice(0, 1).toUpperCase();

  const current = navItemById(activeView);
  const nextTheme = THEME_CYCLE[(THEME_CYCLE.indexOf(theme) + 1) % THEME_CYCLE.length];

  const layouts: Array<{ id: WorkspaceLayout; label: string; icon: typeof MessageSquare }> = [
    { id: "conversational", label: "Chat", icon: MessageSquare },
    { id: "professional", label: "Pro", icon: LayoutGrid },
    { id: "advanced", label: "Control", icon: SlidersHorizontal },
  ];

  const isChat = activeView === "chat";

  return (
    <header
      className={cn(
        "wk-topbar flex h-14 shrink-0 items-center justify-between gap-2 px-4 backdrop-blur-md transition-colors",
        isChat ? "bg-bg/85" : "border-b border-border/70 bg-surface/90"
      )}
    >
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
        <div className="flex min-w-0 items-center gap-2.5">
          {!isChat && <Button size="icon" variant="ghost" aria-label="Back to chat" className="md:hidden"
            onClick={() => setActiveView("chat")}><ArrowLeft className="h-5 w-5" /></Button>}
          {isChat && <ModelPicker />}
          {!isChat && (
            <span className="truncate text-[14px] font-semibold tracking-[-0.015em] text-text">
              {current.label}
            </span>
          )}
          {!isChat && (
            <span className="hidden truncate text-xs text-muted/85 lg:inline">
              {current.description}
            </span>
          )}
        </div>
        {status?.emergency_stop_active ? (
          <Button variant="danger" size="sm" onClick={() => setActiveView("security")}>
            <ShieldAlert className="h-4 w-4" /><span className="sr-only md:not-sr-only">E-Stop Active</span>
          </Button>
        ) : null}
      </div>

      <div className="flex shrink-0 items-center gap-1.5">
        {/* Adaptive Workspace Switcher */}
        <div
          role="group"
          aria-label="Adaptive workspace layout"
          className="hidden items-center rounded-full border border-border/80 bg-surface/80 p-0.5 lg:flex"
        >
          {layouts.map((l) => {
            const Icon = l.icon;
            const active = workspaceLayout === l.id;
            return (
              <button
                key={l.id}
                aria-pressed={active}
                type="button"
                onClick={() => {
                  setWorkspaceLayout(l.id);
                  if (activeView !== "chat") setActiveView("chat");
                }}
                className={cn(
                  "flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px] font-medium transition-all duration-150",
                  active
                    ? "bg-elevated text-text shadow-sm"
                    : "text-muted hover:text-text"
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
          variant="ghost"
          size="icon"
          onClick={() => setCommandPaletteOpen(true)}
          aria-label="Open command palette"
          title="Jump (Ctrl+K)"
          className="md:hidden"
        >
          <Search className="h-5 w-5" />
        </Button>
        {isChat && <Button variant="ghost" size="icon" className="md:hidden"
          aria-label="Start new chat" onClick={resetSession}
          disabled={turns.some(t => t.pending)}>
          <SquarePen className="h-5 w-5" />
        </Button>}
        <Button
          variant="ghost"
          size="sm"
          onClick={() => setCommandPaletteOpen(true)}
          aria-label="Open command palette"
          className="hidden border border-border/70 bg-surface/60 text-muted hover:border-border hover:bg-elevated hover:text-text md:inline-flex"
        >
          <Command className="h-3 w-3" />
          <kbd className="font-mono text-[10px] opacity-80">Ctrl+K</kbd>
        </Button>

        {/* Quiet Connection Status Pill */}
        <Badge
          variant={online ? "verified" : "warn"}
          className="hidden border-transparent bg-transparent px-1.5 md:inline-flex"
          title={online ? "Connected to local Rust kernel" : "Backend unreachable"}
        >
          <span
            className={cn(
              "h-1.5 w-1.5 rounded-full",
              online ? "bg-verified" : "bg-warn"
            )}
          />
          <span className="hidden text-[11px] font-normal text-muted sm:inline">
            {online ? "Local" : "Offline"}
          </span>
        </Badge>

        {/* Quick Theme Cycle */}
        <Button
          variant="ghost"
          size="icon"
          className="hidden md:inline-flex"
          onClick={() => setTheme(nextTheme)}
          aria-label={`Switch theme (current: ${theme})`}
          title={`Theme: ${theme} (click for ${nextTheme})`}
        >
          {theme === "light" ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
        </Button>

        {userInitial ? (
          <button
            type="button"
            onClick={() => setActiveView("settings")}
            title={`Personalize workspace (${userDisplayName.trim()})`}
            aria-label="Open personalization settings"
            className="hidden h-7 w-7 items-center md:flex justify-center rounded-full border border-accent/40 bg-accent/15 text-[11px] font-semibold text-accent transition-colors hover:bg-accent/25"
          >
            {userInitial}
          </button>
        ) : null}
      </div>
    </header>
  );
}
