import { useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { FolderKanban, ArrowRight } from "lucide-react";
import { warkamApi } from "@/lib/api";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge, statusBadgeVariant } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  CapabilityTag,
  EmptyState,
  ErrorState,
  LoadingState,
  PageHeading,
} from "@/components/shared/StateBlocks";

export function ProjectsView() {
  const { setActiveView, setSelectedTaskId } = useWarkamStore();
  const tasksQuery = useQuery({ queryKey: ["tasks"], queryFn: warkamApi.tasks });

  const groups = useMemo(() => {
    const map = new Map<string, typeof tasks>();
    const tasks = tasksQuery.data?.tasks ?? [];
    for (const t of tasks) {
      const key = t.disciplines[0] ?? t.domain_policy ?? "general";
      const list = map.get(key) ?? [];
      list.push(t);
      map.set(key, list);
    }
    return [...map.entries()].sort((a, b) => b[1].length - a[1].length);
  }, [tasksQuery.data]);

  return (
    <div className="mx-auto max-w-6xl p-4 sm:p-6">
      <PageHeading
        title="Projects"
        description="Persistent objectives grouped dynamically by primary discipline and domain policy from real task contracts."
        badge={<CapabilityTag kind="live" text="Derived from /api/tasks" />}
      />

      {tasksQuery.isLoading ? (
        <LoadingState />
      ) : tasksQuery.isError ? (
        <ErrorState message={(tasksQuery.error as Error).message} onRetry={() => tasksQuery.refetch()} />
      ) : groups.length === 0 ? (
        <EmptyState
          title="No project groups yet"
          description="Execute an objective in Chat to initialize persistent task contracts grouped by domain."
          action={<Button onClick={() => setActiveView("chat")}>Open Chat</Button>}
        />
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3">
          {groups.map(([domain, list]) => {
            const verified = list.filter((t) => t.state === "verified_complete").length;
            return (
              <Card key={domain} className="flex flex-col">
                <CardHeader>
                  <div className="flex items-center gap-2">
                    <FolderKanban className="h-4 w-4 text-accent" />
                    <CardTitle className="capitalize">{domain}</CardTitle>
                  </div>
                  <Badge variant="verified">{verified}/{list.length}</Badge>
                </CardHeader>
                <CardContent className="flex flex-1 flex-col gap-2">
                  {list.slice(0, 4).map((t) => (
                    <button
                      key={t.id}
                      type="button"
                      onClick={() => {
                        setSelectedTaskId(t.id);
                        setActiveView("observer");
                      }}
                      className="flex items-center justify-between gap-2 rounded-control border border-border bg-bg px-2.5 py-2 text-left text-xs hover:border-accent/50"
                    >
                      <span className="truncate text-text">{t.objective}</span>
                      <Badge variant={statusBadgeVariant(t.state)}>{t.state}</Badge>
                    </button>
                  ))}
                  <div className="mt-auto pt-2">
                    <Button
                      variant="ghost"
                      size="sm"
                      className="w-full justify-between"
                      onClick={() => setActiveView("tasks")}
                    >
                      <span>View all in Tasks</span>
                      <ArrowRight className="h-3.5 w-3.5" />
                    </Button>
                  </div>
                </CardContent>
              </Card>
            );
          })}
        </div>
      )}
    </div>
  );
}
