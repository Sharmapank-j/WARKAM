import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { warkamApi } from "@/lib/api";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge, statusBadgeVariant } from "@/components/ui/badge";
import { NativeSelect } from "@/components/ui/input";
import {
  CapabilityTag,
  EmptyState,
  LoadingState,
  PageHeading,
} from "@/components/shared/StateBlocks";

export function AgentsView() {
  const { selectedTaskId, setSelectedTaskId } = useWarkamStore();
  const [selectedNodeId, setSelectedNodeId] = useState<string | null>(null);

  const tasksQuery = useQuery({ queryKey: ["tasks"], queryFn: warkamApi.tasks });
  const activeId = selectedTaskId ?? tasksQuery.data?.tasks[0]?.id ?? null;

  const taskDetail = useQuery({
    queryKey: ["task", activeId],
    queryFn: () => warkamApi.task(activeId as string),
    enabled: Boolean(activeId),
  });

  const nodes = taskDetail.data?.execution_graph.nodes ?? [];
  const agents = taskDetail.data?.agents ?? [];

  // Deterministic clean horizontal DAG layout for SVG execution graph
  const nodePositions = new Map<string, { x: number; y: number }>();
  nodes.forEach((n, idx) => {
    nodePositions.set(n.id, {
      x: 40 + (idx % 4) * 200,
      y: 44 + Math.floor(idx / 4) * 105,
    });
  });
  const svgW = Math.max(680, Math.min(4, nodes.length) * 215 + 40);
  const svgH = Math.max(170, (Math.floor(Math.max(0, nodes.length - 1) / 4) + 1) * 115 + 30);
  const activeNode = nodes.find((n) => n.id === selectedNodeId) ?? nodes[0];

  return (
    <div className="mx-auto max-w-6xl p-4 sm:p-6">
      <PageHeading
        title="Agents & Execution Graph"
        description="Dynamic agent roles, multidisciplinary fusion, assigned capabilities, permissions, and interactive DAG execution graph."
        badge={<CapabilityTag kind="live" text="Real Contract Graph" />}
        actions={
          tasksQuery.data && tasksQuery.data.tasks.length > 0 ? (
            <NativeSelect
              value={activeId ?? ""}
              onChange={(e) => setSelectedTaskId(e.target.value)}
              className="max-w-xs text-xs"
            >
              {tasksQuery.data.tasks.slice(0, 20).map((t) => (
                <option key={t.id} value={t.id}>
                  {t.objective.slice(0, 48)}
                </option>
              ))}
            </NativeSelect>
          ) : null
        }
      />

      {taskDetail.isLoading ? (
        <LoadingState />
      ) : !taskDetail.data ? (
        <EmptyState
          title="No agent execution graph available"
          description="Run an objective in Chat to compile dynamic agents and an execution DAG."
        />
      ) : (
        <div className="space-y-4">
          {/* Interactive SVG Execution Graph */}
          <Card>
            <CardHeader>
              <CardTitle>Interactive Execution Graph (DAG)</CardTitle>
              <Badge variant="outline">{nodes.length} nodes · rev {taskDetail.data.compiler_revision}</Badge>
            </CardHeader>
            <CardContent className="space-y-3">
              <div className="overflow-x-auto rounded-control border border-border bg-bg p-2">
                <svg width={svgW} height={svgH} role="img" aria-label="Task execution DAG">
                  <defs>
                    <marker id="wk-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
                      <path d="M 0 0 L 10 5 L 0 10 z" fill="#525866" />
                    </marker>
                  </defs>
                  {nodes.map((n) =>
                    n.depends_on.map((depId) => {
                      const from = nodePositions.get(depId);
                      const to = nodePositions.get(n.id);
                      if (!from || !to) return null;
                      return (
                        <line
                          key={`${depId}->${n.id}`}
                          x1={from.x + 150}
                          y1={from.y + 26}
                          x2={to.x}
                          y2={to.y + 26}
                          stroke="#525866"
                          strokeWidth="1.5"
                          markerEnd="url(#wk-arrow)"
                        />
                      );
                    })
                  )}
                  {nodes.map((n) => {
                    const pos = nodePositions.get(n.id);
                    if (!pos) return null;
                    const selected = activeNode?.id === n.id;
                    const strokeColor =
                      n.status.toLowerCase() === "succeeded"
                        ? "#73CBA0"
                        : n.status.toLowerCase() === "failed"
                          ? "#E07A7A"
                          : selected
                            ? "#A5BAFF"
                            : "#303238";
                    return (
                      <g
                        key={n.id}
                        transform={`translate(${pos.x}, ${pos.y})`}
                        onClick={() => setSelectedNodeId(n.id)}
                        className="cursor-pointer"
                      >
                        <rect
                          width="156"
                          height="52"
                          rx="8"
                          fill="#1B1D22"
                          stroke={strokeColor}
                          strokeWidth={selected ? 2 : 1.2}
                        />
                        <text x="10" y="21" fill="#ECEDF0" fontSize="11" fontWeight="600">
                          {n.label.slice(0, 20)}
                        </text>
                        <text x="10" y="38" fill="#9A9EA8" fontSize="10" fontFamily="JetBrains Mono, monospace">
                          {n.status} · a:{n.attempts}
                        </text>
                      </g>
                    );
                  })}
                </svg>
              </div>
              {activeNode && (
                <div className="flex flex-wrap items-center justify-between gap-2 rounded-control border border-border bg-bg p-3 text-xs">
                  <div>
                    <div className="font-semibold text-text">{activeNode.label}</div>
                    <div className="font-mono text-[11px] text-muted">
                      id={activeNode.id} · depends_on=[{activeNode.depends_on.join(", ") || "none"}]
                    </div>
                  </div>
                  <Badge variant={statusBadgeVariant(activeNode.status)}>{activeNode.status}</Badge>
                </div>
              )}
            </CardContent>
          </Card>

          {/* Dynamic Agent Roles */}
          <div className="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
            {agents.map((a) => (
              <Card key={a.id}>
                <CardHeader>
                  <CardTitle className="truncate">{a.role_name}</CardTitle>
                  <Badge variant={statusBadgeVariant(a.state)}>{a.state}</Badge>
                </CardHeader>
                <CardContent className="space-y-2 text-xs">
                  <div className="flex flex-wrap gap-1">
                    {a.disciplines.map((d) => (
                      <Badge key={d} variant="accent">{d}</Badge>
                    ))}
                    <Badge variant="outline">{a.synthesis_kind}</Badge>
                  </div>
                  <div className="text-[11px] text-muted">
                    Strategies: {a.reasoning_strategies.join(", ") || "none"}
                  </div>
                  <div className="text-[11px] text-muted">
                    Capabilities: {a.assigned_capabilities.join(", ") || "none"}
                  </div>
                </CardContent>
              </Card>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
