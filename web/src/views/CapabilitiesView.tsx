import { useQuery } from "@tanstack/react-query";
import { warkamApi } from "@/lib/api";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import {
  CapabilityTag,
  ErrorState,
  LoadingState,
  PageHeading,
} from "@/components/shared/StateBlocks";

export function CapabilitiesView() {
  const capQuery = useQuery({ queryKey: ["capabilities"], queryFn: warkamApi.capabilities });

  return (
    <div className="mx-auto max-w-6xl space-y-4 p-4 sm:p-6">
      <PageHeading
        title="Capabilities & Tools"
        description="Typed, versioned capability manifests with risk classification, supported platforms, reliability counters, and provenance."
        badge={<CapabilityTag kind="live" text={`${capQuery.data?.length ?? 0} Registered`} />}
      />

      {capQuery.isLoading ? (
        <LoadingState />
      ) : capQuery.isError ? (
        <ErrorState message={(capQuery.error as Error).message} onRetry={() => capQuery.refetch()} />
      ) : (
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {(capQuery.data ?? []).map((c) => (
            <Card key={c.id}>
              <CardHeader>
                <div className="min-w-0">
                  <CardTitle className="font-mono text-accent">{c.id}</CardTitle>
                  <div className="text-xs font-medium text-text">{c.display_name}</div>
                </div>
                <Badge variant={c.risk_level === "high" ? "danger" : c.risk_level === "medium" ? "warn" : "verified"}>
                  {c.risk_level}
                </Badge>
              </CardHeader>
              <CardContent className="space-y-2 text-xs">
                <p className="text-muted">{c.description}</p>
                <div className="flex flex-wrap gap-1">
                  <Badge variant="outline">v{c.version}</Badge>
                  <Badge variant="outline">ok:{c.success_count} fail:{c.failure_count}</Badge>
                  {c.supported_platforms.map((p) => (
                    <Badge key={p} variant="default">{p}</Badge>
                  ))}
                </div>
                {c.validators.length > 0 && (
                  <div className="text-[11px] text-muted">
                    Validators: {c.validators.join(", ")}
                  </div>
                )}
              </CardContent>
            </Card>
          ))}
        </div>
      )}
    </div>
  );
}
