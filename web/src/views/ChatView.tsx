import { useFormatLearning, suggestion } from "@/store/formatLearning";
import { useEffect, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  CheckCircle2,
  Eye,
  RotateCcw,
  Sparkles,
  X,
} from "lucide-react";
import { warkamApi, ApiError } from "@/lib/api";
import { useWarkamStore, type ChatTurn } from "@/store/useWarkamStore";
import { Badge, statusBadgeVariant } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/controls";
import {
  CapabilityTag,
  MeterBar,
  SafeProse,
} from "@/components/shared/StateBlocks";
import { UniversalComposer } from "@/components/workspace/UniversalComposer";
import { ObserverSummary } from "@/components/workspace/ObserverSummary";
import { CodeArtifactEditor, KernelEventTerminal } from "@/components/editors/LazyEditors";
import { formatBytesMb, formatPct } from "@/lib/utils";
import type { StatusResponse } from "@/types/contracts";

const STARTERS = [
  { title: "Calculate", sub: "Check a result offline", prompt: "Calculate -(2 + 3) * 4" },
  { title: "Write", sub: "Draft a project brief", prompt: "Draft a one-page brief for a community library." },
  { title: "Explore", sub: "Combine two perspectives", prompt: "Use design and psychology to make a study space easier to focus in." },
  { title: "Compare", sub: "Weigh two approaches", prompt: "Compare local and hosted models for offline writing." },
];

function inferAutoLayout(text: string): "conversational" | "professional" | "advanced" {
  const l = text.toLowerCase();
  if (/\b(code|typescript|rust|python|function|script|spreadsheet|document|file)\b/.test(l)) {
    return "professional";
  }
  if (/\b(audit|multi-agent|observer|debug|risk|security|architecture|graph)\b/.test(l)) {
    return "advanced";
  }
  return "conversational";
}

