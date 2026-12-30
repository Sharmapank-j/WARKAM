import { useEffect, useRef, useState } from "react";
import {
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  Camera,
  Crosshair,
  Globe,
  Loader2,
  Maximize2,
  Mic,
  Minimize2,
  MousePointer2,
  MousePointerClick,
  RefreshCw,
  Send,
  ShieldAlert,
  Square,
  Type,
  X,
} from "lucide-react";
import { warkamApi, type BrowserSnapshot } from "@/lib/api";
import { isSttSupported } from "@/lib/voice";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

interface BrowserSidePanelProps {
  syncTick: number;
  fullscreenSignal?: { seq: number; enabled: boolean } | null;
  lastReply?: string;
  onCommand?: (text: string) => void;
  onClose: () => void;
  onSnapshot?: (snap: BrowserSnapshot) => void;
}

type PointerMode = "click" | "hover" | "double_click" | "right_click";

const QUICK_KEYS = [
  { label: "Enter", key: "Enter" },
  { label: "Tab", key: "Tab" },
  { label: "Esc", key: "Escape" },
  { label: "Space", key: "Space" },
  { label: "K", key: "k" },
  { label: "M", key: "m" },
  { label: "F", key: "f" },
  { label: "↑", key: "ArrowUp" },
  { label: "↓", key: "ArrowDown" },
];

