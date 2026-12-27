import { useEffect, useMemo, useState } from "react";
import { Search } from "lucide-react";
import { NAV_ITEMS } from "@/lib/navigation";
import { useWarkamStore } from "@/store/useWarkamStore";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { cn } from "@/lib/utils";

export function CommandPalette({ onToggleEstop }: { onToggleEstop: () => void }) {
  const {
    commandPaletteOpen,
    setCommandPaletteOpen,
    setActiveView,
    setTheme,
    setWorkspaceLayout,
    resetSession,
  } = useWarkamStore();
  const [query, setQuery] = useState("");
  const [activeIdx, setActiveIdx] = useState(0);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setCommandPaletteOpen(!commandPaletteOpen);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [commandPaletteOpen, setCommandPaletteOpen]);

  const actions = useMemo(() => {
    const navActions = NAV_ITEMS.map((item) => ({
      id: `nav:${item.id}`,
      label: `Go to ${item.label}`,
      hint: item.description,
      run: () => setActiveView(item.id),
    }));
    const quick = [
      { id: "act:new", label: "New chat", hint: "Start a fresh chat thread", run: () => resetSession() },
      { id: "lay:conv", label: "Layout: Conversational", hint: "Calm minimal home view", run: () => { setWorkspaceLayout("conversational"); setActiveView("chat"); } },
      { id: "lay:pro", label: "Layout: Professional Artifact", hint: "Split chat + Studio + console", run: () => { setWorkspaceLayout("professional"); setActiveView("chat"); } },
      { id: "lay:adv", label: "Layout: Advanced Control", hint: "Chat + Observer + Resources", run: () => { setWorkspaceLayout("advanced"); setActiveView("chat"); } },
      { id: "thm:dark", label: "Theme: Dark (Obsidian)", hint: "#101114 surface", run: () => setTheme("dark") },
      { id: "thm:midnight", label: "Theme: Midnight", hint: "#0D1117 surface", run: () => setTheme("midnight") },
      { id: "thm:amoled", label: "Theme: AMOLED", hint: "True #000000", run: () => setTheme("amoled") },
      { id: "thm:light", label: "Theme: Light", hint: "#F4F5F7 surface", run: () => setTheme("light") },
      { id: "thm:system", label: "Theme: System", hint: "Follow OS color scheme", run: () => setTheme("system") },
      { id: "sec:estop", label: "Toggle Emergency Stop", hint: "Safety kill-switch", run: onToggleEstop },
    ];
    return [...quick, ...navActions];
  }, [setActiveView, setTheme, setWorkspaceLayout, resetSession, onToggleEstop]);

  const filtered = actions.filter((a) => {
    const q = query.trim().toLowerCase();
    if (!q) return true;
    return a.label.toLowerCase().includes(q) || a.hint.toLowerCase().includes(q);
  });

  const safeIdx = filtered.length > 0 ? Math.min(activeIdx, filtered.length - 1) : 0;

  const runAction = (idx: number) => {
    const target = filtered[idx];
    if (!target) return;
    target.run();
    setQuery("");
    setActiveIdx(0);
    setCommandPaletteOpen(false);
  };

  return (
    <Dialog
      open={commandPaletteOpen}
      onOpenChange={(open) => {
        setCommandPaletteOpen(open);
        if (!open) {
          setQuery("");
          setActiveIdx(0);
        }
      }}
    >
      <DialogContent className="p-4">
        <DialogHeader className="mb-2">
          <DialogTitle>Command Palette</DialogTitle>
          <DialogDescription>Jump to any workspace view, layout, theme, or safety control.</DialogDescription>
        </DialogHeader>
        <div className="relative mb-2">
          <Search className="pointer-events-none absolute left-2.5 top-2.5 h-4 w-4 text-muted" />
          <Input
            autoFocus
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setActiveIdx(0);
            }}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") {
                e.preventDefault();
                setActiveIdx((cur) => (filtered.length ? (cur + 1) % filtered.length : 0));
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setActiveIdx((cur) =>
                  filtered.length ? (cur - 1 + filtered.length) % filtered.length : 0
                );
              } else if (e.key === "Enter" && filtered.length > 0) {
                e.preventDefault();
                runAction(safeIdx);
              }
            }}
            placeholder="Search views or actions... (↑↓ Enter)"
            className="pl-8"
          />
        </div>
        <div className="max-h-72 space-y-0.5 overflow-y-auto">
          {filtered.map((a, idx) => (
            <button
              key={a.id}
              type="button"
              onMouseEnter={() => setActiveIdx(idx)}
              onClick={() => runAction(idx)}
              className={cn(
                "flex w-full items-center justify-between gap-2 rounded-control px-2.5 py-2 text-left text-sm transition-colors",
                idx === safeIdx ? "bg-elevated text-text" : "text-muted hover:bg-elevated/60 hover:text-text"
              )}
            >
              <span className="font-medium text-text">{a.label}</span>
              <span className="truncate text-xs text-muted">{a.hint}</span>
            </button>
          ))}
          {!filtered.length && (
            <div className="py-6 text-center text-xs text-muted">No matching commands.</div>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
