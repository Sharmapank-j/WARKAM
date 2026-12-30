import * as Drawer from "@radix-ui/react-dialog";
import {
  ChevronDown,
  ChevronRight,
  Clock,
  PanelLeftClose,
  PanelLeftOpen,
  SquarePen,
  Trash2,
  X,
} from "lucide-react";
import { NAV_GROUPS, NAV_ITEMS, type NavItem } from "@/lib/navigation";
import { useWarkamStore } from "@/store/useWarkamStore";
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
    resetSession,
    projects,
    savedSessions,
    activeSessionId,
    loadSession,
    deleteSavedSession,
    showShortcutsHints,
    showRecentHistory,
    userDisplayName, preferredProvider,
  } = useWarkamStore();

  const settingsItem = NAV_ITEMS.find((item) => item.id === "settings");
  const allNonSettings = NAV_ITEMS.filter((item) => item.id !== "settings");
  const pinnedItems = allNonSettings.filter((item) => !hiddenNavIds.includes(item.id));
  const extraItems = allNonSettings.filter((item) => hiddenNavIds.includes(item.id));
  const activeExtra = extraItems.find((item) => item.id === activeView);

  const readyProvider =
    status?.providers.find((p) => p.available && p.id === preferredProvider) ??
    status?.providers.find((p) => p.available && p.id !== "deterministic-local") ??
    status?.providers.find((p) => p.available);

  const countFor = (id: NavItem["id"]): number | null => {
    if (id === "projects" && projects.length > 0) return projects.length;
    if (id === "history" && savedSessions.length > 0) return savedSessions.length;
    return null;
  };

  const renderNavRow = (item: NavItem, isMobile: boolean) => {
    const Icon = item.icon;
    const active = activeView === item.id;
    const collapsed = sidebarCollapsed && !isMobile;
    const count = countFor(item.id);
    return (
      <button
        key={item.id}
        type="button"
        onClick={() => setActiveView(item.id)}
        title={collapsed ? item.label : item.description}
        aria-label={item.label}
        aria-current={active ? "page" : undefined}
        className={cn(
          "group relative flex w-full items-center gap-2.5 rounded-lg text-[13px] transition-all duration-150",
          collapsed ? "mx-auto h-9 w-9 justify-center px-0" : "h-[34px] px-2.5",
          active
            ? "bg-elevated/90 font-medium text-text"
            : "text-muted hover:bg-elevated/50 hover:text-text"
        )}
      >
        {active && !collapsed ? (
          <span
            aria-hidden="true"
            className="absolute left-0.5 top-1/2 h-4 w-[2.5px] -translate-y-1/2 rounded-full bg-accent"
          />
        ) : null}
        <Icon
          strokeWidth={active ? 2 : 1.75}
          className={cn(
            "h-[15px] w-[15px] shrink-0 transition-colors",
            active ? "text-accent" : "text-muted/80 group-hover:text-text"
          )}
        />
        {!collapsed && (
          <>
            <span className="truncate">{item.label}</span>
            {count !== null ? (
              <span className="ml-auto font-mono text-[10.5px] tabular-nums text-muted/60">
                {count}
              </span>
            ) : showShortcutsHints && item.shortcut ? (
              <span className="ml-auto hidden font-mono text-[10px] tabular-nums text-muted/35 lg:inline">
                {item.shortcut}
              </span>
            ) : null}
          </>
        )}
      </button>
    );
  };

  const statusTone = status
    ? status.emergency_stop_active
      ? "bg-danger"
      : "bg-verified"
    : "bg-warn";

  const statusLabel = status?.emergency_stop_active
    ? "E-Stop active"
    : readyProvider
      ? readyProvider.model_name
      : "Connecting…";

  const statusTooltip = status?.emergency_stop_active
    ? "Emergency Stop is active — click Security to reset"
    : readyProvider
      ? `${readyProvider.display_name} (${readyProvider.model_name}) · local`
      : "Backend unreachable or connecting";

  const railContent = (isMobile: boolean) => {
    const collapsed = sidebarCollapsed && !isMobile;

    return (
      <div className="flex h-full flex-col bg-surface">
        {/* Brand Header */}
        <div
          className={cn(
            "flex h-14 shrink-0 items-center",
            collapsed ? "justify-center px-1" : "justify-between px-3.5"
          )}
        >
          {collapsed ? (
            <button
              type="button"
              onClick={() => setSidebarCollapsed(false)}
              aria-label="Expand sidebar"
              title="Expand sidebar"
              className="group relative flex h-9 w-9 items-center justify-center rounded-lg transition-colors hover:bg-elevated/70"
            >
              <img
                src="/logo.svg"
                alt="warkam"
                className="h-7 w-7 object-contain transition-opacity group-hover:opacity-0"
              />
              <PanelLeftOpen className="absolute h-4 w-4 text-text opacity-0 transition-opacity group-hover:opacity-100" />
            </button>
          ) : (
            <>
              <button
                type="button"
                onClick={() => setActiveView("chat")}
                aria-label="Go to warkam home"
                className="flex min-w-0 items-center gap-2.5 text-left transition-opacity hover:opacity-90"
              >
                <img
                  src="/logo.svg"
                  alt="warkam"
                  className="h-7 w-7 shrink-0 object-contain"
                />
                <span className="truncate text-[16px] font-semibold lowercase tracking-[-0.03em] text-text">
                  warkam
                </span>
              </button>
              <button
                type="button"
                aria-label={isMobile ? "Close navigation" : "Collapse sidebar"}
                title={isMobile ? "Close navigation" : "Collapse sidebar"}
                onClick={() =>
                  isMobile ? setMobileDrawerOpen(false) : setSidebarCollapsed(true)
                }
                className="flex h-7 w-7 items-center justify-center rounded-md text-muted/70 transition-colors hover:bg-elevated/70 hover:text-text"
              >
                {isMobile ? (
                  <X className="h-4 w-4" />
                ) : (
                  <PanelLeftClose className="h-4 w-4" />
                )}
              </button>
            </>
          )}
        </div>

        {/* Primary New Chat Action */}
        <div className={cn("shrink-0 pb-2", collapsed ? "px-2" : "px-2.5")}>
          <button
            type="button"
            onClick={resetSession}
            title="New chat"
            aria-label="New chat"
            className={cn(
              "flex items-center rounded-lg border border-border/75 bg-bg/55 text-[13px] font-medium text-text transition-all duration-150 hover:border-muted/30 hover:bg-elevated/75 active:scale-[0.985]",
              collapsed ? "mx-auto h-9 w-9 justify-center" : "h-[34px] w-full gap-2 px-2.5"
            )}
          >
            <SquarePen className="h-[15px] w-[15px] shrink-0 text-accent" strokeWidth={1.8} />
            {!collapsed && <span>New chat</span>}
          </button>
        </div>

        {/* Primary Nav + Collapsible More Section */}
        <nav
          aria-label="Primary navigation"
          className={cn(
            "wk-rail-scroll flex-1 overflow-y-auto pb-3 pt-1",
            showAllNav && !collapsed ? "wk-nav-fade px-2" : collapsed ? "px-2" : "px-2"
          )}
        >
          {/* Pinned Everyday Workspace */}
          <div className="space-y-0.5">
            {pinnedItems.map((item) => renderNavRow(item, isMobile))}
          </div>

          {/* Keep currently active unpinned view visible when More is collapsed */}
          {!showAllNav && activeExtra && (
            <div className="mt-2 space-y-0.5 border-t border-border/60 pt-2">
              {renderNavRow(activeExtra, isMobile)}
            </div>
          )}

          {/* Progressive Disclosure: More / System & Intelligence */}
          {extraItems.length > 0 && !collapsed && (
            <div className="mt-3">
              <button
                type="button"
                onClick={() => setShowAllNav(!showAllNav)}
                aria-expanded={showAllNav}
                className="flex h-8 w-full items-center gap-2 rounded-lg px-2.5 text-[12px] font-medium text-muted/80 transition-colors hover:bg-elevated/45 hover:text-text"
              >
                {showAllNav ? (
                  <ChevronDown className="h-3.5 w-3.5 text-muted/70" />
                ) : (
                  <ChevronRight className="h-3.5 w-3.5 text-muted/70" />
                )}
                <span>{showAllNav ? "Less" : "More"}</span>
                {!showAllNav && (
                  <span className="ml-auto font-mono text-[10px] tabular-nums text-muted/45">
                    {extraItems.length}
                  </span>
                )}
              </button>

              {showAllNav && (
                <div className="mt-2 space-y-3 border-t border-border/50 pt-2.5">
                  {NAV_GROUPS.map((group) => {
                    const groupItems = extraItems.filter((i) => i.group === group.id);
                    if (!groupItems.length) return null;
                    return (
                      <div key={group.id}>
                        <div className="px-2.5 pb-1 text-[10px] font-semibold uppercase tracking-[0.12em] text-muted/50">
                          {group.label}
                        </div>
                        <div className="space-y-0.5">
                          {groupItems.map((item) => renderNavRow(item, isMobile))}
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          )}

          {/* Collapsed mode: compact icon access to extra views when expanded */}
          {extraItems.length > 0 && collapsed && (
            <div className="mt-2 space-y-0.5 border-t border-border/60 pt-2">
              <button
                type="button"
                onClick={() => setShowAllNav(!showAllNav)}
                title={showAllNav ? "Show pinned views" : "Show all views"}
                aria-label={showAllNav ? "Show pinned views" : "Show all views"}
                className="mx-auto flex h-9 w-9 items-center justify-center rounded-lg text-muted/70 transition-colors hover:bg-elevated/50 hover:text-text"
              >
                {showAllNav ? (
                  <ChevronDown className="h-4 w-4" />
                ) : (
                  <ChevronRight className="h-4 w-4" />
                )}
              </button>
              {showAllNav && extraItems.map((item) => renderNavRow(item, isMobile))}
            </div>
          )}

          {/* Optional Recent History in Sidebar (off by default) */}
          {!collapsed && showRecentHistory && savedSessions.length > 0 && (
            <div className="mt-4 border-t border-border/60 pt-3">
              <div className="flex items-center gap-1.5 px-2.5 pb-1 text-[10px] font-semibold uppercase tracking-[0.12em] text-muted/55">
                <Clock className="h-3 w-3" />
                <span>Recent</span>
              </div>
              <div className="space-y-0.5">
                {savedSessions.slice(0, 6).map((ses) => {
                  const isActive = ses.id === activeSessionId;
                  return (
                    <div
                      key={ses.id}
                      className={cn(
                        "group flex items-center gap-1 rounded-lg px-2.5 py-1.5 text-xs transition-colors",
                        isActive
                          ? "bg-elevated/80 text-text"
                          : "text-muted hover:bg-elevated/45 hover:text-text"
                      )}
                    >
                      <button
                        type="button"
                        onClick={() => loadSession(ses.id)}
                        className="min-w-0 flex-1 truncate text-left"
                        title={ses.title}
                      >
                        {ses.title}
                      </button>
                      <button
                        type="button"
                        aria-label={`Delete session ${ses.title}`}
                        onClick={() => deleteSavedSession(ses.id)}
                        className="rounded p-0.5 opacity-0 transition-opacity hover:text-danger group-hover:opacity-100 focus:opacity-100"
                      >
                        <Trash2 className="h-3 w-3" />
                      </button>
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </nav>

        {/* Pinned Settings & Clean Single-Row Status Footer */}
        <div className="shrink-0 border-t border-border/60">
          {settingsItem && (
            <div className={cn("px-2 pt-2", collapsed ? "pb-1" : "pb-1")}>
              {renderNavRow(settingsItem, isMobile)}
            </div>
          )}
          {!collapsed ? (
            <div
              className="flex items-center justify-between gap-2 px-3 pb-2.5 pt-1 text-[11px]"
              title={statusTooltip}
            >
              <button
                type="button"
                onClick={() =>
                  setActiveView(status?.emergency_stop_active ? "security" : "models")
                }
                className="flex min-w-0 items-center gap-1.5 text-muted/85 transition-colors hover:text-text"
              >
                <span className={cn("h-1.5 w-1.5 shrink-0 rounded-full", statusTone)} />
                <span className="truncate">
                  {userDisplayName.trim() ? userDisplayName.trim() : statusLabel}
                </span>
              </button>
              {status?.active_profile && (
                <button
                  type="button"
                  onClick={() => setActiveView("resources")}
                  title="Active resource & harness profile"
                  className="shrink-0 rounded-md border border-border/70 bg-bg/60 px-1.5 py-0.5 font-mono text-[10px] text-muted/75 transition-colors hover:border-muted/35 hover:text-text"
                >
                  {status.active_profile}
                </button>
              )}
            </div>
          ) : (
            <button
              type="button"
              onClick={() =>
                setActiveView(status?.emergency_stop_active ? "security" : "models")
              }
              title={statusTooltip}
              aria-label={statusTooltip}
              className="flex w-full justify-center pb-3 pt-1"
            >
              <span className={cn("h-2 w-2 rounded-full", statusTone)} />
            </button>
          )}
        </div>
      </div>
    );
  };

  return (
    <>
      {/* Desktop / Tablet Collapsible Rail */}
      <aside
        className={cn(
          "hidden h-full shrink-0 border-r border-border/70 transition-[width] duration-150 md:block",
          sidebarCollapsed ? "w-[60px]" : "w-[232px]"
        )}
      >
        {railContent(false)}
      </aside>

      {/* Mobile Slide-over Drawer */}
      <Drawer.Root open={mobileDrawerOpen} onOpenChange={setMobileDrawerOpen}>
        <Drawer.Portal>
          <Drawer.Overlay className="fixed inset-0 z-40 bg-[var(--wk-overlay)] backdrop-blur-sm" />
          <Drawer.Content className="wk-drawer fixed inset-y-0 left-0 z-50 w-[min(310px,88vw)] overflow-hidden rounded-r-3xl border-r border-border bg-surface shadow-[var(--wk-shadow-pop)]"
            aria-describedby={undefined}>
            <Drawer.Title className="sr-only">Workspace navigation</Drawer.Title>
            {railContent(true)}
          </Drawer.Content>
        </Drawer.Portal>
      </Drawer.Root>
    </>
  );
}
