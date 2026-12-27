import {
  AlertTriangle,
  Database,
  Lock,
  Loader2,
  RefreshCw,
  WifiOff,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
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
  return text.split(/(`[^`\n]+`|\*\*[^*\n]+\*\*)/g).map((part, pIdx) => {
    if (part.startsWith("`") && part.endsWith("`")) {
      return (
        <code
          key={pIdx}
          className="rounded bg-elevated px-1 py-0.5 font-mono text-[12px] text-accent"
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
    return <span key={pIdx}>{part}</span>;
  });
}

export function SafeProse({ content }: { content: string }) {
  const blocks = (content || "(no text output)").split(/(```[\s\S]*?```)/g);
  return (
    <div className="space-y-2 text-sm leading-relaxed text-text">
      {blocks.map((block, idx) => {
        if (block.startsWith("```") && block.endsWith("```")) {
          const match = block.slice(3, -3).match(/^([a-zA-Z0-9_-]+)\n([\s\S]*)$/);
          const lang = match?.[1];
          const inner = (match ? match[2] : block.slice(3, -3)).trim();
          return (
            <div key={idx} className="overflow-hidden rounded-control border border-border bg-bg">
              {lang ? (
                <div className="border-b border-border/70 bg-elevated/50 px-3 py-1 font-mono text-[10px] uppercase tracking-wider text-muted">
                  {lang}
                </div>
              ) : null}
              <pre className="overflow-x-auto p-3 font-mono text-xs text-text">
                <code>{inner}</code>
              </pre>
            </div>
          );
        }

        const lines = block.split("\n");
        const nodes: React.ReactNode[] = [];
        let listItems: string[] = [];
        let orderedItems: string[] = [];

        const flushLists = (keyPrefix: string) => {
          if (listItems.length > 0) {
            nodes.push(
              <ul key={`${keyPrefix}-ul`} className="list-disc space-y-1 pl-5">
                {listItems.map((item, li) => (
                  <li key={li}>{renderInlineMarkdown(item)}</li>
                ))}
              </ul>
            );
            listItems = [];
          }
          if (orderedItems.length > 0) {
            nodes.push(
              <ol key={`${keyPrefix}-ol`} className="list-decimal space-y-1 pl-5">
                {orderedItems.map((item, li) => (
                  <li key={li}>{renderInlineMarkdown(item)}</li>
                ))}
              </ol>
            );
            orderedItems = [];
          }
        };

        lines.forEach((raw, lIdx) => {
          const line = raw.trimEnd();
          const trimmed = line.trim();
          if (!trimmed) {
            flushLists(`${idx}-${lIdx}`);
            return;
          }
          const headingMatch = trimmed.match(/^(#{1,3})\s+(.*)$/);
          if (headingMatch) {
            flushLists(`${idx}-${lIdx}`);
            const level = headingMatch[1].length;
            const cls =
              level === 1
                ? "mt-2 text-base font-semibold tracking-tight text-text"
                : level === 2
                  ? "mt-1.5 text-sm font-semibold text-text"
                  : "mt-1 text-xs font-semibold uppercase tracking-wide text-muted";
            nodes.push(
              <div key={`${idx}-${lIdx}`} className={cls}>
                {renderInlineMarkdown(headingMatch[2])}
              </div>
            );
            return;
          }
          const ulMatch = trimmed.match(/^[-*]\s+(.*)$/);
          if (ulMatch) {
            if (orderedItems.length > 0) flushLists(`${idx}-${lIdx}-pre`);
            listItems.push(ulMatch[1]);
            return;
          }
          const olMatch = trimmed.match(/^\d+\.\s+(.*)$/);
          if (olMatch) {
            if (listItems.length > 0) flushLists(`${idx}-${lIdx}-pre`);
            orderedItems.push(olMatch[1]);
            return;
          }
          flushLists(`${idx}-${lIdx}`);
          if (trimmed.startsWith("> ")) {
            nodes.push(
              <blockquote
                key={`${idx}-${lIdx}`}
                className="border-l-2 border-accent/60 pl-3 text-muted"
              >
                {renderInlineMarkdown(trimmed.slice(2))}
              </blockquote>
            );
          } else {
            nodes.push(
              <p key={`${idx}-${lIdx}`} className="break-words">
                {renderInlineMarkdown(line)}
              </p>
            );
          }
        });
        flushLists(`${idx}-end`);
        return <div key={idx} className="space-y-1.5">{nodes}</div>;
      })}
    </div>
  );
}
