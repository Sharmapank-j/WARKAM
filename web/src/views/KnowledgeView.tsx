import { useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Check, Download, Pencil, Pin, Plus, Search, Trash2, X } from "lucide-react";
import { warkamApi } from "@/lib/api";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input, NativeSelect } from "@/components/ui/input";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/controls";
import {
  CapabilityTag,
  EmptyState,
  ErrorState,
  LoadingState,
  PageHeading,
} from "@/components/shared/StateBlocks";
import type { MemoryEntry } from "@/types/contracts";

const MEMORY_KINDS = [
  "semantic",
  "episodic",
  "procedural",
  "project",
  "failure",
  "evidence",
  "creative",
  "research",
  "device",
  "performance",
  "evolutionary",
];

const EPISTEMIC_OPTIONS = [
  "user_preference",
  "user_belief",
  "verified_fact",
  "hypothesis",
  "assumption",
];

export function KnowledgeView() {
  const qc = useQueryClient();
  const [query, setQuery] = useState("");
  const [submittedQ, setSubmittedQ] = useState("");

  const [memFilter, setMemFilter] = useState("");
  const [memKindFilter, setMemKindFilter] = useState("all");
  const [memTitle, setMemTitle] = useState("");
  const [memKind, setMemKind] = useState("semantic");
  const [memContent, setMemContent] = useState("");
  const [memEpistemic, setMemEpistemic] = useState("user_preference");
  const [memPinned, setMemPinned] = useState(false);

  const [editingMem, setEditingMem] = useState<{
    id: string;
    title: string;
    content: string;
    kind: string;
    epistemic_status: string;
    retention_days: string;
  } | null>(null);

  const [knwSubj, setKnwSubj] = useState("");
  const [knwPred, setKnwPred] = useState("");
  const [knwBody, setKnwBody] = useState("");

  const knwQuery = useQuery({
    queryKey: ["knowledge", submittedQ],
    queryFn: () => warkamApi.knowledge(submittedQ || undefined),
  });

  const memQuery = useQuery({
    queryKey: ["memory"],
    queryFn: () => warkamApi.memory(),
  });

  const ctxQuery = useQuery({
    queryKey: ["context-preview"],
    queryFn: warkamApi.contextPreview,
  });

  const invalidateAll = () => {
    qc.invalidateQueries({ queryKey: ["memory"] });
    qc.invalidateQueries({ queryKey: ["knowledge"] });
    qc.invalidateQueries({ queryKey: ["context-preview"] });
  };

  const addMem = useMutation({
    mutationFn: warkamApi.addMemory,
    onSuccess: () => {
      setMemTitle("");
      setMemContent("");
      setMemPinned(false);
      invalidateAll();
    },
  });

  const updMem = useMutation({
    mutationFn: ({
      id,
      patch,
    }: {
      id: string;
      patch: Parameters<typeof warkamApi.updateMemory>[1];
    }) => warkamApi.updateMemory(id, patch),
    onSuccess: () => {
      setEditingMem(null);
      invalidateAll();
    },
  });

  const delMem = useMutation({
    mutationFn: warkamApi.deleteMemory,
    onSuccess: invalidateAll,
  });

  const addKnw = useMutation({
    mutationFn: warkamApi.addKnowledge,
    onSuccess: () => {
      setKnwSubj("");
      setKnwPred("");
      setKnwBody("");
      invalidateAll();
    },
  });

  const delKnw = useMutation({
    mutationFn: warkamApi.deleteKnowledge,
    onSuccess: invalidateAll,
  });

  const handleExportMemory = async () => {
    const data = await warkamApi.exportMemory();
    const blob = new Blob([JSON.stringify(data, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "warkam-memory.json";
    a.click();
    URL.revokeObjectURL(url);
  };

  const nodes = knwQuery.data?.nodes ?? [];
  const memories = memQuery.data?.entries ?? [];
  const hits = knwQuery.data?.hybrid_hits ?? [];
  const pinnedCount = memories.filter((m) => m.pinned).length;

  const filteredMemories = useMemo(() => {
    const q = memFilter.trim().toLowerCase();
    return memories
      .filter((m) => (memKindFilter === "all" ? true : m.kind === memKindFilter))
      .filter((m) =>
        !q
          ? true
          : `${m.title} ${m.content} ${m.kind} ${m.source}`.toLowerCase().includes(q)
      )
      .sort((a, b) => {
        if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
        return (b.updated_at ?? "").localeCompare(a.updated_at ?? "");
      });
  }, [memories, memFilter, memKindFilter]);

  const startEdit = (m: MemoryEntry) => {
    setEditingMem({
      id: m.id,
      title: m.title,
      content: m.content,
      kind: m.kind,
      epistemic_status: m.epistemic_status,
      retention_days: m.retention_days ? String(m.retention_days) : "",
    });
  };

  return (
    <div className="mx-auto max-w-6xl p-4 sm:p-6">
      <PageHeading
        title="Knowledge, Context & Memory"
        description="Hybrid RRF retrieval, pinned-always hierarchical memory with edit/revision/retention/export controls, provenance graph, and live chat context preview."
        badge={<CapabilityTag kind="live" text="Local Pure-Rust Index" />}
      />

      <form
        onSubmit={(e) => {
          e.preventDefault();
          setSubmittedQ(query.trim());
        }}
        className="mb-4 flex flex-wrap gap-2"
      >
        <div className="relative min-w-[200px] flex-1">
          <Search className="pointer-events-none absolute left-2.5 top-2.5 h-4 w-4 text-muted" />
          <Input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Hybrid RRF search across knowledge nodes and personal memory..."
            className="pl-8 pr-8"
          />
          {(query || submittedQ) && (
            <button
              type="button"
              aria-label="Clear search"
              onClick={() => {
                setQuery("");
                setSubmittedQ("");
              }}
              className="absolute right-2.5 top-2.5 text-muted hover:text-text"
            >
              <X className="h-4 w-4" />
            </button>
          )}
        </div>
        <Button type="submit" variant="default">
          Search
        </Button>
      </form>

      {knwQuery.isLoading ? (
        <LoadingState />
      ) : knwQuery.isError ? (
        <ErrorState message={(knwQuery.error as Error).message} onRetry={() => knwQuery.refetch()} />
      ) : (
        <div className="space-y-4">
          <div className="flex flex-wrap gap-2">
            <Badge variant="verified">Nodes: {knwQuery.data?.total_nodes ?? 0}</Badge>
            <Badge variant="accent">Memories: {memories.length}</Badge>
            <Badge variant={pinnedCount > 0 ? "verified" : "outline"}>
              Pinned (always active): {pinnedCount}
            </Badge>
            <Badge variant={knwQuery.data?.integrity.healthy ? "verified" : "danger"}>
              Integrity: {knwQuery.data?.integrity.healthy ? "healthy" : "mismatch"}
            </Badge>
            <Badge variant={knwQuery.data?.contradictions.length ? "warn" : "outline"}>
              Contradictions: {knwQuery.data?.contradictions.length ?? 0}
            </Badge>
          </div>

          <Tabs defaultValue="memory">
            <TabsList>
              <TabsTrigger value="memory">Hierarchical Memory</TabsTrigger>
              <TabsTrigger value="context">Context Preview</TabsTrigger>
              <TabsTrigger value="retrieval">Hybrid Retrieval</TabsTrigger>
              <TabsTrigger value="graph">Knowledge Graph</TabsTrigger>
              <TabsTrigger value="provenance">Add Verified Fact</TabsTrigger>
            </TabsList>

            <TabsContent value="memory" className="mt-3 space-y-4">
              <Card>
                <CardHeader>
                  <CardTitle>Add Memory Entry</CardTitle>
                  <Button size="sm" variant="ghost" onClick={() => void handleExportMemory()}>
                    <Download className="h-3.5 w-3.5" /> Export JSON
                  </Button>
                </CardHeader>
                <CardContent className="space-y-2">
                  <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-5">
                    <Input
                      placeholder="Title"
                      value={memTitle}
                      onChange={(e) => setMemTitle(e.target.value)}
                    />
                    <NativeSelect value={memKind} onChange={(e) => setMemKind(e.target.value)}>
                      {MEMORY_KINDS.map((k) => (
                        <option key={k} value={k}>
                          {k}
                        </option>
                      ))}
                    </NativeSelect>
                    <NativeSelect
                      value={memEpistemic}
                      onChange={(e) => setMemEpistemic(e.target.value)}
                    >
                      {EPISTEMIC_OPTIONS.map((e) => (
                        <option key={e} value={e}>
                          {e}
                        </option>
                      ))}
                    </NativeSelect>
                    <Button
                      type="button"
                      aria-pressed={memPinned} variant={memPinned ? "default" : "secondary"}
                      onClick={() => setMemPinned((v) => !v)}
                    >
                      <Pin className="h-3.5 w-3.5" /> {memPinned ? "Pinned" : "Pin"}
                    </Button>
                    <Button
                      variant="default"
                      disabled={addMem.isPending || !memTitle.trim() || !memContent.trim()}
                      onClick={() =>
                        addMem.mutate({
                          title: memTitle.trim(),
                          content: memContent.trim(),
                          kind: memKind,
                          epistemic_status: memEpistemic,
                          pinned: memPinned,
                        })
                      }
                    >
                      <Plus className="h-3.5 w-3.5" /> Save Memory
                    </Button>
                  </div>
                  <Input
                    placeholder="Memory content (kept strictly local)..."
                    value={memContent}
                    onChange={(e) => setMemContent(e.target.value)}
                  />
                  {(addMem.isError || updMem.isError || delMem.isError) && (
                    <ErrorState
                      message={((addMem.error ?? updMem.error ?? delMem.error) as Error).message}
                    />
                  )}
                </CardContent>
              </Card>

              <Card>
                <CardHeader className="flex flex-wrap items-center justify-between gap-2">
                  <CardTitle>
                    Stored Memories ({filteredMemories.length} / {memories.length})
                  </CardTitle>
                  <div className="flex flex-wrap items-center gap-2">
                    <Input
                      value={memFilter}
                      onChange={(e) => setMemFilter(e.target.value)}
                      placeholder="Filter memories..."
                      className="h-8 w-44 text-xs"
                    />
                    <NativeSelect
                      value={memKindFilter}
                      onChange={(e) => setMemKindFilter(e.target.value)}
                      className="h-8 w-36 text-xs"
                    >
                      <option value="all">all kinds</option>
                      {MEMORY_KINDS.map((k) => (
                        <option key={k} value={k}>
                          {k}
                        </option>
                      ))}
                    </NativeSelect>
                  </div>
                </CardHeader>
                <CardContent className="space-y-2">
                  {filteredMemories.length === 0 ? (
                    <EmptyState
                      title="No matching memories"
                      description="Adjust the filter or add a pinned memory above to keep critical preferences active in every chat."
                    />
                  ) : (
                    filteredMemories.slice(0, 80).map((m) => {
                      const isEditing = editingMem?.id === m.id;
                      return (
                        <div
                          key={m.id}
                          className="rounded-control border border-border bg-bg p-3 text-xs"
                        >
                          {isEditing ? (
                            <div className="space-y-2">
                              <div className="grid grid-cols-1 gap-2 sm:grid-cols-4">
                                <Input
                                  value={editingMem.title}
                                  onChange={(e) =>
                                    setEditingMem({ ...editingMem, title: e.target.value })
                                  }
                                />
                                <NativeSelect
                                  value={editingMem.kind}
                                  onChange={(e) =>
                                    setEditingMem({ ...editingMem, kind: e.target.value })
                                  }
                                >
                                  {MEMORY_KINDS.map((k) => (
                                    <option key={k} value={k}>
                                      {k}
                                    </option>
                                  ))}
                                </NativeSelect>
                                <NativeSelect
                                  value={editingMem.epistemic_status}
                                  onChange={(e) =>
                                    setEditingMem({
                                      ...editingMem,
                                      epistemic_status: e.target.value,
                                    })
                                  }
                                >
                                  {EPISTEMIC_OPTIONS.map((ep) => (
                                    <option key={ep} value={ep}>
                                      {ep}
                                    </option>
                                  ))}
                                </NativeSelect>
                                <NativeSelect
                                  value={editingMem.retention_days}
                                  onChange={(e) =>
                                    setEditingMem({
                                      ...editingMem,
                                      retention_days: e.target.value,
                                    })
                                  }
                                >
                                  <option value="">Keep forever</option>
                                  <option value="7">7 days</option>
                                  <option value="30">30 days</option>
                                  <option value="90">90 days</option>
                                </NativeSelect>
                              </div>
                              <Input
                                value={editingMem.content}
                                onChange={(e) =>
                                  setEditingMem({ ...editingMem, content: e.target.value })
                                }
                              />
                              <div className="flex justify-end gap-1.5">
                                <Button
                                  size="sm"
                                  variant="ghost"
                                  onClick={() => setEditingMem(null)}
                                >
                                  Cancel
                                </Button>
                                <Button
                                  size="sm"
                                  variant="default"
                                  disabled={!editingMem.title.trim() || !editingMem.content.trim()}
                                  onClick={() =>
                                    updMem.mutate({
                                      id: editingMem.id,
                                      patch: {
                                        title: editingMem.title.trim(),
                                        content: editingMem.content.trim(),
                                        kind: editingMem.kind,
                                        epistemic_status: editingMem.epistemic_status,
                                        retention_days: editingMem.retention_days
                                          ? Number(editingMem.retention_days)
                                          : null,
                                      },
                                    })
                                  }
                                >
                                  <Check className="h-3.5 w-3.5" /> Save Revision
                                </Button>
                              </div>
                            </div>
                          ) : (
                            <div className="flex items-start justify-between gap-3">
                              <div className="min-w-0">
                                <div className="flex flex-wrap items-center gap-1.5">
                                  <span className="font-semibold text-text">{m.title}</span>
                                  {m.pinned && <Badge variant="verified">pinned</Badge>}
                                  <Badge variant="outline">{m.kind}</Badge>
                                  <Badge variant="accent">{m.epistemic_status}</Badge>
                                  {m.revision && m.revision > 1 && (
                                    <Badge variant="outline">v{m.revision}</Badge>
                                  )}
                                  {m.retention_days && (
                                    <Badge variant="outline">{m.retention_days}d</Badge>
                                  )}
                                </div>
                                <p className="mt-1 break-words text-muted">{m.content}</p>
                                <div className="mt-1 font-mono text-[10px] text-muted/75">
                                  src: {m.source}
                                </div>
                              </div>
                              <div className="flex shrink-0 items-center gap-1">
                                <Button
                                  size="icon"
                                  variant="ghost"
                                  aria-label={m.pinned ? `Unpin ${m.title}` : `Pin ${m.title}`}
                                  title={m.pinned ? "Unpin memory" : "Pin so it is always included in chat"}
                                  onClick={() =>
                                    updMem.mutate({ id: m.id, patch: { pinned: !m.pinned } })
                                  }
                                >
                                  <Pin
                                    className={`h-3.5 w-3.5 ${m.pinned ? "text-verified" : "text-muted"}`}
                                  />
                                </Button>
                                <Button
                                  size="icon"
                                  variant="ghost"
                                  aria-label={`Edit memory ${m.title}`}
                                  onClick={() => startEdit(m)}
                                >
                                  <Pencil className="h-3.5 w-3.5 text-muted hover:text-accent" />
                                </Button>
                                <Button
                                  size="icon"
                                  variant="ghost"
                                  aria-label={`Delete memory ${m.title}`}
                                  onClick={() => delMem.mutate(m.id)}
                                >
                                  <Trash2 className="h-3.5 w-3.5 text-danger" />
                                </Button>
                              </div>
                            </div>
                          )}
                        </div>
                      );
                    })
                  )}
                </CardContent>
              </Card>
            </TabsContent>

            <TabsContent value="context" className="mt-3">
              <Card>
                <CardHeader>
                  <CardTitle>Live Chat Context Preview</CardTitle>
                  <Badge variant="outline">
                    Budget: {Math.round((ctxQuery.data?.context_budget_bytes ?? 32768) / 1024)} KB
                  </Badge>
                </CardHeader>
                <CardContent className="space-y-3 text-xs">
                  <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                    <div className="rounded-control border border-border bg-bg p-2.5">
                      <div className="text-muted">Profile items</div>
                      <div className="mt-0.5 text-base font-semibold text-text">
                        {ctxQuery.data?.profile_items_count ?? 0}
                      </div>
                    </div>
                    <div className="rounded-control border border-border bg-bg p-2.5">
                      <div className="text-muted">Pinned memories</div>
                      <div className="mt-0.5 text-base font-semibold text-verified">
                        {ctxQuery.data?.pinned_memories.length ?? 0}
                      </div>
                    </div>
                    <div className="rounded-control border border-border bg-bg p-2.5">
                      <div className="text-muted">Knowledge nodes</div>
                      <div className="mt-0.5 text-base font-semibold text-text">
                        {ctxQuery.data?.knowledge_nodes ?? 0}
                      </div>
                    </div>
                    <div className="rounded-control border border-border bg-bg p-2.5">
                      <div className="text-muted">Chat tools</div>
                      <div className="mt-0.5 text-base font-semibold text-accent">
                        {ctxQuery.data?.tools_available.length ?? 0}
                      </div>
                    </div>
                  </div>
                  <div className="rounded-control border border-border bg-bg p-3">
                    <div className="mb-1 text-[11px] font-semibold uppercase tracking-wide text-accent">
                      Personalization Directive (injected into system prompt)
                    </div>
                    <pre className="whitespace-pre-wrap font-mono text-[11px] text-text">
                      {ctxQuery.data?.profile_directive || "(none set — configure in Settings → Profile)"}
                    </pre>
                  </div>
                  <div className="rounded-control border border-border bg-bg p-3">
                    <div className="mb-1 text-[11px] font-semibold uppercase tracking-wide text-muted">
                      Epistemic User Background
                    </div>
                    <pre className="whitespace-pre-wrap font-mono text-[11px] text-text">
                      {ctxQuery.data?.profile_background || "(none saved yet)"}
                    </pre>
                  </div>
                  <div className="rounded-control border border-border bg-bg p-3">
                    <div className="mb-1.5 text-[11px] font-semibold uppercase tracking-wide text-muted">
                      Active In-App &amp; On-Device Chat Tools
                    </div>
                    <div className="flex flex-wrap gap-1.5">
                      {(ctxQuery.data?.tools_available ?? []).map((t) => (
                        <code
                          key={t}
                          className="rounded border border-border bg-surface px-2 py-0.5 font-mono text-[10.5px] text-accent"
                        >
                          {t}
                        </code>
                      ))}
                    </div>
                  </div>
                </CardContent>
              </Card>
            </TabsContent>

            <TabsContent value="retrieval" className="mt-3">
              <Card>
                <CardHeader>
                  <CardTitle>
                    {submittedQ ? `RRF Results for "${submittedQ}"` : "Indexed Knowledge Nodes"}
                  </CardTitle>
                  <Badge variant="outline">Lexical TF-IDF + Hash Vector RRF</Badge>
                </CardHeader>
                <CardContent className="overflow-x-auto">
                  {submittedQ && hits.length === 0 ? (
                    <EmptyState
                      title={`No matches for "${submittedQ}"`}
                      description="Try different keywords or clear search to view all indexed knowledge nodes."
                    />
                  ) : submittedQ && hits.length > 0 ? (
                    <table className="w-full text-left text-xs">
                      <thead className="border-b border-border text-[11px] uppercase text-muted">
                        <tr>
                          <th className="py-2 pr-3">Doc ID</th>
                          <th className="py-2 pr-3">Resolved Content</th>
                          <th className="py-2 text-right">RRF Score</th>
                        </tr>
                      </thead>
                      <tbody>
                        {hits.map(([docId, score]) => {
                          const knw = docId.startsWith("knw:")
                            ? nodes.find((n) => n.id === docId.slice(4))
                            : undefined;
                          const mem = docId.startsWith("mem:")
                            ? memories.find((m) => m.id === docId.slice(4))
                            : undefined;
                          return (
                            <tr key={docId} className="border-b border-border/60 last:border-0">
                              <td className="py-2 pr-3 font-mono text-[11px] text-accent">
                                {docId}
                              </td>
                              <td className="py-2 pr-3 text-text">
                                {knw
                                  ? `${knw.subject} · ${knw.predicate}: ${knw.content}`
                                  : mem
                                    ? `${mem.title}: ${mem.content}`
                                    : "(indexed entry)"}
                              </td>
                              <td className="py-2 text-right font-mono">{score.toFixed(4)}</td>
                            </tr>
                          );
                        })}
                      </tbody>
                    </table>
                  ) : nodes.length === 0 ? (
                    <EmptyState
                      title="No knowledge nodes found"
                      description="Add facts in the Add Verified Fact tab or execute objectives to populate provenance-tracked knowledge."
                    />
                  ) : (
                    <div className="space-y-2">
                      {nodes.map((n) => (
                        <div
                          key={n.id}
                          className="flex items-start justify-between gap-3 rounded-control border border-border bg-bg p-3 text-xs"
                        >
                          <div className="min-w-0 flex-1">
                            <div className="flex flex-wrap items-center gap-2">
                              <span className="font-semibold text-text">
                                {n.subject} <span className="text-muted">· {n.predicate}</span>
                              </span>
                              <Badge variant="outline">{n.tier}</Badge>
                              <Badge variant="accent">{n.epistemic_status}</Badge>
                            </div>
                            <p className="mt-1 text-muted">{n.content}</p>
                            <div className="mt-1 font-mono text-[10px] text-muted/80">
                              sha256: {n.source_sha256.slice(0, 14)} · src: {n.source_provenance}
                            </div>
                          </div>
                          <Button
                            size="icon"
                            variant="ghost"
                            aria-label={`Delete knowledge node ${n.subject}`}
                            onClick={() => delKnw.mutate(n.id)}
                          >
                            <Trash2 className="h-3.5 w-3.5 text-danger" />
                          </Button>
                        </div>
                      ))}
                    </div>
                  )}
                </CardContent>
              </Card>
            </TabsContent>

            <TabsContent value="graph" className="mt-3">
              <Card>
                <CardHeader>
                  <CardTitle>Provenance Knowledge Graph</CardTitle>
                </CardHeader>
                <CardContent className="overflow-x-auto">
                  {nodes.length === 0 ? (
                    <EmptyState
                      title="Empty graph"
                      description="Add knowledge nodes to visualize relationships."
                    />
                  ) : (
                    <svg
                      width={Math.max(600, nodes.length * 190)}
                      height={220}
                      role="img"
                      aria-label="Knowledge graph"
                    >
                      {nodes.map((n, i) => (
                        <g key={n.id} transform={`translate(${24 + i * 190}, 70)`}>
                          <title>{`${n.subject} · ${n.predicate}: ${n.content}`}</title>
                          <rect
                            width="164"
                            height="72"
                            rx="10"
                            fill="var(--wk-surface)"
                            stroke="var(--wk-accent)"
                            strokeWidth="1.2"
                          />
                          <text x="10" y="24" fill="var(--wk-text)" fontSize="11" fontWeight="600">
                            {n.subject.slice(0, 20)}
                          </text>
                          <text
                            x="10"
                            y="42"
                            fill="var(--wk-accent)"
                            fontSize="10"
                            fontFamily="JetBrains Mono, monospace"
                          >
                            {n.predicate.slice(0, 20)}
                          </text>
                          <text x="10" y="59" fill="var(--wk-muted)" fontSize="10">
                            {n.tier} · v{n.version}
                          </text>
                        </g>
                      ))}
                    </svg>
                  )}
                </CardContent>
              </Card>
            </TabsContent>

            <TabsContent value="provenance" className="mt-3">
              <Card>
                <CardHeader>
                  <CardTitle>Add Knowledge Node</CardTitle>
                </CardHeader>
                <CardContent className="space-y-2">
                  <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                    <Input
                      placeholder="Subject (e.g. Li-ion cell)"
                      value={knwSubj}
                      onChange={(e) => setKnwSubj(e.target.value)}
                    />
                    <Input
                      placeholder="Predicate (e.g. max_temp_c)"
                      value={knwPred}
                      onChange={(e) => setKnwPred(e.target.value)}
                    />
                  </div>
                  <Input
                    placeholder="Content / verifiable claim..."
                    value={knwBody}
                    onChange={(e) => setKnwBody(e.target.value)}
                  />
                  <Button
                    variant="default"
                    disabled={addKnw.isPending || !knwSubj.trim() || !knwPred.trim() || !knwBody.trim()}
                    onClick={() =>
                      addKnw.mutate({ subject: knwSubj, predicate: knwPred, content: knwBody })
                    }
                  >
                    Record &amp; Reindex
                  </Button>
                  {addKnw.isError && <ErrorState message={(addKnw.error as Error).message} />}
                </CardContent>
              </Card>
            </TabsContent>
          </Tabs>
        </div>
      )}
    </div>
  );
}
