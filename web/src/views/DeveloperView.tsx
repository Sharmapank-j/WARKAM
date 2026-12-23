import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { warkamApi } from "@/lib/api";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge, statusBadgeVariant } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  CapabilityTag,
  PageHeading,
} from "@/components/shared/StateBlocks";
import { KernelEventTerminal } from "@/components/editors/LazyEditors";

export function DeveloperView() {
  const [subFilter, setSubFilter] = useState("all");
  const eventsQuery = useQuery({ queryKey: ["events"], queryFn: warkamApi.events, refetchInterval: 8000 });
  const archQuery = useQuery({ queryKey: ["architecture"], queryFn: warkamApi.architecture });
  const subQuery = useQuery({ queryKey: ["subsystems"], queryFn: warkamApi.subsystems });

  const lines = (eventsQuery.data?.recent ?? [])
    .slice(0, 40)
    .reverse()
    .map((e) => `[${e.timestamp.slice(11, 19)}] ${e.severity.toUpperCase()} ${e.source}: ${e.message}`);

  const subsystems = (subQuery.data ?? []).filter(
    (s) => subFilter === "all" || s.status === subFilter
  );

  return (
    <div className="mx-auto max-w-6xl space-y-4 p-4 sm:p-6">
      <PageHeading
        title="Developer Console"
        description="Read-only xterm.js kernel event stream, MCP stdio instructions, REST architecture map, and canonical subsystem registry."
        badge={<CapabilityTag kind="live" text="Read-Only Console" />}
      />

      <Card>
        <CardHeader>
          <CardTitle>Kernel Event Terminal (xterm.js)</CardTitle>
          <Badge variant="outline">{eventsQuery.data?.total ?? 0} total events</Badge>
        </CardHeader>
        <CardContent>
          <KernelEventTerminal lines={lines} />
          <p className="mt-2 text-[11px] text-muted">
            Interactive shell execution is intentionally disabled in the browser UI; run CLI commands locally via <code className="font-mono text-accent">warkam mcp-serve</code> or <code className="font-mono text-accent">warkam run</code>.
          </p>
        </CardContent>
      </Card>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Architecture Map (/api/architecture)</CardTitle>
          </CardHeader>
          <CardContent>
            <pre className="max-h-72 overflow-auto rounded-control border border-border bg-bg p-3 font-mono text-[11px] text-muted">
              {JSON.stringify(archQuery.data ?? {}, null, 2)}
            </pre>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>MCP Stdio Integration</CardTitle>
          </CardHeader>
          <CardContent className="space-y-2 text-xs text-muted">
            <p>Connect external MCP clients strictly through WARKAM&apos;s permission-bounded stdio server:</p>
            <pre className="rounded-control border border-border bg-bg p-3 font-mono text-[11px] text-accent">
              warkam mcp-serve --workspace .
            </pre>
            <p>Enforces <code className="font-mono">PathGuard</code>, least-privilege scopes, and tamper-evident audit logging on every tool call.</p>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Canonical Subsystem Registry ({subsystems.length})</CardTitle>
          <div className="flex flex-wrap gap-1">
            {["all", "tested", "experimental", "interface_only"].map((f) => (
              <Button key={f} size="sm" variant={subFilter === f ? "default" : "secondary"} onClick={() => setSubFilter(f)}>
                {f}
              </Button>
            ))}
          </div>
        </CardHeader>
        <CardContent className="max-h-96 overflow-auto p-0">
          <table className="w-full text-left text-xs">
            <thead className="border-b border-border text-[11px] uppercase text-muted">
              <tr>
                <th className="px-4 py-2">#</th>
                <th className="px-3 py-2">Subsystem</th>
                <th className="px-3 py-2">Crate</th>
                <th className="px-3 py-2">Status</th>
                <th className="px-4 py-2">Summary</th>
              </tr>
            </thead>
            <tbody>
              {subsystems.map((s) => (
                <tr key={s.index} className="border-b border-border/60 last:border-0">
                  <td className="px-4 py-2 font-mono">{s.index}</td>
                  <td className="px-3 py-2 font-medium text-text">{s.name}</td>
                  <td className="px-3 py-2 font-mono text-[11px] text-muted">{s.crate_name}</td>
                  <td className="px-3 py-2"><Badge variant={statusBadgeVariant(s.status)}>{s.status}</Badge></td>
                  <td className="px-4 py-2 text-muted">{s.summary}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </CardContent>
      </Card>
    </div>
  );
}
