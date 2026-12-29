import { useFormatLearning, suggestion } from "@/store/formatLearning";
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { warkamApi, ApiError } from "@/lib/api";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input, Textarea } from "@/components/ui/input";
import {
  CapabilityTag,
  EmptyState,
  ErrorState,
  LoadingState,
  PageHeading,
} from "@/components/shared/StateBlocks";
import { formatPct } from "@/lib/utils";

export function EvolutionView() {
  const qc = useQueryClient();
  const learning = useFormatLearning();
  const [target, setTarget] = useState("context/compaction");
  const [desc, setDesc] = useState("");
  const [rationale, setRationale] = useState("");
  const [errMsg, setErrMsg] = useState<{ text: string; status?: number } | null>(null);
  const [savedMsg, setSavedMsg] = useState<string | null>(null);

  const evoQuery = useQuery({ queryKey: ["evolution"], queryFn: warkamApi.evolution });

  const proposeMut = useMutation({
    mutationFn: () =>
      warkamApi.proposeEvolution({
        target_component: target.trim(),
        description: desc.trim(),
        rationale: rationale.trim(),
      }),
    onSuccess: () => {
      setDesc("");
      setRationale("");
      setErrMsg(null);
      setSavedMsg("Candidate proposal queued for independent validation.");
      window.setTimeout(() => setSavedMsg(null), 3000);
      qc.invalidateQueries({ queryKey: ["evolution"] });
      qc.invalidateQueries({ queryKey: ["audit"] });
    },
    onError: (err) => {
      setSavedMsg(null);
      setErrMsg({
        text: err.message,
        status: err instanceof ApiError ? err.status : undefined,
      });
      qc.invalidateQueries({ queryKey: ["audit"] });
    },
  });

  const data = evoQuery.data;

  return (
    <div className="mx-auto max-w-6xl space-y-4 p-4 sm:p-6">
      <section className="space-y-3 rounded-card border border-border bg-surface p-5 text-sm">
        <h2 className="font-semibold">Learn my output format</h2>
        <p className="text-muted">Opt in to remember the last 12 explicit format choices on this browser for this project. Auto uses the leading format after three matching choices. Ties stay automatic. Only format names are saved here.</p>
        <p>{learning.enabled ? "On" : "Off"} · {learning.history.length} choices · Recommendation {suggestion(learning.history)}</p>
        <div className="flex flex-wrap gap-2">
          <Button onClick={learning.toggle}>{learning.enabled ? "Pause learning" : "Enable learning"}</Button>
          <Button disabled={!learning.history.length} onClick={learning.undo}>Undo last choice</Button>
          <Button onClick={learning.clear}>Clear and disable</Button>
        </div>
      </section>
      <PageHeading
        title="Learning & Controlled Evolution"
        description="Validated experience store, promoted skills, meta-learning counters, and governance-guarded self-evolution proposals."
        badge={<CapabilityTag kind="experimental" text="Protected Governance Active" />}
      />

      {evoQuery.isLoading ? (
        <LoadingState />
      ) : evoQuery.isError ? (
        <ErrorState message={(evoQuery.error as Error).message} onRetry={() => evoQuery.refetch()} />
      ) : data ? (
        <>
          {data.builtin_skills_count !== undefined && <p className="text-sm text-muted">
            {data.builtin_skills_count} built-in skills are available in Chat → Skills.
            The promoted skills below come from reviewed experiences.
          </p>}
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <Card>
              <CardContent className="p-4">
                <div className="text-[11px] uppercase text-muted">Validated Experiences</div>
                <div className="mt-1 text-2xl font-semibold text-text">{data.experiences.length}</div>
              </CardContent>
            </Card>
            <Card>
              <CardContent className="p-4">
                <div className="text-[11px] uppercase text-muted">Promoted Skills</div>
                <div className="mt-1 text-2xl font-semibold text-verified">{data.skills.length}</div>
              </CardContent>
            </Card>
            <Card>
              <CardContent className="p-4">
                <div className="text-[11px] uppercase text-muted">Failure Lessons</div>
                <div className="mt-1 text-2xl font-semibold text-warn">{data.failure_lessons_count}</div>
              </CardContent>
            </Card>
          </div>

          <Card>
            <CardHeader>
              <CardTitle>Propose Candidate Improvement (Governance Guarded)</CardTitle>
              <Badge variant="outline">Protected boundaries reject 403</Badge>
            </CardHeader>
            <CardContent className="space-y-2">
              <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                <Input
                  value={target}
                  onChange={(e) => setTarget(e.target.value)}
                  placeholder="Target component (e.g. context/compaction or ProtectedPolicyKernel)"
                />
                <Input
                  value={desc}
                  onChange={(e) => setDesc(e.target.value)}
                  placeholder="Proposed improvement description"
                />
              </div>
              <Textarea
                rows={2}
                value={rationale}
                onChange={(e) => setRationale(e.target.value)}
                placeholder="Observed weakness & expected measurable gain..."
              />
              {errMsg && <ErrorState message={errMsg.text} status={errMsg.status} />}
              {savedMsg && (
                <div className="rounded-control border border-verified/40 bg-verified/10 px-3 py-2 text-xs text-verified">
                  {savedMsg}
                </div>
              )}
              <Button
                variant="default"
                disabled={proposeMut.isPending || !target.trim() || !desc.trim()}
                onClick={() => proposeMut.mutate()}
              >
                Submit Guarded Proposal
              </Button>
            </CardContent>
          </Card>

          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            <Card>
              <CardHeader>
                <CardTitle>Recent Experiences ({data.experiences.length})</CardTitle>
              </CardHeader>
              <CardContent className="max-h-80 space-y-2 overflow-y-auto text-xs">
                {data.experiences.length === 0 ? (
                  <EmptyState title="No experiences recorded" description="Verified tasks automatically persist reusable experiences." />
                ) : (
                  data.experiences.slice(-15).reverse().map((e) => (
                    <div key={e.id} className="rounded-control border border-border bg-bg p-2.5">
                      <div className="flex items-center justify-between gap-2">
                        <span className="truncate font-medium text-text">{e.objective_pattern}</span>
                        <Badge variant={e.succeeded ? "verified" : "danger"}>
                          {formatPct(e.observer_score)} · reuse:{e.reuse_count}
                        </Badge>
                      </div>
                      <div className="mt-1 text-muted">{e.strategy_summary}</div>
                    </div>
                  ))
                )}
              </CardContent>
            </Card>

            <Card>
              <CardHeader>
                <CardTitle>Evolution Proposals ({data.proposals.length})</CardTitle>
              </CardHeader>
              <CardContent className="max-h-80 space-y-2 overflow-y-auto text-xs">
                {data.proposals.length === 0 ? (
                  <EmptyState title="No proposals yet" description="Submit a candidate above; autonomous mutation of protected security paths is blocked." />
                ) : (
                  data.proposals.slice().reverse().map((p) => (
                    <div key={p.id} className="rounded-control border border-border bg-bg p-2.5">
                      <div className="flex items-center justify-between gap-2">
                        <span className="font-mono text-accent">{p.target_component}</span>
                        <Badge variant="outline">{p.stage}</Badge>
                      </div>
                      <div className="mt-1 text-text">{p.description}</div>
                    </div>
                  ))
                )}
              </CardContent>
            </Card>
          </div>

          {data.skills.length > 0 && (
            <Card>
              <CardHeader>
                <CardTitle>Promoted Skills ({data.skills.length})</CardTitle>
              </CardHeader>
              <CardContent className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3 text-xs">
                {data.skills.map((s) => (
                  <div key={s.id} className="rounded-control border border-border bg-bg p-2.5">
                    <div className="flex items-center justify-between gap-2">
                      <span className="truncate font-semibold text-text">{s.name}</span>
                      <Badge variant={s.verified ? "verified" : "outline"}>v{s.version}</Badge>
                    </div>
                    <div className="mt-1 flex flex-wrap gap-1">
                      {s.disciplines.map((d) => (
                        <Badge key={d} variant="outline">{d}</Badge>
                      ))}
                    </div>
                    {s.tool_sequence.length > 0 && (
                      <div className="mt-1 font-mono text-[10px] text-muted">
                        tools: {s.tool_sequence.join(" → ")}
                      </div>
                    )}
                  </div>
                ))}
              </CardContent>
            </Card>
          )}
        </>
      ) : null}
    </div>
  );
}
