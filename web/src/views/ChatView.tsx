import { followTask, type Milestone } from "@/lib/stream";
import { useEffect, useMemo, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Compass,
  Copy,
  Eye,
  FlaskConical,
  FolderKanban,
  GitBranch,
  Globe,
  Lightbulb,
  PencilLine,
  Code2,
  GraduationCap,
  ListChecks,
  Network,
  RefreshCw,
  RotateCcw,
  Save,
  Sparkles,
  Target,
  UserRound,
  Volume2,
  VolumeX,
  X,
} from "lucide-react";
import { warkamApi, ApiError } from "@/lib/api";
import { LivePreview } from "@/components/shared/LivePreview";
import { previewKind } from "@/lib/livePreview";
import { routeBrowserCommand, type ChatBrowserIntent } from "@/lib/browserIntent";
import { isTtsSupported, speakText, stopSpeaking } from "@/lib/voice";
import { BrowserSidePanel } from "@/components/workspace/BrowserSidePanel";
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
import type { Skill } from "@/lib/api";
import { UniversalComposer } from "@/components/workspace/UniversalComposer";
import { ObserverSummary } from "@/components/workspace/ObserverSummary";
import { CodeArtifactEditor, KernelEventTerminal } from "@/components/editors/LazyEditors";
import { formatBytesMb, formatPct } from "@/lib/utils";
import type { StatusResponse } from "@/types/contracts";

function formatStepKind(kind?: string): string {
  if (!kind) return "Starting task…";
  const words = kind.replace(/_/g, " ").trim();
  return words ? words.charAt(0).toUpperCase() + words.slice(1) : "Working…";
}

