import { useEffect, useRef, useState } from "react";
import {
  ArrowUp, Square,
  Camera,
  Clock,
  Globe,
  Loader2,
  Mic,
  MonitorUp,
  Paperclip,
  SlidersHorizontal,
  Smartphone,
  X,
} from "lucide-react";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { NativeSelect } from "@/components/ui/input";
import { Slider } from "@/components/ui/controls";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type {
  IntelligenceDepth,
  OutputFormat,
  ProviderDescriptor,
} from "@/types/contracts";

const DEPTH_LEVELS: IntelligenceDepth[] = ["instant", "quick", "adaptive", "deep", "maximum"];

export function UniversalComposer({
  providers,
  busy, onStop,
  offline,
  onSubmit,
}: {
  providers: ProviderDescriptor[];
  busy: boolean; onStop?: () => void;
  offline: boolean;
  onSubmit: (text: string) => void;
}) {
  const {
    intelligenceDepth,
    setIntelligenceDepth,
    preferredProvider,
    setPreferredProvider,
    outputFormat,
    callLimit,
    setCallLimit,
    setOutputFormat,
    webResearchRequested,
    setWebResearchRequested,
    deviceActionPreview,
    setDeviceActionPreview,
    attachments,
    addAttachment, activeSessionId,
    removeAttachment,
    setActiveView,
  } = useWarkamStore();

  const [text, setText] = useState("");
  const [showControls, setShowControls] = useState(false);
  const [draggingFile, setDraggingFile] = useState(false);
  const [voiceListening, setVoiceListening] = useState(false);
  const [mediaDialog, setMediaDialog] = useState<"camera" | "screen" | null>(null);
  const [mediaError, setMediaError] = useState<string | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const fileRef = useRef<HTMLInputElement | null>(null);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);

  const depthIdx = Math.max(0, DEPTH_LEVELS.indexOf(intelligenceDepth));
  const speechSupported =
    typeof window !== "undefined" &&
    ("SpeechRecognition" in window || "webkitSpeechRecognition" in window);

  const captureEpoch = useRef(0);
  const recognition = useRef<{abort: () => void} | null>(null);
  const stopMedia = () => {
    captureEpoch.current++;
    if (streamRef.current) {
      streamRef.current.getTracks().forEach((t) => t.stop());
      streamRef.current = null;
    }
    if (videoRef.current) videoRef.current.srcObject = null;
  };

  useEffect(() => () => {
    stopMedia();
    recognition.current?.abort();
  }, []);

  useEffect(() => {
    const el = textareaRef.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(180, Math.max(48, el.scrollHeight))}px`;
  }, [text]);

  const openMediaCapture = async (kind: "camera" | "screen") => {
    stopMedia();
    const epoch = captureEpoch.current;
    setMediaError(null);
    setMediaDialog(kind);
    try {
      const stream =
        kind === "camera"
          ? await navigator.mediaDevices.getUserMedia({ video: true, audio: false })
          : await navigator.mediaDevices.getDisplayMedia({ video: true });
      if (epoch !== captureEpoch.current) {
        stream.getTracks().forEach(track => track.stop());
        return;
      }
      streamRef.current = stream;
      if (videoRef.current) {
        videoRef.current.srcObject = stream;
        await videoRef.current.play().catch(() => {});
      }
    } catch (err) {
      setMediaError(err instanceof Error ? err.message : "Media permission denied or unavailable");
    }
  };

  const handleVoice = () => {
    if (!speechSupported) return;
    if (recognition.current) {
      recognition.current.abort();
      return;
    }
    if (!window.confirm("Your browser may send audio to an external speech service. Allow dictation for this message?")) return;
    const ctor = (window as unknown as Record<string, unknown>).SpeechRecognition ??
      (window as unknown as Record<string, unknown>).webkitSpeechRecognition;
    if (typeof ctor !== "function") return;
    const rec = new (ctor as new () => {
      lang: string;
      onresult: ((ev: { results: ArrayLike<ArrayLike<{ transcript: string }>> }) => void) | null;
      onerror: (() => void) | null;
      onend: (() => void) | null;
      start: () => void;
      abort: () => void;
    })();
    rec.lang = "en-US";
    setVoiceListening(true);
    rec.onresult = (ev) => {
      const transcript = ev.results?.[0]?.[0]?.transcript ?? "";
      setText((prev) => (prev ? `${prev} ${transcript}` : transcript));
      setVoiceListening(false);
    };
    const finish = () => {
      if (recognition.current === rec) {
        recognition.current = null;
        setVoiceListening(false);
      }
    };
    rec.onerror = finish;
    rec.onend = finish;
    recognition.current = rec;
    try { rec.start(); } catch { finish(); }
  };

  const handleFile = (file: File) => {
    const isText =
      file.type.startsWith("text/") ||
      /\.(txt|md|json|rs|py|ts|tsx|js|jsx|css|html|toml|yaml|yml|csv|log)$/i.test(file.name);
    if (isText && file.size <= 64 * 1024) {
      const reader = new FileReader();
      reader.onload = () => {
        if (activeSessionId !== useWarkamStore.getState().activeSessionId) return;
        addAttachment({
          id: `att_${Date.now()}_${file.name}`,
          name: file.name,
          size: file.size,
          kind: "text",
          textContent: String(reader.result ?? "").slice(0, 6000),
        });
      };
      reader.readAsText(file);
    } else {
      addAttachment({
        id: `att_${Date.now()}_${file.name}`,
        name: file.name,
        size: file.size,
        kind: file.type || "binary",
      });
    }
  };

  const send = () => {
    const trimmed = text.trim();
    if ((!trimmed && attachments.length === 0) || busy || offline) return;
    onSubmit(trimmed);
    setText("");
  };

  return (
    <div className="w-full space-y-2">
      {/* Attachments & active tags */}
      {(attachments.length > 0 || webResearchRequested || deviceActionPreview) && (
        <div className="flex flex-wrap items-center gap-1.5 px-1">
          {attachments.map((att) => (
            <Badge key={att.id} variant="accent" className="gap-1.5 pr-1">
              <Paperclip className="h-3 w-3" />
              {att.name} ({Math.max(1, Math.round(att.size / 1024))} KB)
              <button
                type="button"
                aria-label={`Remove ${att.name}`}
                onClick={() => removeAttachment(att.id)}
                className="rounded-full p-0.5 hover:bg-bg/50"
              >
                <X className="h-2.5 w-2.5" />
              </button>
            </Badge>
          ))}
          {webResearchRequested && (
            <Badge variant="warn">Web research requested (blocked in offline mode)</Badge>
          )}
          {deviceActionPreview && (
            <Badge variant="outline">Device action preview enabled</Badge>
          )}
        </div>
      )}

      {/* Main Composer Card */}
      <div
        onDragOver={(e) => {
          e.preventDefault();
          if (!draggingFile) setDraggingFile(true);
        }}
        onDragLeave={() => setDraggingFile(false)}
        onDrop={(e) => {
          e.preventDefault();
          setDraggingFile(false);
          Array.from(e.dataTransfer.files).forEach(handleFile);
        }}
        className={`wk-composer rounded-[24px] border bg-surface px-3.5 pb-3 pt-4 shadow-[var(--wk-shadow-composer)] transition-all duration-150 focus-within:border-accent/60 focus-within:ring-2 focus-within:ring-accent/15 ${
          draggingFile ? "border-accent ring-2 ring-accent/30" : "border-border/90"
        }`}
      >
        <textarea
          ref={textareaRef}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault();
              send();
            } else if (e.key === "Escape" && showControls) {
              setShowControls(false);
            }
          }}
          rows={1}
          placeholder="Ask anything…"
          aria-label="Objective composer"
          className="max-h-[180px] min-h-[54px] w-full resize-none bg-transparent px-1 py-0.5 text-[16px] leading-relaxed text-text placeholder:text-muted focus:outline-none"
        />

        {/* Progressive Advanced Routing & Intelligence Controls */}
        {showControls && (
          <div className="mb-2 mt-2 grid grid-cols-1 gap-3 rounded-xl border border-border/80 bg-bg/80 p-3 sm:grid-cols-3">
            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-[11px]">
                <span className="text-muted">Intelligence depth</span>
                <span className="font-mono font-medium capitalize text-accent">
                  {intelligenceDepth}
                </span>
              </div>
              <Slider
                min={0}
                max={4}
                step={1}
                value={[depthIdx]}
                onValueChange={([v]) => setIntelligenceDepth(DEPTH_LEVELS[v] ?? "adaptive")}
                aria-label="Intelligence depth"
              />
              <div className="flex justify-between font-mono text-[9px] text-muted/70">
                <span>Instant</span>
                <span>Adaptive</span>
                <span>Max</span>
              </div>
            </div>

            <div className="space-y-1">
              <label htmlFor="provider-route" className="text-[11px] text-muted">
                Inference routing
              </label>
              <NativeSelect
                id="provider-route"
                value={preferredProvider}
                onChange={(e) => setPreferredProvider(e.target.value)}
                className="h-8 w-full text-xs"
              >
                <option value="auto">Auto (adaptive routing)</option>
                {providers.map((p) => (
                  <option key={p.id} value={p.id} disabled={!p.available}>
                    {p.display_name} ({p.available ? "ready" : p.status})
                  </option>
                ))}
              </NativeSelect>
            </div>

            <div className="space-y-1">
              <label htmlFor="output-fmt" className="text-[11px] text-muted">
                Output format
              </label>
              <NativeSelect
                id="output-fmt"
                value={outputFormat}
                onChange={(e) => setOutputFormat(e.target.value as OutputFormat)}
                className="h-8 w-full text-xs"
              >
                <option value="auto">Auto</option>
                <option value="markdown">Markdown</option>
                <option value="structured_report">Structured Report</option>
                <option value="json">JSON</option>
                <option value="code">Code</option>
                <option value="summary">Concise Summary</option>
              </NativeSelect>
            </div>
            <div className="flex flex-wrap items-center gap-2 border-t border-border pt-2 sm:col-span-3">
              <label htmlFor="call-limit" className="text-xs font-medium">Model calls per task</label>
              <NativeSelect id="call-limit" className="h-9 w-auto text-xs" value={callLimit}
                onChange={e => setCallLimit(Number(e.target.value))}>
                <option value={0}>Runtime default</option>
                <option value={1}>1 · Answer only</option>
                <option value={2}>2 · Up to one review</option>
                <option value={3}>3 · Up to two reviews</option>
              </NativeSelect>
              <span className="text-[11px] text-muted">Reviews need an eligible local model in Deep or Maximum mode.</span>
            </div>
          </div>
        )}

        {/* Composer Action Toolbar */}
        <div className="mt-1 flex flex-wrap items-center justify-between gap-2 pt-1">
          <div className="flex flex-wrap items-center gap-0.5">
            <input
              ref={fileRef}
              type="file"
              hidden
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) handleFile(f);
                e.target.value = "";
              }}
            />
            <Button
              variant="ghost"
              size="icon"
              aria-label="Attach file"
              title="Attach file (text read locally; binary metadata only)"
              onClick={() => fileRef.current?.click()}
            >
              <Paperclip className="h-4 w-4" />
            </Button>
            <Button
              variant={voiceListening ? "default" : "ghost"}
              size="icon"
              disabled={!speechSupported}
              aria-label="Voice input"
              title={speechSupported ? "Voice input" : "Web Speech API unavailable in this browser"}
              onClick={handleVoice}
            >
              <Mic className="h-4 w-4" />
            </Button>
            {showControls && <>
            <Button
              variant="ghost"
              size="icon"
              aria-label="Camera preview"
              title="Local camera preview (multimodal inference requires vision model)"
              onClick={() => openMediaCapture("camera")}
            >
              <Camera className="h-4 w-4" />
            </Button>
            <Button
              variant="ghost"
              size="icon"
              aria-label="Screen share preview"
              title="Local screen share preview"
              onClick={() => openMediaCapture("screen")}
            >
              <MonitorUp className="h-4 w-4" />
            </Button>
            <Button
              variant={webResearchRequested ? "verified" : "ghost"}
              size="icon"
              aria-label="Toggle web research flag"
              title="Web research (local offline mode blocks external egress)"
              onClick={() => setWebResearchRequested(!webResearchRequested)}
            >
              <Globe className="h-4 w-4" />
            </Button>
            <Button
              variant={deviceActionPreview ? "verified" : "ghost"}
              size="icon"
              aria-label="Toggle device action preview"
              title="Device action preview"
              onClick={() => setDeviceActionPreview(!deviceActionPreview)}
            >
              <Smartphone className="h-4 w-4" />
            </Button>
            <Button
              variant="ghost"
              size="icon"
              aria-label="Schedule objective"
              title="Open Automation & scheduled objectives"
              onClick={() => setActiveView("automation")}
            >
              <Clock className="h-4 w-4" />
            </Button>
            </>}
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            {offline && (
              <span className="text-[11px] text-warn">Offline</span>
            )}
            {!showControls && (preferredProvider !== "auto" || outputFormat !== "auto") && (
              <span className="hidden rounded border border-border bg-bg px-1.5 py-0.5 font-mono text-[10px] text-muted sm:inline">
                {[
                  preferredProvider !== "auto" ? preferredProvider : null,
                  outputFormat !== "auto" ? outputFormat : null,
                ]
                  .filter(Boolean)
                  .join(" · ")}
              </span>
            )}
            <Button
              variant={showControls ? "secondary" : "ghost"}
              size="sm"
              aria-expanded={showControls}
              aria-label="More tools and response settings"
              className="h-10 rounded-full bg-elevated/60 px-3 text-xs"
              onClick={() => setShowControls(!showControls)}
            >
              <SlidersHorizontal className="h-3.5 w-3.5" />
              <span className="capitalize">{intelligenceDepth}{callLimit ? ` · ≤${callLimit}` : ""}</span>
            </Button>
            <button
              type="button"
              disabled={busy ? !onStop : offline || (!text.trim() && attachments.length === 0)}
              onClick={busy ? onStop : send}
              aria-label={busy ? "Stop task" : "Send objective"}
              title={busy ? "Stop this task" : "Send (Enter)"}
              className="flex h-10 w-10 items-center justify-center rounded-full bg-accent text-accent-ink shadow-sm transition-all duration-150 hover:brightness-110 active:scale-95 disabled:cursor-not-allowed disabled:bg-elevated disabled:text-muted disabled:opacity-60 disabled:shadow-none"
            >
              {busy && onStop ? <Square className="h-4 w-4 fill-current" /> : busy ? (
                <Loader2 className="h-4 w-4 animate-spin" />
              ) : (
                <ArrowUp className="h-4 w-4 stroke-[2.25]" />
              )}
            </button>
          </div>
        </div>
      </div>

      {/* Camera / Screen Preview Dialog (Honest Local-Only Preview) */}
      <Dialog
        open={mediaDialog !== null}
        onOpenChange={(open) => {
          if (!open) {
            stopMedia();
            setMediaDialog(null);
          }
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>
              {mediaDialog === "camera" ? "Camera Input Preview" : "Screen Share Preview"}
            </DialogTitle>
            <DialogDescription>
              Local browser stream preview only. No video frames are transmitted externally; multimodal model inference requires a connected vision adapter (interface-only in v0.1).
            </DialogDescription>
          </DialogHeader>
          {mediaError ? (
            <div className="rounded-control border border-warn/40 bg-warn/10 p-3 text-xs text-warn">
              {mediaError}
            </div>
          ) : (
            <video
              ref={videoRef}
              autoPlay
              muted
              playsInline
              className="aspect-video w-full rounded-control border border-border bg-black object-contain"
            />
          )}
          <div className="mt-3 flex justify-end">
            <Button
              variant="secondary"
              size="sm"
              onClick={() => {
                stopMedia();
                setMediaDialog(null);
              }}
            >
              Stop &amp; Close
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </div>
  );
}
