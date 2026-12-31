import { numericArgs } from "@/lib/previewHelpers";
import { useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { Check, Copy, Play } from "lucide-react";
import { warkamApi } from "@/lib/api";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge, statusBadgeVariant } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input, Textarea } from "@/components/ui/input";
import {
  CapabilityTag,
  ErrorState,
  PageHeading,
} from "@/components/shared/StateBlocks";
import { KernelEventTerminal } from "@/components/editors/LazyEditors";

const WASM_PRESETS: Array<{ label: string; wat: string; exp: string; args: string; fuel: string }> = [
  {
    label: "Add (Safe)",
    wat: '(module (func (export "add") (param i32 i32) (result i32) local.get 0 local.get 1 i32.add))',
    exp: "add",
    args: "[19, 23]",
    fuel: "50000",
  },
  {
    label: "Fuel Trap (Loop)",
    wat: '(module (func (export "spin") (loop br 0)))',
    exp: "spin",
    args: "[]",
    fuel: "5000",
  },
  {
    label: "Block WASI Import",
    wat: '(module (import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32))) (func (export "main") (result i32) i32.const 1))',
    exp: "main",
    args: "[]",
    fuel: "50000",
  },
  {
    label: "Block Start Fn",
    wat: '(module (func $s (loop br 0)) (start $s) (func (export "main") (result i32) i32.const 1))',
    exp: "main",
    args: "[]",
    fuel: "50000",
  },
  {
    label: "Memory > 16 MiB",
    wat: '(module (memory 257) (func (export "main") (result i32) i32.const 1))',
    exp: "main",
    args: "[]",
    fuel: "50000",
  },
];

