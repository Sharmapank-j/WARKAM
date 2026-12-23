import { useQuery } from "@tanstack/react-query";
import { MonitorSmartphone, Shield } from "lucide-react";
import { warkamApi } from "@/lib/api";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge, statusBadgeVariant } from "@/components/ui/badge";
import {
  CapabilityTag,
  ErrorState,
  LoadingState,
  PageHeading,
} from "@/components/shared/StateBlocks";

export function DevicesView() {
  const envQuery = useQuery({ queryKey: ["env"], queryFn: warkamApi.env });

  const env = envQuery.data?.environment;
  const apps = envQuery.data?.ecosystem_contracts ?? [];
  const androidEval = envQuery.data?.android_evaluation ?? [];

  return (
    <div className="mx-auto max-w-6xl space-y-4 p-4 sm:p-6">
      <PageHeading
        title="Devices & Distributed Mesh"
        description="Host discovery, ADB-connected Android hardware, restricted Privileged Execution Broker evaluation, and UltraLink interface-only contracts."
        badge={<CapabilityTag kind="live" text="OS & ADB Probe" />}
      />

      {envQuery.isLoading ? (
        <LoadingState />
      ) : envQuery.isError ? (
        <ErrorState message={(envQuery.error as Error).message} onRetry={() => envQuery.refetch()} />
      ) : (
        <>
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            <Card>
              <CardHeader>
                <div className="flex items-center gap-2">
                  <MonitorSmartphone className="h-4 w-4 text-accent" />
                  <CardTitle>Host Environment</CardTitle>
                </div>
                <Badge variant="verified">{env?.os} / {env?.arch}</Badge>
              </CardHeader>
              <CardContent className="space-y-2 text-xs">
                <div className="flex justify-between">
                  <span className="text-muted">Preferred Interaction Tier</span>
                  <span className="font-mono text-text">{env?.preferred_tier}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">WSL2</span>
                  <Badge variant={env?.wsl2_available ? "verified" : "outline"}>
                    {env?.wsl2_available ? "available" : "absent"}
                  </Badge>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">Ollama CLI</span>
                  <Badge variant={env?.ollama_present ? "verified" : "outline"}>
                    {env?.ollama_present ? "present" : "absent"}
                  </Badge>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">ADB Devices</span>
                  <Badge variant={env?.connected_android_devices.length ? "verified" : "outline"}>
                    {env?.connected_android_devices.length ?? 0} connected
                  </Badge>
                </div>
                {(env?.connected_android_devices ?? []).map((dev) => (
                  <div key={dev} className="rounded-control border border-border bg-bg px-2.5 py-1.5 font-mono text-[11px]">
                    {dev}
                  </div>
                ))}
              </CardContent>
            </Card>

            <Card>
              <CardHeader>
                <div className="flex items-center gap-2">
                  <Shield className="h-4 w-4 text-verified" />
                  <CardTitle>Privileged Broker &amp; UltraLink</CardTitle>
                </div>
                <CapabilityTag kind="interface-only" />
              </CardHeader>
              <CardContent className="space-y-2 text-xs text-muted">
                <p>
                  Unrestricted root/su access is unconditionally denied by <code className="font-mono text-text">PrivilegedExecutionBroker</code>. Elevated Android experiments require allowlisted scopes, explicit human approval, and audit receipts.
                </p>
                <div className="rounded-control border border-warn/40 bg-warn/10 p-2.5 text-warn">
                  <strong>Distributed UltraLink Mesh:</strong> interface-only stub (`B-004`). No distributed RAM or VRAM pooling is claimed.
                </div>
              </CardContent>
            </Card>
          </div>

          {androidEval.length > 0 && (
            <Card>
              <CardHeader>
                <CardTitle>Android Capability Evaluation Matrix</CardTitle>
              </CardHeader>
              <CardContent className="overflow-x-auto p-0">
                <table className="w-full text-left text-xs">
                  <thead className="border-b border-border text-[11px] uppercase text-muted">
                    <tr>
                      <th className="px-4 py-2">Component</th>
                      <th className="px-3 py-2">Status</th>
                      <th className="px-3 py-2">Risk</th>
                      <th className="px-4 py-2">Notes</th>
                    </tr>
                  </thead>
                  <tbody>
                    {androidEval.map((item, i) => (
                      <tr key={i} className="border-b border-border/60 last:border-0">
                        <td className="px-4 py-2 font-medium text-text">{item.component ?? item.name}</td>
                        <td className="px-3 py-2"><Badge variant="outline">{item.status ?? "evaluated"}</Badge></td>
                        <td className="px-3 py-2 text-muted">{item.risk ?? "—"}</td>
                        <td className="px-4 py-2 text-muted">{item.notes ?? ""}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </CardContent>
            </Card>
          )}

          <Card>
            <CardHeader>
              <CardTitle>Ecosystem Interoperability Contracts</CardTitle>
            </CardHeader>
            <CardContent className="overflow-x-auto p-0">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-border text-[11px] uppercase text-muted">
                  <tr>
                    <th className="px-4 py-2">Application</th>
                    <th className="px-3 py-2">Domain</th>
                    <th className="px-3 py-2">Isolated Namespace</th>
                    <th className="px-4 py-2">Status</th>
                  </tr>
                </thead>
                <tbody>
                  {apps.map((a) => (
                    <tr key={a.app_id} className="border-b border-border/60 last:border-0">
                      <td className="px-4 py-2 font-medium text-text">{a.display_name}</td>
                      <td className="px-3 py-2 text-muted">{a.domain}</td>
                      <td className="px-3 py-2 font-mono text-[11px]">{a.isolated_data_namespace}</td>
                      <td className="px-4 py-2"><Badge variant={statusBadgeVariant(a.integration_status)}>{a.integration_status}</Badge></td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </CardContent>
          </Card>
        </>
      )}
    </div>
  );
}