export function ChatView({
  status,
  online,
}: {
  status?: StatusResponse;
  online: boolean;
}) {
  const qc = useQueryClient();
  const {
    turns,
    addTurn,
    replaceTurn,
    attachments,
    clearAttachments,
    intelligenceDepth,
    preferredProvider,
    outputFormat,
    webResearchRequested,
    workspaceLayout,
    setWorkspaceLayout,
    autoWorkspace,
    inspectorTurnId,
    setInspectorTurnId,
    studioCode,
    studioLanguage,
    setStudioCode,
    studioMarkdown,
    setStudioMarkdown,
    setSelectedTaskId,
  } = useWarkamStore();

  const [copyState, setCopyState] = useState("");
  const {setActiveView, resetSession, sessionEpoch} = useWarkamStore();
  const ready = status?.providers.filter(p => p.available && p.id !== "deterministic-local") ?? [];
  const current = ready.find(p => p.id === preferredProvider);
  const pending = turns.some(t => t.pending);
  const stop = useMutation({
    mutationFn: () => warkamApi.setEmergencyStop(true),
    onSuccess: () => qc.invalidateQueries({queryKey: ["status"]}),
  });
  const [splitPct, setSplitPct] = useState(52);
  const draggingRef = useRef(false);
  const feedEndRef = useRef<HTMLDivElement | null>(null);

  const hwQuery = useQuery({
    queryKey: ["hardware"],
    queryFn: warkamApi.hardware,
    enabled: workspaceLayout === "advanced",
    refetchInterval: 15000,
  });

  const eventsQuery = useQuery({
    queryKey: ["events"],
    queryFn: warkamApi.events,
    enabled: workspaceLayout === "professional",
    refetchInterval: 8000,
  });

  useEffect(() => {
    feedEndRef.current?.scrollIntoView({ behavior: "smooth", block: "end" });
  }, [turns.length, pending]);

  useEffect(() => {
    const onMove = (e: MouseEvent) => {
      if (!draggingRef.current) return;
      const pct = (e.clientX / window.innerWidth) * 100;
      setSplitPct(Math.max(30, Math.min(72, pct)));
    };
    const onUp = () => {
      draggingRef.current = false;
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, []);

  const runMutation = useMutation({
    mutationFn: warkamApi.runTask,
  });

  const rollbackMutation = useMutation({
    mutationFn: warkamApi.rollbackTask,
    onSuccess: (restored) => {
      addTurn({
        id: `rb_${Date.now()}`,
        role: "assistant",
        createdAt: new Date().toISOString(),
        text: `Rolled back task \`${restored.id}\` to previous checkpoint (${restored.current_state}).`,
      });
      qc.invalidateQueries({ queryKey: ["tasks"] });
      qc.invalidateQueries({ queryKey: ["audit"] });
    },
  });

  const learning = useFormatLearning();
  const learned = learning.enabled ? suggestion(learning.history) : "auto";
  const handleSubmit = (rawText: string) => {
    if (pending || !online || status?.emergency_stop_active) return;
    const attachMeta = attachments.map((a) => ({ name: a.name, size: a.size, kind: a.kind }));
    const attachContext = attachments
      .map((a) =>
        a.textContent
          ? `[Attached File: ${a.name} (${a.size} B)]\n${a.textContent}`
          : `[Attached Metadata: ${a.name} (${a.kind}, ${a.size} B)]`
      )
      .join("\n\n");

    const promptText = [rawText, webResearchRequested ? "(User requested web research note)" : "", attachContext]
      .filter(Boolean)
      .join("\n\n");

    if (autoWorkspace && workspaceLayout === "conversational") {
      const nextLayout = inferAutoLayout(rawText);
      if (nextLayout !== "conversational") setWorkspaceLayout(nextLayout);
    }

    const userId = `u_${Date.now()}`;
    const assistantId = `a_${Date.now()}`;
    addTurn({
      id: userId,
      role: "user",
      text: rawText || `Analyze ${attachments.length} attachment(s)`,
      createdAt: new Date().toISOString(),
      attachments: attachMeta,
      meta: { depth: intelligenceDepth, provider: preferredProvider, outputFormat },
    });
    addTurn({
      id: assistantId,
      role: "assistant",
      text: "",
      createdAt: new Date().toISOString(),
      pending: true,
    });
    clearAttachments();

    void runMutation.mutateAsync(
      {
        objective: promptText,
        session: turns.map(t => t.outcome?.task.session_id ?? t.saved?.session).find(Boolean),
        intelligence_depth: intelligenceDepth,
        preferred_provider: preferredProvider,
        output_format: outputFormat === "auto" ? learned : outputFormat,
        history: turns.filter(t => !t.pending && !t.error && !t.attachments?.length)
          .slice(-8).map(t => t.role + " " + t.text.slice(0, 900)).join("\n"),
      }
    ).then((outcome) => {
          replaceTurn(assistantId, {
            pending: false,
            text: outcome.output_text || "(verified without text output)",
            outcome,
          });
          if (learning.enabled && ["verified_complete","partially_complete","unverified"].includes(outcome.proof.status)) {
            learning.record(outputFormat);
          }
          setSelectedTaskId(outcome.task.id);
          qc.invalidateQueries({ queryKey: ["conversations"] });
          qc.invalidateQueries({ queryKey: ["tasks"] });
          qc.invalidateQueries({ queryKey: ["status"] });
          qc.invalidateQueries({ queryKey: ["audit"] });
          qc.invalidateQueries({ queryKey: ["events"] });
    }).catch((err: unknown) => {
          replaceTurn(assistantId, {
            pending: false,
            error: err instanceof Error ? err.message : "Request failed",
            errorStatus: err instanceof ApiError ? err.status : undefined,
          });
          void qc.invalidateQueries({ queryKey: ["status"] });
    });
  };

  const inspectedTurn: ChatTurn | undefined =
    turns.find((t) => t.id === inspectorTurnId) ??
    [...turns].reverse().find((t) => t.outcome);

  const eventLines = (eventsQuery.data?.recent ?? [])
    .slice(0, 30)
    .reverse()
    .map((e) => `[${e.severity.toUpperCase()}] ${e.source} · ${e.kind}: ${e.message}`);

  const chatPane = (
    <div className="flex h-full min-h-0 flex-1 flex-col">
      <div className="mx-auto flex w-full max-w-3xl shrink-0 items-center justify-between gap-2 px-4 py-2">
        <button className="wk-model" onClick={() => setActiveView("models")}>
          {current?.model_name ?? (ready.length ? "Auto · Choose model" : "Set up a model")} ▾
        </button>
        <Button variant="ghost" disabled={pending} onClick={() => {
          resetSession(); setCopyState("");
        }}>＋ New chat</Button>
      </div>
      <div className="wk-feed flex-1 overflow-y-auto px-4 py-5" role="log" aria-live="polite">
        <div className="mx-auto flex max-w-3xl flex-col gap-5">
          {turns.length === 0 ? (
            <div className="flex wk-welcome flex-col items-center justify-center py-6 text-center">
              <img src="/logo.svg" alt="warkam" className="mb-3 h-11 w-11" />
              <h1 className="text-2xl font-semibold tracking-tight text-text">
                What can I help with?
              </h1>
              <p className="mt-1.5 max-w-lg text-sm text-muted">
                {!status ? "Connecting to the local runtime…" : ready.length ? "Choose a starting point or write your own prompt." : "Calculate offline, or connect a model for writing and analysis."}
              </p>
              <div className="mt-6 grid w-full max-w-2xl grid-cols-1 gap-2.5 sm:grid-cols-2">
                {STARTERS.map((s) => (
                  <button
                    key={s.title}
                    type="button"
                    disabled={!online || !!status?.emergency_stop_active}
                    onClick={() => s.title !== "Calculate" && !ready.length ? setActiveView("models") : handleSubmit(s.prompt)}
                    className="rounded-card border border-border bg-surface p-3.5 text-left transition-colors hover:border-accent/60 hover:bg-elevated/40"
                  >
                    <div className="text-sm font-medium text-text">{s.title}</div>
                    <div className="mt-0.5 text-xs text-muted">{s.sub}</div>
                  </button>
                ))}
              </div>
            </div>
          ) : (
            turns.map((turn) => {
              if (turn.role === "user") {
                return (
                  <div key={turn.id} className="flex justify-end">
                    <div className="max-w-[82%] rounded-card border border-accent/30 bg-accent/10 px-4 py-2.5 text-sm text-text">
                      <div className="whitespace-pre-wrap break-words">{turn.text}</div>
                      {turn.attachments && turn.attachments.length > 0 && (
                        <div className="mt-1.5 flex flex-wrap gap-1">
                          {turn.attachments.map((a) => (
                            <Badge key={a.name} variant="outline">
                              {a.name}
                            </Badge>
                          ))}
                        </div>
                      )}
                    </div>
                  </div>
                );
              }
              if (turn.pending) {
                return (
                  <div key={turn.id} className="rounded-card border border-border bg-surface p-4 text-sm text-muted">
                    <div className="flex items-center gap-2">
                      <Sparkles className="h-4 w-4 animate-pulse text-accent" />
                      <span>Working on your request…</span>
                    </div>
                  </div>
                );
              }
              if (turn.error) {
                return (
                  <div key={turn.id} className="rounded-card border border-danger/40 bg-danger/10 p-4 text-sm text-danger">
                    <div className="font-medium">
                      {turn.errorStatus === 403 || turn.errorStatus === 423
                        ? "Blocked by safety / permission boundary"
                        : "Execution failed"}
                    </div>
                    <p className="mt-1 text-xs">{turn.error}</p>
                    <Button className="mt-2" disabled={pending || !online || !!status?.emergency_stop_active} onClick={() => {
                      const previous = turns[turns.indexOf(turn) - 1];
                      if (previous?.role === "user") handleSubmit(previous.text);
                    }}>Retry text</Button>
                  </div>
                );
              }
              const o = turn.outcome;
              const reports = o?.task.grading_reports ?? [];
              const score = reports.length ? reports[reports.length - 1].aggregate_score : undefined;
              return (
                <div key={turn.id} className="wk-answer space-y-2.5 py-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="text-xs font-semibold lowercase tracking-wide text-muted">
                      warkam
                    </span>
                    {o && (
                      <div className="flex flex-wrap items-center gap-1.5">
                        <Badge variant={statusBadgeVariant(o.proof.status)}>
                          {o.proof.status === "verified_complete" ? (
                            <CheckCircle2 className="h-3 w-3" />
                          ) : null}
                          {o.proof.status}
                        </Badge>
                        <Badge variant="outline">
                          {o.inference_provider} · {o.inference_model}
                        </Badge>
                      </div>
                    )}
                  </div>

                  {turn.saved && <Button size="sm" onClick={() => {
                    setSelectedTaskId(turn.id); setActiveView("observer");
                  }}>{turn.saved.state} · Review</Button>}
                  <SafeProse content={turn.text} />
                  <Button size="sm" variant="ghost" onClick={async () => {
                    try { await navigator.clipboard.writeText(turn.text); setCopyState(turn.id); }
                    catch { setCopyState("failed-" + turn.id); }
                  }}>{copyState === turn.id ? "Copied" : copyState === "failed-" + turn.id ? "Select the text to copy" : "Copy"}</Button>

                  {o && (
                    <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border pt-2.5">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <Button
                          size="sm"
                          variant="secondary"
                          onClick={() => setInspectorTurnId(turn.id)}
                        >
                          <Eye className="h-3.5 w-3.5 text-accent" />
                          Observer {score != null ? `(${formatPct(score)})` : ""}
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => rollbackMutation.mutate(o.task.id)}
                          disabled={rollbackMutation.isPending}
                        >
                          <RotateCcw className="h-3.5 w-3.5" /> Rollback
                        </Button>
                      </div>
                      <span className="text-[11px] text-muted">
                        {o.task.relevant_disciplines.join(" · ")}
                      </span>
                    </div>
                  )}
                </div>
              );
            })
          )}
          <div ref={feedEndRef} />
        </div>
      </div>

      <div className="wk-dock shrink-0 bg-bg px-4 py-3">
        {pending && <div className="mb-2 text-center">
          <Button variant="danger" disabled={stop.isPending} onClick={() => stop.mutate()}>Stop all tasks</Button>
          {stop.error && <p role="alert">{stop.error.message}</p>}
        </div>}
        {status?.emergency_stop_active && <div className="mb-2 text-center">
          <Button onClick={() => setActiveView("security")}>Tasks stopped · Review in Security</Button></div>}
        <div className="mx-auto max-w-3xl">
          {outputFormat === "auto" && learned !== "auto" && <button className="mb-1 text-xs text-muted"
            onClick={() => setActiveView("evolution")}>Learned format · {learned} · Manage</button>}
          <UniversalComposer
            key={sessionEpoch}
            providers={status?.providers ?? []}
            busy={pending || runMutation.isPending}
            offline={!online || !!status?.emergency_stop_active}
            onSubmit={handleSubmit}
          />
        </div>
      </div>
    </div>
  );

  // 1. Conversational layout (default clean home screen)
  if (workspaceLayout === "conversational") {
    return (
      <div className="relative flex h-full min-h-0">
        {chatPane}
        {inspectorTurnId && inspectedTurn?.outcome && (
          <aside className="absolute inset-y-0 right-0 z-20 flex w-[min(94vw,390px)] flex-col border-l border-border bg-surface shadow-2xl xl:static xl:shadow-none">
            <div className="flex h-12 shrink-0 items-center justify-between border-b border-border px-4">
              <span className="text-xs font-semibold uppercase tracking-wider text-muted">
                Observer &amp; Proof
              </span>
              <Button
                variant="ghost"
                size="icon"
                aria-label="Close Observer panel"
                onClick={() => setInspectorTurnId(null)}
              >
                <X className="h-4 w-4" />
              </Button>
            </div>
            <div className="flex-1 overflow-y-auto p-4">
              <ObserverSummary outcome={inspectedTurn.outcome} compact />
            </div>
          </aside>
        )}
      </div>
    );
  }

  // 2. Professional artifact layout (resizable split chat + Studio/Console)
  if (workspaceLayout === "professional") {
    return (
      <div className="flex h-full min-h-0 flex-col lg:flex-row">
        <div className="min-h-0 min-w-0 lg:h-full" style={{ flexBasis: `${splitPct}%` }}>
          {chatPane}
        </div>
        <div
          role="separator"
          aria-orientation="vertical"
          onMouseDown={() => {
            draggingRef.current = true;
          }}
          className="hidden w-1.5 shrink-0 cursor-col-resize bg-border/60 transition-colors hover:bg-accent lg:block"
        />
        <div className="flex min-h-0 min-w-0 flex-1 flex-col border-t border-border bg-surface p-3 lg:border-t-0">
          <Tabs defaultValue="code" className="flex min-h-0 flex-1 flex-col">
            <div className="mb-2 flex items-center justify-between gap-2">
              <TabsList>
                <TabsTrigger value="code">Code (Monaco)</TabsTrigger>
                <TabsTrigger value="doc">Document</TabsTrigger>
                <TabsTrigger value="console">Events (xterm)</TabsTrigger>
              </TabsList>
              <CapabilityTag kind="local" text="Local Workspace" />
            </div>
            <TabsContent value="code" className="min-h-0 flex-1">
              <CodeArtifactEditor
                value={studioCode}
                language={studioLanguage}
                onChange={setStudioCode}
                height="calc(100vh - 180px)"
              />
            </TabsContent>
            <TabsContent value="doc" className="min-h-0 flex-1 overflow-y-auto">
              <textarea
                value={studioMarkdown}
                onChange={(e) => setStudioMarkdown(e.target.value)}
                className="h-full min-h-[280px] w-full rounded-control border border-border bg-bg p-3 font-mono text-xs"
              />
            </TabsContent>
            <TabsContent value="console" className="min-h-0 flex-1">
              <KernelEventTerminal lines={eventLines} />
            </TabsContent>
          </Tabs>
        </div>
      </div>
    );
  }

  // 3. Advanced intelligence control layout (Chat + Observer + Telemetry)
  const snap = hwQuery.data?.snapshot;
  const ramUsedPct = snap
    ? Math.round(((snap.total_ram_mb - snap.free_ram_mb) / Math.max(1, snap.total_ram_mb)) * 100)
    : null;
  const vramUsedPct =
    snap?.total_vram_mb && snap.free_vram_mb != null
      ? Math.round(((snap.total_vram_mb - snap.free_vram_mb) / snap.total_vram_mb) * 100)
      : null;
  const pendingLabel = hwQuery.isError ? "error" : hwQuery.isLoading ? "Probing…" : "unavailable";

  return (
    <div className="grid h-full min-h-0 grid-cols-1 xl:grid-cols-[minmax(0,1.25fr)_400px]">
      <div className="min-h-0 min-w-0 border-r border-border">{chatPane}</div>
      <div className="flex min-h-0 flex-col gap-3 overflow-y-auto bg-surface/50 p-3">
        <Card>
          <CardHeader>
            <CardTitle>Live Resource Telemetry</CardTitle>
            <CapabilityTag
              kind={hwQuery.isError ? "unavailable" : "live"}
              text={snap?.telemetry_source ?? (hwQuery.isLoading ? "Probing…" : "Unavailable")}
            />
          </CardHeader>
          <CardContent className="space-y-2">
            {hwQuery.isError ? (
              <div className="rounded-control border border-danger/40 bg-danger/10 p-2 text-xs text-danger">
                Hardware probe failed: {(hwQuery.error as Error).message}
              </div>
            ) : null}
            <div className="grid grid-cols-2 gap-2">
              <MeterBar
                label="CPU"
                valueText={
                  snap?.cpu_usage_pct != null
                    ? `${Math.round(snap.cpu_usage_pct)}%`
                    : pendingLabel
                }
                percent={snap?.cpu_usage_pct ?? null}
              />
              <MeterBar
                label="RAM"
                valueText={snap ? `${formatBytesMb(snap.free_ram_mb)} free` : pendingLabel}
                percent={ramUsedPct}
              />
              <MeterBar
                label="VRAM"
                valueText={
                  snap?.total_vram_mb && snap.free_vram_mb != null
                    ? `${formatBytesMb(snap.free_vram_mb)} free`
                    : pendingLabel
                }
                percent={vramUsedPct}
                accentClass="bg-verified"
              />
              <MeterBar
                label="GPU Temp"
                valueText={
                  snap?.temperature_c != null ? `${snap.temperature_c.toFixed(0)} °C` : pendingLabel
                }
                percent={snap?.temperature_c != null ? Math.min(100, snap.temperature_c) : null}
                accentClass={
                  snap?.temperature_c != null && snap.temperature_c >= 80 ? "bg-danger" : "bg-accent"
                }
              />
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Active Observer Panel</CardTitle>
            <Badge variant="outline">{hwQuery.data?.elastic_plan.observer_depth ?? "standard"}</Badge>
          </CardHeader>
          <CardContent>
            <ObserverSummary outcome={inspectedTurn?.outcome} compact />
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