export function DeveloperView() {
  const [subFilter, setSubFilter] = useState("all");
  const [copiedMcp, setCopiedMcp] = useState(false);
  const [wat, setWat] = useState(
    '(module (func (export "add") (param i32 i32) (result i32) local.get 0 local.get 1 i32.add))'
  );
  const [wasmExport, setWasmExport] = useState("add");
  const [wasmArgs, setWasmArgs] = useState("[19, 23]");
  const [wasmFuel, setWasmFuel] = useState("50000");
  const wasmMut = useMutation({
    mutationFn: () => {
      const parsedArgs = numericArgs(wasmArgs);
      const fuel = Number(wasmFuel);
      if (!Number.isInteger(fuel) || fuel < 1 || fuel > 5_000_000) throw Error("Choose 1 to 5,000,000 fuel.");
      return warkamApi.runWasmSandbox({
        wat,
        export: wasmExport.trim() || "main",
        args: parsedArgs,
        fuel_limit: fuel,
      });
    },
  });
  const eventsQuery = useQuery({ queryKey: ["events"], queryFn: warkamApi.events, refetchInterval: 8000 });
  const archQuery = useQuery({ queryKey: ["architecture"], queryFn: warkamApi.architecture });
  const subQuery = useQuery({ queryKey: ["subsystems"], queryFn: warkamApi.subsystems });

  const allSubs = subQuery.data ?? [];
  const availableStatuses = ["all", ...Array.from(new Set(allSubs.map((s) => s.status)))];
  const lines = (eventsQuery.data?.recent ?? [])
    .slice(0, 40)
    .reverse()
    .map(
      (e) =>
        `[${e.timestamp.slice(11, 19)}] ${e.severity.toUpperCase()} ${e.source_subsystem || e.source || "kernel"}: ${e.message}`
    );

  const subsystems = allSubs.filter(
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

      <Card>
        <CardHeader>
          <CardTitle>WASM Sandbox (wasmi · Fuel-Metered, Zero Host Access)</CardTitle>
          <Badge variant="verified">pure-Rust air-gapped</Badge>
        </CardHeader>
        <CardContent className="space-y-3 text-xs">
          <p className="text-muted">
            Executes <code className="font-mono">.wat</code> text or <code className="font-mono">.wasm</code> binaries with strict fuel metering, 16 MiB memory cap, and zero WASI/filesystem/network imports.
          </p>
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="text-[11px] text-muted">Presets:</span>
            {WASM_PRESETS.map((p) => (
              <Button
                key={p.label}
                size="sm"
                variant="secondary"
                className="h-7 px-2.5 text-[11px]"
                onClick={() => {
                  setWat(p.wat);
                  setWasmExport(p.exp);
                  setWasmArgs(p.args);
                  setWasmFuel(p.fuel);
                  wasmMut.reset();
                }}
              >
                {p.label}
              </Button>
            ))}
          </div>
          <Textarea
            rows={4}
            value={wat}
            onChange={(e) => setWat(e.target.value)}
            aria-label="WAT module source"
            className="font-mono text-xs"
          />
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-4">
            <Input value={wasmExport} onChange={(e) => setWasmExport(e.target.value)} placeholder="export fn" aria-label="Export function name" className="h-9 font-mono text-xs" />
            <Input value={wasmArgs} onChange={(e) => setWasmArgs(e.target.value)} placeholder="[19, 23]" aria-label="WASM JSON arguments" className="h-9 font-mono text-xs" />
            <Input value={wasmFuel} onChange={(e) => setWasmFuel(e.target.value)} placeholder="50000" aria-label="Fuel limit" className="h-9 font-mono text-xs" />
            <Button size="sm" variant="default" disabled={wasmMut.isPending} onClick={() => wasmMut.mutate()} className="h-9">
              <Play className="h-3.5 w-3.5" />
              {wasmMut.isPending ? "Running…" : "Run in Sandbox"}
            </Button>
          </div>
          {wasmMut.isError && (
            <div role="alert" className="rounded-control border border-danger/40 bg-danger/10 p-2.5 text-danger">
              <strong className="mr-1.5">Blocked / Trapped:</strong>{" "}
              {(wasmMut.error as Error).message}
            </div>
          )}
          {wasmMut.data && (
            <div role="status" className="rounded-control border border-verified/40 bg-verified/10 p-2.5 font-mono text-[11px] text-text">
              result={JSON.stringify(wasmMut.data.results)} · fuel={wasmMut.data.fuel_consumed}/{wasmMut.data.fuel_limit} · {wasmMut.data.duration_ms}ms · sha256={wasmMut.data.module_sha256.slice(0, 12)}…
            </div>
          )}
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
            <div className="flex items-center justify-between gap-2 rounded-control border border-border bg-bg p-3">
              <pre className="overflow-x-auto font-mono text-[11px] text-accent">
                warkam mcp-serve --workspace .
              </pre>
              <Button
                size="sm"
                variant="ghost"
                onClick={() => {
                  void navigator.clipboard?.writeText("warkam mcp-serve --workspace .").then(() => {
                    setCopiedMcp(true);
                    window.setTimeout(() => setCopiedMcp(false), 1500);
                  });
                }}
              >
                {copiedMcp ? <Check className="h-3.5 w-3.5 text-verified" /> : <Copy className="h-3.5 w-3.5" />}
                {copiedMcp ? "Copied" : "Copy"}
              </Button>
            </div>
            <p>Enforces <code className="font-mono">PathGuard</code>, least-privilege scopes, and tamper-evident audit logging on every tool call.</p>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Canonical Subsystem Registry ({subsystems.length})</CardTitle>
          <div className="flex flex-wrap gap-1">
            {availableStatuses.map((f) => {
              const cnt = f === "all" ? allSubs.length : allSubs.filter((s) => s.status === f).length;
              return (
                <Button key={f} size="sm" aria-pressed={subFilter === f} variant={subFilter === f ? "default" : "secondary"} onClick={() => setSubFilter(f)}>
                  {f} <span className="font-mono opacity-80">({cnt})</span>
                </Button>
              );
            })}
          </div>
        </CardHeader>
        <CardContent className="max-h-96 overflow-auto p-0">
          {subQuery.isError ? (
            <div className="p-4">
              <ErrorState message={(subQuery.error as Error).message} onRetry={() => subQuery.refetch()} />
            </div>
          ) : (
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
          )}
        </CardContent>
      </Card>
    </div>
  );
}
