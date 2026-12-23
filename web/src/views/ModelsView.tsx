import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { CheckCircle2, Sparkles } from "lucide-react";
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

type ProviderFilter = "all" | "ready" | "local" | "unconfigured";

export function ModelsView() {
  const { preferredProvider, setPreferredProvider } = useWarkamStore();
  const [filter, setFilter] = useState<ProviderFilter>("all");
  const statusQuery = useQuery({ queryKey: ["status"], queryFn: warkamApi.status });

  const providers = statusQuery.data?.providers ?? [];
  const activeObj = providers.find((p) => p.id === preferredProvider);
  const readyCount = providers.filter((p) => p.available).length;
  const localCount = providers.filter((p) => p.local).length;
  const unconfiguredCount = providers.filter((p) => !p.available).length;

  const filtered = providers.filter((p) => {
    if (filter === "ready") return p.available;
    if (filter === "local") return p.local;
    if (filter === "unconfigured") return !p.available;
    return true;
  });

  const filters: Array<{ id: ProviderFilter; label: string; count: number }> = [
    { id: "all", label: "All", count: providers.length },
    { id: "ready", label: "Ready", count: readyCount },
    { id: "local", label: "Local", count: localCount },
    { id: "unconfigured", label: "Not connected", count: unconfiguredCount },
  ];

  return (
    <div className="mx-auto max-w-6xl space-y-4 p-4 sm:p-6">
      <PageHeading
        title="Models & Inference Engines"
        description="Provider-agnostic harness routing. Choose automatic adaptive selection or pin any connected local, self-hosted, or compatible inference engine."
        badge={
          <CapabilityTag
            kind="live"
            text={preferredProvider === "auto" ? "Routing: Auto" : `Pinned: ${preferredProvider}`}
          />
        }
        actions={
          <Button
            size="sm"
            variant={preferredProvider === "auto" ? "default" : "secondary"}
            onClick={() => setPreferredProvider("auto")}
          >
            <Sparkles className="h-3.5 w-3.5" />
            Use Auto Routing
          </Button>
        }
      />

      {statusQuery.isLoading ? (
        <LoadingState />
      ) : statusQuery.isError ? (
        <ErrorState message={(statusQuery.error as Error).message} onRetry={() => statusQuery.refetch()} />
      ) : (
        <>
          <Card className={preferredProvider === "auto" ? "border-accent/60" : ""}>
            <CardContent className="flex flex-wrap items-center justify-between gap-3 p-4 text-xs">
              <div className="space-y-0.5">
                <div className="font-medium text-text">
                  {preferredProvider === "auto"
                    ? "Auto-Adaptive Routing Active"
                    : `Manual Preference: ${activeObj?.display_name ?? preferredProvider}`}
                </div>
                <div className="text-muted">
                  {preferredProvider === "auto"
                    ? "Selects the best ready engine per task using capability, accuracy, VRAM, latency, privacy, and cost."
                    : activeObj?.available
                      ? `Prefers ${activeObj.display_name} (${activeObj.model_name}) when it matches task constraints.`
                      : "Selected engine is not currently connected; routing falls back to the best ready engine."}
                </div>
              </div>
              <div className="flex items-center gap-1.5">
                <Badge variant="verified">{readyCount} ready</Badge>
                <Badge variant="outline">{providers.length} registered</Badge>
                {statusQuery.data?.offline_only && (
                  <Badge variant="outline">offline-only</Badge>
                )}
              </div>
            </CardContent>
          </Card>

          <div className="flex flex-wrap items-center gap-1.5" role="tablist" aria-label="Filter inference engines">
            {filters.map((f) => (
              <Button
                key={f.id}
                size="sm"
                variant={filter === f.id ? "default" : "secondary"}
                onClick={() => setFilter(f.id)}
              >
                {f.label} <span className="font-mono opacity-80">({f.count})</span>
              </Button>
            ))}
          </div>

          {filtered.length === 0 ? (
            <EmptyState
              title="No engines match this filter"
              description="Switch back to All to inspect every registered inference adapter."
            />
          ) : (
            <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
              {filtered.map((p) => {
                const selected = preferredProvider === p.id;
                const badgeLabel = p.available
                  ? "ready"
                  : p.status === "interface_only"
                    ? "interface-only"
                    : "not connected";
                return (
                  <Card key={p.id} className={selected ? "border-accent" : ""}>
                    <CardHeader>
                      <CardTitle className="flex items-center gap-1.5 truncate">
                        {selected && <CheckCircle2 className="h-3.5 w-3.5 shrink-0 text-accent" />}
                        <span className="truncate">{p.display_name}</span>
                      </CardTitle>
                      <Badge variant={p.available ? "verified" : statusBadgeVariant(p.status)}>
                        {badgeLabel}
                      </Badge>
                    </CardHeader>
                    <CardContent className="space-y-2.5 text-xs">
                      <div className="flex flex-wrap gap-1.5">
                        <Badge variant="outline">{p.local ? "local" : "remote"}</Badge>
                        <Badge variant="outline">{p.model_name}</Badge>
                        <Badge variant="outline">${p.cost_per_1k_tokens_usd.toFixed(2)}/1k</Badge>
                        {p.estimated_vram_mb > 0 && (
                          <Badge variant="outline">{p.estimated_vram_mb} MB VRAM</Badge>
                        )}
                        {p.estimated_latency_ms > 0 && (
                          <Badge variant="outline">~{p.estimated_latency_ms} ms</Badge>
                        )}
                      </div>
                      {p.supported_capabilities.length > 0 && (
                        <div className="flex flex-wrap gap-1">
                          {p.supported_capabilities.map((cap) => (
                            <span
                              key={cap}
                              className="rounded border border-border bg-bg px-1.5 py-0.5 font-mono text-[10px] text-muted"
                            >
                              {cap}
                            </span>
                          ))}
                        </div>
                      )}
                      <p className="text-muted">{p.notes}</p>
                      <div className="flex items-center justify-between pt-1">
                        <span className="font-mono text-[11px] text-muted">{p.id}</span>
                        <Button
                          size="sm"
                          variant={selected ? "default" : "secondary"}
                          disabled={!p.available && !selected}
                          onClick={() => setPreferredProvider(selected ? "auto" : p.id)}
                        >
                          {selected ? "Selected" : p.available ? "Use engine" : "Unavailable"}
                        </Button>
                      </div>
                    </CardContent>
                  </Card>
                );
              })}
            </div>
          )}

          <Card>
            <CardHeader>
              <CardTitle>Connect Another Engine</CardTitle>
              <Badge variant="outline">Env configuration</Badge>
            </CardHeader>
            <CardContent className="space-y-2 text-xs text-muted">
              <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                <div className="rounded-control border border-border bg-bg p-2.5">
                  <div className="font-medium text-text">Ollama</div>
                  <div className="mt-1 font-mono text-[11px]">WARKAM_OLLAMA_ENDPOINT</div>
                  <div className="font-mono text-[11px]">WARKAM_OLLAMA_MODEL</div>
                </div>
                <div className="rounded-control border border-border bg-bg p-2.5">
                  <div className="font-medium text-text">vLLM / llama-server / LM Studio / API</div>
                  <div className="mt-1 font-mono text-[11px]">WARKAM_OPENAI_COMPAT_ENDPOINT</div>
                  <div className="font-mono text-[11px]">WARKAM_OPENAI_COMPAT_MODEL</div>
                  <div className="font-mono text-[11px]">WARKAM_OPENAI_API_KEY</div>
                </div>
                <div className="rounded-control border border-border bg-bg p-2.5">
                  <div className="font-medium text-text">PocketNPU</div>
                  <div className="mt-1 font-mono text-[11px]">WARKAM_POCKETNPU_ENDPOINT</div>
                  <div className="font-mono text-[11px]">WARKAM_POCKETNPU_BIN / _MODEL</div>
                </div>
              </div>
              <p>
                Default <span className="font-mono">offline_only = true</span> allows loopback endpoints (127.0.0.1 / localhost) and blocks external network calls unless explicitly enabled.
              </p>
            </CardContent>
          </Card>
        </>
      )}
    </div>
  );
}
