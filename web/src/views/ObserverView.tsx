import { ReviewPanel } from "./ReviewPanel";
import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { RefreshCw } from "lucide-react";
import { warkamApi } from "@/lib/api";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge, statusBadgeVariant } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ObserverSummary } from "@/components/workspace/ObserverSummary";
import {
  CapabilityTag,
  EmptyState,
  ErrorState,
  LoadingState,
  PageHeading,
} from "@/components/shared/StateBlocks";

export function ObserverView() {
  const { selectedTaskId, setSelectedTaskId } = useWarkamStore();
  const tasksQuery = useQuery({ queryKey: ["tasks"], queryFn: warkamApi.tasks });
  const eventsQuery = useQuery({ queryKey: ["events"], queryFn: warkamApi.events });

  const [directiveMsg, setDirectiveMsg] = useState<string | null>(null);
  const activeId = selectedTaskId ?? tasksQuery.data?.tasks[0]?.id ?? null;

  useEffect(() => setDirectiveMsg(null), [activeId]);

  const issueDirective = async (payload: Record<string, unknown>, label: string) => {
    if (!activeId) return;
    setDirectiveMsg(`Sending ${label}…`);
    try {
      await warkamApi.sendDirective(activeId, payload);
      setDirectiveMsg(`${label} queued. Check the trace for the result.`);
      void trace.refetch();
      void taskDetail.refetch();
    } catch (e) {
      setDirectiveMsg((e as Error).message);
    }
  };

  const trace = useQuery({
    queryKey: ["trace", activeId],
    queryFn: () => warkamApi.trace(activeId as string),
    enabled: Boolean(activeId),
    refetchInterval: q => q.state.data?.running ? 1200 : false,
    staleTime: 0,
  });

  const taskDetail = useQuery({
    queryKey: ["task", activeId],
    queryFn: () => warkamApi.task(activeId as string),
    refetchInterval: q => ["initializing","compiling","executing","verifying","observing"].includes(q.state.data?.current_state ?? "") ? 1200 : false,
    enabled: Boolean(activeId),
  });

  const globalTaskEvents = (eventsQuery.data?.recent ?? []).filter(
    (e) => !activeId || e.task_id === activeId
  );
  const taskEvents: Array<{
    source?: string;
    kind: string;
    message?: string;
  }> =
    globalTaskEvents.length > 0
      ? globalTaskEvents
      : (trace.data?.steps ?? []).map((s) => ({
          source: s.source,
          kind: s.kind,
          message: `#${s.sequence} · ${s.severity} · ${new Date(s.timestamp).toLocaleTimeString()}`,
        }));

  return (
    <div className="mx-auto max-w-6xl p-4 sm:p-6">
      <PageHeading
        title="Observer"
        description="Follow each step, check the evidence and review the final verdict."
        badge={<CapabilityTag kind="live" text="Real Backend Telemetry" />}
        actions={
          <Button
            size="sm"
            variant="secondary"
            disabled={tasksQuery.isFetching || taskDetail.isFetching}
            onClick={() => {
              void tasksQuery.refetch();
              void eventsQuery.refetch();
              if (activeId) {
                void taskDetail.refetch();
                void trace.refetch();
              }
            }}
          >
            <RefreshCw className={`h-3.5 w-3.5 ${tasksQuery.isFetching ? "animate-spin" : ""}`} />
            Refresh
          </Button>
        }
      />

      {tasksQuery.isLoading ? (
        <LoadingState />
      ) : tasksQuery.isError ? (
        <ErrorState message={(tasksQuery.error as Error).message} onRetry={() => tasksQuery.refetch()} />
      ) : !activeId ? (
        <EmptyState
          title="No observed tasks yet"
          description="Execute an objective in Chat to inspect real Observer evaluation reports."
        />
      ) : (
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-[260px_minmax(0,1fr)]">
          <Card className="h-fit">
            <CardHeader>
              <CardTitle>Observed Tasks</CardTitle>
            </CardHeader>
            <CardContent className="max-h-[540px] space-y-1 overflow-y-auto p-2">
              {tasksQuery.data?.tasks.slice(0, 20).map((t) => (
                <button
                  key={t.id}
                  type="button"
                  onClick={() => setSelectedTaskId(t.id)}
                  className={`flex w-full flex-col gap-1 rounded-control border px-2.5 py-2 text-left text-xs ${
                    t.id === activeId
                      ? "border-accent/50 bg-elevated text-text"
                      : "border-transparent hover:bg-elevated/50"
                  }`}
                >
                  <span className="truncate font-medium">{t.objective}</span>
                  <div className="flex items-center justify-between">
                    <Badge variant={statusBadgeVariant(t.state)}>{t.state}</Badge>
                    <span className="font-mono text-[10px] text-muted">rev {t.compiler_revision ?? 1}</span>
                  </div>
                </button>
              ))}
            </CardContent>
          </Card>

          <div className="space-y-4">
            <Card>
              <CardHeader>
                <CardTitle>Evaluation &amp; Proof</CardTitle>
              </CardHeader>
              <CardContent>
                {taskDetail.isLoading ? (
                  <LoadingState label="Loading task contract…" />
                ) : taskDetail.isError ? (
                  <ErrorState message={(taskDetail.error as Error).message} />
                ) : (
                  <ObserverSummary contract={taskDetail.data} />
                )}
              </CardContent>
            </Card>

            {trace.data?.running && <Card>
              <CardHeader><CardTitle>Run controls</CardTitle></CardHeader>
              <CardContent className="space-y-3 text-xs">
                <div className="flex flex-wrap items-center gap-2">
                  {trace.data.team_active && <>
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() =>
                      void issueDirective(
                        {
                          kind: "throttle_concurrency",
                          max_workers: 1,
                          max_local_inference: 1,
                          reason: "Operator requested concurrency throttle",
                        },
                        "Throttle Workers"
                      )
                    }
                  >
                    Throttle Workers
                  </Button>
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() =>
                      void issueDirective(
                        {
                          kind: "swap_model_tier",
                          target_tier: "large_or_remote",
                          escalate_effort: true,
                          reason: "Operator escalated reasoning effort",
                        },
                        "Increase worker effort"
                      )
                    }
                  >
                    Increase worker effort
                  </Button>
                  </>}
                  <Button
                    size="sm"
                    variant="danger"
                    onClick={async () => {
                      if (!activeId) return;
                      setDirectiveMsg("Cancelling run…");
                      try {
                        await warkamApi.cancelTask(activeId);
                        setDirectiveMsg("Run cancelled.");
                        void taskDetail.refetch();
                        void trace.refetch();
                      } catch (e) {
                        setDirectiveMsg((e as Error).message);
                      }
                    }}
                  >
                    Cancel Run
                  </Button>
                  {directiveMsg && <span className="text-muted">{directiveMsg}</span>}
                </div>
              </CardContent>
            </Card>}

            <Card>
              <CardHeader><CardTitle>Execution trace</CardTitle></CardHeader>
              <CardContent className="space-y-3 text-xs">
                {trace.isError ? <ErrorState message={trace.error.message} onRetry={() => trace.refetch()} /> :
                  trace.data ? (
                    <section aria-label="Model call budget" className="space-y-3">
                      <div className="flex flex-wrap items-center gap-2">
                        <Badge variant="outline">{trace.data.calls} / {trace.data.limit} model calls</Badge>
                        <span className="text-muted">{trace.data.plan
                          ? `Planned reviews · ${trace.data.plan.reviewers} · ${trace.data.plan.reason.replace(/_/g, " ")}`
                          : "No review plan recorded"}</span>
                      </div>
                      {trace.data.blood && trace.data.blood.mode !== "idle" && (
                        <section aria-label="BLOOD context flow" className="rounded-xl border border-border bg-bg p-3">
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <h4 className="font-semibold">BLOOD · Context flow</h4>
                            <Badge variant="outline">{trace.data.blood.mode.replace(/_/g, " ")}</Badge>
                          </div>
                          <dl className="my-3 grid grid-cols-2 gap-2 sm:grid-cols-4">
                            {[
                              ["Received", trace.data.blood.received],
                              ["To peer", trace.data.blood.peer_transfers],
                              ["To synthesis", trace.data.blood.synthesis_notes],
                              ["Withheld", trace.data.blood.withheld],
                            ].map(([label, count]) =>
                              <div key={label} className="rounded-lg bg-surface p-2">
                                <dt className="text-muted">{label}</dt>
                                <dd className="mt-1 text-base font-semibold tabular-nums">{count}</dd>
                              </div>
                            )}
                          </dl>
                          <p className="text-muted">{trace.data.blood.bytes} bytes routed · Up to {trace.data.blood.review_tokens} tokens per review</p>
                        </section>
                      )}
                      {trace.data.skills && <section aria-label="Skill plan" className="space-y-2">
                        <h4 className="font-medium">Skills · {trace.data.skills.mode} · {trace.data.skills.bytes} prompt bytes</h4>
                        <ol className="flex flex-wrap gap-1.5">
                          {trace.data.skills.steps.map(skill => <li key={skill.id}>
                            <Badge variant="outline">{skill.stage} · {skill.name}</Badge>
                          </li>)}
                        </ol>
                        {trace.data.skills.reason !== "selected" && <p className="text-muted">
                          {trace.data.skills.reason === "model_required" ? "A language model is required. Select one in Models." :
                            trace.data.skills.reason.replace(/_/g, " ")}
                        </p>}
                      </section>}
                      <details>
                        <summary className="cursor-pointer text-muted">Latest {trace.data.steps.length} of {trace.data.total} events</summary>
                        <ol className="mt-2 max-h-60 divide-y divide-border overflow-auto">
                          {trace.data.steps.map(step => (
                            <li key={step.sequence} className="flex flex-wrap items-center gap-2 py-2">
                              <span className="font-mono text-muted">#{step.sequence}</span>
                              <span>{step.kind.replace(/_/g, " ")}</span>
                              <span className="ml-auto text-muted">{step.source} · {new Date(step.timestamp).toLocaleTimeString()}</span>
                            </li>
                          ))}
                        </ol>
                      </details>
                    </section>
                  ) : <LoadingState />}
              </CardContent>
            </Card>

            {taskDetail.data && (
              <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                <div className="md:col-span-2"><ReviewPanel key={activeId} task={taskDetail.data} /></div>
                <Card>
                  <CardHeader>
                    <CardTitle>Requirements &amp; Criteria</CardTitle>
                  </CardHeader>
                  <CardContent className="space-y-2 text-xs">
                    {taskDetail.data.acceptance_criteria.length === 0 ? (
                      <span className="text-muted">None recorded.</span>
                    ) : (
                      taskDetail.data.acceptance_criteria.map((c, i) => (
                        <div key={i} className="flex items-start justify-between gap-2 rounded-control border border-border bg-bg p-2">
                          <span>{c.description}</span>
                          <Badge variant={c.verified ? "verified" : "outline"}>
                            {c.verified ? "verified" : "pending"}
                          </Badge>
                        </div>
                      ))
                    )}
                  </CardContent>
                </Card>

                <Card>
                  <CardHeader>
                    <CardTitle>Task Event Stream</CardTitle>
                  </CardHeader>
                  <CardContent className="max-h-60 space-y-1.5 overflow-y-auto text-xs">
                    {eventsQuery.isError ? (
                      <ErrorState message={(eventsQuery.error as Error).message} onRetry={() => eventsQuery.refetch()} />
                    ) : taskEvents.length === 0 ? (
                      <span className="text-muted">No recent events for this task.</span>
                    ) : (
                      taskEvents.slice(0, 15).map((ev, i) => (
                        <div key={i} className="rounded-control border border-border bg-bg p-2">
                          <div className="flex items-center justify-between font-mono text-[10px] text-muted">
                            <span>{ev.source}</span>
                            <span>{ev.kind}</span>
                          </div>
                          <div className="mt-0.5 text-text">{ev.message ?? ""}</div>
                        </div>
                      ))
                    )}
                  </CardContent>
                </Card>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
