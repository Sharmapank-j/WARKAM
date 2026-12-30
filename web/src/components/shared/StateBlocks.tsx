import {
  AlertTriangle,
  Check,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  Code2,
  Copy,
  Database,
  Download,
  ExternalLink,
  Eye,
  Lock,
  Loader2,
  Maximize2,
  Minimize2,
  Monitor,
  Play,
  Presentation,
  RefreshCw,
  ShieldCheck,
  Smartphone,
  Tablet,
  WifiOff,
} from "lucide-react";
import { useMemo, useState } from "react";
import { warkamApi } from "@/lib/api";
import { parseSlideDeckJson, parseWatMetadata } from "@/lib/previewHelpers";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import {
  ActionChecklistBlock,
  FlowchartBlock,
  MindmapBlock,
  TimelineBlock,
} from "./VisualBlocks";
import { cn } from "@/lib/utils";

export function LoadingState({ label = "Loading live data..." }: { label?: string }) {
  return (
    <div className="flex items-center gap-2 rounded-card border border-border bg-surface px-4 py-6 text-sm text-muted">
      <Loader2 className="h-4 w-4 animate-spin text-accent" />
      <span>{label}</span>
    </div>
  );
}

export function EmptyState({
  title,
  description,
  action,
}: {
  title: string;
  description: string;
  action?: React.ReactNode;
}) {
  return (
    <div className="flex flex-col items-start gap-2 rounded-card border border-dashed border-border bg-surface/60 px-5 py-6">
      <div className="flex items-center gap-2 text-sm font-medium text-text">
        <Database className="h-4 w-4 text-muted" />
        <span>{title}</span>
      </div>
      <p className="max-w-xl text-xs text-muted">{description}</p>
      {action ? <div className="pt-1">{action}</div> : null}
    </div>
  );
}

export function ErrorState({
  message,
  status,
  onRetry,
}: {
  message: string;
  status?: number;
  onRetry?: () => void;
}) {
  const isPerm = status === 403 || status === 423;
  return (
    <div
      className={cn(
        "flex flex-col gap-2 rounded-card border px-4 py-4 text-sm",
        isPerm
          ? "border-warn/50 bg-warn/10 text-warn"
          : "border-danger/50 bg-danger/10 text-danger"
      )}
    >
      <div className="flex items-center gap-2 font-medium">
        {isPerm ? <Lock className="h-4 w-4" /> : <AlertTriangle className="h-4 w-4" />}
        <span>{isPerm ? "Permission or Safety Boundary Denied" : "Request Failed"}</span>
        {status ? <Badge variant="outline">HTTP {status}</Badge> : null}
      </div>
      <p className="text-xs opacity-90">{message}</p>
      {onRetry ? (
        <div>
          <Button size="sm" variant="secondary" onClick={onRetry}>
            <RefreshCw className="h-3.5 w-3.5" /> Retry
          </Button>
        </div>
      ) : null}
    </div>
  );
}

export function OfflineBanner({ onRetry }: { onRetry?: () => void }) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-2 border-b border-warn/40 bg-warn/10 px-4 py-2 text-xs text-warn">
      <div className="flex items-center gap-2">
        <WifiOff className="h-3.5 w-3.5" />
        <span>Local Rust backend unreachable or browser offline. Cached UI remains accessible; execution actions pause until reconnected.</span>
      </div>
      {onRetry ? (
        <Button size="sm" variant="secondary" onClick={onRetry}>
          Reconnect
        </Button>
      ) : null}
    </div>
  );
}

export function CapabilityTag({
  kind,
  text,
}: {
  kind: "live" | "local" | "experimental" | "interface-only" | "unavailable" | "mock";
  text?: string;
}) {
  const map = {
    live: { label: text ?? "Live Backend", variant: "verified" as const },
    local: { label: text ?? "Local Only", variant: "accent" as const },
    experimental: { label: text ?? "Experimental", variant: "warn" as const },
    "interface-only": { label: text ?? "Interface-Only", variant: "warn" as const },
    unavailable: { label: text ?? "Unavailable", variant: "outline" as const },
    mock: { label: text ?? "Preview / Synthetic", variant: "warn" as const },
  };
  const cfg = map[kind];
  return <Badge variant={cfg.variant}>{cfg.label}</Badge>;
}

