import { useState } from "react";
import { useQuery, useMutation } from "@tanstack/react-query";
import { warkamApi } from "@/lib/api";
import { Button } from "@/components/ui/button";
import type { UniversalTaskContract } from "@/types/contracts";

export function ReviewPanel({task}: {task: UniversalTaskContract}) {
  const [reviewer, setReviewer] = useState("");
  const [basis, setBasis] = useState("");
  const [decision, setDecision] = useState("revise");
  const attestation = task.verified_result?.attestation_sha256;
  const log = useQuery({ queryKey: ["reviews", task.id], queryFn: () => warkamApi.reviews(task.id) });
  const save = useMutation({
    mutationFn: () => warkamApi.review(task.id, { reviewer, basis, decision, attestation }),
    onSuccess: () => { setBasis(""); void log.refetch(); },
  });
  const css = "min-w-0 rounded-control border border-border bg-bg p-2";
  return <section className="space-y-3 rounded-card border border-border bg-surface p-4 text-sm">
    <h2 className="font-semibold">Human review</h2>
    <p className="text-muted">Reviewer identity is self-reported. This entry records feedback only. Professional clearance and action permissions stay unchanged.</p>
    <details><summary className="cursor-pointer">Inspect output and evidence</summary>
      <p className="my-3 whitespace-pre-wrap break-words">{task.output_summary}</p>
      {task.evidence_references.map(e => <p key={e.id} className="my-2 break-words">{e.source} · {e.summary} · {e.epistemic_status}</p>)}
    </details>
    {log.data?.entries.map(e => <p key={e.sequence} className="break-words border-l-2 border-accent pl-2">
      {e.details.proof !== attestation && "Earlier revision · "}{e.details.reviewer} · {e.outcome} · {new Date(e.timestamp).toLocaleString()}<br/>{e.details.basis}
    </p>)}
    {attestation && <form className="grid gap-2" onSubmit={e => {e.preventDefault(); save.mutate();}}>
      <input className={css} aria-label="Reviewer" required minLength={2} maxLength={96} placeholder="Reviewer and role" value={reviewer} onChange={e => setReviewer(e.target.value)} />
      <select className={css} aria-label="Review decision" value={decision} onChange={e => setDecision(e.target.value)}>
        <option value="revise">Request changes</option><option value="reject">Reject</option><option value="concur">Concur with findings</option>
      </select>
      <textarea className={css} aria-label="Evidence and rationale" required minLength={12} maxLength={2000} placeholder="Evidence checked, concerns and rationale. Omit private identifiers." value={basis} onChange={e => setBasis(e.target.value)} />
      <Button type="submit" disabled={save.isPending || log.isError}>Record in audit log</Button>
    </form>}
    <div role="alert">{save.error?.message || log.error?.message}</div>
  </section>;
}