function formatStepTime(iso?: string): string {
  if (!iso) return "—";
  const d = new Date(iso);
  return Number.isNaN(d.getTime())
    ? "—"
    : d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

function greetingFor(name: string): string {
  const clean = name.trim();
  if (!clean) return "What would you like to work on?";
  const hr = new Date().getHours();
  const timeWord = hr < 12 ? "Good morning" : hr < 18 ? "Good afternoon" : "Good evening";
  return `${timeWord}, ${clean}`;
}

function seededShuffle<T>(arr: T[], seed: number): T[] {
  const out = [...arr];
  let s = (seed * 1664525 + 1013904223) >>> 0;
  for (let i = out.length - 1; i > 0; i--) {
    s = (s * 1664525 + 1013904223) >>> 0;
    const j = Math.floor((s / 0x100000000) * (i + 1));
    const tmp = out[i];
    out[i] = out[j];
    out[j] = tmp;
  }
  return out;
}

const PROMPT_VARIANTS: Record<string, Array<{ label: string; prompt: (val: string) => string }>> = {
  project: [
    { label: "Next step", prompt: (v) => `Help me plan the smartest next step for my project "${v}".` },
    { label: "Review risks", prompt: (v) => `What potential risks or bottlenecks should I watch for in "${v}"?` },
    { label: "Quick win", prompt: (v) => `Suggest one high-impact, low-effort improvement I can ship for "${v}".` },
    { label: "Architecture", prompt: (v) => `Help me simplify or refine the structure of "${v}".` },
  ],
  interest: [
    { label: "Explore", prompt: (v) => `Share something practical and surprising about ${v}.` },
    { label: "Fresh angle", prompt: (v) => `What is an underappreciated idea or tradeoff in ${v}?` },
    { label: "Hands-on", prompt: (v) => `Suggest a small weekend idea or experiment related to ${v}.` },
    { label: "Deep question", prompt: (v) => `Give me a thought-provoking question to investigate in ${v}.` },
  ],
  knowledge_gap: [
    { label: "Learn", prompt: (v) => `Teach me the core concepts of ${v} clearly, starting from first principles.` },
    { label: "Practice", prompt: (v) => `Give me a concise hands-on exercise to build intuition for ${v}.` },
    { label: "Pitfalls", prompt: (v) => `What common misconceptions or mistakes should I avoid when learning ${v}?` },
    { label: "Roadmap", prompt: (v) => `Build a short step-by-step roadmap to get comfortable with ${v}.` },
  ],
  research: [
    { label: "Research", prompt: (v) => `Outline key open questions and evidence needs for: ${v}.` },
    { label: "Compare", prompt: (v) => `Compare the main competing approaches to: ${v}.` },
    { label: "Hypothesis", prompt: (v) => `Draft testable hypotheses and falsification criteria for: ${v}.` },
  ],
  goal: [
    { label: "Plan", prompt: (v) => `Break down concrete milestones for my goal: ${v}.` },
    { label: "Unblock", prompt: (v) => `Help me identify the biggest blocker and first move for: ${v}.` },
    { label: "Prioritize", prompt: (v) => `What should I focus on first — and what can wait — for: ${v}?` },
  ],
  expertise: [
    { label: "Deep dive", prompt: (v) => `Give me an advanced perspective or fresh challenge in ${v}.` },
    { label: "Critique", prompt: (v) => `Challenge conventional best practices in ${v} and examine where they break down.` },
    { label: "Cross-domain", prompt: (v) => `Connect ${v} with an unexpected adjacent field for fresh ideas.` },
  ],
};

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

function isImageGenerationRequest(text: string): boolean {
  const l = text.trim().toLowerCase();
  if (/^(how|why|what|explain|can you explain|tell me about)\b/.test(l)) return false;
  return /\b(generate|create|draw|make|render|paint|sketch|produce|design)\b.{0,40}\b(image|picture|photo|illustration|artwork|graphic|icon|logo|wallpaper|poster|drawing|pic)\b/.test(l);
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
    callLimit,
    webResearchRequested,
    searchProvider,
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
    setActiveView,
    userDisplayName,
    draft: composerDraft,
    contentWidth,
    showStarterCards,
    customStarters,
    homeRefreshSeed,
    activeProjectId,
    activeSessionId,
    projects,
    savedSessions,
    setSelectedProjectId,
    assignSessionProject,
    voiceSettings,
    browserPanelOpen,
    setBrowserPanelOpen,
    browserSessionAllowed,
    setBrowserSessionAllowed,
  } = useWarkamStore();
  const activeProject = projects.find((p) => p.id === activeProjectId) ?? null;

  const [splitPct, setSplitPct] = useState(52);
  const [copiedTurnId, setCopiedTurnId] = useState<string | null>(null);
  const [speakingTurnId, setSpeakingTurnId] = useState<string | null>(null);
  const voiceSettingsRef = useRef(voiceSettings);
  useEffect(() => {
    voiceSettingsRef.current = voiceSettings;
  }, [voiceSettings]);
  useEffect(() => {
    stopSpeaking();
    setSpeakingTurnId(null);
  }, [activeSessionId]);
  useEffect(() => () => stopSpeaking(), []);
  const [browserSyncTick, setBrowserSyncTick] = useState(0);
  const [browserFsSignal, setBrowserFsSignal] = useState<{ seq: number; enabled: boolean } | null>(
    null
  );
  const [localRefreshBump, setLocalRefreshBump] = useState(0);
  const [showJumpBottom, setShowJumpBottom] = useState(false);
  const draggingRef = useRef(false);
  const feedScrollRef = useRef<HTMLDivElement | null>(null);
  const feedEndRef = useRef<HTMLDivElement | null>(null);
  const effectiveSeed = homeRefreshSeed + localRefreshBump;

  const widthClass =
    contentWidth === "full"
      ? "max-w-none"
      : contentWidth === "wide"
        ? "max-w-5xl"
        : "max-w-[780px]";

  const handleCopy = (turnId: string, text: string) => {
    void navigator.clipboard?.writeText(text).then(() => {
      setCopiedTurnId(turnId);
      window.setTimeout(() => {
        setCopiedTurnId((cur) => (cur === turnId ? null : cur));
      }, 1500);
    });
  };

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

  const userProfileQuery = useQuery({
    queryKey: ["user-profile"],
    queryFn: warkamApi.userProfile,
    staleTime: 0,
    refetchOnMount: "always",
  });

  const automationQuery = useQuery({
    queryKey: ["automation"],
    queryFn: warkamApi.automation,
    staleTime: 0,
    refetchOnMount: "always",
  });

  const imageCfgQuery = useQuery({
    queryKey: ["image-config"],
    queryFn: warkamApi.imageConfig,
    staleTime: 15_000,
  });

  const refetchProfile = userProfileQuery.refetch;
  const refetchAutomation = automationQuery.refetch;
  useEffect(() => {
    if (turns.length === 0) {
      void refetchProfile();
      void refetchAutomation();
    }
  }, [homeRefreshSeed, turns.length, refetchProfile, refetchAutomation]);

  useEffect(() => {
    feedEndRef.current?.scrollIntoView({ behavior: "smooth", block: "end" });
  }, [turns.length]);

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

  const current = turns.find(t => t.pending);
  const pending = !!current;
  const runId = current?.runId;
  const turnId = current?.id;
  const [skills, setSkills] = useState<Skill[]>();
  const [expandedToolKey, setExpandedToolKey] = useState<string | null>(null);
  const [expandedStepsTurnId, setExpandedStepsTurnId] = useState<string | null>(null);
  const [savedTurnId, setSavedTurnId] = useState<string | null>(null);
  useEffect(() => setSkills(undefined), [activeSessionId, composerDraft]);
  const [draft, setDraft] = useState("");
  const followBottom = useRef(true);
  useEffect(() => {
    if (draft && followBottom.current) feedEndRef.current?.scrollIntoView({block:"end"});
  }, [draft]);
  const [step, setStep] = useState<Milestone>();
  const [liveSteps, setLiveSteps] = useState<Milestone[]>([]);
  const liveStepsRef = useRef<Milestone[]>([]);
  const [stepsOpen, setStepsOpen] = useState(true);
  const stopMut = useMutation({mutationFn: warkamApi.cancelTask});
  const runMutation = useMutation({
    mutationFn: warkamApi.startTask,
  });

  useEffect(() => {
    setStep(undefined);
    setLiveSteps([]);
    liveStepsRef.current = [];
    setStepsOpen(true);
    setDraft("");
    followBottom.current = true;
    if (!runId || !turnId) return;
    const controller = new AbortController();
    const signal = controller.signal;
    setSelectedTaskId(runId);
    void followTask(runId, signal, s => {
      if (!signal.aborted) {
        setStep(s);
        setLiveSteps(prev => {
          if (prev.some(item => item.sequence === s.sequence)) return prev;
          const next = [...prev, s].slice(-100);
          liveStepsRef.current = next;
          return next;
        });
      }
    }, text => {
      if (!signal.aborted) setDraft(text);
    }).then(task => {
      if (signal.aborted || !task) return;
      const proof = task.verified_result;
      const capturedSteps = liveStepsRef.current.map((s) => ({
        sequence: s.sequence,
        kind: s.kind,
        severity: s.severity,
        source: s.source,
        message: s.message,
        role: s.role,
        model: s.model,
        timestamp: s.timestamp,
      }));
      if (task.current_state === "cancelled") {
        replaceTurn(turnId, {pending:false,text:"Task stopped.",steps:capturedSteps});
      } else if (!proof) {
        replaceTurn(turnId, {pending:false,steps:capturedSteps,error:task.blockers[task.blockers.length - 1] || "Task interrupted. Review the run in Observer."});
      } else {
        const text = task.output_summary || proof.summary || "No text returned.";
        replaceTurn(turnId, {pending:false,text,steps:capturedSteps,outcome:{
          task,proof,output_text:text,inference_provider:task.inference_config.selected_provider ?? "",
          inference_model:task.inference_config.selected_model ?? "",
        }});
        const vs = voiceSettingsRef.current;
        if (vs.autoSpeak && vs.enabled) {
          setSpeakingTurnId(turnId);
          speakText(text, vs, () => setSpeakingTurnId((c) => (c === turnId ? null : c)));
        }
      }
      for (const key of ["tasks","status","audit","events","trace","task","user-profile","memory","knowledge","context-preview","automation"]) void qc.invalidateQueries({queryKey:[key]});
    }).catch((err:Error) => {
      if (!signal.aborted) replaceTurn(turnId, {pending:false,steps:liveStepsRef.current,error:err.message});
    });
    return () => controller.abort();
  }, [runId,turnId,qc,replaceTurn,setSelectedTaskId]);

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
    onError: (err) => {
      addTurn({
        id: `rbe_${Date.now()}`,
        role: "assistant",
        createdAt: new Date().toISOString(),
        text: "",
        error: `Rollback failed: ${err.message}`,
        errorStatus: err instanceof ApiError ? err.status : undefined,
      });
    },
  });

  const executeBrowserIntent = async (
    assistantId: string,
    intent: ChatBrowserIntent,
    commandText: string
  ) => {
    replaceTurn(assistantId, {
      pending: true,
      text: "",
      browserApproval: { status: "approved", intent, commandText },
    });
    if (intent.kind !== "stop") {
      setBrowserPanelOpen(true);
    }
    try {
      let summary = "";
      if (intent.kind === "navigate") {
        let snap = await warkamApi.browserNavigate(intent.url);
        summary = `Opened **${snap.title || snap.url}** (\`${snap.url}\`) in the built-in browser.`;
        if (intent.followUpSearch) {
          const searchEl = snap.elements.find(
            (e) =>
              (e.tag === "input" || e.tag === "textarea") &&
              /search|query|find/i.test(`${e.text} ${e.placeholder ?? ""} ${e.role}`)
          );
          const targetInput =
            searchEl ?? snap.elements.find((e) => e.tag === "input" || e.tag === "textarea");
          if (targetInput) {
            const res = await warkamApi.browserAction({
              action: "type",
              ref: targetInput.ref,
              text: intent.followUpSearch,
              submit: true,
            });
            snap = res.state;
            summary += ` Searched **"${intent.followUpSearch}"** → **${snap.title || snap.url}**.`;
          }
        }
        if (intent.followUpScroll) {
          const res = await warkamApi.browserAction({
            action: "scroll",
            direction: intent.followUpScroll,
          });
          snap = res.state;
          summary += ` Scrolled **${intent.followUpScroll}**.`;
        }
        summary += ` Scroll ${Math.round(snap.scroll_y)}/${Math.round(snap.scroll_height)}px · ${snap.elements.length} interactive element(s).`;
        if (snap.captcha_detected) {
          summary += `\n\n> Paused: ${snap.captcha_reason || "CAPTCHA/verification detected."}`;
        }
      } else if (intent.kind === "scroll") {
        const res = await warkamApi.browserAction({
          action: "scroll",
          direction: intent.direction,
        });
        summary = `${res.summary} — now at ${Math.round(res.state.scroll_y)}/${Math.round(res.state.scroll_height)}px on **${res.state.title || res.state.url}**.`;
      } else if (intent.kind === "search") {
        const st = await warkamApi.browserState();
        const searchEl =
          st.state.elements.find(
            (e) =>
              (e.tag === "input" || e.tag === "textarea") &&
              /search|query|find/i.test(`${e.text} ${e.placeholder ?? ""} ${e.role}`)
          ) ?? st.state.elements.find((e) => e.tag === "input" || e.tag === "textarea");
        if (!searchEl) {
          throw new Error("No visible search input found on the current page.");
        }
        const res = await warkamApi.browserAction({
          action: "type",
          ref: searchEl.ref,
          text: intent.query,
          submit: true,
        });
        summary = `Searched **"${intent.query}"** using \`[${searchEl.ref}]\` → **${res.state.title || res.state.url}** (${Math.round(res.state.scroll_height)}px).`;
      } else if (intent.kind === "click_ref") {
        const res = await warkamApi.browserAction({ action: "click", ref: intent.ref });
        summary = `${res.summary} → **${res.state.title || res.state.url}**.`;
      } else if (intent.kind === "hover_ref") {
        const res = await warkamApi.browserAction({ action: "hover", ref: intent.ref });
        summary = `${res.summary} — cursor moved to (${Math.round(res.state.cursor_x ?? 0)}, ${Math.round(res.state.cursor_y ?? 0)}).`;
      } else if (intent.kind === "click_text") {
        const st = await warkamApi.browserState();
        const needle = intent.text.toLowerCase();
        const match = st.state.elements.find((e) =>
          `${e.text} ${e.placeholder ?? ""}`.toLowerCase().includes(needle)
        );
        if (!match) {
          const stepRes = await warkamApi.browserAgentStep({
            goal: commandText,
            provider: preferredProvider !== "auto" ? preferredProvider : undefined,
          });
          summary = `Agent step: ${stepRes.action_taken}${stepRes.reason ? ` (${stepRes.reason})` : ""}.`;
        } else {
          const res = await warkamApi.browserAction({ action: "click", ref: match.ref });
          summary = `${res.summary} → **${res.state.title || res.state.url}**.`;
        }
      } else if (intent.kind === "key") {
        const res = await warkamApi.browserAction({ action: "key", key: intent.key });
        summary = `${res.summary} on **${res.state.title || res.state.url}**.`;
      } else if (intent.kind === "nav_history") {
        const res = await warkamApi.browserAction({ action: intent.action });
        summary = `${res.summary} → **${res.state.title || res.state.url}**.`;
      } else if (intent.kind === "read_page") {
        const st = await warkamApi.browserState();
        const s = st.state;
        const excerpt = (s.text_excerpt || "").trim().slice(0, 700);
        summary = `**${s.title || s.url}** (\`${s.url}\` · scroll ${Math.round(s.scroll_y)}/${Math.round(s.scroll_height)}px · ${s.elements.length} refs)\n\n${excerpt || "No readable text extracted yet."}`;
      } else if (intent.kind === "fullscreen") {
        setBrowserFsSignal((prev) => ({ seq: (prev?.seq ?? 0) + 1, enabled: intent.enabled }));
        summary = intent.enabled
          ? "Expanded the built-in browser to **fullscreen**."
          : "Exited browser fullscreen back to side-by-side mode.";
      } else if (intent.kind === "stop") {
        await warkamApi.browserStop();
        setBrowserPanelOpen(false);
        setBrowserSessionAllowed(false);
        summary = "Stopped the built-in browser session and cleared session browser permission.";
      } else {
        const stepRes = await warkamApi.browserAgentStep({
          goal: intent.goal,
          provider: preferredProvider !== "auto" ? preferredProvider : undefined,
        });
        summary = `${stepRes.action_taken}${stepRes.reason ? ` — ${stepRes.reason}` : ""}`;
      }
      setBrowserSyncTick((t) => t + 1);
      replaceTurn(assistantId, {
        pending: false,
        text: summary,
        browserApproval: { status: "approved", intent, commandText },
      });
      if (voiceSettings.autoSpeak && voiceSettings.enabled) {
        setSpeakingTurnId(assistantId);
        speakText(summary, voiceSettings, () =>
          setSpeakingTurnId((c) => (c === assistantId ? null : c))
        );
      }
    } catch (err) {
      replaceTurn(assistantId, {
        pending: false,
        text: "",
        error: err instanceof Error ? err.message : "Built-in browser action failed.",
        browserApproval: { status: "approved", intent, commandText },
      });
    }
  };

  const handleSubmit = (rawText: string) => {
    if (pending || !online || status?.emergency_stop_active) return;
    const attachMeta = attachments.map((a) => ({ name: a.name, size: a.size, kind: a.kind }));
    const images = attachments.flatMap(a => a.image ? [a.image.split(",")[1]] : []);

    // Intercept built-in browser commands in normal Chat and ask permission before launching.
    if (attachments.length === 0) {
      const route = routeBrowserCommand(rawText, browserPanelOpen, browserSessionAllowed);
      if (route) {
        const {intent: browserIntent} = route;
        const userId = `u_${Date.now()}`;
        const assistantId = `a_${Date.now()}`;
        addTurn({
          id: userId,
          role: "user",
          text: rawText,
          createdAt: new Date().toISOString(),
          meta: { depth: intelligenceDepth, provider: preferredProvider, outputFormat },
        });
        if (route.execute) {
          addTurn({
            id: assistantId,
            role: "assistant",
            text: "",
            createdAt: new Date().toISOString(),
            pending: true,
            browserApproval: { status: "approved", intent: browserIntent, commandText: rawText },
          });
          void executeBrowserIntent(assistantId, browserIntent, rawText);
        } else {
          const promptCopy = `Would you like me to use WARKAM's built-in browser to **${browserIntent.actionLabel}**?\n\nOnce allowed, the browser stays open **side by side** with this chat so you can keep typing or speaking commands (like *"scroll down"*, *"search lo-fi music"*, or *"click [3]"*).`;
          addTurn({
            id: assistantId,
            role: "assistant",
            text: promptCopy,
            createdAt: new Date().toISOString(),
            browserApproval: { status: "pending", intent: browserIntent, commandText: rawText },
          });
          if (voiceSettings.autoSpeak && voiceSettings.enabled) {
            setSpeakingTurnId(assistantId);
            speakText(
              `Would you like me to use the built-in browser to ${browserIntent.actionLabel}?`,
              voiceSettings,
              () => setSpeakingTurnId((c) => (c === assistantId ? null : c))
            );
          }
        }
        return;
      }
    }
    const attachContext = attachments.filter(a => !a.image)
      .map((a) =>
        a.textContent
          ? `[Attached File: ${a.name} (${a.size} B)]\n${a.textContent}`
          : `[Attached Metadata: ${a.name} (${a.kind}, ${a.size} B)]`
      )
      .join("\n\n");

    const promptText = [rawText || (images.length ? "Describe the attached images." : ""), attachContext]
      .filter(Boolean)
      .join("\n\n");

    if (window.innerWidth >= 1024 && autoWorkspace && workspaceLayout === "conversational") {
      const nextLayout = inferAutoLayout(rawText);
      if (nextLayout !== "conversational") setWorkspaceLayout(nextLayout);
    }

    const isImgGen = images.length === 0 && isImageGenerationRequest(rawText);
    const rasterReady = Boolean(imageCfgQuery.data?.backend?.available);

    const backend = imageCfgQuery.data?.backend;
    const remoteImage = isImgGen && rasterReady && backend && !backend.is_local;
    const estimate = remoteImage ? Number(window.prompt(`Send this prompt to ${backend.endpoint}? Enter the estimated price in USD for one image. Cancel to stay local.`)) : 0;
    if (remoteImage && (!Number.isFinite(estimate) || estimate <= 0)) return;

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
      svgFallback: isImgGen && !rasterReady,
    });

    setSkills(undefined);
    stopMut.reset();

    if (isImgGen && rasterReady) {
      void warkamApi
        .generateImage({ prompt: rawText, size: "512x512", estimated_usd: estimate, confirmed_endpoint: backend?.endpoint })
        .then((img) => {
          if (useWarkamStore.getState().attachments === attachments) clearAttachments();
          replaceTurn(assistantId, {
            pending: false,
            text: img.revised_prompt ? img.revised_prompt : "Generated image:",
            generatedImage: img,
          });
        })
        .catch((err: Error) =>
          replaceTurn(assistantId, {
            pending: false,
            error: err.message,
            errorStatus: err instanceof ApiError ? err.status : undefined,
          })
        );
      return;
    }

    const svgHint =
      isImgGen && !rasterReady
        ? "\n\nNo raster image-generation backend is configured yet. Briefly state that in one short sentence and IMMEDIATELY output a complete, compact, self-contained fenced ```svg``` artwork (under 12 lines, 4–7 simple colorful shapes/polygons/circles, explicit width, height, and viewBox; skip long multi-stop gradients so it finishes cleanly) right now. Output the SVG directly without asking first or suggesting Python/Pillow."
        : "";

    const cleanTurns = [...turns]
      .filter(
        (t) =>
          !t.pending &&
          !t.error &&
          t.text.trim().length > 0 &&
          !/\[(?:ProtectedPolicies|ActiveWorkingContext|CurrentObjective|ComputedOutput)\]|<\/?untrusted_data|\[end of text\]/.test(
            t.text
          )
      )
      .sort((a, b) => a.createdAt.localeCompare(b.createdAt))
      .slice(-40);

    const messagesPayload = cleanTurns.map((t) => {
      const attachNote = t.attachments?.length
        ? `\n[Attachments in this turn: ${t.attachments.map((a) => a.name).join(", ")}]`
        : "";
      return {
        role: t.role,
        content: `${t.text.slice(0, 2400)}${attachNote}`,
      };
    });

    const projectParts: string[] = [];
    if (activeProject) {
      projectParts.push(`Project name: ${activeProject.name}`);
      if (activeProject.description.trim()) {
        projectParts.push(`Description: ${activeProject.description.trim()}`);
      }
      if (activeProject.instructions?.trim()) {
        projectParts.push(`Project instructions:\n${activeProject.instructions.trim()}`);
      }
      if (activeProject.shareContext !== false) {
        const siblings = savedSessions
          .filter((s) => s.projectId === activeProject.id && s.id !== activeSessionId && s.turns.length > 0)
          .sort((a, b) => b.updatedAt.localeCompare(a.updatedAt))
          .slice(0, 5);
        if (siblings.length > 0) {
          const digests = siblings.map((s) => {
            const firstUser = s.turns.find((t) => t.role === "user")?.text.slice(0, 120) ?? "";
            const lastAsst = [...s.turns].reverse().find((t) => t.role === "assistant" && !t.error)?.text.slice(0, 180) ?? "";
            return `- ${s.title}: asked "${firstUser}"${lastAsst ? ` -> ${lastAsst}` : ""}`;
          });
          projectParts.push(`Recent sibling chats in this project:\n${digests.join("\n")}`);
        }
      }
    }
    const projectContextText = projectParts.length > 0 ? projectParts.join("\n\n") : undefined;

    const shareChats = activeProject?.shareContext !== false && /\b(chats?|conversations?|sessions?)\b/i.test(rawText);
    const crossChatsPayload = (shareChats ? savedSessions : [])
      .filter((s) => (s.projectId ?? null) === (activeProject?.id ?? null) && s.id !== activeSessionId && s.turns.length > 0)
      .sort((a, b) => b.updatedAt.localeCompare(a.updatedAt))
      .slice(0, 20)
      .map((s) => {
        const clean = s.turns.filter((t) => !t.pending && !t.error && t.text.trim().length > 0);
        const firstUser = clean.find((t) => t.role === "user")?.text.slice(0, 140) ?? "";
        const lastAsst = [...clean].reverse().find((t) => t.role === "assistant")?.text.slice(0, 180) ?? "";
        const preview = clean
          .slice(-6)
          .map((t) => `${t.role === "user" ? "User" : "Assistant"}: ${t.text.replace(/\s+/g, " ").slice(0, 220)}`)
          .join(" | ");
        return {
          id: s.id,
          title: s.title,
          project_id: s.projectId,
          updated_at: s.updatedAt,
          snippet: lastAsst ? `${firstUser} -> ${lastAsst}` : firstUser,
          messages_preview: preview.slice(0, 1100),
        };
      });

    void runMutation.mutateAsync(
      {
        objective: `${promptText}${svgHint}`,
        skills: skills?.map(s => s.id),
        peer_feedback: useWarkamStore.getState().peerFeedback,
        images: images.length ? images : undefined,
        intelligence_depth: intelligenceDepth,
        max_inference_calls: callLimit || undefined,
        preferred_provider: preferredProvider,
        output_format: outputFormat,
        syntax_check: useWarkamStore.getState().pythonSyntaxCheck ? true : undefined,
        web_research: webResearchRequested && !status?.privacy_strict ? true : undefined,
        search_provider: webResearchRequested && !status?.privacy_strict ? searchProvider : undefined,
        messages: messagesPayload.length > 0 ? messagesPayload : undefined,
        project_context: projectContextText,
        cross_chats: crossChatsPayload.length > 0 ? crossChatsPayload : undefined,
        history: messagesPayload
          .slice(-12)
          .map((m) => `${m.role} ${m.content.replace(/\s+/g, " ").slice(0, 700)}`)
          .join("\n"),
      }
    ).then(outcome => {
      if (useWarkamStore.getState().attachments === attachments) clearAttachments();
      if ("task_id" in outcome) {
        replaceTurn(assistantId,{runId:outcome.task_id});
      } else {
        replaceTurn(assistantId,{pending:false,text:outcome.output_text,outcome});
        setSelectedTaskId(outcome.task.id);
        for (const key of ["user-profile","memory","knowledge","context-preview","automation"]) {
          void qc.invalidateQueries({ queryKey: [key] });
        }
      }
    }).catch((err:Error) => replaceTurn(assistantId,{
      pending:false, error:err.message, errorStatus:err instanceof ApiError ? err.status : undefined,
    }));
  };

  const inspectedTurn: ChatTurn | undefined =
    turns.find((t) => t.id === inspectorTurnId) ??
    [...turns].reverse().find((t) => t.outcome);

  const eventLines = (eventsQuery.data?.recent ?? [])
    .slice(0, 30)
    .reverse()
    .map(
      (e) =>
        `[${e.severity.toUpperCase()}] ${e.source_subsystem || e.source || "kernel"} · ${e.kind}: ${e.message}`
    );

  const profileItems = userProfileQuery.data?.items ?? [];
  const profileName =
    userDisplayName.trim() ||
    profileItems.find((i) => i.category === "name" || i.category === "display_name")?.value ||
    "";

  const automationObjectives = automationQuery.data?.objectives ?? [];
  const visiblePersonalized = useMemo(() => {
    type PersonalizedOption = {
      id: string;
      label: string;
      title: string;
      prompt: string;
      icon: typeof Sparkles;
    };
    const pool: PersonalizedOption[] = [];
    if (!showStarterCards) return pool;

    const iconForCategory = (cat: string) => {
      switch (cat) {
        case "project":
          return FolderKanban;
        case "interest":
          return Compass;
        case "knowledge_gap":
          return Lightbulb;
        case "research":
          return FlaskConical;
        case "goal":
          return Target;
        default:
          return Sparkles;
      }
    };

    customStarters.forEach((s) => {
      pool.push({
        id: `custom_${s.id}`,
        label: "Shortcut",
        title: s.title,
        prompt: s.prompt,
        icon: Sparkles,
      });
    });

    profileItems.forEach((item, idx) => {
      const val = item.value.trim();
      if (!val) return;
      const variants = PROMPT_VARIANTS[item.category];
      if (!variants) return;
      const pick = variants[(effectiveSeed + idx) % variants.length];
      pool.push({
        id: `prof_${item.category}_${item.key}_${effectiveSeed}`,
        label: pick.label,
        title: val,
        prompt: pick.prompt(val),
        icon: iconForCategory(item.category),
      });
    });

    automationObjectives.forEach((obj, idx) => {
      const title = obj.title.trim();
      if (!title) return;
      if (pool.some((o) => o.title.toLowerCase() === title.toLowerCase())) return;
      const variants = PROMPT_VARIANTS.goal;
      const pick = variants[(effectiveSeed + idx) % variants.length];
      pool.push({
        id: `obj_${obj.id}_${effectiveSeed}`,
        label: pick.label,
        title,
        prompt: pick.prompt(title),
        icon: Target,
      });
    });

    return seededShuffle(pool, effectiveSeed).slice(0, 4);
  }, [showStarterCards, customStarters, profileItems, automationObjectives, effectiveSeed]);

  const chosenModel = status?.providers.find(p => p.available && p.id === preferredProvider);
  const readyModelLabel = preferredProvider === "auto" ? "Auto routing" : chosenModel?.model_name ?? "Select a model";

  const isEmptyHome = turns.length === 0;
  const insertStarter = (prompt: string) => {
    composerDraft.setState(({text}) => ({text: text ? text + "\n" + prompt : prompt}));
    document.querySelector<HTMLTextAreaElement>('textarea[aria-label="Objective composer"]')?.focus();
  };

  const contextTurnCount = turns.filter((t) => !t.pending && !t.error).length;
  const contextSummary =
    contextTurnCount > 0 || activeProject
      ? [
          contextTurnCount > 0 ? `${contextTurnCount} turn${contextTurnCount === 1 ? "" : "s"}` : null,
          activeProject ? `Project: ${activeProject.name}` : null,
        ]
          .filter(Boolean)
          .join(" · ")
      : undefined;

  const composerEl = (
    <div className="space-y-2">
      {pending && stopMut.error && <p role="alert" className="text-xs text-danger">{stopMut.error.message}</p>}
      {status?.emergency_stop_active && (
        <div className="flex justify-center">
          <Button
            size="sm"
            variant="danger"
            onClick={() => setActiveView("security")}
          >
            Tasks stopped · Review in Security
          </Button>
        </div>
      )}
      <UniversalComposer
        providers={status?.providers ?? []}
        busy={pending || runMutation.isPending}
        offline={!online || !!status?.emergency_stop_active}
        offlineOnly={status?.privacy_strict}
        contextSummary={contextSummary}
        onStop={runId && !stopMut.isPending ? () => stopMut.mutate(runId) : undefined}
        skills={skills}
        onSkillsChange={setSkills}
        onSubmit={handleSubmit}
      />
    </div>
  );

  const projectBarEl = activeProject ? (
    <div className="flex shrink-0 items-center justify-center px-4 pb-1 pt-2 text-xs">
      <div className="inline-flex max-w-full items-center gap-2 rounded-full border border-border/80 bg-surface/90 px-3 py-1 shadow-[var(--wk-shadow-card)]">
        <button
          type="button"
          onClick={() => {
            setSelectedProjectId(activeProject.id);
            setActiveView("projects");
          }}
          className="inline-flex min-w-0 items-center gap-1.5 font-medium text-text transition-colors hover:text-accent"
        >
          <span
            className="h-2 w-2 rounded-full"
            style={{ backgroundColor: activeProject.color }}
          />
          <span className="truncate">{activeProject.name}</span>
        </button>
        {activeSessionId && (
          <button
            type="button"
            aria-label="Detach chat from project"
            onClick={() => assignSessionProject(activeSessionId, null)}
            className="text-muted transition-colors hover:text-text"
          >
            <X className="h-3 w-3" />
          </button>
        )}
      </div>
    </div>
  ) : null;

  const chatPane = isEmptyHome ? (
    <div className="wk-chat flex h-full min-h-0 min-w-0 flex-1 flex-col">
      {projectBarEl}
      <div className="wk-welcome flex min-h-0 flex-1 flex-col items-center overflow-y-auto px-4 py-6">
        <div className="wk-home-content wk-enter my-auto flex w-full max-w-[720px] flex-col items-center text-center">
          <div className="wk-greeting flex w-full flex-col items-center">
          <img
            src="/logo.svg"
            alt="warkam"
            className="wk-hero-glow mb-4 h-16 w-16 object-contain"
          />
          <span className="wk-wordmark hidden">WARKAM</span>
          <h1 className="text-[27px] font-semibold leading-tight tracking-[-0.04em] text-text sm:text-[36px]">
            {greetingFor(profileName)}
          </h1>

          <button onClick={() => setActiveView("models")} className="wk-model-route mt-4 inline-flex max-w-full items-center gap-2 rounded-full border border-border bg-surface px-3 py-1.5 text-xs text-muted hover:text-text">
            <span className={online ? "h-2 w-2 shrink-0 rounded-full bg-verified" : "h-2 w-2 shrink-0 rounded-full bg-warn"}/>
            <span className="truncate">{online ? readyModelLabel : "Offline"}</span>
            <span className="shrink-0 border-l border-border pl-2 text-accent">Manage models</span>
          </button>
          </div>
          <div className="wk-home-dock mt-6 w-full text-left">{composerEl}</div>

          {visiblePersonalized.length > 0 ? (
            <div className="wk-starters mt-5 w-full space-y-2.5 text-left">
              <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                {visiblePersonalized.map((opt) => {
                  const Icon = opt.icon;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      onClick={() => insertStarter(opt.prompt)}
                      className="group rounded-xl border border-border/80 bg-surface/70 px-3.5 py-2.5 text-left transition-all duration-150 hover:border-muted/35 hover:bg-surface"
                    >
                      <div className="flex items-center gap-1.5 text-[10.5px] font-medium uppercase tracking-[0.06em] text-muted/85">
                        <Icon className="h-3 w-3 text-accent/80 transition-colors group-hover:text-accent" />
                        <span>{opt.label}</span>
                      </div>
                      <div className="mt-0.5 truncate text-[13px] font-medium text-text">
                        {opt.title}
                      </div>
                    </button>
                  );
                })}
              </div>
              <div className="flex justify-center">
                <button
                  type="button"
                  onClick={() => setLocalRefreshBump((n) => n + 1)}
                  className="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px] text-muted/80 transition-colors hover:bg-elevated/60 hover:text-text"
                >
                  <RefreshCw className="h-3 w-3" />
                  <span>Refresh options</span>
                </button>
              </div>
            </div>
          ) : (
            <>
              {showStarterCards && <div className="wk-shortcuts" aria-label="Draft a prompt">
                {[
                  { label: "Study", icon: GraduationCap, prompt: "Explain this step by step and quiz me on the key ideas: " },
                  { label: "Write", icon: PencilLine, prompt: "Help me write a clear draft about " },
                  { label: "Code", icon: Code2, prompt: "Help me debug this code and suggest a test: " },
                  { label: "Plan", icon: ListChecks, prompt: "Make a practical step-by-step plan for " },
                ].map(({ label, icon: Icon, prompt }) => (
                  <button type="button" key={label} onClick={() => insertStarter(prompt)}>
                    <Icon aria-hidden="true"/>{label}
                  </button>
                ))}
              </div>}
              <button
                type="button"
                onClick={() => setActiveView("settings")}
                className="wk-personalize mt-5 inline-flex items-center gap-1.5 rounded-full border border-border/80 bg-surface/60 px-3.5 py-1.5 text-xs text-muted transition-all duration-150 hover:border-muted/35 hover:bg-surface hover:text-text"
              >
                <UserRound className="h-3.5 w-3.5 text-accent" />
                <span>Personalize suggestions</span>
              </button>
            </>
          )}

          <p className="mt-5 hidden text-xs text-muted sm:block">
            {online ? "Enter to send · Shift + Enter for a new line" : "Reconnect to the local runtime to send a message."}
          </p>
        </div>
      </div>
    </div>
  ) : (
    <div className="wk-chat flex h-full min-h-0 min-w-0 flex-1 flex-col">
      {projectBarEl}
      <div
        ref={feedScrollRef}
        className="wk-feed relative flex-1 overflow-y-auto px-4 py-6"
        onScroll={e => {
          const el = e.currentTarget;
          const nearBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 120;
          followBottom.current = nearBottom;
          setShowJumpBottom(!nearBottom);
        }}
      >
        <div className={`mx-auto flex ${widthClass} flex-col gap-7`}>
          {[...turns]
            .sort((a, b) => a.createdAt.localeCompare(b.createdAt))
            .map((turn) => {
            if (turn.role === "user") {
              return (
                <div key={turn.id} className="wk-user-turn wk-enter flex justify-end" aria-label="You" role="group">
                  <div className="max-w-[82%] rounded-2xl border border-border/70 bg-elevated/90 px-4 py-2.5 text-[14.5px] leading-relaxed text-text shadow-[var(--wk-shadow-card)]">
                    <div className="whitespace-pre-wrap break-words">{turn.text}</div>
                    {turn.attachments && turn.attachments.length > 0 && (
                      <div className="mt-2 flex flex-wrap gap-1">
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
              const statusText = stopMut.isPending
                ? "Stopping…"
                : draft
                  ? "Generating answer…"
                  : step?.role
                    ? step.role
                    : formatStepKind(step?.kind);
              const latestSeq = liveSteps[liveSteps.length - 1]?.sequence;
              return (
                <div key={turn.id} className="wk-enter flex items-start gap-3">
                  <img
                    src="/logo.svg"
                    alt=""
                    aria-hidden="true"
                    className="mt-1 h-6 w-6 shrink-0 animate-pulse object-contain opacity-90"
                  />
                  <div className="min-w-0 flex-1 space-y-3">
                    <div className="overflow-hidden rounded-xl border border-border/80 bg-surface/65">
                      <div className="flex flex-wrap items-center gap-2 px-3 py-2 text-xs">
                        <div className="flex min-w-0 flex-1 items-center gap-2" role="status">
                          <span
                            aria-hidden="true"
                            className={`h-1.5 w-1.5 shrink-0 rounded-full ${
                              stopMut.isPending ? "bg-warn" : "animate-pulse bg-accent"
                            }`}
                          />
                          <span className="truncate font-medium text-text">{statusText}</span>
                          {step?.model && (
                            <span className="hidden truncate font-mono text-[10.5px] text-muted/80 sm:inline">
                              · {step.model}
                            </span>
                          )}
                          {step?.limit ? (
                            <span className="shrink-0 font-mono text-[10.5px] tabular-nums text-muted/80">
                              · {step.calls}/{step.limit}
                            </span>
                          ) : null}
                        </div>
                        {runId && (
                          <button
                            type="button"
                            aria-expanded={stepsOpen}
                            aria-controls="live-steps-timeline"
                            onClick={() => setStepsOpen((open) => !open)}
                            className="inline-flex shrink-0 items-center gap-1 rounded-md px-2 py-1 text-[11.5px] font-medium text-accent transition-colors hover:bg-elevated/75"
                          >
                            {stepsOpen ? (
                              <ChevronDown className="h-3.5 w-3.5" />
                            ) : (
                              <ChevronRight className="h-3.5 w-3.5" />
                            )}
                            <span>{stepsOpen ? "Hide live steps" : "View live steps"}</span>
                            {liveSteps.length > 0 && (
                              <span className="rounded bg-elevated px-1.5 py-0.5 font-mono text-[10px] tabular-nums text-muted">
                                {liveSteps.length}
                              </span>
                            )}
                          </button>
                        )}
                      </div>

                      {stepsOpen && (
                        <div
                          id="live-steps-timeline"
                          className="border-t border-border/60 bg-bg/50 px-3 py-2"
                        >
                          {liveSteps.length === 0 ? (
                            <p className="py-1 text-xs text-muted">
                              Waiting for first recorded event…
                            </p>
                          ) : (
                            <ol className="max-h-52 space-y-1.5 overflow-y-auto pr-1 text-xs">
                              {liveSteps.map((s) => {
                                const isLatest = s.sequence === latestSeq;
                                const dotClass =
                                  s.severity === "error"
                                    ? "bg-danger"
                                    : s.severity === "warn"
                                      ? "bg-warn"
                                      : isLatest
                                        ? "animate-pulse bg-accent"
                                        : "bg-verified/80";
                                return (
                                  <li
                                    key={s.sequence}
                                    className="flex items-start gap-2.5 leading-snug"
                                  >
                                    <span className="mt-[2px] w-7 shrink-0 font-mono text-[10.5px] tabular-nums text-muted/70">
                                      #{s.sequence}
                                    </span>
                                    <span
                                      aria-hidden="true"
                                      className={`mt-[5px] h-1.5 w-1.5 shrink-0 rounded-full ${dotClass}`}
                                    />
                                    <div className="min-w-0 flex-1">
                                      <span className={isLatest ? "font-medium text-text" : "text-text/85"}>
                                        {formatStepKind(s.kind)}
                                      </span>
                                      {(s.role || s.model || s.limit) && (
                                        <span className="ml-1.5 font-mono text-[10.5px] text-muted">
                                          {[
                                            s.role,
                                            s.model,
                                            s.limit ? `call ${s.calls}/${s.limit}` : null,
                                          ]
                                            .filter(Boolean)
                                            .join(" · ")}
                                        </span>
                                      )}
                                      {s.message && (
                                        <div className="mt-0.5 break-words text-[11px] text-muted">
                                          {s.message}
                                        </div>
                                      )}
                                    </div>
                                    <span className="hidden shrink-0 font-mono text-[10px] text-muted/60 sm:inline">
                                      {s.source ?? ""}
                                    </span>
                                    <span className="shrink-0 font-mono text-[10.5px] tabular-nums text-muted/70">
                                      {formatStepTime(s.timestamp)}
                                    </span>
                                  </li>
                                );
                              })}
                            </ol>
                          )}
                        </div>
                      )}
                    </div>

                    {draft && (
                      <div
                        data-live-answer
                        className="break-words text-[14.5px] leading-[1.68] text-text [overflow-wrap:anywhere]"
                      >
                        <SafeProse
                          content={draft}
                          streaming
                          onOpenInStudio={(code, lang) => {
                            setStudioCode(code);
                            useWarkamStore.getState().setStudioLanguage(lang);
                            setActiveView("studio");
                          }}
                        />
                        <span
                          aria-hidden="true"
                          className="ml-0.5 inline-block h-3.5 w-1.5 animate-pulse rounded-full bg-accent align-middle"
                        />
                      </div>
                    )}
                  </div>
                </div>
              );
            }
            if (turn.error) {
              const isTimeout = /timed out|timeout|budget exhausted/i.test(turn.error);
              const isPolicy = turn.errorStatus === 403 || turn.errorStatus === 423;
              const prevUser = [...turns]
                .slice(0, turns.findIndex((t) => t.id === turn.id))
                .reverse()
                .find((t) => t.role === "user");
              const errSteps = turn.steps ?? [];
              const showErrSteps = expandedStepsTurnId === turn.id;
              return (
                <div key={turn.id} className="wk-enter flex items-start gap-3">
                  <img
                    src="/logo.svg"
                    alt=""
                    aria-hidden="true"
                    className="mt-0.5 h-6 w-6 shrink-0 object-contain opacity-75"
                  />
                  <div className="min-w-0 flex-1 space-y-2 rounded-xl border border-danger/35 bg-danger/10 px-4 py-3 text-xs text-text">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <span className="text-sm font-medium text-danger">
                        {isPolicy
                          ? "Blocked by safety / permission boundary"
                          : isTimeout
                            ? "Generation timed out"
                            : "Execution failed"}
                      </span>
                      <div className="flex items-center gap-1.5">
                        {errSteps.length > 0 && (
                          <button
                            type="button"
                            onClick={() => setExpandedStepsTurnId(showErrSteps ? null : turn.id)}
                            className="rounded border border-danger/30 px-2 py-0.5 text-[11px] text-danger hover:bg-danger/15"
                          >
                            {showErrSteps ? "Hide steps" : `Steps (${errSteps.length})`}
                          </button>
                        )}
                        {prevUser && (
                          <button
                            type="button"
                            onClick={() => handleSubmit(prevUser.text)}
                            className="inline-flex items-center gap-1 rounded border border-border bg-bg px-2 py-0.5 text-[11px] font-medium text-text hover:border-accent/50 hover:text-accent"
                          >
                            <RefreshCw className="h-3 w-3" /> Retry
                          </button>
                        )}
                      </div>
                    </div>
                    <ol className="list-decimal space-y-1 pl-5 text-[12px] text-text/90">
                      <li>
                        <strong className="text-danger">Error:</strong> {turn.error}
                        {turn.errorStatus ? ` (HTTP ${turn.errorStatus})` : ""}
                      </li>
                      <li>
                        <strong>Likely cause:</strong>{" "}
                        {isPolicy
                          ? "Action crossed an active safety, offline, privacy, or workspace policy."
                          : isTimeout
                            ? "Local model decode exceeded the task wall-time budget (often CPU-only llama.cpp or long output)."
                            : "Provider connection error, model mismatch, or runtime interruption."}
                      </li>
                      <li>
                        <strong>Suggested fix:</strong>{" "}
                        {isPolicy
                          ? "Review Security permissions or switch workspace mode if intentional."
                          : isTimeout
                            ? "Switch to Quick/Adaptive depth, enable GPU Vulkan offload (WARKAM_LLAMA_NGL=99), or select Ollama / a faster model."
                            : "Check active model in Models, verify server status, and click Retry."}
                      </li>
                    </ol>
                    {showErrSteps && errSteps.length > 0 && (
                      <ol className="max-h-48 space-y-1 overflow-auto rounded border border-border/60 bg-bg/80 p-2 font-mono text-[10.5px] text-muted">
                        {errSteps.map((s) => (
                          <li key={s.sequence}>
                            #{s.sequence} [{s.severity ?? "info"}] {formatStepKind(s.kind)}
                            {s.message ? ` — ${s.message}` : ""}
                          </li>
                        ))}
                      </ol>
                    )}
                  </div>
                </div>
              );
            }
            const o = turn.outcome;
            const reports = o?.task.grading_reports ?? [];
            const score = reports.length ? reports[reports.length - 1].aggregate_score : undefined;
            const statusVal = o?.proof.status ?? "";
            const isVerified = statusVal === "verified_complete";

            const hasToolsOrCheckpoints =
              Boolean(
                o?.task.execution_graph.nodes.some(
                  (n) => n.id.startsWith("tool") || n.id.startsWith("n_tool")
                )
              ) || (o?.task.checkpoints.length ?? 0) > 1;
            const showElevatedStatus = Boolean(o && statusVal);

            return (
              <div key={turn.id} className="wk-assistant-turn wk-enter group flex items-start gap-3" aria-label="WARKAM" role="group">
                <img
                  src="/logo.svg"
                  alt=""
                  aria-hidden="true"
                  className="mt-0.5 h-6 w-6 shrink-0 object-contain"
                />
                <div className="min-w-0 flex-1 space-y-2.5">
                  {turn.generatedImage ? (
                    <div className="space-y-2">
                      {turn.text && (
                        <div className="text-[14px] text-muted">{turn.text}</div>
                      )}
                      <img
                        src={`data:${turn.generatedImage.mime_type};base64,${turn.generatedImage.image_base64}`}
                        alt={turn.text || "Generated raster image"}
                        className="max-h-96 rounded-xl border border-border bg-bg"
                      />
                      <div className="flex flex-wrap items-center gap-2 font-mono text-[11px] text-muted">
                        <span>
                          {turn.generatedImage.provider} · {turn.generatedImage.model} ·{" "}
                          {turn.generatedImage.latency_ms}ms
                        </span>
                        <a
                          download="warkam-generated.png"
                          href={`data:${turn.generatedImage.mime_type};base64,${turn.generatedImage.image_base64}`}
                          className="text-accent hover:underline"
                        >
                          Download
                        </a>
                      </div>
                    </div>
                  ) : (
                    <div className="wk-answer text-text">
                      <SafeProse
                        content={turn.text}
                        onOpenInStudio={(code, lang) => {
                          setStudioCode(code);
                          useWarkamStore.getState().setStudioLanguage(lang);
                          setActiveView("studio");
                        }}
                        onRunAction={(prompt) => handleSubmit(prompt)}
                        onSaveMemory={(title, content) => {
                          void warkamApi
                            .addMemory({
                              title,
                              content,
                              kind: "procedural",
                              epistemic_status: "user_preference",
                              pinned: false,
                            })
                            .then(() => {
                              setSavedTurnId(turn.id);
                              void qc.invalidateQueries({ queryKey: ["memory"] });
                              void qc.invalidateQueries({ queryKey: ["context-preview"] });
                              window.setTimeout(
                                () => setSavedTurnId((c) => (c === turn.id ? null : c)),
                                1800
                              );
                            });
                        }}
                      />
                    </div>
                  )}

                  {turn.svgFallback && (
                    <button
                      type="button"
                      onClick={() => setActiveView("models")}
                      className="inline-flex items-center gap-1.5 rounded-full border border-border/80 bg-surface/70 px-2.5 py-1 text-[11px] text-muted transition-colors hover:border-accent/40 hover:text-accent"
                    >
                      <span>Vector SVG preview · Configure a raster image backend in Models</span>
                    </button>
                  )}

                  {turn.browserApproval && (
                    <div
                      role="region"
                      aria-label="Built-in browser permission request"
                      className="rounded-xl border border-accent/40 bg-surface/85 p-3 text-xs"
                    >
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex min-w-0 items-center gap-2 font-medium text-text">
                          <Globe className="h-4 w-4 shrink-0 text-accent" />
                          <span className="truncate">{turn.browserApproval.intent.actionLabel}</span>
                        </div>
                        <Badge
                          variant={
                            turn.browserApproval.status === "approved"
                              ? "verified"
                              : turn.browserApproval.status === "denied"
                                ? "outline"
                                : "warn"
                          }
                        >
                          {turn.browserApproval.status === "approved"
                            ? "Allowed"
                            : turn.browserApproval.status === "denied"
                              ? "Denied"
                              : "Awaiting Approval"}
                        </Badge>
                      </div>
                      <p className="mt-1 text-[11px] text-muted">
                        Runs in an isolated ephemeral Chrome/Edge profile with zero access to your
                        personal cookies or accounts. Stops automatically on CAPTCHAs.
                      </p>
                      {turn.browserApproval.status === "pending" && (
                        <div className="mt-2.5 flex flex-wrap items-center gap-2">
                          <Button
                            size="sm"
                            className="h-7 px-3 text-[11px]"
                            onClick={() => {
                              const ba = turn.browserApproval!;
                              void executeBrowserIntent(turn.id, ba.intent, ba.commandText);
                            }}
                          >
                            Allow &amp; Open Browser
                          </Button>
                          <Button
                            size="sm"
                            variant="secondary"
                            className="h-7 px-3 text-[11px]"
                            onClick={() => {
                              const ba = turn.browserApproval!;
                              setBrowserSessionAllowed(true);
                              void executeBrowserIntent(turn.id, ba.intent, ba.commandText);
                            }}
                          >
                            Allow This Session
                          </Button>
                          <Button
                            size="sm"
                            variant="ghost"
                            className="h-7 px-2.5 text-[11px]"
                            onClick={() => {
                              replaceTurn(turn.id, {
                                text: "Cancelled — I did not open the built-in browser.",
                                browserApproval: { ...turn.browserApproval!, status: "denied" },
                              });
                            }}
                          >
                            Deny
                          </Button>
                        </div>
                      )}
                    </div>
                  )}

                  {!o && turn.text && isTtsSupported() && voiceSettings.enabled && (
                    <div className="flex flex-wrap items-center gap-1.5 pt-0.5">
                      <button
                        type="button"
                        onClick={() => {
                          if (speakingTurnId === turn.id) {
                            stopSpeaking();
                            setSpeakingTurnId(null);
                          } else {
                            setSpeakingTurnId(turn.id);
                            speakText(turn.text, voiceSettings, () =>
                              setSpeakingTurnId((c) => (c === turn.id ? null : c))
                            );
                          }
                        }}
                        className="inline-flex h-7 items-center gap-1 rounded-md px-2 text-[11.5px] text-muted transition-colors hover:bg-elevated/80 hover:text-text"
                      >
                        {speakingTurnId === turn.id ? (
                          <VolumeX className="h-3.5 w-3.5 text-accent" />
                        ) : (
                          <Volume2 className="h-3.5 w-3.5" />
                        )}
                        <span>{speakingTurnId === turn.id ? "Stop" : "Speak"}</span>
                      </button>
                      {turn.browserApproval?.status === "approved" && (
                        <button
                          type="button"
                          onClick={() => setBrowserPanelOpen(!browserPanelOpen)}
                          className="inline-flex h-7 items-center gap-1 rounded-md px-2 text-[11.5px] text-muted transition-colors hover:bg-elevated/80 hover:text-accent"
                        >
                          <Globe className="h-3.5 w-3.5" />
                          <span>{browserPanelOpen ? "Hide Browser" : "Show Browser"}</span>
                        </button>
                      )}
                    </div>
                  )}

                  {(() => {
                    const toolItems = o?.chat_tool_results?.length
                      ? o.chat_tool_results.map((r, idx) => ({
                          key: `${turn.id}:tr:${idx}`,
                          tool: r.tool,
                          ok: r.ok,
                          summary: r.summary,
                          detail: JSON.stringify(r.data, null, 2),
                        }))
                      : (o?.task.evidence_references ?? [])
                          .filter(
                            (ev) =>
                              ev.source_artifact_ref === "chat_tool_ok" ||
                              ev.source_artifact_ref === "chat_tool_err"
                          )
                          .map((ev) => ({
                            key: `${turn.id}:ev:${ev.id}`,
                            tool: ev.source.replace(/^tool:/, ""),
                            ok: ev.source_artifact_ref === "chat_tool_ok",
                            summary: ev.summary,
                            detail: ev.summary,
                          }));
                    if (toolItems.length === 0) return null;
                    return (
                      <div className="space-y-1.5 pt-0.5">
                        <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
                          <span className="text-muted">Tools:</span>
                          {toolItems.map((it) => {
                            const open = expandedToolKey === it.key;
                            return (
                              <button
                                key={it.key}
                                type="button"
                                onClick={() => setExpandedToolKey(open ? null : it.key)}
                                className={`inline-flex items-center gap-1 rounded-full border px-2 py-0.5 font-mono transition-colors ${
                                  it.ok
                                    ? "border-verified/40 bg-verified/10 text-verified hover:bg-verified/20"
                                    : "border-warn/40 bg-warn/10 text-warn hover:bg-warn/20"
                                }`}
                              >
                                <span>{it.ok ? "✓" : "!"}</span>
                                <span>{it.tool}</span>
                              </button>
                            );
                          })}
                        </div>
                        {toolItems
                          .filter((it) => it.key === expandedToolKey)
                          .map((it) => (
                            <div
                              key={`${it.key}:panel`}
                              className="max-h-52 overflow-auto rounded-control border border-border bg-bg p-2.5 text-[11px]"
                            >
                              <div className="mb-1 font-medium text-text">{it.summary}</div>
                              <pre className="whitespace-pre-wrap font-mono text-[10.5px] text-muted">
                                {it.detail}
                              </pre>
                            </div>
                          ))}
                      </div>
                    );
                  })()}

                  {!!o?.task.evidence_references?.some(
                    (ev) => ev.source_artifact_ref === "web_source" && /^https:\/\//.test(ev.source)
                  ) && (
                    <div className="flex flex-wrap items-center gap-1.5 pt-0.5 text-[11.5px]">
                      <span className="text-muted">Sources:</span>
                      {o.task.evidence_references
                        .filter(
                          (ev) =>
                            ev.source_artifact_ref === "web_source" &&
                            /^https:\/\//.test(ev.source)
                        )
                        .map((ev) => (
                          <a
                            key={ev.id}
                            href={ev.source}
                            target="_blank"
                            rel="noopener noreferrer"
                            className="inline-flex items-center gap-1 rounded-full border border-border/80 bg-surface/75 px-2.5 py-0.5 text-accent transition-colors hover:border-accent/40 hover:bg-elevated/70"
                          >
                            <span>{ev.summary}</span>
                          </a>
                        ))}
                    </div>
                  )}

                  {!!o?.task.inference_config.applied_skills?.length && (
                    <button
                      type="button"
                      aria-label="Applied skills"
                      title="View skill plan in Observer"
                      className="block max-w-full text-left text-xs leading-5 text-muted hover:text-accent"
                      onClick={() => { setSelectedTaskId(o.task.id); setActiveView("observer"); }}
                    >
                      Skills · {o.task.inference_config.applied_skills.join(" → ")}
                    </button>
                  )}
                  {statusVal === "awaiting_authorization" && (
                    <div role="note" className="rounded-control border border-warn/40 bg-warn/5 px-3 py-2 text-xs leading-5 text-text">
                      <strong>Review required.</strong> Check the evidence with a qualified reviewer before acting.
                      <button type="button" className="ml-2 underline underline-offset-2"
                        onClick={() => setInspectorTurnId(turn.id)}>Inspect evidence</button>
                    </div>
                  )}
                  {o && (
                    <div className="wk-reply-tools flex flex-wrap items-center gap-1.5 pt-0.5" role="group" aria-label="Reply actions">
                      {showElevatedStatus && (
                        <Badge variant={statusBadgeVariant(o.proof.status)}>
                          {isVerified ? <CheckCircle2 className="h-3 w-3" /> : null}
                          {isVerified ? "Verified" : o.proof.status.replace(/_/g, " ")}
                        </Badge>
                      )}
                      <button
                        type="button"
                        onClick={() => handleCopy(turn.id, turn.text)}
                        className="inline-flex h-7 items-center gap-1 rounded-md px-2 text-[11.5px] text-muted transition-colors hover:bg-elevated/80 hover:text-text"
                        aria-label={copiedTurnId === turn.id ? "Copied" : "Copy reply"}
                        title="Copy reply"
                      >
                        {copiedTurnId === turn.id ? (
                          <Check className="h-3.5 w-3.5 text-verified" />
                        ) : (
                          <Copy className="h-3.5 w-3.5" />
                        )}
                        <span>{copiedTurnId === turn.id ? "Copied" : "Copy"}</span>
                      </button>
                      {isTtsSupported() && voiceSettings.enabled && (
                        <button
                          type="button"
                          onClick={() => {
                            if (speakingTurnId === turn.id) {
                              stopSpeaking();
                              setSpeakingTurnId(null);
                            } else {
                              setSpeakingTurnId(turn.id);
                              speakText(turn.text, voiceSettings, () =>
                                setSpeakingTurnId((c) => (c === turn.id ? null : c))
                              );
                            }
                          }}
                          className="inline-flex h-7 items-center gap-1 rounded-md px-2 text-[11.5px] text-muted transition-colors hover:bg-elevated/80 hover:text-text"
                          aria-label={speakingTurnId === turn.id ? "Stop reading" : "Read aloud"}
                          aria-pressed={speakingTurnId === turn.id}
                          title="Read aloud using free local speech synthesis"
                        >
                          {speakingTurnId === turn.id ? (
                            <VolumeX className="h-3.5 w-3.5 text-accent" />
                          ) : (
                            <Volume2 className="h-3.5 w-3.5" />
                          )}
                          <span className="hidden sm:inline">
                            {speakingTurnId === turn.id ? "Stop" : "Speak"}
                          </span>
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() => setInspectorTurnId(turn.id)}
                        className="inline-flex h-7 items-center gap-1 rounded-md px-2 text-[11.5px] text-muted transition-colors hover:bg-elevated/80 hover:text-text"
                        title="Inspect Observer evidence & task proof"
                      >
                        <Eye className="h-3.5 w-3.5" />
                        <span>
                          {showElevatedStatus && score != null
                            ? `Observer ${formatPct(score)}`
                            : "Inspect"}
                        </span>
                      </button>
                      {turn.steps && turn.steps.length > 0 && (
                        <button
                          type="button"
                          onClick={() =>
                            setExpandedStepsTurnId(expandedStepsTurnId === turn.id ? null : turn.id)
                          }
                          className="inline-flex h-7 items-center gap-1 rounded-md px-2 text-[11.5px] text-muted transition-colors hover:bg-elevated/80 hover:text-text"
                          aria-expanded={expandedStepsTurnId === turn.id}
                          title="Show progressive numbered execution steps"
                        >
                          <ListChecks className="h-3.5 w-3.5" />
                          <span>Steps ({turn.steps.length})</span>
                        </button>
                      )}
                      <details className="wk-reply-extra">
                        <summary><ChevronDown aria-hidden="true" className="h-4 w-4"/>More</summary>
                        <div role="group" aria-label="More reply actions">
                      <button
                        type="button"
                        onClick={() =>
                          handleSubmit(
                            `Make a mindmap summarizing your previous response in a \`\`\`mindmap\`\`\` block.`
                          )
                        }
                        className="inline-flex h-7 items-center gap-1 rounded-md px-2 text-[11.5px] text-muted transition-colors hover:bg-elevated/80 hover:text-accent"
                        title="Visualize as interactive mindmap"
                      >
                        <Network className="h-3.5 w-3.5" />
                        <span>Mindmap</span>
                      </button>
                      <button
                        type="button"
                        onClick={() =>
                          handleSubmit(
                            `Create a flowchart of your previous response in a \`\`\`flowchart\`\`\` block.`
                          )
                        }
                        className="inline-flex h-7 items-center gap-1 rounded-md px-2 text-[11.5px] text-muted transition-colors hover:bg-elevated/80 hover:text-verified"
                        title="Visualize as interactive flowchart"
                      >
                        <GitBranch className="h-3.5 w-3.5" />
                        <span>Flowchart</span>
                      </button>
                      <button
                        type="button"
                        onClick={() =>
                          handleSubmit(
                            `Extract an action checklist from your previous response in an \`\`\`actions\`\`\` block.`
                          )
                        }
                        className="inline-flex h-7 items-center gap-1 rounded-md px-2 text-[11.5px] text-muted transition-colors hover:bg-elevated/80 hover:text-text"
                        title="Convert to interactive action checklist"
                      >
                        <ListChecks className="h-3.5 w-3.5" />
                        <span>Checklist</span>
                      </button>
                      <button
                        type="button"
                        onClick={() => {
                          void warkamApi
                            .addMemory({
                              title: turn.text.slice(0, 48).replace(/\s+/g, " ").trim() || "Saved reply",
                              content: turn.text.slice(0, 2000),
                              kind: "semantic",
                              epistemic_status: "provisional_finding",
                            })
                            .then(() => {
                              setSavedTurnId(turn.id);
                              void qc.invalidateQueries({ queryKey: ["memory"] });
                              void qc.invalidateQueries({ queryKey: ["context-preview"] });
                              window.setTimeout(
                                () => setSavedTurnId((c) => (c === turn.id ? null : c)),
                                1800
                              );
                            });
                        }}
                        className="inline-flex h-7 items-center gap-1 rounded-md px-2 text-[11.5px] text-muted transition-colors hover:bg-elevated/80 hover:text-text"
                        title="Save this reply to local memory"
                      >
                        <Save className="h-3.5 w-3.5" />
                        <span>
                          {savedTurnId === turn.id ? "Saved" : "Save"}
                        </span>
                      </button>
                      {hasToolsOrCheckpoints && (
                        <button
                          type="button"
                          onClick={() => rollbackMutation.mutate(o.task.id)}
                          disabled={rollbackMutation.isPending}
                          className="inline-flex h-7 items-center gap-1 rounded-md px-2 text-[11.5px] text-muted transition-colors hover:bg-elevated/80 hover:text-text disabled:opacity-45"
                          title="Rollback to previous checkpoint"
                        >
                          <RotateCcw className="h-3.5 w-3.5" />
                          <span>Rollback</span>
                        </button>
                      )}
                        </div>
                      </details>
                      <span className="ml-auto font-mono text-[10.5px] text-muted/60">
                        {o.inference_model}
                      </span>
                    </div>
                  )}
                  {turn.steps && turn.steps.length > 0 && expandedStepsTurnId === turn.id && (
                    <ol className="max-h-56 space-y-1.5 overflow-auto rounded-control border border-border/70 bg-bg/70 p-2.5 text-xs">
                      {turn.steps.map((s) => (
                        <li key={s.sequence} className="flex items-start gap-2 leading-snug">
                          <span className="mt-0.5 w-7 shrink-0 font-mono text-[10.5px] tabular-nums text-muted/70">
                            #{s.sequence}
                          </span>
                          <span
                            className={`mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full ${
                              s.severity === "error"
                                ? "bg-danger"
                                : s.severity === "warn"
                                  ? "bg-warn"
                                  : "bg-verified/80"
                            }`}
                          />
                          <div className="min-w-0 flex-1">
                            <span className="font-medium text-text">{formatStepKind(s.kind)}</span>
                            {s.message && (
                              <div className="break-words text-[11px] text-muted">{s.message}</div>
                            )}
                          </div>
                          <span className="shrink-0 font-mono text-[10px] text-muted/60">
                            {formatStepTime(s.timestamp)}
                          </span>
                        </li>
                      ))}
                    </ol>
                  )}
                </div>
              </div>
            );
          })}
          <div ref={feedEndRef} />
        </div>
      </div>

      <div className="wk-chat-dock relative shrink-0 bg-gradient-to-t from-bg via-bg to-transparent px-4 pb-4 pt-2">
        {showJumpBottom && (
          <button
            type="button"
            onClick={() => feedEndRef.current?.scrollIntoView({ behavior: "smooth", block: "end" })}
            className="absolute -top-3 right-5 z-20 rounded-full border border-border bg-elevated px-3 py-1 text-[11px] font-medium text-text shadow-[var(--wk-shadow-card)] transition-colors hover:border-accent/50 hover:text-accent"
          >
            Jump to latest ↓
          </button>
        )}
        <div className={`mx-auto ${widthClass}`}>
          {browserPanelOpen && (
            <div className="mb-1.5 flex flex-wrap items-center justify-between gap-2 px-1 text-[11px] text-muted">
              <span className="inline-flex items-center gap-1.5 text-accent">
                <Globe className="h-3 w-3" />
                Side-by-side browser active — type or speak commands below
              </span>
              <div className="flex items-center gap-3">
                <button
                  type="button"
                  onClick={() => setActiveView("settings")}
                  className="hover:text-text"
                >
                  Voice: {voiceSettings.language}
                </button>
                <button
                  type="button"
                  onClick={() => setBrowserPanelOpen(false)}
                  className="hover:text-text"
                >
                  Hide panel
                </button>
              </div>
            </div>
          )}
          {composerEl}
        </div>
      </div>
    </div>
  );

  // Keep multi-pane layouts on wider displays. Preserve the saved desktop choice.
  const [compact, setCompact] = useState(() => matchMedia("(max-width: 767px)").matches);
  useEffect(() => {
    const small = matchMedia("(max-width: 767px)");
    const resize = () => setCompact(small.matches);
    small.addEventListener("change", resize);
    return () => small.removeEventListener("change", resize);
  }, []);
  const lastBrowserReply = [...turns]
    .reverse()
    .find((t) => t.role === "assistant" && t.browserApproval)?.text;

  const withBrowserSplit = (node: JSX.Element) => {
    if (!browserPanelOpen) return node;
    return (
      <div className="grid h-full min-h-0 grid-cols-1 min-[840px]:grid-cols-[minmax(300px,0.88fr)_minmax(420px,1.25fr)]">
        <div className="min-h-0 min-w-0 overflow-hidden">{node}</div>
        <div className="min-h-[360px] min-w-0 min-[840px]:min-h-0">
          <BrowserSidePanel
            syncTick={browserSyncTick}
            fullscreenSignal={browserFsSignal}
            lastReply={lastBrowserReply}
            onCommand={(cmd) => handleSubmit(cmd)}
            onClose={() => setBrowserPanelOpen(false)}
          />
        </div>
      </div>
    );
  };

  if (workspaceLayout === "conversational" || compact) {
    return withBrowserSplit(
      <div className="relative flex h-full min-h-0">
        {chatPane}
        {inspectorTurnId && inspectedTurn?.outcome && (
          <aside className="absolute inset-y-0 right-0 z-20 flex w-[min(94vw,400px)] flex-col border-l border-border/80 bg-surface shadow-[var(--wk-shadow-pop)] xl:static xl:shadow-none">
            <div className="flex h-14 shrink-0 items-center justify-between border-b border-border/70 px-4">
              <span className="text-[11px] font-semibold uppercase tracking-[0.08em] text-muted">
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
    return withBrowserSplit(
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
                <TabsTrigger value="code">Code</TabsTrigger>
                {previewKind(studioLanguage, studioCode) && <TabsTrigger value="preview">Preview</TabsTrigger>}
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
                height="100%"
              />
            </TabsContent>
            <TabsContent value="preview" className="min-h-0 flex-1 overflow-y-auto">
              <LivePreview key={studioLanguage} studio language={studioLanguage} code={studioCode}/>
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

  return withBrowserSplit(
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
