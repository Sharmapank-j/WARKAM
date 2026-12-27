import { useState } from "react";
import { Check, CheckCircle2, Copy, ShieldAlert, ShieldCheck } from "lucide-react";
import { Badge, statusBadgeVariant } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { MeterBar } from "@/components/shared/StateBlocks";
import { formatDimLabel, formatPct } from "@/lib/utils";
import type { TaskOutcome, UniversalTaskContract } from "@/types/contracts";

export function ObserverSummary({
  outcome,
  contract,
  compact = false,
}: {
  outcome?: TaskOutcome;
  contract?: UniversalTaskContract;
  compact?: boolean;
}) {
  const [showRaw, setShowRaw] = useState(false);
  const [copiedKey, setCopiedKey] = useState<"sha" | "json" | null>(null);
  const task = outcome?.task ?? contract;
  const proof = outcome?.proof ?? contract?.verified_result;
  const reports = task?.grading_reports ?? [];
  const latest = reports.length ? reports[reports.length - 1] : undefined;

  const copyText = (key: "sha" | "json", text: string) => {
    void navigator.clipboard?.writeText(text).then(() => {
      setCopiedKey(key);
      window.setTimeout(() => setCopiedKey((c) => (c === key ? null : c)), 1500);
    });
  };

  if (!task) {
    return (
      <div className="rounded-control border border-dashed border-border px-3 py-4 text-xs text-muted">
        No task selected yet. Execute an objective or pick a durable task to inspect real Observer telemetry.
      </div>
    );
  }

  const onlyProvisional =
    task.evidence_references.length > 0 &&
    task.evidence_references.every((ev) => ev.epistemic_status !== "verified_fact");

  return (
    <div className="space-y-3">
      {/* Honest Evidence Score Header */}
      <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-border/80 bg-bg px-3.5 py-3">
        <div className="space-y-0.5">
          <div className="flex items-center gap-2">
            <span className="text-[11px] font-semibold uppercase tracking-[0.08em] text-muted">
              Evidence score
            </span>
            <Badge variant="outline" className="text-[10px]">heuristic</Badge>
          </div>
          <p className="text-[11px] text-muted/85">
            {onlyProvisional
              ? "Tracks independent verification evidence, not conversational reply quality."
              : proof
                ? `${proof.criteria_verified}/${proof.criteria_total} acceptance criteria backed by verified evidence.`
                : "Computed from rule-based criteria and evidence checks."}
          </p>
        </div>
        <div className="font-mono text-xl font-semibold tabular-nums text-text">
          {latest ? formatPct(latest.aggregate_score) : "—"}
        </div>
      </div>

      {/* Status & Gate Strip */}
      <div className="flex flex-wrap items-center gap-1.5">
        <Badge variant={statusBadgeVariant(proof?.status ?? task.current_state)}>
          {proof?.status === "verified_complete" ? <CheckCircle2 className="h-3 w-3" /> : null}
          {proof?.status ?? task.current_state}
        </Badge>
        <Badge variant="outline">Risk: {task.risk_classification}</Badge>
        <Badge variant={proof?.safety_gate_passed ? "verified" : "danger"}>
          {proof?.safety_gate_passed ? (
            <ShieldCheck className="h-3 w-3" />
          ) : (
            <ShieldAlert className="h-3 w-3" />
          )}
          Safety {proof?.safety_gate_passed ? "PASS" : "BLOCK"}
        </Badge>
        <Badge
          variant={
            proof?.verification_gate_passed
              ? "verified"
              : proof?.status === "failed" || proof?.status === "blocked"
                ? "danger"
                : "warn"
          }
        >
          Verify{" "}
          {proof?.verification_gate_passed
            ? "PASS"
            : proof?.status === "failed" || proof?.status === "blocked"
              ? "FAIL"
              : "HOLD"}
        </Badge>
      </div>

      {/* Meta-observer warnings */}
      {outcome?.meta_assessment && (
        <div className="rounded-control border border-border bg-bg px-3 py-2 text-xs">
          <div className="flex items-center justify-between">
            <span className="font-medium text-text">Meta-Observer Check</span>
            <Badge variant={outcome.meta_assessment.grade_justified ? "verified" : "warn"}>
              {outcome.meta_assessment.grade_justified ? "justified" : "flagged"}
            </Badge>
          </div>
          {outcome.meta_assessment.warnings.length > 0 && (
            <ul className="mt-1 list-disc pl-4 text-warn">
              {outcome.meta_assessment.warnings.map((w, i) => (
                <li key={i}>{w}</li>
              ))}
            </ul>
          )}
        </div>
      )}

      {/* Real 7 Grading Dimensions */}
      {latest?.scores && latest.scores.length > 0 ? (
        <div className={compact ? "grid grid-cols-1 gap-2" : "grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3"}>
          {latest.scores.map((s) => (
            <MeterBar
              key={s.dimension}
              label={formatDimLabel(s.dimension)}
              valueText={formatPct(s.score)}
              percent={Math.round(s.score * 100)}
              accentClass={s.score >= 0.7 ? "bg-verified" : "bg-warn"}
            />
          ))}
        </div>
      ) : (
        <div className="text-xs text-muted">No grading report emitted for this task contract.</div>
      )}

      {/* Agents & Disciplines */}
      <div className="flex flex-wrap gap-1.5">
        {task.relevant_disciplines.map((d) => (
          <Badge key={d} variant="accent">
            {d}
          </Badge>
        ))}
        {task.agents.map((a) => (
          <Badge key={a.id} variant="outline">
            {a.role_name} ({a.state})
          </Badge>
        ))}
      </div>

      {/* Blockers */}
      {task.blockers.length > 0 && (
        <div className="rounded-control border border-danger/40 bg-danger/10 p-2.5 text-xs text-danger">
          <strong className="block font-medium">Blockers</strong>
          <ul className="mt-1 list-disc pl-4">
            {task.blockers.map((b, i) => (
              <li key={i}>{b}</li>
            ))}
          </ul>
        </div>
      )}

      {/* Evidence & Proof Attestation */}
      <div className="rounded-control border border-border bg-bg p-3 text-xs">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="font-medium text-text">
            Evidence ({task.evidence_references.length}) · Proof Attestation
          </span>
          <div className="flex items-center gap-1.5">
            <span className="font-mono text-[11px] text-muted" title={proof?.attestation_sha256}>
              {proof?.attestation_sha256 ? proof.attestation_sha256.slice(0, 16) + "…" : "none"}
            </span>
            {proof?.attestation_sha256 ? (
              <button
                type="button"
                aria-label="Copy proof SHA-256"
                onClick={() => copyText("sha", proof.attestation_sha256)}
                className="rounded p-0.5 text-muted hover:text-text"
              >
                {copiedKey === "sha" ? (
                  <Check className="h-3 w-3 text-verified" />
                ) : (
                  <Copy className="h-3 w-3" />
                )}
              </button>
            ) : null}
          </div>
        </div>
        {task.evidence_references.length > 0 && (
          <div className="mt-2 space-y-1">
            {task.evidence_references.slice(0, 5).map((ev) => (
              <div key={ev.id} className="flex flex-wrap items-center justify-between gap-2 text-[11px]">
                <span className="text-text">{ev.summary}</span>
                <Badge variant="outline">{ev.epistemic_status}</Badge>
              </div>
            ))}
          </div>
        )}
      </div>

      <div className="flex items-center justify-end gap-1.5">
        {showRaw && (
          <Button
            size="sm"
            variant="secondary"
            onClick={() => copyText("json", JSON.stringify(outcome ?? contract, null, 2))}
          >
            {copiedKey === "json" ? <Check className="h-3.5 w-3.5 text-verified" /> : <Copy className="h-3.5 w-3.5" />}
            {copiedKey === "json" ? "Copied" : "Copy JSON"}
          </Button>
        )}
        <Button size="sm" variant="ghost" onClick={() => setShowRaw(!showRaw)}>
          {showRaw ? "Hide raw contract JSON" : "Show raw contract JSON"}
        </Button>
      </div>

      {showRaw && (
        <pre className="max-h-72 overflow-auto rounded-control border border-border bg-bg p-3 font-mono text-[11px] text-muted">
          {JSON.stringify(outcome ?? contract, null, 2)}
        </pre>
      )}
    </div>
  );
}
