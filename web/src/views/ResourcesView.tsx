import { useQuery } from "@tanstack/react-query";
import { warkamApi } from "@/lib/api";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import {
  CapabilityTag,
  ErrorState,
  LoadingState,
  MeterBar,
  PageHeading,
} from "@/components/shared/StateBlocks";
import { formatBytesMb } from "@/lib/utils";

export function ResourcesView() {
  const hwQuery = useQuery({
    queryKey: ["hardware"],
    queryFn: warkamApi.hardware,
    refetchInterval: 10000,
  });

  const snap = hwQuery.data?.snapshot;
  const plan = hwQuery.data?.elastic_plan;

  const ramPct = snap
    ? Math.round(((snap.total_ram_mb - snap.free_ram_mb) / Math.max(1, snap.total_ram_mb)) * 100)
    : null;
  const vramPct =
    snap?.total_vram_mb && snap.free_vram_mb != null
      ? Math.round(((snap.total_vram_mb - snap.free_vram_mb) / snap.total_vram_mb) * 100)
      : null;

  return (
    <div className="mx-auto max-w-6xl space-y-4 p-4 sm:p-6">
      <PageHeading
        title="Resources & Elastic Intelligence"
        description="Real host telemetry from HardwareTelemetryCollector. Sensors not exposed by the host are explicitly labeled unavailable."
        badge={<CapabilityTag kind="live" text={snap?.telemetry_source ?? "Live Probe"} />}
      />

      {hwQuery.isLoading ? (
        <LoadingState />
      ) : hwQuery.isError ? (
        <ErrorState message={(hwQuery.error as Error).message} onRetry={() => hwQuery.refetch()} />
      ) : snap && plan ? (
        <>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <MeterBar
              label={`CPU (${snap.cpu_cores_logical} logical)`}
              valueText={snap.cpu_usage_pct != null ? `${Math.round(snap.cpu_usage_pct)}%` : "unavailable"}
              percent={snap.cpu_usage_pct}
            />
            <MeterBar
              label="RAM Used"
              valueText={snap.total_ram_mb ? `${formatBytesMb(snap.total_ram_mb - snap.free_ram_mb)} / ${formatBytesMb(snap.total_ram_mb)}` : "unavailable"}
              percent={ramPct}
            />
            <MeterBar
              label="GPU VRAM"
              valueText={
                snap.total_vram_mb && snap.free_vram_mb != null
                  ? `${formatBytesMb(snap.free_vram_mb)} free`
                  : "unavailable"
              }
              percent={vramPct}
              accentClass="bg-verified"
            />
            <MeterBar
              label="Storage Free"
              valueText={snap.disk_free_mb != null ? formatBytesMb(snap.disk_free_mb) : "unavailable"}
              percent={null}
            />
          </div>

          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            <Card>
              <CardHeader>
                <CardTitle>Hardware &amp; Sensor Availability</CardTitle>
              </CardHeader>
              <CardContent className="space-y-2 text-xs">
                <div className="flex justify-between">
                  <span className="text-muted">GPU</span>
                  <span className="font-medium text-text">{snap.gpu_name ?? "none detected"}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">NPU</span>
                  <Badge variant={snap.npu_detected ? "verified" : "outline"}>
                    {snap.npu_detected ? "detected" : "none detected"}
                  </Badge>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">Battery</span>
                  <span className="font-mono text-text">
                    {snap.battery_pct != null ? `${Math.round(snap.battery_pct)}%` : "unavailable"}
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">Temperature</span>
                  <span className="font-mono text-text">
                    {snap.temperature_c != null ? `${snap.temperature_c.toFixed(0)} °C` : "unavailable"}
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">Thermal Throttling</span>
                  <Badge variant={snap.thermal_throttling ? "danger" : "verified"}>
                    {snap.thermal_throttling ? "throttling" : "normal"}
                  </Badge>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">Network State</span>
                  <Badge variant="outline">{snap.network_available ? "online" : "unconfirmed"}</Badge>
                </div>
              </CardContent>
            </Card>

            <Card>
              <CardHeader>
                <CardTitle>Elastic Adaptation Plan (RAKE)</CardTitle>
                <Badge variant="accent">{plan.resource_profile}</Badge>
              </CardHeader>
              <CardContent className="space-y-2 text-xs">
                <div className="flex justify-between">
                  <span className="text-muted">Preferred Model Tier</span>
                  <span className="font-mono text-text">{plan.preferred_model_tier}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">Observer Depth</span>
                  <span className="font-mono text-text">{plan.observer_depth}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">Max Active Agents</span>
                  <span className="font-mono text-text">{plan.max_active_agents}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">Context Budget</span>
                  <span className="font-mono text-text">{Math.round(plan.context_budget_bytes / 1024)} KB</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">Knowledge Tier Target</span>
                  <span className="font-mono text-text">{plan.knowledge_tier}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">Compression Aggressiveness</span>
                  <span className="font-mono text-text">{Math.round(plan.compression_aggressiveness * 100)}%</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">Mandatory Safety / Verify Gates</span>
                  <Badge variant="verified">preserved</Badge>
                </div>
                {plan.degradation_notice && (
                  <div className="rounded-control border border-warn/40 bg-warn/10 p-2 text-warn">
                    {plan.degradation_notice}
                  </div>
                )}
              </CardContent>
            </Card>
          </div>
        </>
      ) : null}
    </div>
  );
}