export function MeterBar({
  label,
  valueText,
  percent,
  accentClass = "bg-accent",
}: {
  label: string;
  valueText: string;
  percent: number | null;
  accentClass?: string;
}) {
  const p = percent == null || !Number.isFinite(percent) ? 0 : Math.max(0, Math.min(100, percent));
  return (
    <div className="flex flex-col gap-2 rounded-xl border border-border/80 bg-bg p-3">
      <div className="flex items-center justify-between gap-2 text-xs">
        <span className="text-muted">{label}</span>
        <span className="font-mono font-medium tabular-nums text-text">{valueText}</span>
      </div>
      <div className="h-1.5 w-full overflow-hidden rounded-full bg-elevated">
        <div
          className={cn("h-full rounded-full transition-all duration-300", accentClass)}
          style={{ width: `${percent == null ? 0 : p}%` }}
        />
      </div>
    </div>
  );
}

export function PageHeading({
  title,
  description,
  badge,
  actions,
}: {
  title: string;
  description: string;
  badge?: React.ReactNode;
  actions?: React.ReactNode;
}) {
  return (
    <header className="mb-5 flex flex-wrap items-start justify-between gap-3">
      <div className="min-w-0">
        <div className="flex flex-wrap items-center gap-2.5">
          <h1 className="text-[20px] font-semibold tracking-[-0.02em] text-text">{title}</h1>
          {badge}
        </div>
        <p className="mt-1 max-w-2xl text-[13px] leading-relaxed text-muted">{description}</p>
      </div>
      {actions ? <div className="flex flex-wrap items-center gap-2">{actions}</div> : null}
    </header>
  );
}

function renderInlineMarkdown(text: string) {
  return text
    .split(/(\[[^\]\n]+\]\(https:\/\/[^)\s]+\)|`[^`\n]+`|\*\*[^*\n]+\*\*|\*[^*\n]+\*)/g)
    .map((part, pIdx) => {
      const linkMatch = part.match(/^\[([^\]\n]+)\]\((https:\/\/[^)\s]+)\)$/);
      if (linkMatch) {
        return (
          <a
            key={pIdx}
            href={linkMatch[2]}
            target="_blank"
            rel="noopener noreferrer"
            className="text-accent underline decoration-accent/40 underline-offset-2 transition-colors hover:decoration-accent"
          >
            {linkMatch[1]}
          </a>
        );
      }
      if (part.startsWith("`") && part.endsWith("`")) {
        return (
          <code
            key={pIdx}
            className="rounded border border-border/60 bg-elevated/80 px-1.5 py-0.5 font-mono text-[12px] text-accent"
          >
            {part.slice(1, -1)}
          </code>
        );
      }
      if (part.startsWith("**") && part.endsWith("**")) {
        return (
          <strong key={pIdx} className="font-semibold text-text">
            {part.slice(2, -2)}
          </strong>
        );
      }
      if (part.startsWith("*") && part.endsWith("*") && part.length > 2) {
        return (
          <em key={pIdx} className="italic text-text">
            {part.slice(1, -1)}
          </em>
        );
      }
      return <span key={pIdx}>{part}</span>;
    });
}

export function buildSafePreviewDoc(
  lang: string,
  code: string,
  interactive = false,
  compactSvg = true
): string {
  const csp = interactive
    ? `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:;">`
    : `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline';">`;
  const lower = lang.toLowerCase();
  if (lower === "svg" || (lower === "xml" && /<svg[\s>]/i.test(code))) {
    const maxH = compactSvg ? "240px" : "92vh";
    return `<!doctype html><html><head><meta charset="utf-8">${csp}<style>html,body{margin:0;padding:12px;min-height:100vh;box-sizing:border-box;display:flex;align-items:center;justify-content:center;background:#101114;color:#ECEDF0;overflow:hidden;}svg{max-width:100%;max-height:${maxH};height:auto;display:block;}</style></head><body>${code}</body></html>`;
  }
  // If the snippet is already a full HTML document, inject our CSP cleanly instead of nesting <html>.
  if (lower === "html" && /<(?:!doctype\s+html|html[\s>])/i.test(code)) {
    const injectedHead = code.replace(/<head(?:\s[^>]*)?>/i, (m) => `${m}<meta charset="utf-8">${csp}`);
    if (injectedHead !== code) {
      return injectedHead;
    }
    const injectedHtml = code.replace(
      /<html(?:\s[^>]*)?>/i,
      (m) => `${m}<head><meta charset="utf-8">${csp}</head>`
    );
    if (injectedHtml !== code) {
      return injectedHtml;
    }
  }
  return `<!doctype html><html><head><meta charset="utf-8">${csp}<style>body{margin:0;padding:16px;font-family:system-ui,-apple-system,sans-serif;background:#ffffff;color:#101114;}</style></head><body>${code}</body></html>`;
}

