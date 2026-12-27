import { ReviewPanel } from "./ReviewPanel";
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

  const activeId = selectedTaskId ?? tasksQuery.data?.tasks[0]?.id ?? null;

  const taskDetail = useQuery({
    queryKey: ["task", activeId],
    queryFn: () => warkamApi.task(activeId as string),
    enabled: Boolean(activeId),
  });

  const taskEvents = (eventsQuery.data?.recent ?? []).filter(
    (e) => !activeId || e.task_id === activeId
  );

  return (
    <div className="mx-auto max-w-6xl p-4 sm:p-6">
      <PageHeading
        title="Observer"
        description="Real task progress, requirements, grading dimensions, interventions, evidence, verification gates, and proof-of-completion. Zero fabricated scores or traces."
        badge={<CapabilityTag kind="live" text="Real Backend Telemetry" />}
        actions={
          <Button
            size="sm"
            variant="secondary"
            disabled={tasksQuery.isFetching || taskDetail.isFetching}
            onClick={() => {
              void tasksQuery.refetch();
              void eventsQuery.refetch();
              if (activeId) void taskDetail.refetch();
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
                          <div className="mt-0.5 text-text">{ev.message}</div>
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
