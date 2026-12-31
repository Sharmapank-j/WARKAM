import { ModelLibrary } from "./ModelLibrary";
import { LocalRouting } from "./LocalRouting";
import { CloudModelsPanel } from "./CloudModelsPanel";
import { ImageGenPanel } from "./ImageGenPanel";
import { useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { CheckCircle2, RefreshCw, Sparkles } from "lucide-react";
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

type ProviderFilter = "all" | "ready" | "local" | "cloud" | "unconfigured";

export function ModelsView() {
  const { preferredProvider, setPreferredProvider } = useWarkamStore();
  const [filter, setFilter] = useState<ProviderFilter>("all");
  const statusQuery = useQuery({ queryKey: ["status"], queryFn: warkamApi.status });

  const local = useQuery({queryKey: ["installed-models"], queryFn: warkamApi.localModels, retry: false});
  const [choice, setChoice] = useState("");
  const selectedName = choice || local.data?.models?.[0] || "";
  const load = useMutation({
    mutationFn: warkamApi.loadModel,
    onSuccess: () => {
      setPreferredProvider("ollama-local");
      void statusQuery.refetch();
    },
  });
  const providers = statusQuery.data?.providers ?? [];
  const vision = useQuery({
    queryKey: ["vision", "ollama-local", load.data?.model],
    queryFn: () => warkamApi.vision("ollama-local"),
    enabled: !!load.data,
    retry: false,
    staleTime: 0,
  });
  const activeObj = providers.find((p) => p.id === preferredProvider);
  const readyCount = providers.filter((p) => p.available).length;
  const localCount = providers.filter((p) => p.local).length;
  const cloudCount = providers.filter((p) => !p.local).length;
  const unconfiguredCount = providers.filter((p) => !p.available).length;

  const filtered = providers.filter((p) => {
    if (filter === "ready") return p.available;
    if (filter === "local") return p.local;
    if (filter === "cloud") return !p.local;
    if (filter === "unconfigured") return !p.available;
    return true;
  });

  const filters: Array<{ id: ProviderFilter; label: string; count: number }> = [
    { id: "all", label: "All", count: providers.length },
    { id: "ready", label: "Ready", count: readyCount },
    { id: "local", label: "Local", count: localCount },
    { id: "cloud", label: "Cloud / Remote", count: cloudCount },
    { id: "unconfigured", label: "Not connected", count: unconfiguredCount },
  ];

  return (
    <div className="wk-models mx-auto max-w-6xl space-y-4 p-4 sm:p-6">
      <ModelLibrary />
      <section className="rounded-card border border-border bg-surface p-5" aria-label="Local model setup">
        <h2 className="font-semibold">Ollama</h2>
        <p className="my-2 text-sm text-muted">Choose a model installed in local Ollama. WARKAM sends a short test prompt before switching this runtime. Loading can use significant memory.</p>
        <div className="flex flex-wrap items-center gap-2">
          <select aria-label="Installed Ollama models" value={selectedName} disabled={load.isPending}
            onChange={e => {setChoice(e.target.value); load.reset();}}
            className="min-w-0 max-w-full flex-1 rounded-control border border-border bg-bg p-2">
            {!local.data?.models?.length && <option value="">{local.isFetching ? "Searching…" : "No models found"}</option>}
            {local.data?.models?.map(m => <option key={m} value={m}>{m}</option>)}
          </select>
          <Button disabled={load.isPending || local.isFetching} onClick={() => {setChoice(""); load.reset(); void local.refetch();}}>Refresh</Button>
          <Button variant="default" disabled={!selectedName || load.isPending || local.isFetching || !!statusQuery.data?.emergency_stop_active}
            onClick={() => load.mutate(selectedName)}>{load.isPending ? "Testing…" : "Load and test"}</Button>
        </div>
        <div role="status" className="mt-3 text-sm">
          {local.error?.message || load.error?.message || (load.data ? (
            <div className="flex flex-wrap items-center gap-3 text-verified">
              {load.data.model} answered the test.
              <span className="text-muted">{vision.isFetching ? "Checking image support…" :
                vision.data?.vision ? "Text + images" : "Text only · vision unavailable"}</span>
              <Button onClick={() => useWarkamStore.getState().setActiveView("chat")}>Open chat</Button>
            </div>
          ) : !local.isFetching && !selectedName ? "Start Ollama on this device and install a model, then refresh. You can still use the offline calculator." : null)}
        </div>
      </section>
      <LocalRouting names={local.data?.models ?? []} />
      <CloudModelsPanel emergencyStopActive={statusQuery.data?.emergency_stop_active} />
      <ImageGenPanel emergencyStopActive={statusQuery.data?.emergency_stop_active} />
      <PageHeading
        title="Models & Inference Engines"
        description="Choose Auto or select a connected engine for this project."
        badge={
          <CapabilityTag
            kind="live"
            text={preferredProvider === "auto" ? "Routing: Auto" : `Pinned: ${preferredProvider}`}
          />
        }
        actions={
          <div className="flex items-center gap-2">
            <Button
              size="sm"
              variant="secondary"
              disabled={statusQuery.isFetching}
              onClick={() => statusQuery.refetch()}
            >
              <RefreshCw className={`h-3.5 w-3.5 ${statusQuery.isFetching ? "animate-spin" : ""}`} />
              Refresh
            </Button>
            <Button
              size="sm"
              aria-pressed={preferredProvider === "auto"} variant={preferredProvider === "auto" ? "default" : "secondary"}
              onClick={() => setPreferredProvider("auto")}
            >
              <Sparkles className="h-3.5 w-3.5" />
              Use Auto Routing
            </Button>
          </div>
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

          <div className="flex flex-wrap items-center gap-1.5" role="group" aria-label="Filter inference engines">
            {filters.map((f) => (
              <Button
                key={f.id}
                size="sm"
                aria-pressed={filter === f.id} variant={filter === f.id ? "default" : "secondary"}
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
                          aria-pressed={selected} variant={selected ? "default" : "secondary"}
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