export function downloadFilenameForLang(lang: string | undefined, content = ""): string {
  const lower = (lang ?? "").toLowerCase();
  if (lower === "xml" && /<svg[\s>]/i.test(content)) return "artwork.svg";
  const map: Record<string, string> = {
    html: "index.html",
    svg: "artwork.svg",
    xml: "artwork.xml",
    python: "script.py",
    py: "script.py",
    rust: "main.rs",
    rs: "main.rs",
    typescript: "app.ts",
    ts: "app.ts",
    tsx: "App.tsx",
    javascript: "app.js",
    js: "app.js",
    jsx: "App.jsx",
    css: "styles.css",
    json: "data.json",
    markdown: "notes.md",
    md: "notes.md",
    sh: "script.sh",
    bash: "script.sh",
    sql: "query.sql",
    wat: "module.wat",
  };
  return map[lower] ?? "snippet.txt";
}

export function isPreviewableLanguage(lang: string | undefined, code: string): boolean {
  if (!lang) return false;
  const lower = lang.toLowerCase();
  return lower === "svg" || lower === "html" || (lower === "xml" && /<svg[\s>]/i.test(code));
}

function normalizeStudioLanguage(lang: string | undefined): string {
  const lower = (lang ?? "typescript").toLowerCase();
  if (lower === "ts" || lower === "tsx" || lower === "typescript") return "typescript";
  if (lower === "js" || lower === "jsx" || lower === "javascript") return "javascript";
  if (lower === "py" || lower === "python") return "python";
  if (lower === "rs" || lower === "rust") return "rust";
  if (lower === "md" || lower === "markdown") return "markdown";
  if (lower === "svg" || lower === "xml") return "xml";
  if (lower === "html" || lower === "css" || lower === "json") return lower;
  return "plaintext";
}

const CHECKABLE_LANGS = new Set([
  "html",
  "svg",
  "xml",
  "python",
  "py",
  "javascript",
  "js",
  "typescript",
  "ts",
  "json",
]);

