import { useMemo, useState } from "react";
import {
  Check,
  MessageSquare,
  Pencil,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Card, CardContent } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input, NativeSelect } from "@/components/ui/input";
import { EmptyState, PageHeading } from "@/components/shared/StateBlocks";

function formatTimestamp(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function dateBucketLabel(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "Earlier";
  const now = new Date();
  const startToday = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const dayMs = 86_400_000;
  const ts = d.getTime();
  if (ts >= startToday) return "Today";
  if (ts >= startToday - dayMs) return "Yesterday";
  if (ts >= startToday - 7 * dayMs) return "This week";
  return "Older";
}

export function HistoryView() {
  const {
    savedSessions,
    projects,
    loadSession,
    renameSession,
    assignSessionProject,
    deleteSavedSession,
    clearSavedSessions,
    setActiveView,
  } = useWarkamStore();

  const [query, setQuery] = useState("");
  const [projectFilter, setProjectFilter] = useState<string>("all");
  const [sortOrder, setSortOrder] = useState<"newest" | "oldest" | "messages">("newest");
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState("");
  const [confirmClear, setConfirmClear] = useState(false);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return [...savedSessions]
      .sort((a, b) => {
        if (sortOrder === "oldest") return a.createdAt.localeCompare(b.createdAt);
        if (sortOrder === "messages") return b.turns.length - a.turns.length;
        return b.updatedAt.localeCompare(a.updatedAt);
      })
      .filter((ses) => {
        if (projectFilter === "none" && ses.projectId !== null) return false;
        if (
          projectFilter !== "all" &&
          projectFilter !== "none" &&
          ses.projectId !== projectFilter
        ) {
          return false;
        }
        if (!q) return true;
        if (ses.title.toLowerCase().includes(q)) return true;
        return ses.turns.some((t) => t.text.toLowerCase().includes(q));
      });
  }, [savedSessions, query, projectFilter, sortOrder]);

  const grouped = useMemo(() => {
    if (sortOrder === "messages") {
      return [{ label: "Ranked by message count", items: filtered }];
    }
    const groups: Array<{ label: string; items: typeof filtered }> = [];
    for (const ses of filtered) {
      const label = dateBucketLabel(sortOrder === "oldest" ? ses.createdAt : ses.updatedAt);
      const last = groups[groups.length - 1];
      if (last && last.label === label) {
        last.items.push(ses);
      } else {
        groups.push({ label, items: [ses] });
      }
    }
    return groups;
  }, [filtered, sortOrder]);

  return (
    <div className="mx-auto max-w-5xl space-y-4 p-4 sm:p-6">
      <PageHeading
        title="Chat History"
        description="Search, resume, rename, organize into projects, or delete saved conversations (stored locally in your browser)."
        actions={
          savedSessions.length > 0 ? (
            confirmClear ? (
              <div className="flex items-center gap-1.5">
                <Button size="sm" variant="secondary" onClick={() => setConfirmClear(false)}>
                  Cancel
                </Button>
                <Button
                  size="sm"
                  variant="danger"
                  onClick={() => {
                    clearSavedSessions();
                    setConfirmClear(false);
                  }}
                >
                  Confirm clear all
                </Button>
              </div>
            ) : (
              <Button size="sm" variant="secondary" onClick={() => setConfirmClear(true)}>
                <Trash2 className="h-3.5 w-3.5" /> Clear history
              </Button>
            )
          ) : null
        }
      />

      {savedSessions.length === 0 ? (
        <EmptyState
          title="No chat history yet"
          description="Conversations you start in Chat will appear here for search and organization."
          action={<Button onClick={() => setActiveView("chat")}>Start a chat</Button>}
        />
      ) : (
        <>
          <div className="flex flex-wrap items-center gap-2">
            <div className="relative min-w-[220px] flex-1">
              <Search className="pointer-events-none absolute left-2.5 top-2.5 h-3.5 w-3.5 text-muted" />
              <Input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Search titles and messages…"
                className="pl-8 text-xs"
              />
            </div>
            <NativeSelect
              value={projectFilter}
              onChange={(e) => setProjectFilter(e.target.value)}
              aria-label="Filter by project"
              className="h-9 w-48 py-1 text-xs"
            >
              <option value="all">All projects ({savedSessions.length})</option>
              <option value="none">
                No project ({savedSessions.filter((s) => !s.projectId).length})
              </option>
              {projects.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name} ({savedSessions.filter((s) => s.projectId === p.id).length})
                </option>
              ))}
            </NativeSelect>
            <NativeSelect
              value={sortOrder}
              onChange={(e) => setSortOrder(e.target.value as "newest" | "oldest" | "messages")}
              aria-label="Sort conversations"
              className="h-9 w-48 py-1 text-xs"
            >
              <option value="newest">Newest first</option>
              <option value="oldest">Oldest first (chronological)</option>
              <option value="messages">Most messages</option>
            </NativeSelect>
          </div>

          {filtered.length === 0 ? (
            <EmptyState
              title="No matching conversations"
              description="Try a different search query or project filter."
            />
          ) : (
            <div className="space-y-4">
              {grouped.map((group) => (
                <div key={group.label} className="space-y-2">
                  <div className="px-1 text-[10.5px] font-semibold uppercase tracking-[0.09em] text-muted/75">
                    {group.label}
                  </div>
                  {group.items.map((ses) => {
                const proj = projects.find((p) => p.id === ses.projectId);
                return (
                  <Card key={ses.id}>
                    <CardContent className="flex flex-wrap items-center justify-between gap-3 p-3.5 text-xs">
                      {renamingId === ses.id ? (
                        <div className="flex min-w-0 flex-1 items-center gap-1.5">
                          <Input
                            value={renameDraft}
                            onChange={(e) => setRenameDraft(e.target.value)}
                            onKeyDown={(e) => {
                              if (e.key === "Enter") {
                                renameSession(ses.id, renameDraft);
                                setRenamingId(null);
                              }
                            }}
                            className="h-8 text-xs"
                          />
                          <Button
                            size="icon"
                            variant="ghost"
                            className="h-8 w-8"
                            aria-label="Save title"
                            onClick={() => {
                              renameSession(ses.id, renameDraft);
                              setRenamingId(null);
                            }}
                          >
                            <Check className="h-3.5 w-3.5 text-verified" />
                          </Button>
                          <Button
                            size="icon"
                            variant="ghost"
                            className="h-8 w-8"
                            aria-label="Cancel rename"
                            onClick={() => setRenamingId(null)}
                          >
                            <X className="h-3.5 w-3.5" />
                          </Button>
                        </div>
                      ) : (
                        <button
                          type="button"
                          onClick={() => loadSession(ses.id)}
                          className="flex min-w-0 flex-1 items-start gap-2.5 text-left"
                        >
                          <MessageSquare className="mt-0.5 h-4 w-4 shrink-0 text-accent" />
                          <div className="min-w-0">
                            <div className="truncate text-sm font-medium text-text hover:text-accent">
                              {ses.title}
                            </div>
                            <div className="mt-0.5 flex flex-wrap items-center gap-2 text-[11px] text-muted">
                              <span>{ses.turns.length} message{ses.turns.length === 1 ? "" : "s"}</span>
                              <span>·</span>
                              <span>{formatTimestamp(ses.updatedAt)}</span>
                              {proj && (
                                <Badge variant="outline" className="gap-1">
                                  <span
                                    className="h-1.5 w-1.5 rounded-full"
                                    style={{ backgroundColor: proj.color }}
                                  />
                                  {proj.name}
                                </Badge>
                              )}
                            </div>
                          </div>
                        </button>
                      )}

                      <div className="flex items-center gap-1.5">
                        <NativeSelect
                          aria-label={`Assign project for ${ses.title}`}
                          value={ses.projectId ?? ""}
                          onChange={(e) =>
                            assignSessionProject(ses.id, e.target.value || null)
                          }
                          className="h-8 w-36 text-[11px]"
                        >
                          <option value="">No project</option>
                          {projects.map((p) => (
                            <option key={p.id} value={p.id}>
                              {p.name}
                            </option>
                          ))}
                        </NativeSelect>
                        <Button
                          size="icon"
                          variant="ghost"
                          className="h-8 w-8"
                          aria-label={`Rename ${ses.title}`}
                          onClick={() => {
                            setRenamingId(ses.id);
                            setRenameDraft(ses.title);
                          }}
                        >
                          <Pencil className="h-3.5 w-3.5 text-muted" />
                        </Button>
                        <Button
                          size="icon"
                          variant="ghost"
                          className="h-8 w-8"
                          aria-label={`Delete ${ses.title}`}
                          onClick={() => deleteSavedSession(ses.id)}
                        >
                          <Trash2 className="h-3.5 w-3.5 text-muted hover:text-danger" />
                        </Button>
                      </div>
                    </CardContent>
                  </Card>
                );
              })}
                </div>
              ))}
            </div>
          )}
        </>
      )}
    </div>
  );
}
