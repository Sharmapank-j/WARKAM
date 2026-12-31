import { useEffect, useRef, useState } from "react";
import {
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  Bot,
  ChevronsDown,
  ChevronsUp,
  Crosshair,
  ExternalLink,
  Globe,
  Hand,
  Keyboard,
  Loader2,
  Maximize2,
  Minimize2,
  Mouse,
  MousePointer2,
  MousePointerClick,
  PanelRight,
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

type PointerMode = "click" | "hover" | "double_click" | "right_click" | "drag";

const POINTER_MODES: { id: PointerMode; label: string }[] = [
  { id: "click", label: "Click" },
  { id: "hover", label: "Hover" },
  { id: "double_click", label: "Double" },
  { id: "right_click", label: "Right" },
  { id: "drag", label: "Drag" },
];

const QUICK_KEYS = [
  { label: "Enter", key: "Enter" },
  { label: "Tab", key: "Tab" },
  { label: "Esc", key: "Escape" },
  { label: "Bksp", key: "Backspace" },
  { label: "Space", key: "Space" },
  { label: "↑", key: "ArrowUp" },
  { label: "↓", key: "ArrowDown" },
  { label: "PgUp", key: "PageUp" },
  { label: "PgDn", key: "PageDown" },
];

const QUICK_SITES = [
  { label: "YouTube", url: "https://www.youtube.com" },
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

  // On-screen pointer, cursor HUD & overlay controls
  const [pointerMode, setPointerMode] = useState<PointerMode>("click");
  const [showRefs, setShowRefs] = useState(true);
  const [showCursor, setShowCursor] = useState(true);
  const [wheelCapture, setWheelCapture] = useState(false);
  const [keyCapture, setKeyCapture] = useState(false);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [showFsElements, setShowFsElements] = useState(false);
  const fsContainerRef = useRef<HTMLDivElement | null>(null);
  const [hoveredRef, setHoveredRef] = useState<number | null>(null);
  const [hoverPoint, setHoverPoint] = useState<{ x: number; y: number } | null>(null);
  const [dragState, setDragState] = useState<{
    sx: number;
    sy: number;
    cx: number;
    cy: number;
  } | null>(null);
  const viewportStageRef = useRef<HTMLDivElement | null>(null);
  const viewportImgRef = useRef<HTMLImageElement | null>(null);
  const wheelLockRef = useRef(false);
  const wheelHandlerRef = useRef<(e: WheelEvent) => void>(() => {});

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

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && isFullscreen && !keyCapture) {
        setIsFullscreen(false);
        if (document.fullscreenElement) {
          void document.exitFullscreen().catch(() => {});
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [isFullscreen, keyCapture]);

  const toggleFullscreen = () => {
    if (isFullscreen) {
      setIsFullscreen(false);
      if (document.fullscreenElement) {
        void document.exitFullscreen().catch(() => {});
      }
    } else {
      setIsFullscreen(true);
    }
  };

  const toggleNativeFullscreen = () => {
    if (!isFullscreen) setIsFullscreen(true);
    if (document.fullscreenElement) {
      void document.exitFullscreen().catch(() => {});
    } else {
      const target = fsContainerRef.current ?? document.documentElement;
      void target.requestFullscreen?.().catch(() => {});
    }
  };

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

  const toViewportPoint = (clientX: number, clientY: number) => {
    const img = viewportImgRef.current;
    if (!img || !snap) return null;
    const rect = img.getBoundingClientRect();
    if (!rect.width || !rect.height) return null;
    const rawX = ((clientX - rect.left) / rect.width) * snap.viewport_width;
    const rawY = ((clientY - rect.top) / rect.height) * snap.viewport_height;
    return {
      x: Math.max(0, Math.min(snap.viewport_width - 1, Math.round(rawX))),
      y: Math.max(0, Math.min(snap.viewport_height - 1, Math.round(rawY))),
    };
  };

  const handleViewportPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!snap?.running || busy || pointerMode !== "drag") return;
    if (e.button !== 0) return;
    const pt = toViewportPoint(e.clientX, e.clientY);
    if (!pt) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    setDragState({ sx: pt.x, sy: pt.y, cx: pt.x, cy: pt.y });
  };

  const handleViewportPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!snap?.running) return;
    const pt = toViewportPoint(e.clientX, e.clientY);
    if (!pt) return;
    setHoverPoint(pt);
    if (dragState) {
      setDragState((prev) => (prev ? { ...prev, cx: pt.x, cy: pt.y } : null));
    }
  };

  const handleViewportPointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragState || !snap?.running) {
      setDragState(null);
      return;
    }
    const pt = toViewportPoint(e.clientX, e.clientY) ?? { x: dragState.cx, y: dragState.cy };
    const { sx, sy } = dragState;
    setDragState(null);
    if (busy) return;
    if (Math.hypot(pt.x - sx, pt.y - sy) < 4) {
      void handleAction({ action: "click", x: pt.x, y: pt.y });
    } else {
      void handleAction({ action: "drag", x: sx, y: sy, to_x: pt.x, to_y: pt.y });
    }
  };

  const handleViewportClick = (e: React.MouseEvent<HTMLImageElement>) => {
    if (!snap?.running || busy || pointerMode === "drag" || pointerMode === "right_click") return;
    const pt = toViewportPoint(e.clientX, e.clientY);
    if (!pt) return;
    void handleAction({ action: pointerMode, x: pt.x, y: pt.y });
  };

  const handleViewportContextMenu = (e: React.MouseEvent<HTMLDivElement>) => {
    if (!snap?.running || pointerMode !== "right_click") return;
    e.preventDefault();
    if (busy) return;
    const pt = toViewportPoint(e.clientX, e.clientY);
    if (!pt) return;
    void handleAction({ action: "right_click", x: pt.x, y: pt.y });
  };

  wheelHandlerRef.current = (e: WheelEvent) => {
    if (!wheelCapture || !snap?.running || busy || wheelLockRef.current) return;
    e.preventDefault();
    const pt = toViewportPoint(e.clientX, e.clientY) ?? {
      x: Math.round(snap.cursor_x ?? snap.viewport_width / 2),
      y: Math.round(snap.cursor_y ?? snap.viewport_height / 2),
    };
    wheelLockRef.current = true;
    void handleAction({
      action: "scroll",
      x: pt.x,
      y: pt.y,
      delta_x: Math.round(e.deltaX),
      delta_y: Math.round(e.deltaY || 320),
    }).finally(() => {
      wheelLockRef.current = false;
    });
  };

  useEffect(() => {
    const el = viewportStageRef.current;
    if (!el || !wheelCapture) return;
    const listener = (e: WheelEvent) => wheelHandlerRef.current(e);
    el.addEventListener("wheel", listener, { passive: false });
    return () => el.removeEventListener("wheel", listener);
  }, [wheelCapture, snap?.screenshot_png_base64]);

  const handleViewportKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (!keyCapture || !snap?.running || busy) return;
    const supported = new Set([
      "Enter",
      "Escape",
      "Tab",
      "Backspace",
      "ArrowDown",
      "ArrowUp",
      "PageDown",
      "PageUp",
      " ",
    ]);
    if (!supported.has(e.key)) return;
    e.preventDefault();
    void handleAction({ action: "key", key: e.key === " " ? "Space" : e.key });
  };

  const handleRefOverlayAction = (refId: number, e: React.MouseEvent<HTMLButtonElement>) => {
    e.stopPropagation();
    if (!snap?.running || busy) return;
    if (pointerMode === "drag") return;
    void handleAction({ action: pointerMode, ref: refId });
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
  const vpW = snap?.viewport_width || 1280;
  const vpH = snap?.viewport_height || 720;
  const cursorX = Math.max(0, Math.min(vpW - 1, Math.round(snap?.cursor_x ?? vpW / 2)));
  const cursorY = Math.max(0, Math.min(vpH - 1, Math.round(snap?.cursor_y ?? vpH / 2)));
  const cursorPctX = (cursorX / vpW) * 100;
  const cursorPctY = (cursorY / vpH) * 100;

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
          <TabsTrigger value="live" className="inline-flex items-center gap-1.5 whitespace-nowrap">
            <Globe className="h-3.5 w-3.5 shrink-0" />
            <span>Live Headless Browser</span>
          </TabsTrigger>
          <TabsTrigger value="local" className="inline-flex items-center gap-1.5 whitespace-nowrap">
            Local API Frame
          </TabsTrigger>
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

          <div
            ref={fsContainerRef}
            className={
              isFullscreen
                ? showFsElements
                  ? "fixed inset-0 z-50 grid grid-cols-1 gap-2.5 bg-bg p-2.5 lg:grid-cols-[minmax(0,1fr)_330px] sm:p-3"
                  : "fixed inset-0 z-50 flex flex-col gap-2 bg-bg p-2.5 sm:p-3"
                : "grid grid-cols-1 gap-4 xl:grid-cols-[minmax(0,1.5fr)_380px]"
            }
          >
            {/* Clickable Live Screenshot + Visual Cursor & On-Screen Controls */}
            <Card className={isFullscreen ? "flex min-h-0 flex-1 flex-col" : "min-w-0"}>
              <CardHeader className="flex-col items-stretch gap-2 space-y-0 pb-2">
                {isFullscreen && (
                  <div className="flex flex-wrap items-center gap-1.5">
                    <Button
                      size="icon"
                      variant="secondary"
                      aria-label="Back"
                      className="h-7 w-7"
                      disabled={!isRunning || busy}
                      onClick={() => void handleAction({ action: "back" })}
                    >
                      <ArrowLeft className="h-3.5 w-3.5" />
                    </Button>
                    <Button
                      size="icon"
                      variant="secondary"
                      aria-label="Forward"
                      className="h-7 w-7"
                      disabled={!isRunning || busy}
                      onClick={() => void handleAction({ action: "forward" })}
                    >
                      <ArrowRight className="h-3.5 w-3.5" />
                    </Button>
                    <Button
                      size="icon"
                      variant="secondary"
                      aria-label="Reload page"
                      className="h-7 w-7"
                      disabled={!isRunning || busy}
                      onClick={() => void handleAction({ action: "reload" })}
                    >
                      <RefreshCw className="h-3.5 w-3.5" />
                    </Button>
                    <Input
                      value={browseUrl}
                      onChange={(e) => setBrowseUrl(e.target.value)}
                      onKeyDown={(e) => e.key === "Enter" && void handleNavigate()}
                      placeholder="https://www.youtube.com"
                      className="h-7 min-w-[180px] flex-1 font-mono text-xs"
                      aria-label="Fullscreen browser URL"
                    />
                    <Button
                      size="sm"
                      className="h-7 px-2.5 text-[11px]"
                      disabled={busy || !available || privacyStrict}
                      onClick={() => void handleNavigate()}
                    >
                      Go
                    </Button>
                    {QUICK_SITES.slice(0, 2).map((s) => (
                      <Button
                        key={s.url}
                        size="sm"
                        variant="ghost"
                        className="h-7 px-2 text-[11px]"
                        disabled={busy || !available || privacyStrict}
                        onClick={() => void handleNavigate(s.url)}
                      >
                        {s.label}
                      </Button>
                    ))}
                    <Button
                      size="sm"
                      variant="secondary"
                      className="h-7 px-2 text-[11px]"
                      disabled={!isRunning || busy}
                      onClick={() => void handleAction({ action: "scroll", direction: "up" })}
                    >
                      <ArrowUp className="h-3 w-3" />
                    </Button>
                    <Button
                      size="sm"
                      variant="secondary"
                      className="h-7 px-2 text-[11px]"
                      disabled={!isRunning || busy}
                      onClick={() => void handleAction({ action: "scroll", direction: "down" })}
                    >
                      <ArrowDown className="h-3 w-3" />
                    </Button>
                    {isRunning && (
                      <Button
                        size="sm"
                        variant="danger"
                        className="h-7 px-2 text-[11px]"
                        disabled={busy}
                        onClick={() => void handleStop()}
                      >
                        <Square className="h-3 w-3" /> Stop
                      </Button>
                    )}
                  </div>
                )}
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0">
                    <CardTitle className="truncate">
                      {snap?.title || (isRunning ? "Blank Tab" : "Viewport Offline")}
                    </CardTitle>
                    {isRunning && (
                      <p className="truncate font-mono text-[10.5px] text-muted">
                        scroll {snap?.scroll_y ?? 0}/{snap?.scroll_height ?? 0}px · cursor ({cursorX},{" "}
                        {cursorY})
                        {hoverPoint ? ` · hover (${hoverPoint.x}, ${hoverPoint.y})` : ""}
                        {snap?.last_action ? ` · last: ${snap.last_action}` : ""}
                      </p>
                    )}
                  </div>
                  <div className="flex shrink-0 items-center gap-1.5">
                    {busy && <Loader2 className="h-4 w-4 shrink-0 animate-spin text-accent" />}
                    {isFullscreen && (
                      <Button
                        size="sm"
                        aria-pressed={showFsElements} variant={showFsElements ? "secondary" : "ghost"}
                        className="h-7 px-2 text-[11px]"
                        onClick={() => setShowFsElements((v) => !v)}
                      >
                        <PanelRight className="h-3.5 w-3.5" /> Elements ({snap?.elements.length ?? 0})
                      </Button>
                    )}
                    {isFullscreen && (
                      <Button
                        size="sm"
                        variant="ghost"
                        className="h-7 px-2 text-[11px]"
                        title="Toggle native OS fullscreen"
                        onClick={toggleNativeFullscreen}
                      >
                        <Maximize2 className="h-3 w-3" /> Native FS
                      </Button>
                    )}
                    <Button
                      size="sm"
                      variant={isFullscreen ? "secondary" : "ghost"}
                      className="h-7 px-2 text-[11px]"
                      aria-pressed={isFullscreen}
                      onClick={toggleFullscreen}
                    >
                      {isFullscreen ? (
                        <>
                          <Minimize2 className="h-3.5 w-3.5" /> Exit Fullscreen
                        </>
                      ) : (
                        <>
                          <Maximize2 className="h-3.5 w-3.5" /> Fullscreen
                        </>
                      )}
                    </Button>
                  </div>
                </div>
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex flex-wrap items-center gap-1" role="group" aria-label="Pointer mode">
                    {POINTER_MODES.map((m) => (
                      <Button
                        key={m.id}
                        size="sm"
                        variant={pointerMode === m.id ? "default" : "secondary"}
                        className="h-7 px-2 text-[11px]"
                        disabled={!isRunning}
                        aria-pressed={pointerMode === m.id}
                        onClick={() => setPointerMode(m.id)}
                      >
                        {m.id === "drag" ? (
                          <Hand className="h-3 w-3" />
                        ) : m.id === "hover" ? (
                          <MousePointer2 className="h-3 w-3" />
                        ) : (
                          <MousePointerClick className="h-3 w-3" />
                        )}
                        {m.label}
                      </Button>
                    ))}
                  </div>
                  <div className="flex flex-wrap items-center gap-1">
                    <Button
                      size="sm"
                      variant={showRefs ? "secondary" : "ghost"}
                      className="h-7 px-2 text-[11px]"
                      aria-pressed={showRefs}
                      onClick={() => setShowRefs((v) => !v)}
                    >
                      <Crosshair className="h-3 w-3" /> Refs
                    </Button>
                    <Button
                      size="sm"
                      variant={showCursor ? "secondary" : "ghost"}
                      className="h-7 px-2 text-[11px]"
                      aria-pressed={showCursor}
                      onClick={() => setShowCursor((v) => !v)}
                    >
                      <MousePointer2 className="h-3 w-3" /> Cursor
                    </Button>
                    <Button
                      size="sm"
                      variant={wheelCapture ? "secondary" : "ghost"}
                      className="h-7 px-2 text-[11px]"
                      aria-pressed={wheelCapture}
                      onClick={() => setWheelCapture((v) => !v)}
                    >
                      <Mouse className="h-3 w-3" /> Wheel
                    </Button>
                    <Button
                      size="sm"
                      variant={keyCapture ? "secondary" : "ghost"}
                      className="h-7 px-2 text-[11px]"
                      aria-pressed={keyCapture}
                      onClick={() => setKeyCapture((v) => !v)}
                    >
                      <Keyboard className="h-3 w-3" /> Keys
                    </Button>
                  </div>
                </div>
              </CardHeader>
              <CardContent
                className={
                  isFullscreen
                    ? "flex min-h-0 flex-1 flex-col gap-2 overflow-hidden pb-3"
                    : "space-y-2"
                }
              >
                {snap?.screenshot_png_base64 ? (
                  <div
                    className={
                      isFullscreen
                        ? "flex min-h-0 flex-1 items-center justify-center overflow-hidden rounded-control border border-border/50 bg-black/50 p-1"
                        : ""
                    }
                  >
                    <div
                      ref={viewportStageRef}
                      tabIndex={0}
                      onPointerDown={handleViewportPointerDown}
                      onPointerMove={handleViewportPointerMove}
                      onPointerUp={handleViewportPointerUp}
                      onPointerLeave={() => {
                        setHoverPoint(null);
                        if (dragState) setDragState(null);
                      }}
                      onContextMenu={handleViewportContextMenu}
                      onKeyDown={handleViewportKeyDown}
                      aria-label="Live headless browser viewport"
                      className={`relative rounded-control border bg-bg focus:outline-none focus:ring-2 focus:ring-accent/60 ${
                        isFullscreen ? "inline-block max-h-full max-w-full" : "block w-full"
                      } ${keyCapture ? "border-accent" : "border-border"}`}
                    >
                      <img
                        ref={viewportImgRef}
                        src={`data:image/png;base64,${snap.screenshot_png_base64}`}
                        alt="Live headless browser viewport"
                        draggable={false}
                        onClick={handleViewportClick}
                        className={`block select-none rounded-control ${
                          isFullscreen ? "max-h-[calc(100vh-205px)] max-w-full w-auto h-auto" : "w-full"
                        } ${
                          pointerMode === "drag"
                            ? "cursor-grab active:cursor-grabbing"
                            : pointerMode === "hover"
                              ? "cursor-default"
                              : "cursor-crosshair"
                        }`}
                      />

                    {/* Optional Set-of-Mark [ref] overlay boxes */}
                    {showRefs && snap.elements.length > 0 && (
                      <div className="pointer-events-none absolute inset-0">
                        {snap.elements.map((el) => {
                          const left = Math.max(0, ((el.x - el.w / 2) / vpW) * 100);
                          const top = Math.max(0, ((el.y - el.h / 2) / vpH) * 100);
                          const width = Math.min(100 - left, Math.max(1.2, (el.w / vpW) * 100));
                          const height = Math.min(100 - top, Math.max(1.8, (el.h / vpH) * 100));
                          const active = hoveredRef === el.ref;
                          return (
                            <div
                              key={el.ref}
                              style={{
                                left: `${left}%`,
                                top: `${top}%`,
                                width: `${width}%`,
                                height: `${height}%`,
                              }}
                              className={`absolute rounded-[3px] border transition-colors ${
                                active
                                  ? "border-accent bg-accent/20"
                                  : "border-accent/45 bg-accent/5"
                              }`}
                            >
                              <button
                                type="button"
                                title={`[${el.ref}] ${el.text || el.tag} (${pointerMode})`}
                                onMouseEnter={() => setHoveredRef(el.ref)}
                                onMouseLeave={() => setHoveredRef(null)}
                                onClick={(e) => handleRefOverlayAction(el.ref, e)}
                                className={`pointer-events-auto absolute rounded-[3px] px-1 py-0 font-mono text-[9px] font-semibold leading-[13px] shadow-sm transition-transform hover:scale-110 ${
                                  top < 2.2 ? "left-[2px] top-[2px]" : "-left-[1px] -top-[14px]"
                                } ${
                                  active
                                    ? "bg-accent text-accent-ink"
                                    : "bg-bg/90 text-accent ring-1 ring-accent/60"
                                }`}
                              >
                                {el.ref}
                              </button>
                            </div>
                          );
                        })}
                      </div>
                    )}

                    {/* Live SVG drag preview line */}
                    {dragState && (
                      <svg
                        viewBox={`0 0 ${vpW} ${vpH}`}
                        className="pointer-events-none absolute inset-0 h-full w-full"
                      >
                        <line
                          x1={dragState.sx}
                          y1={dragState.sy}
                          x2={dragState.cx}
                          y2={dragState.cy}
                          stroke="var(--wk-accent)"
                          strokeWidth={3}
                          strokeDasharray="8 6"
                        />
                        <circle cx={dragState.sx} cy={dragState.sy} r={7} fill="var(--wk-accent)" />
                        <circle
                          cx={dragState.cx}
                          cy={dragState.cy}
                          r={9}
                          fill="none"
                          stroke="var(--wk-accent)"
                          strokeWidth={3}
                        />
                      </svg>
                    )}

                    {/* Visual headless CDP cursor pointer + ripple */}
                    {showCursor && (
                      <div
                        style={{ left: `${cursorPctX}%`, top: `${cursorPctY}%` }}
                        className="pointer-events-none absolute z-10 transition-[left,top] duration-200 ease-out"
                      >
                        <span
                          key={snap.cursor_seq ?? 0}
                          className="absolute -left-3 -top-3 h-6 w-6 animate-ping rounded-full border-2 border-accent/70 [animation-iteration-count:1]"
                        />
                        <svg
                          width="22"
                          height="22"
                          viewBox="0 0 24 24"
                          className="relative -left-[2px] -top-[2px] drop-shadow-[0_2px_4px_rgba(0,0,0,0.65)]"
                          aria-hidden="true"
                        >
                          <path
                            d="M4 3L19 11L12.5 13L10 20L4 3Z"
                            fill="#A5BAFF"
                            stroke="#101114"
                            strokeWidth="2"
                            strokeLinejoin="round"
                          />
                        </svg>
                        {snap.last_action && (
                          <span
                            className={`absolute whitespace-nowrap rounded bg-bg/90 px-1.5 py-0.5 font-mono text-[9.5px] text-accent ring-1 ring-accent/50 ${
                              cursorPctX > 80 ? "right-2" : "left-4"
                            } ${cursorPctY > 88 ? "-top-6" : "top-4"}`}
                          >
                            {snap.last_action} ({cursorX},{cursorY})
                          </span>
                        )}
                      </div>
                    )}
                    </div>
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

                {/* On-screen key & horizontal scroll bar */}
                {isRunning && (
                  <div className="flex flex-wrap items-center justify-between gap-1.5 rounded-control border border-border/70 bg-bg/50 p-1.5">
                    <div className="flex flex-wrap items-center gap-1" role="group" aria-label="On-screen keys">
                      {QUICK_KEYS.map((k) => (
                        <Button
                          key={k.key}
                          size="sm"
                          variant="ghost"
                          className="h-6 px-2 font-mono text-[10.5px]"
                          disabled={busy}
                          onClick={() => void handleAction({ action: "key", key: k.key })}
                        >
                          {k.label}
                        </Button>
                      ))}
                    </div>
                    <div className="flex items-center gap-1">
                      <Button
                        size="sm"
                        variant="ghost"
                        className="h-6 px-1.5 text-[10.5px]"
                        disabled={busy}
                        onClick={() => void handleAction({ action: "scroll", direction: "left" })}
                      >
                        ← Scroll
                      </Button>
                      <Button
                        size="sm"
                        variant="ghost"
                        className="h-6 px-1.5 text-[10.5px]"
                        disabled={busy}
                        onClick={() => void handleAction({ action: "scroll", direction: "right" })}
                      >
                        Scroll →
                      </Button>
                    </div>
                  </div>
                )}
              </CardContent>
            </Card>

            {/* Interactive DOM Elements + Action Log */}
            <div
              className={
                isFullscreen
                  ? showFsElements
                    ? "flex min-h-0 flex-col gap-3 overflow-y-auto"
                    : "hidden"
                  : "flex min-w-0 flex-col gap-4"
              }
            >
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
                          onMouseEnter={() => setHoveredRef(el.ref)}
                          onMouseLeave={() => setHoveredRef(null)}
                          className={`space-y-1.5 rounded-control border p-2 text-xs transition-colors ${
                            hoveredRef === el.ref
                              ? "border-accent bg-accent/10"
                              : "border-border/70 bg-bg/60"
                          }`}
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
                            <div className="flex shrink-0 items-center gap-1">
                              <Button
                                size="sm"
                                variant="ghost"
                                className="h-6 px-1.5 text-[10.5px]"
                                disabled={busy}
                                title="Move cursor to element"
                                onClick={() => void handleAction({ action: "hover", ref: el.ref })}
                              >
                                <MousePointer2 className="h-3 w-3" />
                              </Button>
                              <Button
                                size="sm"
                                variant="ghost"
                                className="h-6 px-2 text-[10.5px]"
                                disabled={busy}
                                onClick={() => void handleAction({ action: "click", ref: el.ref })}
                              >
                                <MousePointerClick className="h-3 w-3" /> Click
                              </Button>
                            </div>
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
                      aria-pressed={activeLocalUrl === preset} variant={activeLocalUrl === preset ? "secondary" : "ghost"}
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