function CodeBlock({
  lang,
  inner,
  truncated = false,
  onOpenInStudio,
}: {
  lang?: string;
  inner: string;
  truncated?: boolean;
  onOpenInStudio?: (code: string, lang: string) => void;
}) {
  const lowerLang = (lang ?? "").toLowerCase();
  const previewable = !truncated && isPreviewableLanguage(lang, inner);
  const canInteractive = previewable && lowerLang === "html";
  const isWat = !truncated && lowerLang === "wat";
  const canCheck = !truncated && CHECKABLE_LANGS.has(lowerLang);
  const slideDeck = useMemo(
    () => (!truncated && lowerLang === "json" ? parseSlideDeckJson(inner) : null),
    [truncated, lowerLang, inner]
  );

  const [mode, setMode] = useState<"code" | "preview" | "interactive" | "slides">(
    previewable ? "preview" : slideDeck ? "slides" : "code"
  );
  const [viewport, setViewport] = useState<"desktop" | "tablet" | "mobile">("desktop");
  const [expandedHeight, setExpandedHeight] = useState(false);
  const [slideIdx, setSlideIdx] = useState(0);
  const [copied, setCopied] = useState(false);

  const [checkBusy, setCheckBusy] = useState(false);
  const [checkResult, setCheckResult] = useState<{
    ok: boolean;
    language: string;
    ast_checked: boolean;
    warnings: string[];
    error?: string;
  } | null>(null);

  const watMeta = useMemo(() => (isWat ? parseWatMetadata(inner) : null), [isWat, inner]);
  const [wasmArgsText, setWasmArgsText] = useState(() =>
    watMeta ? JSON.stringify(watMeta.defaultArgs) : "[]"
  );
  const [wasmBusy, setWasmBusy] = useState(false);
  const [wasmResult, setWasmResult] = useState<{
    ok: boolean;
    summary: string;
  } | null>(null);

  const handleCopy = () => {
    void navigator.clipboard?.writeText(inner).then(() => {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    });
  };

  const handleDownload = () => {
    const blob = new Blob([inner], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = downloadFilenameForLang(lang, inner);
    document.body.appendChild(a);
    a.click();
    a.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  };

  const handleCheck = async () => {
    setCheckBusy(true);
    try {
      const pythonAst =
        useWarkamStore.getState().pythonSyntaxCheck &&
        (lowerLang === "python" || lowerLang === "py");
      const res = await warkamApi.checkCode({
        code: inner,
        language: lowerLang === "xml" && /<svg[\s>]/i.test(inner) ? "svg" : lowerLang,
        python_ast: pythonAst,
      });
      setCheckResult({
        ok: res.ok,
        language: res.language,
        ast_checked: res.ast_checked,
        warnings: res.warnings,
      });
    } catch (err) {
      setCheckResult({
        ok: false,
        language: lowerLang,
        ast_checked: false,
        warnings: [],
        error: err instanceof Error ? err.message : "Static check failed",
      });
    } finally {
      setCheckBusy(false);
    }
  };

  const handleRunWasm = async () => {
    if (!watMeta) return;
    setWasmBusy(true);
    try {
      const parsed = JSON.parse(wasmArgsText || "[]") as number[];
      if (!Array.isArray(parsed)) throw new Error("Args must be a JSON array of numbers.");
      const res = await warkamApi.runWasmSandbox({
        wat: inner,
        export: watMeta.exportName,
        args: parsed,
        fuel_limit: 50000,
      });
      setWasmResult({
        ok: true,
        summary: `${res.export}(${parsed.join(", ")}) = ${JSON.stringify(res.results)} · fuel=${res.fuel_consumed}/${res.fuel_limit} · ${res.duration_ms}ms · sha256=${res.module_sha256.slice(0, 12)}…`,
      });
    } catch (err) {
      setWasmResult({
        ok: false,
        summary: err instanceof Error ? err.message : "WASM execution rejected or trapped",
      });
    } finally {
      setWasmBusy(false);
    }
  };

  const activeSlide = slideDeck
    ? slideDeck.slides[Math.min(slideIdx, slideDeck.slides.length - 1)]
    : null;
  const viewportWidthClass =
    viewport === "mobile"
      ? "mx-auto w-[390px] max-w-full"
      : viewport === "tablet"
        ? "mx-auto w-[768px] max-w-full"
        : "w-full";
  const iframeHeightClass = expandedHeight
    ? "h-[520px]"
    : mode === "interactive"
      ? "h-[420px]"
      : "h-[272px]";

  return (
    <div className="overflow-hidden rounded-control border border-border bg-bg">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border/70 bg-elevated/50 px-3 py-1">
        <div className="flex items-center gap-2">
          <span className="font-mono text-[10px] uppercase tracking-wider text-muted">
            {lang || "code"}
          </span>
          {truncated && (
            <span className="rounded border border-warn/40 bg-warn/15 px-1.5 py-0.5 text-[10px] font-medium text-warn">
              Truncated / incomplete
            </span>
          )}
        </div>
        <div className="flex flex-wrap items-center gap-1">
          {slideDeck && (
            <button
              type="button"
              onClick={() => setMode((m) => (m === "slides" ? "code" : "slides"))}
              className={cn(
                "inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] font-medium transition-colors hover:bg-bg/80",
                mode === "slides" ? "text-accent" : "text-muted hover:text-text"
              )}
              title="Toggle rendered presentation slides vs raw JSON"
            >
              {mode === "slides" ? <Code2 className="h-3 w-3" /> : <Presentation className="h-3 w-3" />}
              <span>{mode === "slides" ? "JSON" : `Slides (${slideDeck.slides.length})`}</span>
            </button>
          )}
          {previewable && (
            <button
              type="button"
              onClick={() => setMode((m) => (m === "preview" ? "code" : "preview"))}
              className={cn(
                "inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] font-medium transition-colors hover:bg-bg/80",
                mode === "preview" ? "text-accent" : "text-muted hover:text-text"
              )}
              title="Show static sandboxed preview (no scripts)"
            >
              {mode === "preview" ? <Code2 className="h-3 w-3" /> : <Eye className="h-3 w-3" />}
              <span>{mode === "preview" ? "Code" : "Static"}</span>
            </button>
          )}
          {canInteractive && (
            <button
              type="button"
              onClick={() => setMode((m) => (m === "interactive" ? "preview" : "interactive"))}
              className={cn(
                "inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] font-medium transition-colors hover:bg-bg/80",
                mode === "interactive" ? "text-verified" : "text-muted hover:text-text"
              )}
              title="Run interactive JS in isolated opaque iframe (no network, cookies, or host access)"
            >
              <Play className="h-3 w-3" />
              <span>{mode === "interactive" ? "Stop JS" : "Run Interactive"}</span>
            </button>
          )}
          {canCheck && (
            <button
              type="button"
              disabled={checkBusy}
              onClick={() => void handleCheck()}
              className={cn(
                "inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] transition-colors hover:bg-bg/80 disabled:opacity-50",
                checkResult?.ok
                  ? "text-verified"
                  : checkResult && !checkResult.ok
                    ? "text-warn"
                    : "text-muted hover:text-text"
              )}
              title="Run zero-execution Observer static & AST validation"
            >
              {checkBusy ? <Loader2 className="h-3 w-3 animate-spin" /> : <ShieldCheck className="h-3 w-3" />}
              <span>Check</span>
            </button>
          )}
          {isWat && (
            <button
              type="button"
              disabled={wasmBusy}
              onClick={() => void handleRunWasm()}
              className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] font-medium text-accent transition-colors hover:bg-bg/80 disabled:opacity-50"
              title="Execute WAT in air-gapped fuel-metered wasmi WASM sandbox"
            >
              {wasmBusy ? <Loader2 className="h-3 w-3 animate-spin" /> : <Play className="h-3 w-3" />}
              <span>Run WASM</span>
            </button>
          )}
          <button
            type="button"
            onClick={handleDownload}
            className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] text-muted transition-colors hover:bg-bg/80 hover:text-text"
            title={`Download as ${downloadFilenameForLang(lang, inner)}`}
          >
            <Download className="h-3 w-3" />
            <span className="hidden sm:inline">Save</span>
          </button>
          <button
            type="button"
            onClick={handleCopy}
            className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] text-muted transition-colors hover:bg-bg/80 hover:text-text"
            title="Copy code block"
          >
            {copied ? <Check className="h-3 w-3 text-verified" /> : <Copy className="h-3 w-3" />}
            <span>{copied ? "Copied" : "Copy"}</span>
          </button>
          {onOpenInStudio && (
            <button
              type="button"
              onClick={() => onOpenInStudio(inner, normalizeStudioLanguage(lang))}
              className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] text-muted transition-colors hover:bg-bg/80 hover:text-text"
              title="Open in Studio editor"
            >
              <ExternalLink className="h-3 w-3" />
              <span className="hidden sm:inline">Studio</span>
            </button>
          )}
        </div>
      </div>

      {isWat && watMeta && (
        <div className="space-y-1.5 border-b border-border/60 bg-surface/50 px-3 py-1.5 text-[11px]">
          <div className="flex flex-wrap items-center gap-2">
            <span className="inline-flex items-center gap-1 font-mono text-[10.5px] text-verified">
              <Lock className="h-3 w-3" /> wasmi · fuel=50k · 16 MiB · 0 imports
            </span>
            <span className="font-mono text-[10.5px] text-muted">fn {watMeta.exportName}</span>
            <input
              type="text"
              value={wasmArgsText}
              onChange={(e) => setWasmArgsText(e.target.value)}
              aria-label="WASM JSON arguments"
              className="h-6 w-28 rounded border border-border bg-bg px-1.5 font-mono text-[10.5px] text-text"
            />
          </div>
          {wasmResult && (
            <div
              role={wasmResult.ok ? "status" : "alert"}
              className={`break-all font-mono text-[10.5px] ${
                wasmResult.ok ? "text-verified" : "text-danger"
              }`}
            >
              {wasmResult.ok ? wasmResult.summary : `Blocked / Trapped: ${wasmResult.summary}`}
            </div>
          )}
        </div>
      )}

      {checkResult && (
        <div
          role={checkResult.error ? "alert" : "status"}
          className={cn(
            "space-y-1 border-b border-border/60 px-3 py-2 text-[11px]",
            checkResult.error
              ? "bg-danger/10 text-danger"
              : checkResult.ok
                ? "bg-verified/10 text-verified"
                : "bg-warn/10 text-warn"
          )}
        >
          <div className="flex flex-wrap items-center gap-1.5 font-medium">
            {checkResult.ok ? <CheckCircle2 className="h-3.5 w-3.5" /> : <AlertTriangle className="h-3.5 w-3.5" />}
            <span>
              {checkResult.error
                ? checkResult.error
                : checkResult.ok
                  ? "Static check passed — zero issues detected"
                  : `Observer flagged ${checkResult.warnings.length} issue(s)`}
            </span>
            <span className="ml-auto font-mono text-[10px] opacity-80">
              {checkResult.language}
              {checkResult.ast_checked ? " · AST checked (isolated)" : " · zero-execution"}
            </span>
          </div>
          {checkResult.warnings.length > 0 && (
            <ul className="list-disc space-y-0.5 pl-4 text-text/90">
              {checkResult.warnings.map((w, wi) => (
                <li key={wi}>{w}</li>
              ))}
            </ul>
          )}
        </div>
      )}

      {slideDeck && mode === "slides" && activeSlide ? (
        <div className="space-y-2.5 p-3">
          <div className="flex flex-wrap items-center justify-between gap-2 text-[11px]">
            <span className="font-mono text-muted">
              Slide {Math.min(slideIdx, slideDeck.slides.length - 1) + 1} / {slideDeck.slides.length}
              {slideDeck.normalizedControlChars ? " · multiline JSON strings normalized" : ""}
            </span>
            <div className="flex items-center gap-1">
              <button
                type="button"
                disabled={slideIdx <= 0}
                onClick={() => setSlideIdx((i) => Math.max(0, i - 1))}
                aria-label="Previous slide"
                className="rounded border border-border bg-surface p-1 text-text hover:border-accent/50 disabled:opacity-40"
              >
                <ChevronLeft className="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                disabled={slideIdx >= slideDeck.slides.length - 1}
                onClick={() => setSlideIdx((i) => Math.min(slideDeck.slides.length - 1, i + 1))}
                aria-label="Next slide"
                className="rounded border border-border bg-surface p-1 text-text hover:border-accent/50 disabled:opacity-40"
              >
                <ChevronRight className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
          <div className="rounded-control border border-border bg-surface p-4">
            <h4 className="text-[15px] font-semibold text-text">{activeSlide.title}</h4>
            <ul className="mt-2.5 list-disc space-y-1.5 pl-5 text-[12.5px] text-text/90">
              {activeSlide.bullets.map((line, bi) => (
                <li key={bi}>{renderInlineMarkdown(line.replace(/^[-*•]\s+/, ""))}</li>
              ))}
            </ul>
          </div>
        </div>
      ) : previewable && (mode === "preview" || mode === "interactive") ? (
        <div className="space-y-1.5 p-2">
          <div className="flex flex-wrap items-center justify-between gap-1.5 text-[10.5px]">
            <div className="inline-flex items-center gap-0.5 rounded border border-border bg-surface p-0.5">
              {(
                [
                  { id: "desktop", label: "Desktop", icon: Monitor },
                  { id: "tablet", label: "768px", icon: Tablet },
                  { id: "mobile", label: "390px", icon: Smartphone },
                ] as const
              ).map(({ id, label, icon: Icon }) => (
                <button
                  key={id}
                  type="button"
                  onClick={() => setViewport(id)}
                  aria-pressed={viewport === id}
                  className={cn(
                    "inline-flex items-center gap-1 rounded px-1.5 py-0.5 font-medium transition-colors",
                    viewport === id ? "bg-elevated text-accent" : "text-muted hover:text-text"
                  )}
                >
                  <Icon className="h-2.5 w-2.5" />
                  <span>{label}</span>
                </button>
              ))}
            </div>
            <button
              type="button"
              onClick={() => setExpandedHeight((v) => !v)}
              className="inline-flex items-center gap-1 rounded border border-border bg-surface px-1.5 py-0.5 text-muted hover:text-text"
              title={expandedHeight ? "Compact preview height" : "Expand preview height"}
            >
              {expandedHeight ? <Minimize2 className="h-2.5 w-2.5" /> : <Maximize2 className="h-2.5 w-2.5" />}
              <span>{expandedHeight ? "Compact" : "Tall"}</span>
            </button>
          </div>
          <div className="overflow-x-auto rounded border border-border/70 bg-black/30 p-1">
            <iframe
              key={`${mode}-${viewport}`}
              title={`Sandboxed ${lang} ${mode === "interactive" ? "interactive" : "static"} preview`}
              sandbox={mode === "interactive" ? "allow-scripts" : ""}
              referrerPolicy="no-referrer"
              srcDoc={buildSafePreviewDoc(
                lang || "html",
                inner,
                mode === "interactive",
                !expandedHeight
              )}
              className={cn(
                "block rounded border border-border/60 bg-[#101114]",
                viewportWidthClass,
                iframeHeightClass
              )}
            />
          </div>
          <div className="flex flex-wrap items-center gap-1.5 text-[10px]">
            <Lock className={cn("h-3 w-3 shrink-0", mode === "interactive" ? "text-verified" : "text-accent")} />
            <span className={mode === "interactive" ? "text-verified" : "text-muted/85"}>
              {mode === "interactive"
                ? "Sandbox: Isolated JS Only · allow-scripts with opaque origin, zero network, cookies, DOM host, or storage"
                : "Sandbox: Strict Static · CSP default-src 'none' (scripts, network, cookies & storage blocked)"}
            </span>
          </div>
        </div>
      ) : (
        <pre className="max-h-[460px] overflow-auto p-3 font-mono text-xs text-text">
          <code>{inner}</code>
        </pre>
      )}
    </div>
  );
}

