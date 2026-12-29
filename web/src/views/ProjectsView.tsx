import { useMemo, useState } from "react";
import {
  Check,
  FolderKanban,
  MessageSquare,
  Pencil,
  Plus,
  Trash2,
  X,
} from "lucide-react";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input, NativeSelect } from "@/components/ui/input";
import { EmptyState, PageHeading } from "@/components/shared/StateBlocks";
import { cn } from "@/lib/utils";

const PROJECT_COLORS = ["#A5BAFF", "#73CBA0", "#82CFFF", "#E6B566", "#E7A1B3"];

function formatWhen(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

export function ProjectsView() {
  const {
    projects,
    savedSessions,
    selectedProjectId,
    setSelectedProjectId,
    createProject,
    updateProject,
    deleteProject,
    startNewChatInProject,
    loadSession,
    assignSessionProject,
    renameSession,
    deleteSavedSession,
  } = useWarkamStore();

  const [creating, setCreating] = useState(false);
  const [draftName, setDraftName] = useState("");
  const [draftDesc, setDraftDesc] = useState("");
  const [draftInstructions, setDraftInstructions] = useState("");
  const [draftColor, setDraftColor] = useState(PROJECT_COLORS[0]);

  const [editingId, setEditingId] = useState<string | null>(null);
  const [editName, setEditName] = useState("");
  const [editDesc, setEditDesc] = useState("");
  const [editInstructions, setEditInstructions] = useState("");
  const [editShareContext, setEditShareContext] = useState(true);
  const [editColor, setEditColor] = useState(PROJECT_COLORS[0]);
  const [chatSort, setChatSort] = useState<"newest" | "oldest" | "messages">("newest");

  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const [addExistingId, setAddExistingId] = useState("");
  const [renamingChatId, setRenamingChatId] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState("");

  const activeProject =
    projects.find((p) => p.id === selectedProjectId) ?? projects[0] ?? null;

  const projectChats = useMemo(() => {
    if (!activeProject) return [];
    const list = savedSessions.filter((s) => s.projectId === activeProject.id);
    if (chatSort === "oldest") {
      return [...list].sort((a, b) => a.createdAt.localeCompare(b.createdAt));
    }
    if (chatSort === "messages") {
      return [...list].sort((a, b) => b.turns.length - a.turns.length);
    }
    return [...list].sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
  }, [savedSessions, activeProject, chatSort]);

  const availableToAdd = useMemo(() => {
    if (!activeProject) return [];
    return savedSessions.filter((s) => s.projectId !== activeProject.id);
  }, [savedSessions, activeProject]);

  const handleCreate = () => {
    if (!draftName.trim()) return;
    createProject({
      name: draftName,
      description: draftDesc,
      instructions: draftInstructions,
      shareContext: true,
      color: draftColor,
    });
    setDraftName("");
    setDraftDesc("");
    setDraftInstructions("");
    setDraftColor(PROJECT_COLORS[0]);
    setCreating(false);
  };

  const beginEdit = () => {
    if (!activeProject) return;
    setEditingId(activeProject.id);
    setEditName(activeProject.name);
    setEditDesc(activeProject.description);
    setEditInstructions(activeProject.instructions ?? "");
    setEditShareContext(activeProject.shareContext !== false);
    setEditColor(activeProject.color);
  };

  const saveEdit = () => {
    if (!editingId || !editName.trim()) return;
    updateProject(editingId, {
      name: editName,
      description: editDesc,
      instructions: editInstructions,
      shareContext: editShareContext,
      color: editColor,
    });
    setEditingId(null);
  };

  return (
    <div className="mx-auto max-w-6xl space-y-4 p-4 sm:p-6">
      <PageHeading
        title="Projects"
        description="Organize your own projects. Each project holds any number of conversations."
        actions={
          <Button
            size="sm"
            onClick={() => {
              setCreating((v) => !v);
            }}
          >
            <Plus className="h-3.5 w-3.5" />
            New project
          </Button>
        }
      />

      {creating && (
        <Card>
          <CardHeader>
            <CardTitle>Create project</CardTitle>
            <Button
              size="icon"
              variant="ghost"
              aria-label="Cancel new project"
              onClick={() => setCreating(false)}
            >
              <X className="h-4 w-4" />
            </Button>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
              <Input
                value={draftName}
                onChange={(e) => setDraftName(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") handleCreate();
                }}
                placeholder="Project name"
                className="text-xs"
              />
              <Input
                value={draftDesc}
                onChange={(e) => setDraftDesc(e.target.value)}
                placeholder="Short description (optional)"
                className="text-xs"
              />
            </div>
            <textarea
              value={draftInstructions}
              onChange={(e) => setDraftInstructions(e.target.value)}
              rows={3}
              placeholder="Shared project instructions & context (goals, domain rules, coding conventions, facts every chat inside this project should remember)…"
              className="w-full rounded-control border border-border bg-bg px-3 py-2 text-xs text-text placeholder:text-muted/65 focus:border-accent/70 focus:outline-none"
            />
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-1.5">
                <span className="text-muted">Color</span>
                {PROJECT_COLORS.map((c) => (
                  <button
                    key={c}
                    type="button"
                    aria-label={`Color ${c}`}
                    onClick={() => setDraftColor(c)}
                    className={cn(
                      "h-5 w-5 rounded-full border",
                      draftColor === c
                        ? "ring-2 ring-text ring-offset-1 ring-offset-surface"
                        : "border-border"
                    )}
                    style={{ backgroundColor: c }}
                  />
                ))}
              </div>
              <Button size="sm" onClick={handleCreate} disabled={!draftName.trim()}>
                Create project
              </Button>
            </div>
          </CardContent>
        </Card>
      )}

      {projects.length === 0 ? (
        <EmptyState
          title="No projects yet"
          description="Create your first project above to group any number of conversations together."
          action={
            <Button size="sm" onClick={() => setCreating(true)}>
              <Plus className="h-3.5 w-3.5" /> Create project
            </Button>
          }
        />
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-[270px_1fr]">
          {/* Project List */}
          <Card className="h-fit">
            <CardHeader>
              <CardTitle>Your projects ({projects.length})</CardTitle>
            </CardHeader>
            <CardContent className="space-y-1 p-2">
              {projects.map((p) => {
                const count = savedSessions.filter((s) => s.projectId === p.id).length;
                const active = activeProject?.id === p.id;
                return (
                  <button
                    key={p.id}
                    type="button"
                    onClick={() => {
                      setSelectedProjectId(p.id);
                      setEditingId(null);
                      setConfirmDeleteId(null);
                    }}
                    className={cn(
                      "flex w-full items-center gap-2.5 rounded-control px-3 py-2 text-left text-xs transition-colors",
                      active
                        ? "bg-elevated text-text"
                        : "text-muted hover:bg-elevated/60 hover:text-text"
                    )}
                  >
                    <span
                      className="h-2.5 w-2.5 shrink-0 rounded-full"
                      style={{ backgroundColor: p.color }}
                    />
                    <span className="min-w-0 flex-1 truncate font-medium">{p.name}</span>
                    <Badge variant="outline">{count}</Badge>
                  </button>
                );
              })}
            </CardContent>
          </Card>

          {/* Selected Project Detail & Conversations */}
          {activeProject && (
            <Card>
              <CardHeader className="flex-wrap gap-2">
                {editingId === activeProject.id ? (
                  <div className="flex w-full flex-col gap-2 text-xs">
                    <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                      <Input
                        value={editName}
                        onChange={(e) => setEditName(e.target.value)}
                        className="text-xs"
                        placeholder="Project name"
                      />
                      <Input
                        value={editDesc}
                        onChange={(e) => setEditDesc(e.target.value)}
                        className="text-xs"
                        placeholder="Description"
                      />
                    </div>
                    <textarea
                      value={editInstructions}
                      onChange={(e) => setEditInstructions(e.target.value)}
                      rows={4}
                      placeholder="Shared project instructions & background context injected into every chat inside this project…"
                      className="w-full rounded-control border border-border bg-bg px-3 py-2 text-xs text-text placeholder:text-muted/65 focus:border-accent/70 focus:outline-none"
                    />
                    <label className="flex items-center gap-2 text-[11px] text-muted">
                      <input
                        type="checkbox"
                        checked={editShareContext}
                        onChange={(e) => setEditShareContext(e.target.checked)}
                        className="rounded border-border accent-accent"
                      />
                      Share summaries of recent sibling conversations across chats in this project
                    </label>
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-1.5">
                        {PROJECT_COLORS.map((c) => (
                          <button
                            key={c}
                            type="button"
                            onClick={() => setEditColor(c)}
                            className={cn(
                              "h-4 w-4 rounded-full border",
                              editColor === c
                                ? "ring-2 ring-text ring-offset-1 ring-offset-surface"
                                : "border-border"
                            )}
                            style={{ backgroundColor: c }}
                          />
                        ))}
                      </div>
                      <div className="flex gap-1.5">
                        <Button size="sm" variant="ghost" onClick={() => setEditingId(null)}>
                          Cancel
                        </Button>
                        <Button size="sm" onClick={saveEdit} disabled={!editName.trim()}>
                          Save
                        </Button>
                      </div>
                    </div>
                  </div>
                ) : (
                  <>
                    <div className="flex min-w-0 items-start gap-2.5">
                      <span
                        className="mt-1.5 h-3 w-3 shrink-0 rounded-full"
                        style={{ backgroundColor: activeProject.color }}
                      />
                      <div className="min-w-0">
                        <CardTitle className="truncate">{activeProject.name}</CardTitle>
                        {activeProject.description && (
                          <p className="mt-0.5 text-xs text-muted">{activeProject.description}</p>
                        )}
                      </div>
                    </div>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <Button
                        size="sm"
                        onClick={() => startNewChatInProject(activeProject.id)}
                      >
                        <Plus className="h-3.5 w-3.5" /> New chat
                      </Button>
                      <Button
                        size="icon"
                        variant="ghost"
                        aria-label="Edit project"
                        onClick={beginEdit}
                      >
                        <Pencil className="h-3.5 w-3.5" />
                      </Button>
                      <Button
                        size="icon"
                        variant="ghost"
                        aria-label="Delete project"
                        onClick={() => setConfirmDeleteId(activeProject.id)}
                      >
                        <Trash2 className="h-3.5 w-3.5 text-muted hover:text-danger" />
                      </Button>
                    </div>
                  </>
                )}
              </CardHeader>

              <CardContent className="space-y-3 text-xs">
                {activeProject.instructions?.trim() && editingId !== activeProject.id && (
                  <div className="rounded-control border border-accent/25 bg-accent/5 p-3">
                    <div className="mb-1 flex items-center justify-between gap-2">
                      <span className="text-[10.5px] font-semibold uppercase tracking-[0.06em] text-accent">
                        Shared project context
                      </span>
                      <Badge variant="outline">
                        {activeProject.shareContext !== false ? "Sibling chats shared" : "Instructions only"}
                      </Badge>
                    </div>
                    <p className="whitespace-pre-wrap text-[12px] leading-relaxed text-text/90">
                      {activeProject.instructions}
                    </p>
                  </div>
                )}

                {confirmDeleteId === activeProject.id && (
                  <div className="flex flex-wrap items-center justify-between gap-2 rounded-control border border-danger/40 bg-danger/10 p-3">
                    <span className="text-danger">
                      Delete &ldquo;{activeProject.name}&rdquo;? ({projectChats.length} conversation(s))
                    </span>
                    <div className="flex flex-wrap gap-1.5">
                      <Button size="sm" variant="secondary" onClick={() => setConfirmDeleteId(null)}>
                        Cancel
                      </Button>
                      <Button
                        size="sm"
                        variant="secondary"
                        onClick={() => {
                          deleteProject(activeProject.id, false);
                          setConfirmDeleteId(null);
                        }}
                      >
                        Keep chats
                      </Button>
                      <Button
                        size="sm"
                        variant="danger"
                        onClick={() => {
                          deleteProject(activeProject.id, true);
                          setConfirmDeleteId(null);
                        }}
                      >
                        Delete chats too
                      </Button>
                    </div>
                  </div>
                )}

                {availableToAdd.length > 0 && (
                  <div className="flex flex-wrap items-center gap-2">
                    <NativeSelect
                      value={addExistingId}
                      onChange={(e) => setAddExistingId(e.target.value)}
                      className="h-8 min-w-[200px] flex-1 py-0 text-xs"
                    >
                      <option value="">Move an existing chat into this project…</option>
                      {availableToAdd.map((ses) => (
                        <option key={ses.id} value={ses.id}>
                          {ses.title}
                        </option>
                      ))}
                    </NativeSelect>
                    <Button
                      size="sm"
                      variant="secondary"
                      disabled={!addExistingId}
                      onClick={() => {
                        if (!addExistingId) return;
                        assignSessionProject(addExistingId, activeProject.id);
                        setAddExistingId("");
                      }}
                    >
                      Add chat
                    </Button>
                  </div>
                )}

                {projectChats.length === 0 ? (
                  <div className="flex flex-col items-center justify-center rounded-control border border-dashed border-border py-10 text-center">
                    <FolderKanban className="mb-2 h-6 w-6 text-muted/60" />
                    <div className="text-sm font-medium text-text">No conversations yet</div>
                    <p className="mt-1 text-xs text-muted">
                      Start a new chat inside &ldquo;{activeProject.name}&rdquo; or move one in from History.
                    </p>
                    <Button
                      size="sm"
                      variant="secondary"
                      className="mt-3"
                      onClick={() => startNewChatInProject(activeProject.id)}
                    >
                      <Plus className="h-3.5 w-3.5" /> Start first chat
                    </Button>
                  </div>
                ) : (
                  <div className="space-y-1.5">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="text-[11px] text-muted">
                        {projectChats.length} conversation{projectChats.length === 1 ? "" : "s"}
                      </div>
                      <NativeSelect
                        aria-label="Sort project conversations"
                        value={chatSort}
                        onChange={(e) =>
                          setChatSort(e.target.value as "newest" | "oldest" | "messages")
                        }
                        className="h-7 w-auto py-0 text-[11px]"
                      >
                        <option value="newest">Newest first</option>
                        <option value="oldest">Oldest first (chronological)</option>
                        <option value="messages">Most messages</option>
                      </NativeSelect>
                    </div>
                    {projectChats.map((ses) => (
                      <div
                        key={ses.id}
                        className="flex flex-wrap items-center justify-between gap-2 rounded-control border border-border bg-bg px-3 py-2"
                      >
                        {renamingChatId === ses.id ? (
                          <div className="flex min-w-0 flex-1 items-center gap-1.5">
                            <Input
                              value={renameDraft}
                              onChange={(e) => setRenameDraft(e.target.value)}
                              onKeyDown={(e) => {
                                if (e.key === "Enter") {
                                  renameSession(ses.id, renameDraft);
                                  setRenamingChatId(null);
                                }
                              }}
                              className="h-7 text-xs"
                            />
                            <Button
                              size="icon"
                              variant="ghost"
                              className="h-7 w-7"
                              aria-label="Save chat title"
                              onClick={() => {
                                renameSession(ses.id, renameDraft);
                                setRenamingChatId(null);
                              }}
                            >
                              <Check className="h-3.5 w-3.5 text-verified" />
                            </Button>
                            <Button
                              size="icon"
                              variant="ghost"
                              className="h-7 w-7"
                              aria-label="Cancel rename"
                              onClick={() => setRenamingChatId(null)}
                            >
                              <X className="h-3.5 w-3.5" />
                            </Button>
                          </div>
                        ) : (
                          <button
                            type="button"
                            onClick={() => loadSession(ses.id)}
                            className="flex min-w-0 flex-1 items-center gap-2 text-left hover:text-accent"
                          >
                            <MessageSquare className="h-3.5 w-3.5 shrink-0 text-muted" />
                            <span className="truncate font-medium text-text">{ses.title}</span>
                            <span className="shrink-0 text-[11px] text-muted">
                              {ses.turns.length} msgs · {formatWhen(ses.updatedAt)}
                            </span>
                          </button>
                        )}
                        <div className="flex items-center gap-1">
                          <NativeSelect
                            aria-label={`Assign project for ${ses.title}`}
                            value={ses.projectId ?? ""}
                            onChange={(e) =>
                              assignSessionProject(ses.id, e.target.value || null)
                            }
                            className="h-7 w-32 text-[11px]"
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
                            className="h-7 w-7"
                            aria-label={`Rename ${ses.title}`}
                            onClick={() => {
                              setRenamingChatId(ses.id);
                              setRenameDraft(ses.title);
                            }}
                          >
                            <Pencil className="h-3 w-3 text-muted" />
                          </Button>
                          <Button
                            size="icon"
                            variant="ghost"
                            className="h-7 w-7"
                            aria-label={`Delete ${ses.title}`}
                            onClick={() => deleteSavedSession(ses.id)}
                          >
                            <Trash2 className="h-3 w-3 text-muted hover:text-danger" />
                          </Button>
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </CardContent>
            </Card>
          )}
        </div>
      )}
    </div>
  );
}
