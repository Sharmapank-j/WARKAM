import { useState } from "react";
import { useMutation } from "@tanstack/react-query";
import { FlaskConical, Sparkles } from "lucide-react";
import { warkamApi } from "@/lib/api";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input, Textarea } from "@/components/ui/input";
import {
  CapabilityTag,
  EmptyState,
  ErrorState,
  PageHeading,
} from "@/components/shared/StateBlocks";

export function ResearchView() {
  const [question, setQuestion] = useState(
    "Does adaptive L0-L3 knowledge compression preserve clinical dosage accuracy under 4 GB RAM?"
  );
  const [conceptsRaw, setConceptsRaw] = useState("thermal limits, edge quantization, provenance");

  const draftMut = useMutation({
    mutationFn: () =>
      warkamApi.draftResearch(
        question.trim(),
        conceptsRaw
          .split(",")
          .map((c) => c.trim())
          .filter(Boolean)
      ),
  });

  const data = draftMut.data;

  return (
    <div className="mx-auto max-w-5xl p-4 sm:p-6">
      <PageHeading
        title="Research & Creative Science"
        description="10-stage scientific workflow, competing falsifiable hypotheses, and cross-domain concept recombination strictly separated from verified facts."
        badge={<CapabilityTag kind="experimental" text="Local Scientific Engine" />}
      />

      <Card className="mb-4">
        <CardHeader>
          <CardTitle>Draft Study &amp; Competing Hypotheses</CardTitle>
          <CapabilityTag kind="unavailable" text="External literature API offline" />
        </CardHeader>
        <CardContent className="space-y-3">
          <div className="space-y-1">
            <label htmlFor="research-question" className="text-xs text-muted">Research question</label>
            <Textarea
              id="research-question"
              rows={2}
              value={question}
              onChange={(e) => setQuestion(e.target.value)}
            />
          </div>
          <div className="space-y-1">
            <label htmlFor="research-concepts" className="text-xs text-muted">Concepts for cross-domain recombination (comma-separated)</label>
            <Input
              id="research-concepts"
              value={conceptsRaw}
              onChange={(e) => setConceptsRaw(e.target.value)}
            />
          </div>
          <Button
            variant="default"
            disabled={draftMut.isPending || !question.trim()}
            onClick={() => draftMut.mutate()}
          >
            <FlaskConical className="h-4 w-4" />
            {draftMut.isPending ? "Drafting…" : "Generate Study Draft"}
          </Button>
          {draftMut.isError && <ErrorState message={(draftMut.error as Error).message} />}
        </CardContent>
      </Card>

      {data ? (
        <div className="space-y-4">
          <div className="rounded-control border border-warn/40 bg-warn/10 px-3 py-2 text-xs text-warn">
            {data.note}
          </div>

          <Card>
            <CardHeader>
              <CardTitle>Competing Hypotheses</CardTitle>
              <Badge variant="outline">Stage: {data.study.stage}</Badge>
            </CardHeader>
            <CardContent className="space-y-2.5 text-xs">
              {data.study.hypotheses.map((h, i) => (
                <div key={i} className="rounded-control border border-border bg-bg p-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="font-semibold text-text">{h.statement}</span>
                    <Badge variant="warn">{h.epistemic_status}</Badge>
                  </div>
                  <p className="mt-1 text-muted">Falsification test: {h.falsification_test}</p>
                </div>
              ))}
              <div className="rounded-control border border-border bg-surface p-3 text-muted">
                <strong className="text-text">Reproducible protocol:</strong>{" "}
                {data.study.reproducible_protocol}
              </div>
            </CardContent>
          </Card>

          {data.creative_recombinations.length > 0 && (
            <Card>
              <CardHeader>
                <div className="flex items-center gap-2">
                  <Sparkles className="h-4 w-4 text-accent" />
                  <CardTitle>Creative Recombinations</CardTitle>
                </div>
                <Badge variant="warn">synthetic_output</Badge>
              </CardHeader>
              <CardContent className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                {data.creative_recombinations.map((c, i) => (
                  <div key={i} className="rounded-control border border-border bg-bg p-3 text-xs">
                    <div className="font-semibold text-text">{c.title}</div>
                    <div className="mt-1 font-mono text-[11px] text-muted">
                      novelty={c.novelty_score.toFixed(2)} · feasibility={c.feasibility_score.toFixed(2)}
                    </div>
                  </div>
                ))}
              </CardContent>
            </Card>
          )}
        </div>
      ) : (
        <EmptyState
          title="No draft generated yet"
          description="Enter a falsifiable research question above to generate competing hypotheses, a reproducible protocol, and cross-domain synthetic recombinations."
        />
      )}
    </div>
  );
}
