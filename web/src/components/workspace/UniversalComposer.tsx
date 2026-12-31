import { useStore } from "zustand";
import { AttachmentMenu, VideoFrames } from "./AttachmentMenu";
import { SkillPicker } from "./SkillPicker";
import { type Skill, warkamApi } from "@/lib/api";
import { useQuery } from "@tanstack/react-query";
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
  X,
} from "lucide-react";
import { isSttSupported } from "@/lib/voice";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { NativeSelect } from "@/components/ui/input";
import { Switch } from "@/components/ui/controls";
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
  offlineOnly,
  contextSummary,
  skills, onSkillsChange,
  onSubmit,
}: {
  providers: ProviderDescriptor[];
  busy: boolean; onStop?: () => void;
  offline: boolean;
  offlineOnly?: boolean;
  contextSummary?: string;
  skills?: Skill[];
  onSkillsChange: (skills: Skill[] | undefined) => void;
  onSubmit: (text: string) => void;
}) {
  const {
    intelligenceDepth,
    setIntelligenceDepth,
    peerFeedback, setPeerFeedback,
    theme, setTheme,
    preferredProvider,
    setPreferredProvider,
    outputFormat,
    callLimit,
    setCallLimit,
    setOutputFormat,
    webResearchRequested,
    setWebResearchRequested,
    searchProvider,
    setSearchProvider,
    deviceActionPreview,
    setDeviceActionPreview,
    draft, attachments,
    addAttachment, activeSessionId,
    removeAttachment,
    setActiveView,
    voiceSettings,
    updateVoiceSettings,
  } = useWarkamStore();

  const text = useStore(draft, s => s.text);
  const setText = (value: string) => draft.setState({text: value});
  const [showControls, setShowControls] = useState(false);
  const [draggingFile, setDraggingFile] = useState(false);
  const [voiceListening, setVoiceListening] = useState(false);
  const [voiceError, setVoiceError] = useState<string | null>(null);
  const [showVoiceConsent, setShowVoiceConsent] = useState(false);
  const [mediaDialog, setMediaDialog] = useState<"camera" | "screen" | null>(null);
  const [mediaError, setMediaError] = useState<string | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const fileRef = useRef<HTMLInputElement | null>(null);
  const [attachmentMenu, setAttachmentMenu] = useState(false);
  const [clip, setClip] = useState<File>();
  const clipPicker = useRef<HTMLInputElement>(null);
  useEffect(() => {
    setClip(undefined);
    setAttachmentMenu(false);
    setFileError("");
    stopMedia();
    setMediaDialog(null);
  }, [draft, activeSessionId]);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);

  const reviewEligible = intelligenceDepth === "deep" || intelligenceDepth === "maximum";
  const speechSupported = isSttSupported();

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

  const startSpeechRecognition = () => {
    setVoiceError(null);
    const ctor = (window as unknown as Record<string, unknown>).SpeechRecognition ??
      (window as unknown as Record<string, unknown>).webkitSpeechRecognition;
    if (typeof ctor !== "function") {
      setVoiceError("Web Speech API unavailable in this browser.");
      return;
    }
    const rec = new (ctor as new () => {
      lang: string;
      continuous: boolean;
      interimResults: boolean;
      onresult: ((ev: {
        resultIndex: number;
        results: ArrayLike<{ isFinal?: boolean; 0: { transcript: string } }>;
      }) => void) | null;
      onerror: ((ev: { error?: string }) => void) | null;
      onend: (() => void) | null;
      start: () => void;
      abort: () => void;
    })();
    rec.lang = voiceSettings.language || "en-US";
    rec.continuous = voiceSettings.continuous;
    rec.interimResults = false;
    setVoiceListening(true);
    rec.onresult = (ev) => {
      const idx = ev.resultIndex ?? ev.results.length - 1;
      const item = ev.results?.[idx];
      if (!item) return;
      const raw = (item[0]?.transcript ?? "").trim();
      if (!raw) return;
      const wake = voiceSettings.wakePhrase.trim().toLowerCase();
      let cleaned = raw;
      if (wake) {
        const lower = raw.toLowerCase();
        if (!lower.startsWith(wake)) return;
        cleaned = raw.slice(wake.length).replace(/^[\s,.:;-]+/, "").trim();
        if (!cleaned) return;
      }
      if (voiceSettings.autoSend && !busy && !offline) {
        onSubmit(cleaned);
      } else {
        draft.setState(({ text: prev }) => ({ text: prev ? `${prev} ${cleaned}` : cleaned }));
      }
      if (!voiceSettings.continuous) {
        setVoiceListening(false);
      }
    };
    const finish = () => {
      if (recognition.current === rec) {
        recognition.current = null;
        setVoiceListening(false);
      }
    };
    rec.onerror = (ev) => {
      if (ev?.error && ev.error !== "no-speech" && ev.error !== "aborted") {
        setVoiceError(`Voice error: ${ev.error}`);
      }
      finish();
    };
    rec.onend = finish;
    recognition.current = rec;
    try {
      rec.start();
    } catch (err) {
      setVoiceError(err instanceof Error ? err.message : "Could not start microphone.");
      finish();
    }
  };

  const handleVoice = () => {
    if (!speechSupported || !voiceSettings.enabled) return;
    if (recognition.current) {
      recognition.current.abort();
      recognition.current = null;
      setVoiceListening(false);
      return;
    }
    if (!voiceSettings.consentGranted) {
      setShowVoiceConsent(true);
      return;
    }
    startSpeechRecognition();
  };

  const [fileError, setFileError] = useState("");
  const [loadingFiles, setLoadingFiles] = useState(0);
  const images = attachments.filter(a => !!a.image);
  const localModel = providers.find(p => p.id === "ollama-local" && p.available)?.model_name;
  const llamaModel = providers.find(p => p.id === "llama-cpp" && p.available)?.model_name;
  const providerAllowsVision = ["auto", "ollama-local", "llama-cpp"].includes(preferredProvider);
  const vision = useQuery({
    queryKey: ["vision", preferredProvider, localModel, llamaModel],
    queryFn: () => warkamApi.vision(preferredProvider),
    enabled: images.length > 0 && !busy && providerAllowsVision,
    retry: false,
    staleTime: 0,
  });
  const searchProvidersQuery = useQuery({
    queryKey: ["search-providers"],
    queryFn: warkamApi.searchProviders,
    enabled: webResearchRequested || showControls,
    staleTime: 60_000,
  });
  const incompatible = images.length > 0 && (!vision.data?.vision || vision.isFetching || vision.isError || !providerAllowsVision);
  const handleFiles = async (files: File[]) => {
    setFileError("");
    for (const file of files) {
      if (useWarkamStore.getState().draft !== draft) return;
      await handleFile(file, false);
    }
  };
  const handleFile = async (file: File, reset = true) => {
    if (busy) return;
    if (reset) setFileError("");
    setLoadingFiles(n => n + 1);
    try {
      if (useWarkamStore.getState().attachments.length >= 8) throw Error("Use up to eight attachments per message.");
      const id = crypto.randomUUID();
      const meta = {id, name:file.name, size:file.size};
      let attachment;
      if (/^image\/(png|jpeg|webp)$/i.test(file.type) || /\.(jpe?g|png|webp)$/i.test(file.name)) {
        if (file.size > 16 * 1024 * 1024) throw Error("Choose an image under 16 MB.");
        const bitmap = await createImageBitmap(file);
        const canvas = document.createElement("canvas");
        try {
          const scale = Math.min(1, 1600 / Math.max(bitmap.width, bitmap.height));
          canvas.width = Math.max(1, Math.round(bitmap.width * scale));
          canvas.height = Math.max(1, Math.round(bitmap.height * scale));
          const ctx = canvas.getContext("2d");
          if (!ctx) throw Error("Image processing unavailable.");
          ctx.fillStyle = "#fff";
          ctx.fillRect(0,0,canvas.width,canvas.height);
          ctx.drawImage(bitmap,0,0,canvas.width,canvas.height);
        } finally { bitmap.close(); }
        const image = canvas.toDataURL("image/jpeg", .9);
        const existing = useWarkamStore.getState().attachments.filter(a => a.image);
        if (existing.length >= 3 || existing.reduce((n,a) => n + (a.image?.length ?? 0), image.length) > 6 * 1024 * 1024) {
          throw Error("Use up to three images. Try a smaller image or remove one.");
        }
        attachment = {...meta, kind:"image", image};
      } else if (file.type === "application/pdf" || /\.pdf$/i.test(file.name) || /^(audio|video)\//i.test(file.type) || /\.(wav|flac|mp3|ogg|mp4|webm|mkv)$/i.test(file.name)) {
        if (file.size > 10 * 1024 * 1024) throw Error("Choose a PDF, audio, or video file under 10 MB.");
        const buf = new Uint8Array(await file.arrayBuffer());
        let bin = "";
        for (let i = 0; i < buf.length; i += 0x8000) {
          bin += String.fromCharCode(...buf.subarray(i, i + 0x8000));
        }
        const ingested = await warkamApi.ingestMultimodal({
          filename: file.name,
          mime_type: file.type || undefined,
          data_base64: btoa(bin),
        });
        const textContent = ingested.extracted_text
          ? ingested.extracted_text.slice(0, 6000)
          : `[${ingested.artifact.modality} metadata: ${JSON.stringify(ingested.artifact.metadata)}]${ingested.notes.length ? ` Note: ${ingested.notes.join(" ")}` : ""}`;
        const detail = !ingested.extracted_text ? "Metadata only" :
          ingested.truncated || ingested.extracted_text.length > 6000 ? "Text excerpt" : "Extracted text";
        attachment = { ...meta, kind: ingested.artifact.modality, textContent, detail };
      } else if (file.type.startsWith("text/") || /\.(txt|md|json|rs|py|ts|tsx|js|jsx|css|html|toml|yaml|yml|csv|log|srt|vtt)$/i.test(file.name)) {
        if (file.size > 64 * 1024) throw Error("Choose a text file under 64 KB.");
        const textContent = await file.text();
        if (!textContent.trim() || textContent.length > 6000) throw Error("Attach a text excerpt of 1–6,000 characters.");
        attachment = {...meta, kind:"text", textContent};
      } else throw Error("Choose a JPEG, PNG, WebP, PDF, audio, video, or text file.");
      if (draft === useWarkamStore.getState().draft && activeSessionId === useWarkamStore.getState().activeSessionId) addAttachment(attachment);
    } catch (e) {
      setFileError(e instanceof Error ? e.message : "Could not read file.");
    } finally { setLoadingFiles(n => n - 1); }
  };

  function attachFrame() {
    const video = videoRef.current;
    if (!video?.videoWidth || !video?.videoHeight) {
      setMediaError("Preview frame is not ready yet. Wait a moment and try again.");
      return;
    }
    const canvas = document.createElement("canvas");
    canvas.width = video.videoWidth;
    canvas.height = video.videoHeight;
    canvas.getContext("2d")?.drawImage(video,0,0);
    const name = mediaDialog + "-frame.jpg";
    canvas.toBlob(blob => {
      if (blob) void handleFile(new File([blob], name, {type:"image/jpeg"}));
      else setFileError("Could not capture frame from preview.");
    }, "image/jpeg", .95);
    stopMedia();
    setMediaDialog(null);
  }

  const send = () => {
    const trimmed = text.trim();
    if (loadingFiles || incompatible) return;
    if ((!trimmed && attachments.length === 0) || busy || offline) return;
    onSubmit(trimmed);
    setText("");
  };

  return (
    <div className="w-full space-y-2">
      <AttachmentMenu open={attachmentMenu} close={() => setAttachmentMenu(false)}
        capture={kind => void openMediaCapture(kind)} imageCount={images.length}
        pick={(types, video) => {
          const el = video ? clipPicker.current : fileRef.current;
          if (el) { el.accept = types; el.click(); }
        }}/>
      <input hidden type="file" ref={clipPicker} accept="video/*" aria-label="Choose local video"
        onChange={e => {setClip(e.target.files?.[0]); e.target.value = "";}}/>
      {clip && <VideoFrames file={clip} count={images.length} close={() => setClip(undefined)} attach={handleFile}/>}
      {fileError && <div role="alert" className="text-xs text-danger">{fileError}</div>}
      {!!loadingFiles && <div role="status" className="text-xs text-muted">Preparing attachments…</div>}
      {attachments.some(a => a.detail === "Metadata only") &&
        <p role="status" className="text-xs text-muted">Metadata only. For content, attach a transcript, PDF text, or a video frame.</p>}
      {images.length > 0 && <div role="status" className="flex flex-wrap items-center gap-2 rounded-xl bg-accent/5 px-3 py-2 text-xs text-muted [overflow-wrap:anywhere]">
        {vision.isFetching ? "Checking vision support…" : !providerAllowsVision ?
          <>Images require Auto, Ollama Local, or llama.cpp (with mmproj) routing (currently {preferredProvider}).<Button size="sm" onClick={() => setPreferredProvider("auto")}>Use Auto</Button></> :
          vision.isError ?
          <>Vision check failed. {(vision.error as Error).message}<Button size="sm" onClick={() => void vision.refetch()}>Retry</Button></> :
          !vision.data?.vision ?
          <>{vision.data?.model ? `Active model (${vision.data.model}) does not report vision support. ` : ""}Select a local Ollama vision model or a llama.cpp GGUF paired with mmproj.<Button size="sm" onClick={() => setActiveView("models")}>Models</Button></> :
          <>Vision · {vision.data?.model} ({vision.data?.provider === "llama-cpp" ? "llama.cpp CPU" : "Ollama"}) · Up to 1600 px · Sent locally on submit</>}
      </div>}
      {/* Attachments & active tags */}
      {(attachments.length > 0 || webResearchRequested || deviceActionPreview) && (
        <div className="wk-attachments flex flex-wrap items-center gap-1.5 px-1">
          {attachments.map((att) => (
            <Badge key={att.id} variant="accent" className="max-w-full gap-1.5 pr-1">
              {att.image ? <img src={att.image} alt={att.name} className="h-14 w-14 rounded-lg object-contain"/> : <Paperclip className="h-3 w-3" />}
              <span className="min-w-0 max-w-32 truncate">{att.name}</span> {att.detail ?? (Math.max(1, Math.round(att.size / 1024)) + " KB")}
              <button
                type="button"
                aria-label={`Remove ${att.name}`}
                onClick={() => {
                  removeAttachment(att.id);
                  setFileError("");
                }}
                className="rounded-full p-0.5 hover:bg-bg/50"
              >
                <X className="h-2.5 w-2.5" />
              </button>
            </Badge>
          ))}
          {webResearchRequested && (
            <>
              <Badge variant={offline || offlineOnly ? "warn" : "verified"}>
                {offline || offlineOnly
                  ? "Web search paused (offline mode)"
                  : `Web search ON · ${
                      searchProvider === "auto"
                        ? "Auto (Wiki + DDG)"
                        : searchProvider === "wikipedia"
                          ? "Wikipedia"
                          : searchProvider === "duckduckgo"
                            ? "DuckDuckGo"
                            : "Google CSE (legacy)"
                    }`}
              </Badge>
              {!(offline || offlineOnly) && (
                <NativeSelect
                  aria-label="Search engine"
                  value={searchProvider}
                  onChange={(e) =>
                    setSearchProvider(
                      e.target.value as "auto" | "wikipedia" | "duckduckgo" | "google_cse"
                    )
                  }
                  className="h-6 w-auto rounded-full px-2 py-0 text-[10.5px]"
                  title="Choose free zero-key web search provider (Google CSE accepts legacy keys only; closed Jan 2026, retiring Jan 2027)"
                >
                  {(searchProvidersQuery.data?.providers ?? [
                    { id: "auto", display_name: "Auto (Wikipedia + DuckDuckGo)", available: true, notes: "" },
                    { id: "wikipedia", display_name: "Wikipedia (free)", available: true, notes: "" },
                    { id: "duckduckgo", display_name: "DuckDuckGo Instant Answer (free)", available: true, notes: "" },
                    { id: "google_cse", display_name: "Google CSE (legacy key)", available: false, notes: "" },
                  ]).map((sp) => (
                    <option key={sp.id} value={sp.id} disabled={!sp.available}>
                      {sp.display_name}{!sp.available ? " (env key unset)" : ""}
                    </option>
                  ))}
                </NativeSelect>
              )}
            </>
          )}
          {deviceActionPreview && (
            <Badge variant="outline">Device action preview enabled</Badge>
          )}
        </div>
      )}

      {showVoiceConsent && (
        <div
          role="dialog"
          aria-label="Enable free browser voice dictation"
          className="mb-2 flex flex-wrap items-center justify-between gap-2 rounded-control border border-accent/40 bg-accent/10 px-3 py-2 text-xs text-text"
        >
          <span>
            Free browser Web Speech dictation ({voiceSettings.language}). Your browser may route
            audio through its built-in speech engine.
          </span>
          <div className="flex shrink-0 items-center gap-1.5">
            <Button
              size="sm"
              className="h-7 px-2.5 text-[11px]"
              onClick={() => {
                updateVoiceSettings({ consentGranted: true });
                setShowVoiceConsent(false);
                startSpeechRecognition();
              }}
            >
              Allow &amp; Listen
            </Button>
            <Button
              size="sm"
              variant="ghost"
              className="h-7 px-2 text-[11px]"
              onClick={() => setShowVoiceConsent(false)}
            >
              Cancel
            </Button>
          </div>
        </div>
      )}
      {voiceListening && (
        <div className="mb-1.5 flex items-center justify-between rounded-full border border-accent/40 bg-accent/10 px-3 py-1 text-[11px] text-accent">
          <span>
            Listening · {voiceSettings.language}
            {voiceSettings.continuous ? " · continuous" : ""}
            {voiceSettings.autoSend ? " · auto-send" : ""}
            {voiceSettings.wakePhrase ? ` · wake "${voiceSettings.wakePhrase}"` : ""}
          </span>
          <button
            type="button"
            onClick={handleVoice}
            className="font-medium underline underline-offset-2"
          >
            Stop
          </button>
        </div>
      )}
      {voiceError && (
        <div className="mb-1.5 rounded-control border border-danger/40 bg-danger/10 px-3 py-1.5 text-[11px] text-danger">
          {voiceError}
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
          void handleFiles(Array.from(e.dataTransfer.files));
        }}
        className={`wk-composer rounded-[24px] border bg-surface px-3.5 pb-3 pt-4 shadow-[var(--wk-shadow-composer)] transition-all duration-150 focus-within:border-accent/60 focus-within:ring-2 focus-within:ring-accent/15 ${
          draggingFile ? "border-accent ring-2 ring-accent/30" : "border-border/90"
        }`}
      >
        <textarea
          ref={textareaRef}
          onPaste={e => {
            if (e.clipboardData.files.length) {
              e.preventDefault();
              void handleFiles(Array.from(e.clipboardData.files));
            }
          }}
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
          enterKeyHint="send"
          rows={1}
          placeholder="Message WARKAM…"
          aria-label="Objective composer"
          className="max-h-[180px] min-h-[54px] w-full resize-none bg-transparent px-1 py-0.5 text-[16px] leading-relaxed text-text placeholder:text-muted focus:outline-none"
        />

        {/* Progressive Advanced Routing & Intelligence Controls */}
        <Dialog open={showControls} onOpenChange={setShowControls}>
          <DialogContent className="wk-tools-panel max-w-[590px]">
            <DialogHeader>
              <DialogTitle>Response settings</DialogTitle>
              <DialogDescription>Choose how WARKAM handles your message.</DialogDescription>
            </DialogHeader>
            <div className="wk-response-options" role="region" aria-label="Response options" tabIndex={0}>
              <div className="wk-depth">
                <div className="mb-2 text-sm font-medium">Response depth</div>
                <div role="group" aria-label="Intelligence depth" className="wk-segments">
                  {DEPTH_LEVELS.map(level =>
                    <button key={level} type="button" aria-pressed={intelligenceDepth === level}
                      onClick={() => setIntelligenceDepth(level)}>
                      {level === "maximum" ? "Max" : level === "adaptive" ? "Auto" : level}
                    </button>
                  )}
                </div>
                <p className="mt-2 text-xs text-muted" role="status">
                  {intelligenceDepth === "instant" ? "Prioritize a short answer." :
                   intelligenceDepth === "quick" ? "Keep the answer focused and use a smaller response budget." :
                   intelligenceDepth === "adaptive" ? "WARKAM adjusts effort to the task and available resources." :
                   "Allow specialist reviews when the task, model and call budget support them."}
                </p>
              </div>
              <div className="grid min-w-0 grid-cols-1 gap-3 sm:grid-cols-2">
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
                      {p.display_name} ({p.local ? "local" : "cloud"} · {p.available ? "ready" : p.status})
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
              <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border/70 pt-2.5 sm:col-span-2">
                <div className="flex min-w-0 flex-wrap items-center gap-2">
                  <label htmlFor="call-limit" className="text-[11px] text-muted">
                    Model calls per task
                  </label>
                  <NativeSelect
                    id="call-limit"
                    className="h-8 w-auto py-0 text-xs"
                    value={callLimit}
                    onChange={e => setCallLimit(Number(e.target.value))}
                  >
                    <option value={0}>Runtime default</option>
                    <option value={1}>1 · Answer only</option>
                    <option value={2}>2 · Up to one review</option>
                    <option value={3}>3 · Up to two reviews</option>
                  </NativeSelect>
                </div>
              </div>
              </div>
              <div className="wk-tool-rows">
                <label>
                  <span><strong>BLOOD · Peer feedback</strong>
                    <small>{!peerFeedback ? "Reviewers work independently." :
                      !reviewEligible ? "Available in Deep or Max for eligible local tasks." :
                      callLimit > 0 && callLimit < 3 ? "Peer feedback needs two reviews and one final call." :
                      "Let a second specialist check a short finding. Supervised reviews stay independent."}</small>
                  </span>
                  <Switch checked={peerFeedback} onCheckedChange={setPeerFeedback} aria-label="BLOOD peer feedback"/>
                </label>
                <label>
                  <span><strong>Web search</strong><small>{offline || offlineOnly ? "Unavailable in offline mode." :
                      "Allow a search for this message."}</small></span>
                  <Switch checked={webResearchRequested} disabled={!webResearchRequested && (offline || offlineOnly)}
                    aria-label="Web search" onCheckedChange={setWebResearchRequested}/>
                </label>
                <label>
                  <span><strong>Device preview</strong><small>Preview the requested device action.</small></span>
                  <Switch checked={deviceActionPreview} onCheckedChange={setDeviceActionPreview} aria-label="Device preview"/>
                </label>
                <label className="wk-appearance">
                  <span><strong>Appearance</strong></span>
                  <NativeSelect value={theme} aria-label="Appearance" onChange={e => setTheme(e.target.value as typeof theme)}>
                    <option value="system">System</option><option value="light">Light</option>
                    <option value="dark">Dark</option><option value="midnight">Midnight</option>
                    <option value="amoled">AMOLED</option>
                  </NativeSelect>
                </label>
              </div>
              <div className="grid grid-cols-2 gap-2">
                {typeof navigator.mediaDevices?.getUserMedia === "function" && !/; wv\)/.test(navigator.userAgent) ?
                  <Button onClick={() => { setShowControls(false); void openMediaCapture("camera"); }}>
                    <Camera className="h-4 w-4"/>Camera preview
                  </Button> :
                  <Button onClick={() => { setShowControls(false); if (fileRef.current) { fileRef.current.accept = "image/*"; fileRef.current.click(); } }}>
                    <Camera className="h-4 w-4"/>Attach photo
                  </Button>}
                {speechSupported && <Button className="min-[377px]:hidden" onClick={() => {
                  setShowControls(false);
                  handleVoice();
                }}>
                  <Mic className="h-4 w-4"/>Dictate
                </Button>}
                {typeof navigator.mediaDevices?.getDisplayMedia === "function" &&
                  <Button onClick={() => { setShowControls(false); void openMediaCapture("screen"); }}>
                    <MonitorUp className="h-4 w-4"/>Share screen
                  </Button>}
                <Button onClick={() => {setShowControls(false); setActiveView("automation");}}>
                  <Clock className="h-4 w-4"/>Schedule
                </Button>
              </div>
            </div>
            <Button className="wk-controls-done w-full shrink-0" variant="default" onClick={() => setShowControls(false)}>Done</Button>
          </DialogContent>
        </Dialog>

        {/* Composer Action Toolbar */}
        <div className="wk-toolbar mt-1 flex flex-wrap items-center justify-between gap-2 pt-1">
          <div className="wk-actions flex flex-wrap items-center gap-0.5">
            <input
              ref={fileRef}
              type="file"
              aria-label="Attach images or text"
              multiple
              hidden
              onChange={(e) => {
                void handleFiles(Array.from(e.target.files ?? []));
                e.target.value = "";
              }}
            />
            <Button
              variant="ghost"
              size="icon"
              aria-label="Attach file"
              aria-expanded={attachmentMenu}
              title="Add images, documents, video frames or media details"
              aria-haspopup="dialog"
              disabled={busy}
              onClick={() => setAttachmentMenu(true)}
            >
              <Paperclip className="h-4 w-4" />
            </Button>
            <Button
              variant={voiceListening ? "default" : "ghost"}
              size="icon"
              disabled={!speechSupported || !voiceSettings.enabled}
              className={speechSupported && voiceSettings.enabled ? "wk-mic" : "wk-mic wk-unavailable"}
              aria-label="Voice input"
              aria-pressed={voiceListening}
              title={
                !voiceSettings.enabled
                  ? "Voice disabled in Settings"
                  : speechSupported
                    ? `Voice input (${voiceSettings.language}${voiceSettings.continuous ? ", continuous" : ""})`
                    : "Web Speech API unavailable in this browser"
              }
              onClick={handleVoice}
            >
              <Mic className={`h-4 w-4 ${voiceListening ? "animate-pulse" : ""}`} />
            </Button>
            <SkillPicker value={skills} onChange={onSkillsChange} disabled={busy || offline}
              ready={providers.some(p => p.available && p.id !== "deterministic-local" &&
                (preferredProvider === "auto" || p.id === preferredProvider))} />
            <Button
              variant={webResearchRequested ? (offline || offlineOnly ? "secondary" : "verified") : "ghost"}
              size="icon"
              aria-pressed={webResearchRequested}
              className="wk-search"
              disabled={!webResearchRequested && (offline || offlineOnly)}
              aria-label="Toggle web search"
              title={
                offline || offlineOnly
                  ? "Web search unavailable in offline mode"
                  : webResearchRequested
                    ? "Web search ON — click to turn off"
                    : "Web search OFF — click to ground answers (Wikipedia, DuckDuckGo, optional legacy Google CSE)"
              }
              onClick={() => setWebResearchRequested(!webResearchRequested)}
            >
              <Globe className="h-4 w-4" />
            </Button>

          </div>

          <div className="wk-send-group flex flex-wrap items-center gap-1.5">
            {offline && (
              <span className="text-[11px] text-warn">Offline</span>
            )}
            {contextSummary && (
              <span
                className="hidden rounded-full border border-border/70 bg-bg/70 px-2 py-0.5 font-mono text-[10px] text-muted sm:inline"
                title="Active conversation and project context sent natively to the model"
              >
                {contextSummary}
              </span>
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
              aria-haspopup="dialog"
              title={`Response settings · ${intelligenceDepth}`}
              className="wk-response-toggle h-10 rounded-full bg-elevated/60 px-3 text-xs"
              onClick={() => setShowControls(!showControls)}
            >
              <SlidersHorizontal className="h-3.5 w-3.5" />
              <span className="capitalize">{intelligenceDepth}{callLimit ? ` · ≤${callLimit}` : ""}</span>
            </Button>
            <button
              type="button"
              disabled={busy ? !onStop : !!loadingFiles || incompatible || offline || (!text.trim() && attachments.length === 0)}
              onClick={busy ? onStop : send}
              aria-label={busy ? "Stop task" : "Send objective"}
              title={busy ? "Stop this task" : "Send (Enter)"}
              className="wk-send flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-accent text-accent-ink shadow-sm transition-all duration-150 hover:brightness-110 active:scale-95 disabled:cursor-not-allowed disabled:bg-elevated disabled:text-muted disabled:opacity-60 disabled:shadow-none"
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
              Attach a still image from the preview. Only the selected frame is sent when you submit your message.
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
          <div className="mt-3 flex justify-end gap-2">
            {!mediaError && <Button size="sm" onClick={attachFrame}>Attach frame</Button>}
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