export function BrowserSidePanel({
  syncTick,
  fullscreenSignal,
  lastReply,
  onCommand,
  onClose,
  onSnapshot,
}: BrowserSidePanelProps) {
  const { voiceSettings, updateVoiceSettings } = useWarkamStore();
  const [snap, setSnap] = useState<BrowserSnapshot | null>(null);
  const [urlInput, setUrlInput] = useState("https://www.youtube.com");
  const [cmdDraft, setCmdDraft] = useState("");
  const [listening, setListening] = useState(false);
  const [showVoiceConsent, setShowVoiceConsent] = useState(false);
  const recRef = useRef<{ abort: () => void } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pointerMode, setPointerMode] = useState<PointerMode>("click");
  const [showRefs, setShowRefs] = useState(true);
  const [showCursor, setShowCursor] = useState(true);
  const [showElements, setShowElements] = useState(false);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [hoveredRef, setHoveredRef] = useState<number | null>(null);
  const [typeDrafts, setTypeDrafts] = useState<Record<number, string>>({});
  const imgRef = useRef<HTMLImageElement | null>(null);

  const applySnap = (next: BrowserSnapshot) => {
    setSnap(next);
    if (next.url && next.url !== "about:blank") setUrlInput(next.url);
    onSnapshot?.(next);
  };

  const refresh = async () => {
    try {
      const res = await warkamApi.browserState();
      applySnap(res.state);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to inspect browser state");
    }
  };

  useEffect(() => {
    void refresh();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [syncTick]);

  useEffect(() => {
    if (fullscreenSignal) setIsFullscreen(fullscreenSignal.enabled);
  }, [fullscreenSignal]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && isFullscreen) setIsFullscreen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [isFullscreen]);

  useEffect(() => () => recRef.current?.abort(), []);

  const submitFullscreenCommand = (override?: string) => {
    const cmd = (override ?? cmdDraft).trim();
    if (!cmd || !onCommand) return;
    setCmdDraft("");
    onCommand(cmd);
  };

  const toggleFullscreenVoice = (skipConsentCheck = false) => {
    if (!isSttSupported() || !voiceSettings.enabled || !onCommand) return;
    if (!skipConsentCheck && !voiceSettings.consentGranted) {
      setShowVoiceConsent(true);
      return;
    }
    setShowVoiceConsent(false);
    if (recRef.current) {
      recRef.current.abort();
      recRef.current = null;
      setListening(false);
      return;
    }
    const ctor =
      (window as unknown as Record<string, unknown>).SpeechRecognition ??
      (window as unknown as Record<string, unknown>).webkitSpeechRecognition;
    if (typeof ctor !== "function") return;
    const rec = new (ctor as new () => {
      lang: string;
      continuous: boolean;
      interimResults: boolean;
      onresult: ((ev: {
        resultIndex: number;
        results: ArrayLike<{ 0: { transcript: string } }>;
      }) => void) | null;
      onerror: ((ev: { error?: string }) => void) | null;
      onend: (() => void) | null;
      start: () => void;
      abort: () => void;
    })();
    rec.lang = voiceSettings.language || "en-US";
    rec.continuous = false;
    rec.interimResults = false;
    setError(null);
    setListening(true);
    rec.onresult = (ev) => {
      const idx = ev.resultIndex ?? ev.results.length - 1;
      const text = (ev.results?.[idx]?.[0]?.transcript ?? "").trim();
      if (!text) return;
      if (voiceSettings.autoSend) {
        submitFullscreenCommand(text);
      } else {
        setCmdDraft((prev) => (prev ? `${prev} ${text}` : text));
      }
    };
    const done = () => {
      if (recRef.current === rec) {
        recRef.current = null;
        setListening(false);
      }
    };
    rec.onerror = (ev) => {
      if (ev?.error && ev.error !== "no-speech" && ev.error !== "aborted") {
        setError(`Fullscreen voice error: ${ev.error}`);
      }
      done();
    };
    rec.onend = done;
    recRef.current = rec;
    try {
      rec.start();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not start fullscreen microphone.");
      done();
    }
  };

  const handleNavigate = async (target?: string) => {
    const url = (target ?? urlInput).trim();
    if (!url) return;
    setBusy(true);
    setError(null);
    try {
      const next = await warkamApi.browserNavigate(url);
      applySnap(next);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Navigation failed");
    } finally {
      setBusy(false);
    }
  };

  const handleAction = async (payload: Parameters<typeof warkamApi.browserAction>[0]) => {
    setBusy(true);
    setError(null);
    try {
      const res = await warkamApi.browserAction(payload);
      applySnap(res.state);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Action failed");
    } finally {
      setBusy(false);
    }
  };

  const handleStop = async () => {
    setBusy(true);
    try {
      await warkamApi.browserStop();
      setSnap((prev) =>
        prev
          ? { ...prev, running: false, screenshot_png_base64: null, elements: [], title: "" }
          : null
      );
    } finally {
      setBusy(false);
    }
  };

  const toPoint = (e: React.MouseEvent<HTMLImageElement>) => {
    const img = imgRef.current;
    if (!img || !snap) return null;
    const rect = img.getBoundingClientRect();
    if (!rect.width || !rect.height) return null;
    return {
      x: Math.max(
        0,
        Math.min(
          snap.viewport_width - 1,
          Math.round(((e.clientX - rect.left) / rect.width) * snap.viewport_width)
        )
      ),
      y: Math.max(
        0,
        Math.min(
          snap.viewport_height - 1,
          Math.round(((e.clientY - rect.top) / rect.height) * snap.viewport_height)
        )
      ),
    };
  };

  const isRunning = Boolean(snap?.running);
  const vpW = snap?.viewport_width || 1280;
  const vpH = snap?.viewport_height || 720;
  const cursorX = Math.max(0, Math.min(vpW - 1, Math.round(snap?.cursor_x ?? vpW / 2)));
  const cursorY = Math.max(0, Math.min(vpH - 1, Math.round(snap?.cursor_y ?? vpH / 2)));

  return (
    <div
      className={
        isFullscreen
          ? "fixed inset-0 z-50 flex flex-col gap-2 bg-bg p-2.5 sm:p-3"
          : "flex h-full min-h-0 flex-col border-l border-border bg-surface"
      }
    >
      {/* Header */}
      <div className="flex shrink-0 items-center justify-between gap-2 border-b border-border/70 px-3 py-2">
        <div className="flex min-w-0 items-center gap-2">
          <Globe className="h-3.5 w-3.5 shrink-0 text-accent" />
          <span className="truncate text-xs font-semibold text-text">
            {snap?.title || "Built-in Browser"}
          </span>
          <Badge variant={isRunning ? "verified" : "outline"} className="shrink-0 text-[10px]">
            {isRunning ? "Live" : "Stopped"}
          </Badge>
        </div>
        <div className="flex shrink-0 items-center gap-1">
          {busy && <Loader2 className="h-3.5 w-3.5 animate-spin text-accent" />}
          {isRunning && (
            <Button
              size="icon"
              variant="ghost"
              aria-label="Refresh frame"
              title="Capture fresh screenshot without reloading"
              className="h-6 w-6"
              disabled={busy}
              onClick={() => void handleAction({ action: "screenshot" })}
            >
              <Camera className="h-3.5 w-3.5" />
            </Button>
          )}
          <Button
            size="sm"
            variant="ghost"
            className="h-6 px-1.5 text-[10.5px]"
            title={isFullscreen ? "Exit Fullscreen" : "Expand Fullscreen"}
            onClick={() => setIsFullscreen((v) => !v)}
          >
            {isFullscreen ? (
              <>
                <Minimize2 className="h-3.5 w-3.5" /> Exit
              </>
            ) : (
              <Maximize2 className="h-3.5 w-3.5" />
            )}
          </Button>
          {isRunning && (
            <Button
              size="sm"
              variant="danger"
              className="h-6 px-2 text-[10.5px]"
              disabled={busy}
              onClick={() => void handleStop()}
            >
              <Square className="h-2.5 w-2.5" /> Stop
            </Button>
          )}
          {!isFullscreen && (
            <Button
              size="icon"
              variant="ghost"
              aria-label="Close browser panel"
              className="h-6 w-6"
              onClick={onClose}
            >
              <X className="h-3.5 w-3.5" />
            </Button>
          )}
        </div>
      </div>

      {/* Navigation & pointer controls */}
      <div className="shrink-0 space-y-1.5 border-b border-border/60 px-3 py-2">
        <div className="flex items-center gap-1">
          <Button
            size="icon"
            variant="secondary"
            className="h-7 w-7"
            disabled={!isRunning || busy}
            aria-label="Back"
            onClick={() => void handleAction({ action: "back" })}
          >
            <ArrowLeft className="h-3 w-3" />
          </Button>
          <Button
            size="icon"
            variant="secondary"
            className="h-7 w-7"
            disabled={!isRunning || busy}
            aria-label="Forward"
            onClick={() => void handleAction({ action: "forward" })}
          >
            <ArrowRight className="h-3 w-3" />
          </Button>
          <Button
            size="icon"
            variant="secondary"
            className="h-7 w-7"
            disabled={!isRunning || busy}
            aria-label="Reload"
            onClick={() => void handleAction({ action: "reload" })}
          >
            <RefreshCw className="h-3 w-3" />
          </Button>
          <Input
            value={urlInput}
            onChange={(e) => setUrlInput(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && void handleNavigate()}
            placeholder="https://www.youtube.com"
            className="h-7 min-w-0 flex-1 font-mono text-[11px]"
          />
          <Button
            size="sm"
            className="h-7 px-2 text-[11px]"
            disabled={busy}
            onClick={() => void handleNavigate()}
          >
            Go
          </Button>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-1">
          <div className="flex items-center gap-1">
            {(["click", "hover", "double_click", "right_click"] as PointerMode[]).map((m) => (
              <Button
                key={m}
                size="sm"
                variant={pointerMode === m ? "default" : "secondary"}
                className="h-6 px-1.5 text-[10px]"
                disabled={!isRunning}
                onClick={() => setPointerMode(m)}
              >
                {m === "double_click" ? "2×" : m === "right_click" ? "Right" : m[0].toUpperCase() + m.slice(1)}
              </Button>
            ))}
          </div>
          <div className="flex items-center gap-1">
            <Button
              size="sm"
              variant={showRefs ? "secondary" : "ghost"}
              className="h-6 px-1.5 text-[10px]"
              onClick={() => setShowRefs((v) => !v)}
            >
              <Crosshair className="h-2.5 w-2.5" /> Refs
            </Button>
            <Button
              size="sm"
              variant={showCursor ? "secondary" : "ghost"}
              className="h-6 px-1.5 text-[10px]"
              onClick={() => setShowCursor((v) => !v)}
            >
              <MousePointer2 className="h-2.5 w-2.5" /> Cursor
            </Button>
            <Button
              size="sm"
              variant={showElements ? "secondary" : "ghost"}
              className="h-6 px-1.5 text-[10px]"
              onClick={() => setShowElements((v) => !v)}
            >
              Refs ({snap?.elements.length ?? 0})
            </Button>
          </div>
        </div>
      </div>

      {error && (
        <div className="mx-3 mt-2 flex items-start gap-1.5 rounded-control border border-danger/40 bg-danger/10 p-2 text-[11px] text-danger">
          <ShieldAlert className="mt-0.5 h-3.5 w-3.5 shrink-0" />
          <span>{error}</span>
        </div>
      )}

      {snap?.captcha_detected && (
        <div className="mx-3 mt-2 flex items-start gap-1.5 rounded-control border border-warn/40 bg-warn/10 p-2 text-[11px] text-warn">
          <ShieldAlert className="mt-0.5 h-3.5 w-3.5 shrink-0" />
          <span>{snap.captcha_reason}</span>
        </div>
      )}

      {/* Viewport */}
      <div className="flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto p-3">
        {snap?.screenshot_png_base64 ? (
          <div className="flex min-h-0 flex-1 items-center justify-center rounded-control border border-border/60 bg-black/40 p-1">
            <div
              className="relative inline-block max-h-full max-w-full"
              onContextMenu={(e) => {
                if (pointerMode !== "right_click" || !isRunning || busy) return;
                e.preventDefault();
                const img = imgRef.current;
                if (!img) return;
                const rect = img.getBoundingClientRect();
                const x = Math.max(0, Math.min(vpW - 1, Math.round(((e.clientX - rect.left) / rect.width) * vpW)));
                const y = Math.max(0, Math.min(vpH - 1, Math.round(((e.clientY - rect.top) / rect.height) * vpH)));
                void handleAction({ action: "right_click", x, y });
              }}
            >
              <img
                ref={imgRef}
                src={`data:image/png;base64,${snap.screenshot_png_base64}`}
                alt="Built-in browser live view"
                draggable={false}
                onClick={(e) => {
                  if (!isRunning || busy || pointerMode === "right_click") return;
                  const pt = toPoint(e);
                  if (pt) void handleAction({ action: pointerMode, x: pt.x, y: pt.y });
                }}
                className={`block select-none rounded-control ${
                  isFullscreen ? "max-h-[calc(100vh-255px)] max-w-full h-auto w-auto" : "w-full"
                } ${pointerMode === "hover" ? "cursor-default" : "cursor-crosshair"}`}
              />

              {showRefs &&
                snap.elements.map((el) => {
                  const left = Math.max(0, ((el.x - el.w / 2) / vpW) * 100);
                  const top = Math.max(0, ((el.y - el.h / 2) / vpH) * 100);
                  const width = Math.min(100 - left, Math.max(1.2, (el.w / vpW) * 100));
                  const height = Math.min(100 - top, Math.max(1.8, (el.h / vpH) * 100));
                  const active = hoveredRef === el.ref;
                  return (
                    <div
                      key={el.ref}
                      style={{ left: `${left}%`, top: `${top}%`, width: `${width}%`, height: `${height}%` }}
                      className={`pointer-events-none absolute rounded-[2px] border ${
                        active ? "border-accent bg-accent/20" : "border-accent/45 bg-accent/5"
                      }`}
                    >
                      <button
                        type="button"
                        onMouseEnter={() => setHoveredRef(el.ref)}
                        onMouseLeave={() => setHoveredRef(null)}
                        onClick={(e) => {
                          e.stopPropagation();
                          if (!busy) void handleAction({ action: pointerMode, ref: el.ref });
                        }}
                        className={`pointer-events-auto absolute rounded-[2px] px-1 font-mono text-[8.5px] font-semibold leading-[12px] ${
                          top < 2.2 ? "left-[1px] top-[1px]" : "-left-[1px] -top-[12px]"
                        } ${active ? "bg-accent text-accent-ink" : "bg-bg/90 text-accent ring-1 ring-accent/60"}`}
                      >
                        {el.ref}
                      </button>
                    </div>
                  );
                })}

              {showCursor && (
                <div
                  style={{ left: `${(cursorX / vpW) * 100}%`, top: `${(cursorY / vpH) * 100}%` }}
                  className="pointer-events-none absolute z-10 transition-[left,top] duration-200 ease-out"
                >
                  <span
                    key={snap.cursor_seq ?? 0}
                    className="absolute -left-2.5 -top-2.5 h-5 w-5 animate-ping rounded-full border-2 border-accent/70 [animation-iteration-count:1]"
                  />
                  <svg
                    width="18"
                    height="18"
                    viewBox="0 0 24 24"
                    className="relative -left-[2px] -top-[2px] drop-shadow-[0_2px_4px_rgba(0,0,0,0.65)]"
                  >
                    <path
                      d="M4 3L19 11L12.5 13L10 20L4 3Z"
                      fill="#A5BAFF"
                      stroke="#101114"
                      strokeWidth="2"
                      strokeLinejoin="round"
                    />
                  </svg>
                </div>
              )}
            </div>
          </div>
        ) : (
          <div className="flex flex-1 flex-col items-center justify-center gap-2 rounded-control border border-dashed border-border bg-bg/40 p-4 text-center text-xs text-muted">
            <Globe className="h-7 w-7 opacity-40" />
            <p>Ask Chat to open a site (e.g. &ldquo;open youtube&rdquo;) or click Go above.</p>
          </div>
        )}

        {/* Quick scroll + on-screen keys */}
        <div className="flex shrink-0 flex-wrap items-center justify-between gap-1 rounded-control border border-border/70 bg-bg/60 p-1.5 text-[10px]">
          <div className="flex flex-wrap items-center gap-1">
            {QUICK_KEYS.map((k) => (
              <Button
                key={k.key}
                size="sm"
                variant="ghost"
                className="h-6 px-1.5 font-mono text-[10px]"
                disabled={!isRunning || busy}
                onClick={() => void handleAction({ action: "key", key: k.key })}
              >
                {k.label}
              </Button>
            ))}
          </div>
          <div className="flex items-center gap-1">
            <Button
              size="sm"
              variant="secondary"
              className="h-6 px-1.5 text-[10px]"
              disabled={!isRunning || busy}
              onClick={() => void handleAction({ action: "scroll", direction: "up" })}
            >
              <ArrowUp className="h-2.5 w-2.5" />
            </Button>
            <Button
              size="sm"
              variant="secondary"
              className="h-6 px-1.5 text-[10px]"
              disabled={!isRunning || busy}
              onClick={() => void handleAction({ action: "scroll", direction: "down" })}
            >
              <ArrowDown className="h-2.5 w-2.5" />
            </Button>
            <span className="ml-1 font-mono text-[9.5px] text-muted">
              ({cursorX},{cursorY}) · {snap?.scroll_y ?? 0}/{snap?.scroll_height ?? 0}
            </span>
          </div>
        </div>

        {/* Compact Chat & Voice command bar while in Fullscreen */}
        {isFullscreen && onCommand && (
          <div className="shrink-0 space-y-1.5">
            {showVoiceConsent && (
              <div
                role="dialog"
                aria-label="Enable fullscreen voice dictation"
                className="flex flex-wrap items-center justify-between gap-2 rounded-control border border-accent/40 bg-accent/10 px-3 py-2 text-[11px] text-text"
              >
                <span>
                  Allow free browser Web Speech dictation ({voiceSettings.language})? Audio may be
                  processed by your browser/OS speech service.
                </span>
                <div className="flex shrink-0 items-center gap-1.5">
                  <Button
                    size="sm"
                    className="h-6 px-2.5 text-[11px]"
                    onClick={() => {
                      updateVoiceSettings({ consentGranted: true });
                      toggleFullscreenVoice(true);
                    }}
                  >
                    Allow &amp; Listen
                  </Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    className="h-6 px-2 text-[11px]"
                    onClick={() => setShowVoiceConsent(false)}
                  >
                    Cancel
                  </Button>
                </div>
              </div>
            )}
            <div className="flex flex-wrap items-center gap-1.5 rounded-control border border-accent/40 bg-surface/95 p-2 shadow-sm">
              {isSttSupported() && voiceSettings.enabled && (
                <Button
                  size="icon"
                  variant={listening ? "default" : "secondary"}
                  className="h-8 w-8 shrink-0"
                  aria-label="Voice command in fullscreen"
                  aria-pressed={listening}
                  title={`Voice command (${voiceSettings.language})`}
                  onClick={() => toggleFullscreenVoice()}
                >
                  <Mic className={`h-3.5 w-3.5 ${listening ? "animate-pulse" : ""}`} />
                </Button>
              )}
            {listening && (
              <Badge variant="accent" className="shrink-0 text-[10px]">
                Listening…
              </Badge>
            )}
            <Input
              value={cmdDraft}
              onChange={(e) => setCmdDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  submitFullscreenCommand();
                }
              }}
              placeholder="Command WARKAM in fullscreen (e.g. scroll down, press f, mute, click Skip, read this page, exit fullscreen)…"
              aria-label="Fullscreen chat command"
              className="h-8 min-w-[180px] flex-1 text-xs"
            />
            <Button
              size="sm"
              className="h-8 px-3 text-xs"
              disabled={!cmdDraft.trim()}
              onClick={() => submitFullscreenCommand()}
            >
              <Send className="h-3.5 w-3.5" /> Send
            </Button>
            {lastReply && (
              <span className="hidden max-w-[320px] truncate text-[11px] text-muted xl:inline">
                {lastReply.replace(/\*\*/g, "").slice(0, 90)}
              </span>
            )}
            </div>
          </div>
        )}

        {/* Collapsible interactive refs */}
        {showElements && snap && (
          <div className="max-h-56 shrink-0 space-y-1.5 overflow-y-auto rounded-control border border-border/70 bg-bg/60 p-2 text-[11px]">
            {snap.elements.length === 0 ? (
              <p className="text-muted">No interactive elements detected.</p>
            ) : (
              snap.elements.map((el) => {
                const isInput = el.tag === "input" || el.tag === "textarea";
                return (
                  <div
                    key={el.ref}
                    onMouseEnter={() => setHoveredRef(el.ref)}
                    onMouseLeave={() => setHoveredRef(null)}
                    className={`space-y-1 rounded border p-1.5 ${
                      hoveredRef === el.ref ? "border-accent bg-accent/10" : "border-border/50"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-1">
                      <span className="min-w-0 truncate">
                        <span className="font-mono text-[10px] text-accent">[{el.ref}]</span>{" "}
                        {el.text || el.placeholder || el.href || el.tag}
                      </span>
                      <div className="flex shrink-0 gap-0.5">
                        <Button
                          size="sm"
                          variant="ghost"
                          className="h-5 px-1"
                          disabled={busy}
                          onClick={() => void handleAction({ action: "hover", ref: el.ref })}
                        >
                          <MousePointer2 className="h-2.5 w-2.5" />
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          className="h-5 px-1 text-[10px]"
                          disabled={busy}
                          onClick={() => void handleAction({ action: "click", ref: el.ref })}
                        >
                          <MousePointerClick className="h-2.5 w-2.5" />
                        </Button>
                      </div>
                    </div>
                    {isInput && (
                      <div className="flex gap-1">
                        <Input
                          value={typeDrafts[el.ref] ?? ""}
                          onChange={(e) =>
                            setTypeDrafts((prev) => ({ ...prev, [el.ref]: e.target.value }))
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
                          placeholder="Type & Enter…"
                          className="h-6 flex-1 text-[10.5px]"
                        />
                        <Button
                          size="sm"
                          variant="secondary"
                          className="h-6 px-1.5 text-[10px]"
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
                          <Type className="h-2.5 w-2.5" />
                        </Button>
                      </div>
                    )}
                  </div>
                );
              })
            )}
          </div>
        )}
      </div>
    </div>
  );
}
