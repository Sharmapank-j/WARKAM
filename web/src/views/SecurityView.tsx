import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { RefreshCw, ShieldAlert, ShieldCheck } from "lucide-react";
import { warkamApi } from "@/lib/api";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge, statusBadgeVariant } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/controls";
import {
  CapabilityTag,
  ErrorState,
  LoadingState,
  PageHeading,
} from "@/components/shared/StateBlocks";
import { formatShortTime } from "@/lib/utils";

export function SecurityView() {
  const qc = useQueryClient();
  const { requireApprovalForWrite, setRequireApprovalForWrite } = useWarkamStore();
  const statusQuery = useQuery({ queryKey: ["status"], queryFn: warkamApi.status });
  const auditQuery = useQuery({ queryKey: ["audit"], queryFn: warkamApi.audit });

  const estopActive = statusQuery.data?.emergency_stop_active ?? false;
  const estopMut = useMutation({
    mutationFn: (active: boolean) => warkamApi.setEmergencyStop(active),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["status"] });
      qc.invalidateQueries({ queryKey: ["audit"] });
    },
  });

  return (
    <div className="mx-auto max-w-6xl space-y-4 p-4 sm:p-6">
      <PageHeading
        title="Security, Privacy & Audit"
        description="Protected policy kernel controls, Emergency Stop kill-switch, local/remote boundary status, and tamper-evident SHA-256 audit ledger."
        badge={<CapabilityTag kind="live" text="Policy Kernel Enforced" />}
        actions={
          <Button
            size="sm"
            variant="secondary"
            disabled={auditQuery.isFetching}
            onClick={() => {
              void statusQuery.refetch();
              void auditQuery.refetch();
            }}
          >
            <RefreshCw className={`h-3.5 w-3.5 ${auditQuery.isFetching ? "animate-spin" : ""}`} />
            Refresh
          </Button>
        }
      />

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        <Card className={estopActive ? "border-danger" : ""}>
          <CardHeader>
            <div className="flex items-center gap-2">
              {estopActive ? (
                <ShieldAlert className="h-4 w-4 text-danger" />
              ) : (
                <ShieldCheck className="h-4 w-4 text-verified" />
              )}
              <CardTitle>Emergency Stop Kill-Switch</CardTitle>
            </div>
            <Badge variant={estopActive ? "danger" : "verified"}>
              {estopActive ? "STOP REQUESTED" : "armed & ready"}
            </Badge>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <p className="text-muted">
              Blocks new tasks and signals active inference to stop. An external operation already in progress may finish.
            </p>
            <Button
              variant={estopActive ? "verified" : "danger"}
              disabled={estopMut.isPending}
              onClick={() => estopMut.mutate(!estopActive)}
            >
              {estopActive ? "Reset Emergency Stop" : "Trigger Emergency Stop"}
            </Button>
            {estopMut.isError && (
              <ErrorState message={(estopMut.error as Error).message} />
            )}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Execution Boundaries &amp; Approvals</CardTitle>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <div className="flex items-center justify-between">
              <div>
                <div className="font-medium text-text">Offline-Only Mode</div>
                <div className="text-muted">Blocks non-local HTTP egress</div>
              </div>
              <Badge variant={statusQuery.data?.offline_only === true ? "verified" : "warn"}>
                {statusQuery.data?.offline_only === true ? "enforced" : statusQuery.data ? "off" : "unknown"}
              </Badge>
            </div>
            <div className="flex items-center justify-between">
              <div>
                <div className="font-medium text-text">Approval Gate for Write Actions</div>
                <div className="text-muted">Client-side confirmation preference</div>
              </div>
              <Switch
                checked={requireApprovalForWrite}
                onCheckedChange={setRequireApprovalForWrite}
                aria-label="Require approval for write actions"
              />
            </div>
            <div className="flex flex-wrap gap-1.5 pt-1">
              <Badge variant="verified">Local: active</Badge>
              <Badge variant="outline">Remote Cloud: disabled ($0.00)</Badge>
              <Badge variant="warn">Distributed Mesh: interface-only</Badge>
            </div>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Tamper-Evident Audit Ledger (SHA-256 Chain)</CardTitle>
          <Badge variant={auditQuery.data?.chain_verified ? "verified" : "danger"}>
            {auditQuery.data?.chain_verified ? "chain intact" : "verify failed"} · {auditQuery.data?.total_entries ?? 0} entries
          </Badge>
        </CardHeader>
        <CardContent className="overflow-x-auto p-0">
          {auditQuery.isLoading ? (
            <div className="p-4"><LoadingState /></div>
          ) : auditQuery.isError ? (
            <div className="p-4"><ErrorState message={(auditQuery.error as Error).message} /></div>
          ) : (
            <table className="w-full text-left text-xs">
              <thead className="border-b border-border text-[11px] uppercase text-muted">
                <tr>
                  <th className="px-4 py-2">#</th>
                  <th className="px-3 py-2">Time</th>
                  <th className="px-3 py-2">Actor</th>
                  <th className="px-3 py-2">Action</th>
                  <th className="px-3 py-2">Outcome</th>
                  <th className="px-4 py-2">Hash</th>
                </tr>
              </thead>
              <tbody>
                {(auditQuery.data?.recent ?? []).slice(0, 30).map((e) => (
                  <tr key={e.sequence} className="border-b border-border/60 last:border-0">
                    <td className="px-4 py-2 font-mono">{e.sequence}</td>
                    <td className="px-3 py-2 text-muted">{formatShortTime(e.timestamp)}</td>
                    <td className="px-3 py-2 font-mono text-[11px] text-accent">{e.actor}</td>
                    <td className="px-3 py-2 text-text">{e.action}</td>
                    <td className="px-3 py-2">
                      <Badge variant={statusBadgeVariant(e.outcome)}>{e.outcome}</Badge>
                    </td>
                    <td className="px-4 py-2 font-mono text-[11px] text-muted" title={e.entry_hash}>{e.entry_hash.slice(0, 14)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
