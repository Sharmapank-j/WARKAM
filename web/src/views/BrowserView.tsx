import { useEffect, useRef, useState } from "react";
import {
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  Bot,
  ChevronsDown,
  ChevronsUp,
  ExternalLink,
  Globe,
  Loader2,
  MousePointerClick,
  Play,
  RefreshCw,
  ShieldAlert,
  Square,
  Type,
} from "lucide-react";
import { warkamApi, type BrowserSnapshot } from "@/lib/api";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { Input } from "@/components/ui/input";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/controls";
import { CapabilityTag, PageHeading } from "@/components/shared/StateBlocks";

interface ActionLogItem {
  id: number;
  at: string;
  label: string;
  detail?: string;
}

const QUICK_SITES = [
  { label: "Wikipedia", url: "https://en.wikipedia.org/wiki/Main_Page" },
  { label: "Example", url: "https://example.com" },
  { label: "MDN Docs", url: "https://developer.mozilla.org/en-US/" },
  { label: "Rust Lang", url: "https://www.rust-lang.org/" },
];

export function BrowserView() {
  const { preferredProvider } = useWarkamStore();

  // Live headless CDP browser state
  const [available, setAvailable] = useState<boolean>(true);
  const [privacyStrict, setPrivacyStrict] = useState<boolean>(false);
  const [snap, setSnap] = useState<BrowserSnapshot | null>(null);
  const [browseUrl, setBrowseUrl] = useState("https://example.com");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [typeDrafts, setTypeDrafts] = useState<Record<number, string>>({});
  const [logs, setLogs] = useState<ActionLogItem[]>([]);
  const logSeq = useRef(0);

  // Harness autonomous browser agent
  const [agentGoal, setAgentGoal] = useState("");
  const [agentRunning, setAgentRunning] = useState(false);
  const stopAgentRef = useRef(false);

  // Legacy local API iframe state
  const [localUrlInput, setLocalUrlInput] = useState("/api/health");
  const [activeLocalUrl, setActiveLocalUrl] = useState("/api/health");
  const [frameKey, setFrameKey] = useState(0);
  const [localWarning, setLocalWarning] = useState<string | null>(null);

  const pushLog = (label: string, detail?: string) => {
    const item: ActionLogItem = {
      id: ++logSeq.current,
      at: new Date().toLocaleTimeString(undefined, { hour12: false }),
      label,
      detail,
    };
    setLogs((prev) => [item, ...prev].slice(0, 30));
  };

  const refreshState = async () => {
    try {
      const res = await warkamApi.browserState();
      setAvailable(res.available);
      setPrivacyStrict(res.privacy_strict);
      setSnap(res.state);
      if (res.state.url && res.state.url !== "about:blank") {
        setBrowseUrl(res.state.url);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to inspect browser state");
    }
  };

  useEffect(() => {
    void refreshState();
  }, []);

  const handleStart = async () => {
    setBusy(true);
    setError(null);
    try {
      const next = await warkamApi.browserStart();
      setSnap(next);
      pushLog("Started headless browser", next.browser_binary ?? undefined);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to start browser");
    } finally {
      setBusy(false);
    }
  };

  const handleStop = async () => {
    stopAgentRef.current = true;
    setBusy(true);
    setError(null);
    try {
      await warkamApi.browserStop();
      setSnap((prev) =>
        prev
          ? {
              ...prev,
              running: false,
              title: "",
              url: "about:blank",
              scroll_x: 0,
              scroll_y: 0,
              scroll_height: 0,
              text_excerpt: "",
              screenshot_png_base64: null,
              elements: [],
              captcha_detected: false,
              captcha_reason: null,
            }
          : null
      );
      pushLog("Stopped headless browser");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to stop browser");
    } finally {
      setBusy(false);
    }
  };

  const handleNavigate = async (target?: string) => {
    const url = (target ?? browseUrl).trim();
    if (!url) return;
    setBusy(true);
    setError(null);
    try {
      const next = await warkamApi.browserNavigate(url);
      setSnap(next);
      setBrowseUrl(next.url);
      pushLog("Navigated", next.url);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Navigation failed");
    } finally {
      setBusy(false);
    }
  };

  const handleAction = async (
    payload: Parameters<typeof warkamApi.browserAction>[0]
  ) => {
    setBusy(true);
    setError(null);
    try {
      const res = await warkamApi.browserAction(payload);
      setSnap(res.state);
      if (res.state.url && res.state.url !== "about:blank") {
        setBrowseUrl(res.state.url);
      }
      pushLog(res.summary);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Action failed");
    } finally {
      setBusy(false);
    }
  };

  const handleViewportClick = (e: React.MouseEvent<HTMLImageElement>) => {
    if (!snap?.running || busy) return;
    const rect = e.currentTarget.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    const x = Math.round(((e.clientX - rect.left) / rect.width) * snap.viewport_width);
    const y = Math.round(((e.clientY - rect.top) / rect.height) * snap.viewport_height);
    void handleAction({ action: "click", x, y });
  };

  const runAgentSteps = async (maxSteps: number) => {
    const goal = agentGoal.trim();
    if (!goal) return;
    stopAgentRef.current = false;
    setAgentRunning(true);
    setError(null);
    try {
      for (let step = 1; step <= maxSteps; step++) {
        if (stopAgentRef.current) {
          pushLog("Agent stopped by user");
          break;
        }
        const res = await warkamApi.browserAgentStep({
          goal,
          provider: preferredProvider !== "auto" ? preferredProvider : undefined,
        });
        setSnap(res.state);
        if (res.state.url && res.state.url !== "about:blank") {
          setBrowseUrl(res.state.url);
        }
        pushLog(
          `Agent step ${step}: ${res.action_taken}`,
          res.reason || res.provider || undefined
        );
        if (res.done || res.paused_for_captcha) break;
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Browser agent step failed");
    } finally {
      setAgentRunning(false);
      stopAgentRef.current = false;
    }
  };

  const loadLocal = (url: string) => {
    setLocalUrlInput(url);
    setLocalWarning(null);
    setActiveLocalUrl(url);
    setFrameKey((k) => k + 1);
  };

  const navigateLocal = () => {
    const trimmed = localUrlInput.trim();
    let candidate: URL;
    try {
      candidate = new URL(trimmed, window.location.href);
    } catch {
      setLocalWarning("Enter a valid local address.");
      return;
    }
    if (
      candidate.origin === window.location.origin &&
      !candidate.username &&
      !candidate.password
    ) {
      loadLocal(candidate.href);
    } else {
      setLocalWarning(
        "This tab previews local runtime routes only. Switch to Live Headless Browser to surf external https:// sites."
      );
    }
  };

  const isRunning = Boolean(snap?.running);

  return (
    <div className="mx-auto max-w-6xl space-y-4 p-4 sm:p-6">
      <PageHeading
        title="Browser"
        description="Isolated headless Chrome/Edge automation via localhost CDP — surf, scroll, click, type, inspect DOM refs, and capture live viewport screenshots with zero access to your personal browser profile."
        badge={
          <CapabilityTag
            kind={available && !privacyStrict ? "experimental" : "unavailable"}
            text={
              privacyStrict
                ? "Blocked (privacy_strict)"
                : available
                  ? "CDP Headless Ready"
                  : "No Browser Found"
            }
          />
        }
      />

      <Tabs defaultValue="live" className="space-y-4">
        <TabsList>
          <TabsTrigger value="live">
            <Globe className="mr-1.5 h-3.5 w-3.5" />
            Live Headless Browser
          </TabsTrigger>
          <TabsTrigger value="local">Local API Frame</TabsTrigger>
        </TabsList>

        <TabsContent value="live" className="space-y-4">
          {privacyStrict && (
            <div className="flex items-start gap-2 rounded-control border border-warn/40 bg-warn/10 p-3 text-xs text-warn">
              <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0" />
              <span>External headless browsing is blocked while privacy_strict is active.</span>
            </div>
          )}

          {error && (
            <div
              role="alert"
              className="flex items-start gap-2 rounded-control border border-danger/40 bg-danger/10 p-3 text-xs text-danger"
            >
              <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0" />
              <span>{error}</span>
            </div>
          )}

          {snap?.captcha_detected && (
            <div
              role="alert"
              className="flex items-start gap-2 rounded-control border border-warn/50 bg-warn/15 p-3 text-xs text-warn"
            >
              <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0" />
              <span>{snap.captcha_reason}</span>
            </div>
          )}

          <Card>
            <CardHeader>
              <div className="flex flex-wrap items-center gap-2">
                <CardTitle>Session &amp; Navigation</CardTitle>
                <Badge variant={isRunning ? "verified" : "outline"}>
                  {isRunning ? "Running · Ephemeral Profile" : "Stopped"}
                </Badge>
                {snap?.browser_binary && (
                  <span className="hidden truncate font-mono text-[10.5px] text-muted lg:inline">
                    {snap.browser_binary}
                  </span>
                )}
              </div>
              <div className="flex items-center gap-2">
                {!isRunning ? (
                  <Button
                    size="sm"
                    disabled={busy || !available || privacyStrict}
                    onClick={() => void handleStart()}
                  >
                    {busy ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Play className="h-3.5 w-3.5" />
                    )}
                    Start Browser
                  </Button>
                ) : (
                  <Button
                    size="sm"
                    variant="danger"
                    disabled={busy}
                    onClick={() => void handleStop()}
                  >
                    <Square className="h-3.5 w-3.5" />
                    Stop
                  </Button>
                )}
              </div>
            </CardHeader>

            <CardContent className="space-y-3">
              <div className="flex flex-wrap items-center gap-1.5">
                <Button
                  size="icon"
                  variant="secondary"
                  aria-label="Back"
                  disabled={!isRunning || busy}
                  onClick={() => void handleAction({ action: "back" })}
                >
                  <ArrowLeft className="h-3.5 w-3.5" />
                </Button>
                <Button
                  size="icon"
                  variant="secondary"
                  aria-label="Forward"
                  disabled={!isRunning || busy}
                  onClick={() => void handleAction({ action: "forward" })}
                >
                  <ArrowRight className="h-3.5 w-3.5" />
                </Button>
                <Button
                  size="icon"
                  variant="secondary"
                  aria-label="Reload page"
                  disabled={!isRunning || busy}
                  onClick={() => void handleAction({ action: "reload" })}
                >
                  <RefreshCw className="h-3.5 w-3.5" />
                </Button>
                <Input
                  value={browseUrl}
                  onChange={(e) => setBrowseUrl(e.target.value)}
                  onKeyDown={(e) => e.key === "Enter" && void handleNavigate()}
                  placeholder="https://en.wikipedia.org/wiki/Rust_(programming_language)"
                  className="min-w-[200px] flex-1 font-mono text-xs"
                  aria-label="Browser URL"
                />
                <Button
                  variant="default"
                  disabled={busy || !available || privacyStrict}
                  onClick={() => void handleNavigate()}
                >
                  Go
                </Button>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-1.5">
                  {QUICK_SITES.map((s) => (
                    <Button
                      key={s.url}
                      size="sm"
                      variant="ghost"
                      className="h-7 text-[11px]"
                      disabled={busy || !available || privacyStrict}
                      onClick={() => void handleNavigate(s.url)}
                    >
                      {s.label}
                    </Button>
                  ))}
                </div>
                <div className="flex flex-wrap items-center gap-1">
                  <Button
                    size="sm"
                    variant="secondary"
                    className="h-7 text-[11px]"
                    disabled={!isRunning || busy}
                    onClick={() => void handleAction({ action: "scroll", direction: "top" })}
                  >
                    <ChevronsUp className="h-3 w-3" /> Top
                  </Button>
                  <Button
                    size="sm"
                    variant="secondary"
                    className="h-7 text-[11px]"
                    disabled={!isRunning || busy}
                    onClick={() => void handleAction({ action: "scroll", direction: "up" })}
                  >
                    <ArrowUp className="h-3 w-3" /> Up
                  </Button>
                  <Button
                    size="sm"
                    variant="secondary"
                    className="h-7 text-[11px]"
                    disabled={!isRunning || busy}
                    onClick={() => void handleAction({ action: "scroll", direction: "down" })}
                  >
                    <ArrowDown className="h-3 w-3" /> Down
                  </Button>
                  <Button
                    size="sm"
                    variant="secondary"
                    className="h-7 text-[11px]"
                    disabled={!isRunning || busy}
                    onClick={() => void handleAction({ action: "scroll", direction: "bottom" })}
                  >
                    <ChevronsDown className="h-3 w-3" /> Bottom
                  </Button>
                </div>
              </div>

              {/* Autonomous bounded harness step controls */}
              <div className="flex flex-wrap items-center gap-2 rounded-control border border-border/80 bg-bg/60 p-2.5">
                <Bot className="h-4 w-4 shrink-0 text-accent" />
                <Input
                  value={agentGoal}
                  onChange={(e) => setAgentGoal(e.target.value)}
                  onKeyDown={(e) =>
                    e.key === "Enter" && !agentRunning && void runAgentSteps(1)
                  }
                  placeholder="Harness goal (e.g. 'Scroll down to find the documentation link and open it')"
                  className="min-w-[200px] flex-1 text-xs"
                  aria-label="Browser agent goal"
                />
                {agentRunning ? (
                  <Button
                    size="sm"
                    variant="danger"
                    onClick={() => {
                      stopAgentRef.current = true;
                    }}
                  >
                    <Square className="h-3 w-3" /> Stop Agent
                  </Button>
                ) : (
                  <>
                    <Button
                      size="sm"
                      variant="secondary"
                      disabled={!agentGoal.trim() || busy || !available || privacyStrict}
                      onClick={() => void runAgentSteps(1)}
                    >
                      1 Step
                    </Button>
                    <Button
                      size="sm"
                      disabled={!agentGoal.trim() || busy || !available || privacyStrict}
                      onClick={() => void runAgentSteps(5)}
                    >
                      Run (≤5 steps)
                    </Button>
                  </>
                )}
              </div>
              <p className="text-[11px] text-muted">
                Public http(s) sites only. Localhost/LAN/file/javascript URLs are blocked to prevent SSRF.
              </p>
            </CardContent>
          </Card>

          <div className="grid grid-cols-1 gap-4 xl:grid-cols-[minmax(0,1.5fr)_380px]">
            {/* Clickable Live Screenshot */}
            <Card className="min-w-0">
              <CardHeader>
                <div className="min-w-0">
                  <CardTitle className="truncate">
                    {snap?.title || (isRunning ? "Blank Tab" : "Viewport Offline")}
                  </CardTitle>
                  {isRunning && (
                    <p className="truncate font-mono text-[10.5px] text-muted">
                      scroll {snap?.scroll_y ?? 0}/{snap?.scroll_height ?? 0}px · Click screenshot to interact
                    </p>
                  )}
                </div>
                {busy && <Loader2 className="h-4 w-4 shrink-0 animate-spin text-accent" />}
              </CardHeader>
              <CardContent>
                {snap?.screenshot_png_base64 ? (
                  <div className="overflow-hidden rounded-control border border-border bg-bg">
                    <img
                      src={`data:image/png;base64,${snap.screenshot_png_base64}`}
                      alt="Live headless browser viewport"
                      onClick={handleViewportClick}
                      className="block w-full cursor-crosshair select-none"
                    />
                  </div>
                ) : (
                  <div className="flex h-[360px] flex-col items-center justify-center gap-2 rounded-control border border-dashed border-border bg-bg/50 px-4 text-center text-xs text-muted">
                    <Globe className="h-8 w-8 opacity-40" />
                    <p>
                      Click <strong>Start Browser</strong> or enter a public URL and click{" "}
                      <strong>Go</strong> to launch an isolated headless Chrome/Edge session.
                    </p>
                  </div>
                )}
              </CardContent>
            </Card>

            {/* Interactive DOM Elements + Action Log */}
            <div className="flex min-w-0 flex-col gap-4">
              <Card>
                <CardHeader>
                  <CardTitle>Interactive Elements ({snap?.elements.length ?? 0})</CardTitle>
                </CardHeader>
                <CardContent className="max-h-[340px] space-y-2 overflow-y-auto">
                  {!snap?.elements.length ? (
                    <p className="text-xs text-muted">
                      No interactive links, buttons, or inputs detected in the current viewport.
                    </p>
                  ) : (
                    snap.elements.map((el) => {
                      const isInput = el.tag === "input" || el.tag === "textarea";
                      return (
                        <div
                          key={el.ref}
                          className="space-y-1.5 rounded-control border border-border/70 bg-bg/60 p-2 text-xs"
                        >
                          <div className="flex items-start justify-between gap-2">
                            <div className="min-w-0 flex-1">
                              <span className="font-mono text-[10.5px] text-accent">
                                [{el.ref}] &lt;{el.tag}&gt;
                              </span>{" "}
                              <span className="break-words text-text">
                                {el.text || el.placeholder || el.href || "(unlabeled)"}
                              </span>
                            </div>
                            <Button
                              size="sm"
                              variant="ghost"
                              className="h-6 shrink-0 px-2 text-[10.5px]"
                              disabled={busy}
                              onClick={() => void handleAction({ action: "click", ref: el.ref })}
                            >
                              <MousePointerClick className="h-3 w-3" /> Click
                            </Button>
                          </div>
                          {isInput && (
                            <div className="flex gap-1">
                              <Input
                                value={typeDrafts[el.ref] ?? ""}
                                onChange={(e) =>
                                  setTypeDrafts((prev) => ({
                                    ...prev,
                                    [el.ref]: e.target.value,
                                  }))
                                }
                                onKeyDown={(e) => {
                                  if (e.key === "Enter") {
                                    void handleAction({
                                      action: "type",
                                      ref: el.ref,
                                      text: typeDrafts[el.ref] ?? "",
                                      submit: true,
                                    });
                                  }
                                }}
                                placeholder="Type text…"
                                className="h-7 flex-1 text-[11px]"
                              />
                              <Button
                                size="sm"
                                variant="secondary"
                                className="h-7 px-2 text-[10.5px]"
                                disabled={busy || !(typeDrafts[el.ref] ?? "")}
                                onClick={() =>
                                  void handleAction({
                                    action: "type",
                                    ref: el.ref,
                                    text: typeDrafts[el.ref] ?? "",
                                    submit: true,
                                  })
                                }
                              >
                                <Type className="h-3 w-3" /> Send
                              </Button>
                            </div>
                          )}
                        </div>
                      );
                    })
                  )}
                </CardContent>
              </Card>

              <Card>
                <CardHeader>
                  <CardTitle>Action Log</CardTitle>
                </CardHeader>
                <CardContent className="max-h-[200px] space-y-1.5 overflow-y-auto text-[11px]">
                  {logs.length === 0 ? (
                    <p className="text-muted">No browser actions recorded in this session yet.</p>
                  ) : (
                    logs.map((item) => (
                      <div key={item.id} className="border-b border-border/40 pb-1 last:border-0">
                        <div className="flex items-center justify-between gap-2">
                          <span className="font-medium text-text">{item.label}</span>
                          <span className="font-mono text-[10px] text-muted">{item.at}</span>
                        </div>
                        {item.detail && (
                          <div className="truncate font-mono text-[10px] text-muted">
                            {item.detail}
                          </div>
                        )}
                      </div>
                    ))
                  )}
                </CardContent>
              </Card>
            </div>
          </div>

          {snap?.text_excerpt && (
            <Card>
              <CardHeader>
                <CardTitle>Extracted Page Text</CardTitle>
              </CardHeader>
              <CardContent>
                <pre className="max-h-[220px] overflow-y-auto whitespace-pre-wrap break-words rounded-control border border-border bg-bg p-3 font-mono text-[11px] leading-relaxed text-text/90">
                  {snap.text_excerpt}
                </pre>
              </CardContent>
            </Card>
          )}
        </TabsContent>

        <TabsContent value="local">
          <Card>
            <CardHeader>
              <CardTitle>Sandboxed Local Runtime Frame</CardTitle>
            </CardHeader>
            <CardContent className="space-y-3">
              <div className="flex flex-wrap gap-2">
                <Input
                  value={localUrlInput}
                  onChange={(e) => setLocalUrlInput(e.target.value)}
                  onKeyDown={(e) => e.key === "Enter" && navigateLocal()}
                  placeholder="/api/health or http://127.0.0.1:..."
                  className="flex-1 font-mono text-xs"
                />
                <Button variant="default" onClick={navigateLocal}>
                  Load
                </Button>
                <Button
                  variant="secondary"
                  size="icon"
                  aria-label="Reload preview"
                  onClick={() => setFrameKey((k) => k + 1)}
                >
                  <RefreshCw className="h-3.5 w-3.5" />
                </Button>
                <Button variant="secondary" asChild>
                  <a href={activeLocalUrl} target="_blank" rel="noreferrer">
                    <ExternalLink className="h-3.5 w-3.5" /> Open
                  </a>
                </Button>
              </div>
              <div className="flex flex-wrap gap-1.5">
                {["/api/health", "/api/status", "/api/hardware", "/api/subsystems"].map(
                  (preset) => (
                    <Button
                      key={preset}
                      size="sm"
                      variant={activeLocalUrl === preset ? "secondary" : "ghost"}
                      className="h-7 font-mono text-[11px]"
                      onClick={() => loadLocal(preset)}
                    >
                      {preset}
                    </Button>
                  )
                )}
              </div>
              {localWarning && (
                <div className="flex items-start gap-2 rounded-control border border-warn/40 bg-warn/10 p-2.5 text-xs text-warn">
                  <ShieldAlert className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                  <span>{localWarning}</span>
                </div>
              )}
              <iframe
                key={frameKey}
                title="warkam local sandbox preview"
                src={activeLocalUrl}
                sandbox="allow-same-origin"
                className="h-[460px] w-full rounded-control border border-border bg-bg"
              />
            </CardContent>
          </Card>
        </TabsContent>
      </Tabs>
    </div>
  );
}
