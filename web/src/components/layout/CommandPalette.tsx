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
      { id: "act:new", label: "New Session", hint: "Keep the current chat in this window", run: () => resetSession() },
      { id: "lay:conv", label: "Layout: Conversational", hint: "Calm minimal home view", run: () => { setWorkspaceLayout("conversational"); setActiveView("chat"); } },
      { id: "lay:pro", label: "Layout: Professional Artifact", hint: "Split chat + Studio + console", run: () => { setWorkspaceLayout("professional"); setActiveView("chat"); } },
      { id: "lay:adv", label: "Layout: Advanced Control", hint: "Chat + Observer + Graph + Resources", run: () => { setWorkspaceLayout("advanced"); setActiveView("chat"); } },
      { id: "thm:dark", label: "Theme: Dark (Obsidian)", hint: "#101114 surface", run: () => setTheme("dark") },
      { id: "thm:amoled", label: "Theme: AMOLED", hint: "True #000000", run: () => setTheme("amoled") },
      { id: "thm:light", label: "Theme: Light", hint: "#F4F5F7 surface", run: () => setTheme("light") },
      { id: "sec:estop", label: "Toggle Emergency Stop", hint: "Safety kill-switch", run: onToggleEstop },
    ];
    return [...quick, ...navActions];
  }, [setActiveView, setTheme, setWorkspaceLayout, resetSession, onToggleEstop]);

  const filtered = actions.filter((a) => {
    const q = query.trim().toLowerCase();
    if (!q) return true;
    return a.label.toLowerCase().includes(q) || a.hint.toLowerCase().includes(q);
  });

  return (
    <Dialog open={commandPaletteOpen} onOpenChange={setCommandPaletteOpen}>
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
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search views or actions..."
            className="pl-8"
          />
        </div>
        <div className="max-h-72 space-y-0.5 overflow-y-auto">
          {filtered.map((a) => (
            <button
              key={a.id}
              type="button"
              onClick={() => {
                a.run();
                setQuery("");
                setCommandPaletteOpen(false);
              }}
              className="flex w-full items-center justify-between gap-2 rounded-control px-2.5 py-2 text-left text-sm hover:bg-elevated"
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