export function SafeProse({
  content,
  onOpenInStudio,
  onRunAction,
  onSaveMemory,
}: {
  content: string;
  onOpenInStudio?: (code: string, lang: string) => void;
  onRunAction?: (prompt: string) => void;
  onSaveMemory?: (title: string, content: string) => void;
}) {
  const normalized = (content || "(no text output)").replace(/\r\n/g, "\n");
  // Split closed fenced blocks AND gracefully capture a trailing unclosed fence as truncated code.
  const blocks: Array<{ kind: "text" | "code"; raw: string; lang?: string; truncated?: boolean }> = [];
  let cursor = 0;
  while (cursor < normalized.length) {
    const openIdx = normalized.indexOf("```", cursor);
    if (openIdx === -1) {
      blocks.push({ kind: "text", raw: normalized.slice(cursor) });
      break;
    }
    if (openIdx > cursor) {
      blocks.push({ kind: "text", raw: normalized.slice(cursor, openIdx) });
    }
    const afterOpen = openIdx + 3;
    const closeIdx = normalized.indexOf("```", afterOpen);
    if (closeIdx === -1) {
      const rest = normalized.slice(afterOpen);
      const m = rest.match(/^([a-zA-Z0-9_-]+)\n([\s\S]*)$/);
      blocks.push({
        kind: "code",
        lang: m?.[1],
        raw: (m ? m[2] : rest).trimEnd(),
        truncated: true,
      });
      break;
    }
    const innerAll = normalized.slice(afterOpen, closeIdx);
    const m = innerAll.match(/^([a-zA-Z0-9_-]+)\n([\s\S]*)$/);
    blocks.push({
      kind: "code",
      lang: m?.[1],
      raw: (m ? m[2] : innerAll).trim(),
      truncated: false,
    });
    cursor = closeIdx + 3;
  }
  return (
    <div className="space-y-2 text-sm leading-relaxed text-text">
      {blocks.map((b, idx) => {
        if (b.kind === "code") {
          const lc = (b.lang ?? "").toLowerCase();
          if (!b.truncated) {
            if (lc === "mindmap") {
              return (
                <MindmapBlock key={idx} raw={b.raw} onOpenInStudio={onOpenInStudio} />
              );
            }
            if (lc === "flowchart" || lc === "mermaid" || lc === "graph") {
              return (
                <FlowchartBlock
                  key={idx}
                  raw={b.raw}
                  label={lc === "mermaid" ? "Mermaid Diagram" : "Flowchart"}
                  onOpenInStudio={onOpenInStudio}
                />
              );
            }
            if (lc === "timeline") {
              return <TimelineBlock key={idx} raw={b.raw} />;
            }
            if (lc === "actions" || lc === "checklist") {
              return (
                <ActionChecklistBlock
                  key={idx}
                  raw={b.raw}
                  onRunAction={onRunAction}
                  onSaveMemory={onSaveMemory}
                />
              );
            }
          }
          return (
            <CodeBlock
              key={idx}
              lang={b.lang}
              inner={b.raw}
              truncated={b.truncated}
              onOpenInStudio={onOpenInStudio}
            />
          );
        }
        const block = b.raw;

        const lines = block.split("\n");
        const nodes: React.ReactNode[] = [];
        let listItems: string[] = [];
        let orderedItems: Array<{ num: number; text: string }> = [];
        let tableRows: string[][] = [];

        const splitTableRow = (row: string) =>
          row
            .trim()
            .replace(/^\||\|$/g, "")
            .split("|")
            .map((c) => c.trim());

        const isTableSeparator = (row: string) =>
          /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)+\|?\s*$/.test(row);

        const flushLists = (keyPrefix: string) => {
          if (listItems.length > 0) {
            nodes.push(
              <ul key={`${keyPrefix}-ul`} className="list-disc space-y-1.5 pl-5 marker:text-accent/70">
                {listItems.map((item, li) => (
                  <li key={li} className="leading-relaxed">{renderInlineMarkdown(item)}</li>
                ))}
              </ul>
            );
            listItems = [];
          }
          if (orderedItems.length > 0) {
            const startNum = orderedItems[0].num;
            nodes.push(
              <ol
                key={`${keyPrefix}-ol`}
                start={startNum}
                className="list-decimal space-y-1.5 pl-6 marker:font-mono marker:text-xs marker:text-accent/90"
              >
                {orderedItems.map((item, li) => (
                  <li key={li} value={item.num} className="leading-relaxed">
                    {renderInlineMarkdown(item.text)}
                  </li>
                ))}
              </ol>
            );
            orderedItems = [];
          }
          if (tableRows.length > 0) {
            const [head, ...body] = tableRows;
            nodes.push(
              <div key={`${keyPrefix}-tbl`} className="my-2 overflow-x-auto rounded-lg border border-border/80 bg-surface/60">
                <table className="w-full border-collapse text-left text-[12.5px]">
                  <thead className="border-b border-border/80 bg-elevated/60">
                    <tr>
                      {head.map((cell, ci) => (
                        <th key={ci} className="px-3 py-2 font-semibold text-text">
                          {renderInlineMarkdown(cell)}
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {body.map((row, ri) => (
                      <tr key={ri} className="border-b border-border/40 last:border-0">
                        {row.map((cell, ci) => (
                          <td key={ci} className="px-3 py-1.5 text-text/90">
                            {renderInlineMarkdown(cell)}
                          </td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            );
            tableRows = [];
          }
        };

        lines.forEach((raw, lIdx) => {
          const line = raw.trimEnd();
          const trimmed = line.trim();
          if (!trimmed) {
            flushLists(`${idx}-${lIdx}`);
            return;
          }
          if (trimmed.includes("|") && (trimmed.startsWith("|") || tableRows.length > 0)) {
            if (isTableSeparator(trimmed)) return;
            if (listItems.length > 0 || orderedItems.length > 0) flushLists(`${idx}-${lIdx}-pre`);
            tableRows.push(splitTableRow(trimmed));
            return;
          }
          const headingMatch = trimmed.match(/^(#{1,4})\s+(.*)$/);
          if (headingMatch) {
            flushLists(`${idx}-${lIdx}`);
            const level = headingMatch[1].length;
            const cls =
              level === 1
                ? "mt-3 border-b border-border/50 pb-1 text-[16.5px] font-semibold tracking-tight text-text"
                : level === 2
                  ? "mt-2.5 text-[14.5px] font-semibold tracking-tight text-text"
                  : level === 3
                    ? "mt-2 text-[13px] font-semibold text-accent/95"
                    : "mt-1.5 text-[11.5px] font-semibold uppercase tracking-[0.06em] text-muted";
            nodes.push(
              <div key={`${idx}-${lIdx}`} className={cls}>
                {renderInlineMarkdown(headingMatch[2])}
              </div>
            );
            return;
          }
          const ulMatch = trimmed.match(/^[-*•]\s+(.*)$/);
          if (ulMatch) {
            if (orderedItems.length > 0 || tableRows.length > 0) flushLists(`${idx}-${lIdx}-pre`);
            listItems.push(ulMatch[1]);
            return;
          }
          const olMatch = trimmed.match(/^(\d+)[.)]\s+(.*)$/);
          if (olMatch) {
            if (listItems.length > 0 || tableRows.length > 0) flushLists(`${idx}-${lIdx}-pre`);
            orderedItems.push({ num: Number(olMatch[1]), text: olMatch[2] });
            return;
          }
          flushLists(`${idx}-${lIdx}`);
          if (/^([-*_]){3,}$/.test(trimmed)) {
            nodes.push(<hr key={`${idx}-${lIdx}`} className="my-3 border-border/60" />);
            return;
          }
          if (trimmed.startsWith("> ")) {
            nodes.push(
              <blockquote
                key={`${idx}-${lIdx}`}
                className="my-1.5 rounded-r-md border-l-2 border-accent/65 bg-surface/50 py-1.5 pl-3 pr-2 text-muted"
              >
                {renderInlineMarkdown(trimmed.slice(2))}
              </blockquote>
            );
          } else {
            nodes.push(
              <p key={`${idx}-${lIdx}`} className="break-words leading-[1.68]">
                {renderInlineMarkdown(line)}
              </p>
            );
          }
        });
        flushLists(`${idx}-end`);
        return <div key={idx} className="space-y-2">{nodes}</div>;
      })}
    </div>
  );
}
