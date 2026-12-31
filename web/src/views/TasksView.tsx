import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Ban, Eye, Play, RefreshCw, RotateCcw } from "lucide-react";
import { warkamApi } from "@/lib/api";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Badge, statusBadgeVariant } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  CapabilityTag,
  EmptyState,
  ErrorState,
  LoadingState,
  PageHeading,
} from "@/components/shared/StateBlocks";
import { formatPct, formatShortTime } from "@/lib/utils";
import type { MilestoneReport } from "@/types/contracts";

export function TasksView() {
  const qc = useQueryClient();
  const { setActiveView, setSelectedTaskId } = useWarkamStore();
  const [filter, setFilter] = useState("all");
  const [demoReport, setDemoReport] = useState<MilestoneReport | null>(null);

  const tasksQuery = useQuery({ queryKey: ["tasks"], queryFn: warkamApi.tasks });

  const rollbackMut = useMutation({
    mutationFn: warkamApi.rollbackTask,
    onSuccess: () => qc.invalidateQueries({ queryKey: ["tasks"] }),
  });

  const cancelMut = useMutation({
    mutationFn: warkamApi.cancelTask,
    onSuccess: () => qc.invalidateQueries({ queryKey: ["tasks"] }),
  });

  const demoMut = useMutation({
    mutationFn: warkamApi.runDemo,
    onSuccess: (report) => {
      setDemoReport(report);
      qc.invalidateQueries({ queryKey: ["tasks"] });
      qc.invalidateQueries({ queryKey: ["audit"] });
      qc.invalidateQueries({ queryKey: ["status"] });
    },
  });

  const allTasks = tasksQuery.data?.tasks ?? [];
  const filtered =
    filter === "all" ? allTasks : allTasks.filter((t) => t.state === filter);

  return (
    <div className="mx-auto max-w-6xl p-4 sm:p-6">
      <PageHeading
        title="Tasks"
        description="Durable task contracts with checkpoints, rollback, cancellation, and reproducible 7-scenario milestone verification."
        badge={<CapabilityTag kind="live" />}
        actions={
          <div className="flex items-center gap-2">
            <Button
              variant="secondary"
              size="sm"
              disabled={tasksQuery.isFetching}
              onClick={() => tasksQuery.refetch()}
            >
              <RefreshCw className={`h-3.5 w-3.5 ${tasksQuery.isFetching ? "animate-spin" : ""}`} />
              Refresh
            </Button>
            <Button
              variant="default"
              size="sm"
              disabled={demoMut.isPending}
              onClick={() => demoMut.mutate()}
            >
              <Play className="h-3.5 w-3.5" />
              {demoMut.isPending ? "Running 7 scenarios…" : "Run 7-Scenario Milestone"}
            </Button>
          </div>
        }
      />

      {(demoMut.isError || rollbackMut.isError || cancelMut.isError) && (
        <div className="mb-4">
          <ErrorState
            message={((demoMut.error ?? rollbackMut.error ?? cancelMut.error) as Error).message}
          />
        </div>
      )}

      {demoReport && (
        <Card className="mb-4">
          <CardHeader>
            <CardTitle>Milestone Suite Result</CardTitle>
            <Badge variant={demoReport.passed === demoReport.total ? "verified" : "danger"}>
              {demoReport.passed}/{demoReport.total} passed · {demoReport.audit_chain_entries} audit entries
            </Badge>
          </CardHeader>
          <CardContent className="overflow-x-auto">
            <table className="w-full text-left text-xs">
              <thead className="border-b border-border text-[11px] uppercase text-muted">
                <tr>
                  <th className="py-2 pr-3">#</th>
                  <th className="py-2 pr-3">Scenario</th>
                  <th className="py-2 pr-3">Status</th>
                  <th className="py-2">Evidence</th>
                </tr>
              </thead>
              <tbody>
                {demoReport.scenarios.map((s) => (
                  <tr key={s.id} className="border-b border-border/60 last:border-0">
                    <td className="py-2 pr-3 font-mono">{s.id}</td>
                    <td className="py-2 pr-3 font-medium text-text">{s.name}</td>
                    <td className="py-2 pr-3">
                      <Badge variant={s.passed ? "verified" : "danger"}>{s.status}</Badge>
                    </td>
                    <td className="py-2 font-mono text-[11px] text-muted">{s.evidence}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </CardContent>
        </Card>
      )}

      <div className="mb-3 flex flex-wrap gap-1.5">
        {["all", "verified_complete", "partially_complete", "blocked", "failed", "cancelled"].map((st) => {
          const count =
            st === "all" ? allTasks.length : allTasks.filter((t) => t.state === st).length;
          return (
            <Button
              key={st}
              size="sm"
              aria-pressed={filter === st} variant={filter === st ? "default" : "secondary"}
              onClick={() => setFilter(st)}
            >
              {st.replace("_", " ")} <span className="font-mono opacity-80">({count})</span>
            </Button>
          );
        })}
      </div>

      {tasksQuery.isLoading ? (
        <LoadingState />
      ) : tasksQuery.isError ? (
        <ErrorState message={(tasksQuery.error as Error).message} onRetry={() => tasksQuery.refetch()} />
      ) : filtered.length === 0 ? (
        <EmptyState
          title="No matching tasks"
          description="Submit an objective in Chat or change the filter above."
        />
      ) : (
        <Card>
          <CardContent className="overflow-x-auto p-0">
            <table className="w-full text-left text-xs">
              <thead className="border-b border-border text-[11px] uppercase text-muted">
                <tr>
                  <th className="px-4 py-2.5">Objective</th>
                  <th className="px-3 py-2.5">State</th>
                  <th className="px-3 py-2.5">Provider</th>
                  <th className="px-3 py-2.5">Score</th>
                  <th className="px-3 py-2.5">Updated</th>
                  <th className="px-4 py-2.5 text-right">Actions</th>
                </tr>
              </thead>
              <tbody>
                {filtered.map((t) => (
                  <tr key={t.id} className="border-b border-border/60 last:border-0 hover:bg-elevated/30">
                    <td className="max-w-xs truncate px-4 py-2.5 font-medium text-text">
                      {t.objective}
                    </td>
                    <td className="px-3 py-2.5">
                      <Badge variant={statusBadgeVariant(t.state)}>{t.state}</Badge>
                    </td>
                    <td className="px-3 py-2.5 font-mono text-[11px] text-muted">
                      {t.provider ?? "—"}
                    </td>
                    <td className="px-3 py-2.5 font-mono">
                      {t.score != null ? formatPct(t.score) : "—"}
                    </td>
                    <td className="px-3 py-2.5 text-muted">{formatShortTime(t.updated_at)}</td>
                    <td className="px-4 py-2.5">
                      <div className="flex justify-end gap-1">
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => {
                            setSelectedTaskId(t.id);
                            setActiveView("observer");
                          }}
                        >
                          <Eye className="h-3.5 w-3.5" /> Inspect
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          disabled={rollbackMut.isPending || t.checkpoints === 0}
                          onClick={() => rollbackMut.mutate(t.id)}
                          title="Rollback to last checkpoint"
                        >
                          <RotateCcw className="h-3.5 w-3.5" />
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          disabled={cancelMut.isPending}
                          onClick={() => cancelMut.mutate(t.id)}
                          title="Cancel task"
                        >
                          <Ban className="h-3.5 w-3.5" />
                        </Button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </CardContent>
        </Card>
      )}
    </div>
  );
}
