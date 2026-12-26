import { project } from "@/lib/api";
import { ChevronLeft, ChevronRight, Eye, EyeOff, Plus, Trash2, X } from "lucide-react";
import { NAV_GROUPS, NAV_ITEMS } from "@/lib/navigation";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import type { StatusResponse } from "@/types/contracts";

export function Sidebar({ status }: { status?: StatusResponse }) {
  const {
    activeView,
    setActiveView,
    sidebarCollapsed,
    setSidebarCollapsed,
    mobileDrawerOpen,
    setMobileDrawerOpen,
    showAllNav,
    setShowAllNav,
    hiddenNavIds,
    resetSession, turns, recentChats, resumeChat, forgetChat,
  } = useWarkamStore();

  const visibleItems = showAllNav
    ? NAV_ITEMS
    : NAV_ITEMS.filter((item) => !hiddenNavIds.includes(item.id) || item.id === activeView);

  const readyProvider =
    status?.providers.find((p) => p.available && p.id !== "deterministic-local") ??
    status?.providers.find((p) => p.available);

  const railContent = (isMobile: boolean) => (
    <div className="flex h-full flex-col bg-surface">
      {/* Brand header */}
      <div className="flex h-12 shrink-0 items-center justify-between border-b border-border px-3">
        <button
          type="button"
          onClick={() => setActiveView("chat")}
          className="flex min-w-0 items-center gap-2 text-left"
        >
          <img src="/logo.svg" alt="warkam" className="h-6 w-6 shrink-0" />
          {(!sidebarCollapsed || isMobile) && (
            <span className="truncate text-[15px] font-semibold lowercase tracking-tight text-text">
              warkam
            </span>
          )}
        </button>
        {isMobile ? (
          <Button
            variant="ghost"
            size="icon"
            aria-label="Close navigation"
            onClick={() => setMobileDrawerOpen(false)}
          >
            <X className="h-4 w-4" />
          </Button>
        ) : (
          <Button
            variant="ghost"
            size="icon"
            aria-label={sidebarCollapsed ? "Expand sidebar" : "Collapse sidebar"}
            onClick={() => setSidebarCollapsed(!sidebarCollapsed)}
          >
            {sidebarCollapsed ? <ChevronRight className="h-4 w-4" /> : <ChevronLeft className="h-4 w-4" />}
          </Button>
        )}
      </div>

      {/* Primary New Session CTA */}
      <div className="shrink-0 p-2.5">
        <Button
          variant="secondary"
          size={sidebarCollapsed && !isMobile ? "icon" : "default"}
          className={cn(sidebarCollapsed && !isMobile ? "mx-auto flex" : "w-full justify-start")}
          disabled={turns.some(turn => turn.pending)}
          onClick={resetSession}
          title="New chat"
        >
          <Plus className="h-4 w-4 text-accent" />
          {(!sidebarCollapsed || isMobile) && <span>New chat</span>}
        </Button>
      </div>

      {(!sidebarCollapsed || isMobile) && <button className="mx-3 mb-3 truncate rounded-control border border-border p-2 text-left text-xs text-muted"
        onClick={() => setActiveView("projects")}>Saved chats · {project}</button>}
      {/* Customizable Navigation Groups */}
      <nav aria-label="Primary navigation" className="flex-1 overflow-y-auto px-2 pb-2">
        {(!sidebarCollapsed || isMobile) && recentChats.length > 0 && (
          <section className="mb-4" aria-label="Recent chats">
            <p className="px-2 py-1 text-xs text-muted">Recent chats · this window</p>
            {recentChats.map(chat => {
              const first = chat[0];
              if (!first) return null;
              const title = first.text.trim().slice(0, 64) || "Conversation";
              return (
                <div key={first.id} className="flex items-center rounded-control hover:bg-bg">
                  <button className="h-11 min-w-0 flex-1 truncate px-2 text-left text-sm"
                    disabled={turns.some(turn => turn.pending)}
                    onClick={() => resumeChat(first.id)}>{title}</button>
                  <button className="grid h-11 w-11 shrink-0 place-items-center text-muted hover:text-text"
                    aria-label={`Remove ${title} from recent chats`}
                    title="Remove from recent chats only. Task records remain."
                    onClick={() => forgetChat(first.id)}><Trash2 size={15} /></button>
                </div>
              );
            })}
          </section>
        )}
        {NAV_GROUPS.map((group) => {
          const items = visibleItems.filter((i) => i.group === group.id);
          if (!items.length) return null;
          return (
            <div key={group.id} className="mb-3">
              {(!sidebarCollapsed || isMobile) && (
                <div className="px-2 pb-1 text-[10px] font-semibold uppercase tracking-widest text-muted/80">
                  {group.label}
                </div>
              )}
              <div className="space-y-0.5">
                {items.map((item) => {
                  const Icon = item.icon;
                  const active = activeView === item.id;
                  return (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => setActiveView(item.id)}
                      title={item.label}
                      aria-current={active ? "page" : undefined}
                      className={cn(
                        "flex w-full items-center gap-2.5 rounded-control px-2.5 text-sm transition-colors",
                        "h-[var(--wk-row-h)]",
                        active
                          ? "bg-elevated font-medium text-text"
                          : "text-muted hover:bg-elevated/60 hover:text-text",
                        sidebarCollapsed && !isMobile && "justify-center px-0"
                      )}
                    >
                      <Icon className={cn("h-4 w-4 shrink-0", active && "text-accent")} />
                      {(!sidebarCollapsed || isMobile) && (
                        <>
                          <span className="truncate">{item.label}</span>
                          {item.shortcut ? (
                            <span className="ml-auto hidden font-mono text-[10px] text-muted/60 lg:inline">
                              {item.shortcut}
                            </span>
                          ) : null}
                        </>
                      )}
                    </button>
                  );
                })}
              </div>
            </div>
          );
        })}

        {(!sidebarCollapsed || isMobile) && (
          <button
            type="button"
            onClick={() => setShowAllNav(!showAllNav)}
            className="mt-1 flex w-full items-center gap-2 rounded-control px-2.5 py-1.5 text-xs text-muted hover:bg-elevated/60 hover:text-text"
          >
            {showAllNav ? <EyeOff className="h-3.5 w-3.5" /> : <Eye className="h-3.5 w-3.5" />}
            <span>{showAllNav ? "Show pinned views" : `Show all ${NAV_ITEMS.length} views`}</span>
          </button>
        )}
      </nav>

      {/* Quiet Footer */}
      {(!sidebarCollapsed || isMobile) && (
        <div className="shrink-0 border-t border-border px-3 py-2.5 text-[11px] text-muted">
          <div className="flex items-center gap-1.5">
            <span
              className={cn(
                "h-2 w-2 rounded-full",
                status ? (status.emergency_stop_active ? "bg-danger" : "bg-verified") : "bg-warn"
              )}
            />
            <span className="truncate">
              {status?.emergency_stop_active
                ? "E-Stop active"
                : readyProvider
                  ? `${readyProvider.model_name} · local`
                  : "Offline / connecting"}
            </span>
          </div>
        </div>
      )}
    </div>
  );

  return (
    <>
      {/* Desktop / Tablet Collapsible Rail */}
      <aside
        className={cn(
          "hidden h-full shrink-0 border-r border-border transition-[width] duration-150 md:block",
          sidebarCollapsed ? "w-14" : "w-56"
        )}
      >
        {railContent(false)}
      </aside>

      {/* Mobile Slide-over Drawer */}
      {mobileDrawerOpen && (
        <div className="fixed inset-0 z-40 flex md:hidden">
          <div
            className="fixed inset-0 bg-black/60"
            onClick={() => setMobileDrawerOpen(false)}
            aria-hidden="true"
          />
          <aside className="relative z-50 h-full w-64 max-w-[82vw] border-r border-border shadow-2xl">
            {railContent(true)}
          </aside>
        </div>
      )}
    </>
  );
}
