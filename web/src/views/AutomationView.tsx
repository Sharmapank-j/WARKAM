import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { warkamApi } from "@/lib/api";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  CapabilityTag,
  EmptyState,
  ErrorState,
  LoadingState,
  PageHeading,
} from "@/components/shared/StateBlocks";

export function AutomationView() {
  const qc = useQueryClient();
  const [objTitle, setObjTitle] = useState("");
  const [trigger, setTrigger] = useState("daily 09:00");
  const [schObj, setSchObj] = useState("");

  const autoQuery = useQuery({ queryKey: ["automation"], queryFn: warkamApi.automation });

  const addObj = useMutation({
    mutationFn: () => warkamApi.addObjective(objTitle.trim()),
    onSuccess: () => {
      setObjTitle("");
      qc.invalidateQueries({ queryKey: ["automation"] });
    },
  });

  const addSch = useMutation({
    mutationFn: () => warkamApi.addSchedule(trigger.trim(), schObj.trim()),
    onSuccess: () => {
      setSchObj("");
      qc.invalidateQueries({ queryKey: ["automation"] });
    },
  });

  return (
    <div className="mx-auto max-w-5xl space-y-4 p-4 sm:p-6">
      <PageHeading
        title="Automation & Personal Objectives"
        description="Persistent long-term objectives and scheduled task definitions backed by PersonalIntelligenceStore."
        badge={<CapabilityTag kind="experimental" text="Saved schedules only · automatic runs unavailable" />}
      />

      {autoQuery.isLoading ? (
        <LoadingState />
      ) : autoQuery.isError ? (
        <ErrorState message={(autoQuery.error as Error).message} onRetry={() => autoQuery.refetch()} />
      ) : (
        <>
          <div className="rounded-control border border-warn/40 bg-warn/10 px-3 py-2 text-xs text-warn">
            {autoQuery.data?.note}
          </div>

          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            <Card>
              <CardHeader>
                <CardTitle>Long-Term Objectives ({autoQuery.data?.objectives.length ?? 0})</CardTitle>
              </CardHeader>
              <CardContent className="space-y-3">
                <div className="flex gap-2">
                  <Input
                    value={objTitle}
                    onChange={(e) => setObjTitle(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" && objTitle.trim() && !addObj.isPending) addObj.mutate();
                    }}
                    placeholder="Add persistent objective..."
                  />
                  <Button
                    variant="default"
                    disabled={addObj.isPending || !objTitle.trim()}
                    onClick={() => addObj.mutate()}
                  >
                    <Plus className="h-3.5 w-3.5" /> Add
                  </Button>
                </div>
                {addObj.isError && <ErrorState message={(addObj.error as Error).message} />}
                {autoQuery.data?.objectives.length === 0 ? (
                  <EmptyState title="No objectives saved" description="Record a persistent collaboration objective above." />
                ) : (
                  <div className="space-y-2">
                    {autoQuery.data?.objectives.map((o) => (
                      <div key={o.id} className="flex items-center justify-between gap-2 rounded-control border border-border bg-bg p-2.5 text-xs">
                        <span className="font-medium text-text">{o.title}</span>
                        <Badge variant={o.active ? "verified" : "outline"}>{o.active ? "active" : "paused"}</Badge>
                      </div>
                    ))}
                  </div>
                )}
              </CardContent>
            </Card>

            <Card>
              <CardHeader>
                <CardTitle>Scheduled Workflows ({autoQuery.data?.schedules.length ?? 0})</CardTitle>
              </CardHeader>
              <CardContent className="space-y-3">
                <div className="space-y-2">
                  <Input value={trigger} onChange={(e) => setTrigger(e.target.value)} placeholder="Trigger (e.g. daily 09:00)" />
                  <div className="flex gap-2">
                    <Input
                      value={schObj}
                      onChange={(e) => setSchObj(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" && trigger.trim() && schObj.trim() && !addSch.isPending) addSch.mutate();
                      }}
                      placeholder="Task objective..."
                    />
                    <Button
                      variant="default"
                      disabled={addSch.isPending || !trigger.trim() || !schObj.trim()}
                      onClick={() => addSch.mutate()}
                    >
                      Save
                    </Button>
                  </div>
                  {addSch.isError && <ErrorState message={(addSch.error as Error).message} />}
                </div>
                {autoQuery.data?.schedules.length === 0 ? (
                  <EmptyState title="No schedules yet" description="Define a recurring workflow trigger above." />
                ) : (
                  <div className="space-y-2">
                    {autoQuery.data?.schedules.map((s) => (
                      <div key={s.id} className="rounded-control border border-border bg-bg p-2.5 text-xs">
                        <div className="flex items-center justify-between gap-2">
                          <span className="font-mono text-accent">{s.trigger}</span>
                          <Badge variant={s.enabled ? "verified" : "outline"}>{s.enabled ? "enabled" : "disabled"}</Badge>
                        </div>
                        <div className="mt-1 text-text">{s.objective}</div>
                      </div>
                    ))}
                  </div>
                )}
              </CardContent>
            </Card>
          </div>
        </>
      )}
    </div>
  );
}
