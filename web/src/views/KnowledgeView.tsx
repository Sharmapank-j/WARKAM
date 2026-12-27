import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus, Search, Trash2, X } from "lucide-react";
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

export function KnowledgeView() {
  const qc = useQueryClient();
  const [query, setQuery] = useState("");
  const [submittedQ, setSubmittedQ] = useState("");

  const [memTitle, setMemTitle] = useState("");
  const [memKind, setMemKind] = useState("semantic");
  const [memContent, setMemContent] = useState("");
  const [memEpistemic, setMemEpistemic] = useState("user_belief");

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

  const addMem = useMutation({
    mutationFn: warkamApi.addMemory,
    onSuccess: () => {
      setMemTitle("");
      setMemContent("");
      qc.invalidateQueries({ queryKey: ["memory"] });
      qc.invalidateQueries({ queryKey: ["knowledge"] });
    },
  });

  const delMem = useMutation({
    mutationFn: warkamApi.deleteMemory,
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["memory"] });
      qc.invalidateQueries({ queryKey: ["knowledge"] });
    },
  });

  const addKnw = useMutation({
    mutationFn: warkamApi.addKnowledge,
    onSuccess: () => {
      setKnwSubj("");
      setKnwPred("");
      setKnwBody("");
      qc.invalidateQueries({ queryKey: ["knowledge"] });
    },
  });

  const nodes = knwQuery.data?.nodes ?? [];
  const memories = memQuery.data?.entries ?? [];
  const hits = knwQuery.data?.hybrid_hits ?? [];

  return (
    <div className="mx-auto max-w-6xl p-4 sm:p-6">
      <PageHeading
        title="Knowledge & Memory"
        description="Hybrid RRF retrieval (full-text + cosine lexical vector), hierarchical memory controls, provenance integrity, contradiction checks, and knowledge graph."
        badge={<CapabilityTag kind="live" text="Local Pure-Rust Index" />}
      />

      {/* Search bar */}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          setSubmittedQ(query.trim());
        }}
        className="mb-4 flex flex-wrap gap-2"
      >
        <div className="relative flex-1 min-w-[200px]">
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
        <Button type="submit" variant="default">Search</Button>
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
            <Badge variant={knwQuery.data?.integrity.healthy ? "verified" : "danger"}>
              Integrity: {knwQuery.data?.integrity.healthy ? "healthy" : "mismatch"}
            </Badge>
            <Badge variant={knwQuery.data?.contradictions.length ? "warn" : "outline"}>
              Contradictions: {knwQuery.data?.contradictions.length ?? 0}
            </Badge>
          </div>

          <Tabs defaultValue="retrieval">
            <TabsList>
              <TabsTrigger value="retrieval">Hybrid Retrieval</TabsTrigger>
              <TabsTrigger value="memory">Hierarchical Memory</TabsTrigger>
              <TabsTrigger value="graph">Knowledge Graph</TabsTrigger>
              <TabsTrigger value="provenance">Add Verified Fact</TabsTrigger>
            </TabsList>

            <TabsContent value="retrieval" className="mt-3">
              <Card>
                <CardHeader>
                  <CardTitle>{submittedQ ? `RRF Results for "${submittedQ}"` : "Indexed Knowledge Nodes"}</CardTitle>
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
                              <td className="py-2 pr-3 font-mono text-[11px] text-accent">{docId}</td>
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
                        <div key={n.id} className="rounded-control border border-border bg-bg p-3 text-xs">
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <span className="font-semibold text-text">
                              {n.subject} <span className="text-muted">· {n.predicate}</span>
                            </span>
                            <div className="flex gap-1">
                              <Badge variant="outline">{n.tier}</Badge>
                              <Badge variant="accent">{n.epistemic_status}</Badge>
                            </div>
                          </div>
                          <p className="mt-1 text-muted">{n.content}</p>
                          <div className="mt-1 font-mono text-[10px] text-muted/80">
                            sha256: {n.source_sha256.slice(0, 14)} · src: {n.source_provenance}
                          </div>
                        </div>
                      ))}
                    </div>
                  )}
                </CardContent>
              </Card>
            </TabsContent>

            <TabsContent value="memory" className="mt-3 space-y-4">
              <Card>
                <CardHeader>
                  <CardTitle>Add Memory Entry</CardTitle>
                </CardHeader>
                <CardContent>
                  <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-4">
                    <Input placeholder="Title" value={memTitle} onChange={(e) => setMemTitle(e.target.value)} />
                    <NativeSelect value={memKind} onChange={(e) => setMemKind(e.target.value)}>
                      {["semantic", "episodic", "procedural", "project", "failure", "evidence", "creative", "research", "device", "performance", "evolutionary"].map((k) => (
                        <option key={k} value={k}>{k}</option>
                      ))}
                    </NativeSelect>
                    <NativeSelect value={memEpistemic} onChange={(e) => setMemEpistemic(e.target.value)}>
                      {["user_belief", "user_preference", "verified_fact", "hypothesis", "assumption"].map((e) => (
                        <option key={e} value={e}>{e}</option>
                      ))}
                    </NativeSelect>
                    <Button
                      variant="default"
                      disabled={addMem.isPending || !memTitle.trim() || !memContent.trim()}
                      onClick={() =>
                        addMem.mutate({
                          title: memTitle.trim(),
                          content: memContent.trim(),
                          kind: memKind,
                          epistemic_status: memEpistemic,
                        })
                      }
                    >
                      <Plus className="h-3.5 w-3.5" /> Save Memory
                    </Button>
                  </div>
                  <Input
                    className="mt-2"
                    placeholder="Memory content (kept strictly local)..."
                    value={memContent}
                    onChange={(e) => setMemContent(e.target.value)}
                  />
                  {(addMem.isError || delMem.isError) && (
                    <div className="mt-2">
                      <ErrorState message={((addMem.error ?? delMem.error) as Error).message} />
                    </div>
                  )}
                </CardContent>
              </Card>

              <Card>
                <CardHeader>
                  <CardTitle>Stored Memories ({memories.length})</CardTitle>
                </CardHeader>
                <CardContent className="space-y-2">
                  {memories.slice().reverse().map((m) => (
                    <div key={m.id} className="flex items-start justify-between gap-3 rounded-control border border-border bg-bg p-3 text-xs">
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <span className="font-semibold text-text">{m.title}</span>
                          <Badge variant="outline">{m.kind}</Badge>
                          <Badge variant="accent">{m.epistemic_status}</Badge>
                        </div>
                        <p className="mt-1 break-words text-muted">{m.content}</p>
                      </div>
                      <Button
                        size="icon"
                        variant="ghost"
                        aria-label={`Delete memory ${m.title}`}
                        onClick={() => delMem.mutate(m.id)}
                      >
                        <Trash2 className="h-3.5 w-3.5 text-danger" />
                      </Button>
                    </div>
                  ))}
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
                    <EmptyState title="Empty graph" description="Add knowledge nodes to visualize relationships." />
                  ) : (
                    <svg width={Math.max(600, nodes.length * 190)} height={220} role="img" aria-label="Knowledge graph">
                      {nodes.map((n, i) => (
                        <g key={n.id} transform={`translate(${24 + i * 190}, 70)`}>
                          <title>{`${n.subject} · ${n.predicate}: ${n.content}`}</title>
                          <rect width="164" height="72" rx="10" fill="var(--wk-surface)" stroke="var(--wk-accent)" strokeWidth="1.2" />
                          <text x="10" y="24" fill="var(--wk-text)" fontSize="11" fontWeight="600">{n.subject.slice(0, 20)}</text>
                          <text x="10" y="42" fill="var(--wk-accent)" fontSize="10" fontFamily="JetBrains Mono, monospace">{n.predicate.slice(0, 20)}</text>
                          <text x="10" y="59" fill="var(--wk-muted)" fontSize="10">{n.tier} · v{n.version}</text>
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
                    <Input placeholder="Subject (e.g. Li-ion cell)" value={knwSubj} onChange={(e) => setKnwSubj(e.target.value)} />
                    <Input placeholder="Predicate (e.g. max_temp_c)" value={knwPred} onChange={(e) => setKnwPred(e.target.value)} />
                  </div>
                  <Input placeholder="Content / verifiable claim..." value={knwBody} onChange={(e) => setKnwBody(e.target.value)} />
                  <Button
                    variant="default"
                    disabled={addKnw.isPending || !knwSubj.trim() || !knwPred.trim() || !knwBody.trim()}
                    onClick={() => addKnw.mutate({ subject: knwSubj, predicate: knwPred, content: knwBody })}
                  >
                    Record &amp; Reindex
                  </Button>
                  {addKnw.isError && (
                    <ErrorState message={(addKnw.error as Error).message} />
                  )}
                </CardContent>
              </Card>
            </TabsContent>
          </Tabs>
        </div>
      )}
    </div>
  );
}
