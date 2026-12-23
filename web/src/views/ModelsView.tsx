import { useQuery } from "@tanstack/react-query";
import { Check, Circle } from "lucide-react";
import { warkamApi } from "@/lib/api";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge, statusBadgeVariant } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  CapabilityTag,
  ErrorState,
  LoadingState,
  PageHeading,
} from "@/components/shared/StateBlocks";

export function ModelsView() {
  const { preferredProvider, setPreferredProvider } = useWarkamStore();
  const statusQuery = useQuery({ queryKey: ["status"], queryFn: warkamApi.status });

  const providers = statusQuery.data?.providers ?? [];
  const audit = statusQuery.data?.pocketnpu_audit;

  const pnpuChecks: Array<[string, boolean]> = audit
    ? [
        ["Public repo (Sharmapank-j/pocketnpu v0.1.1)", audit.public_repo_verified],
        ["GGUF support (llama, qwen2, qwen3, mistral3)", audit.gguf_support_verified],
        ["Android support (JNI, AAR, APK)", audit.android_support_verified],
        ["CPU backend (ARM64 DotProd, x86-64 AVX2+FMA)", audit.cpu_backend_verified],
        ["GPU end-to-end (Vulkan 1.1 prefill experimental)", audit.gpu_backend_verified],
        ["NPU kernels (Qualcomm Hexagon QNN/HTP probe-only)", audit.npu_backend_verified],
        ["Streaming (C ABI, SSE, JNI)", audit.streaming_verified],
        ["Embeddings (/v1/embeddings)", audit.embedding_verified],
        ["License (Apache-2.0 OR MIT)", audit.license_verified],
      ]
    : [];

  return (
    <div className="mx-auto max-w-6xl space-y-4 p-4 sm:p-6">
      <PageHeading
        title="Models & Inference Gateway"
        description="Model-independent routing across deterministic, local neural (Ollama, PocketNPU), remote OpenAI-compatible, and distributed providers."
        badge={<CapabilityTag kind="live" text={`Route: ${preferredProvider}`} />}
        actions={
          <Button
            size="sm"
            variant={preferredProvider === "auto" ? "default" : "secondary"}
            onClick={() => setPreferredProvider("auto")}
          >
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
          <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            {providers.map((p) => {
              const selected = preferredProvider === p.id;
              return (
                <Card key={p.id} className={selected ? "border-accent" : ""}>
                  <CardHeader>
                    <CardTitle className="truncate">{p.display_name}</CardTitle>
                    <Badge variant={p.available ? "verified" : statusBadgeVariant(p.status)}>
                      {p.available ? "ready" : p.status}
                    </Badge>
                  </CardHeader>
                  <CardContent className="space-y-2 text-xs">
                    <div className="flex flex-wrap gap-1.5">
                      <Badge variant="outline">{p.local ? "local" : "remote"}</Badge>
                      <Badge variant="outline">model: {p.model_name}</Badge>
                      <Badge variant="outline">${p.cost_per_1k_tokens_usd.toFixed(2)}/1k</Badge>
                      {p.estimated_vram_mb > 0 && (
                        <Badge variant="outline">{p.estimated_vram_mb} MB VRAM</Badge>
                      )}
                    </div>
                    <p className="text-muted">{p.notes}</p>
                    <div className="flex items-center justify-between pt-1">
                      <span className="font-mono text-[11px] text-muted">{p.id}</span>
                      <Button
                        size="sm"
                        variant={selected ? "default" : "secondary"}
                        disabled={!p.available && !selected}
                        onClick={() => setPreferredProvider(selected ? "auto" : p.id)}
                      >
                        {selected ? "Selected" : "Prefer"}
                      </Button>
                    </div>
                  </CardContent>
                </Card>
              );
            })}
          </div>

          {audit && (
            <Card>
              <CardHeader>
                <CardTitle>PocketNPU Verified Audit Matrix</CardTitle>
                <CapabilityTag kind="experimental" text="v0.1.1 · commit 2954dbc" />
              </CardHeader>
              <CardContent className="space-y-3">
                <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
                  {pnpuChecks.map(([label, ok]) => (
                    <div
                      key={label}
                      className="flex items-center gap-2 rounded-control border border-border bg-bg px-3 py-2 text-xs"
                    >
                      {ok ? (
                        <Check className="h-3.5 w-3.5 shrink-0 text-verified" />
                      ) : (
                        <Circle className="h-3.5 w-3.5 shrink-0 text-warn" />
                      )}
                      <span className={ok ? "text-text" : "text-muted"}>{label}</span>
                    </div>
                  ))}
                </div>
                <p className="text-xs text-muted">{audit.notes}</p>
              </CardContent>
            </Card>
          )}
        </>
      )}
    </div>
  );
}
