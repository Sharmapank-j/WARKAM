//! Pure React/SVG offline visual renderers for `mindmap`, `flowchart`/`mermaid`,
//! `timeline`, and interactive `actions`/`checklist` fenced blocks.
//! Zero external CDNs, zero eval, zero innerHTML injection — 100% declarative SVG/JSX.

import { useMemo, useRef, useState } from "react";
import {
  Check,
  CheckSquare,
  Code2,
  Copy,
  Download,
  ExternalLink,
  GitBranch,
  Network,
  Play,
  Save,
  Square,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { cn } from "@/lib/utils";

interface MindNode {
  label: string;
  depth: number;
  children: MindNode[];
}

interface PlacedMindNode {
  id: number;
  label: string;
  depth: number;
  x: number;
  y: number;
  w: number;
  h: number;
  parent?: { x: number; y: number; w: number; h: number };
}

function parseMindmap(raw: string): MindNode {
  const lines = raw
    .replace(/\r\n/g, "\n")
    .split("\n")
    .filter((l) => l.trim().length > 0 && !/^\s*mindmap\s*$/i.test(l));
  if (lines.length === 0) {
    return { label: "Mindmap", depth: 0, children: [] };
  }
  const cleanLabel = (s: string) =>
    s
      .trim()
      .replace(/^[-*•#]+\s*/, "")
      .replace(/^\(\((.*)\)\)$/, "$1")
      .replace(/^\[(.*)\]$/, "$1")
      .replace(/^\((.*)\)$/, "$1")
      .replace(/\*\*/g, "")
      .trim() || "Node";

  const root: MindNode = { label: cleanLabel(lines[0]), depth: 0, children: [] };
  const stack: Array<{ indent: number; node: MindNode }> = [
    { indent: lines[0].match(/^\s*/)?.[0].replace(/\t/g, "  ").length ?? 0, node: root },
  ];

  for (let i = 1; i < lines.length; i++) {
    const line = lines[i];
    const indent = line.match(/^\s*/)?.[0].replace(/\t/g, "  ").length ?? 0;
    const label = cleanLabel(line);
    while (stack.length > 1 && stack[stack.length - 1].indent >= indent) {
      stack.pop();
    }
    const parent = stack[stack.length - 1].node;
    const node: MindNode = { label, depth: parent.depth + 1, children: [] };
    parent.children.push(node);
    stack.push({ indent, node });
  }
  return root;
}

function layoutMindmap(root: MindNode): {
  nodes: PlacedMindNode[];
  width: number;
  height: number;
} {
  const COL_W = 235;
  const ROW_H = 44;
  const PAD_X = 28;
  const PAD_Y = 26;
  const NODE_H = 30;
  let nextRow = 0;
  let nextId = 0;
  let maxDepth = 0;
  const nodes: PlacedMindNode[] = [];

  const place = (node: MindNode, parent?: PlacedMindNode): number => {
    maxDepth = Math.max(maxDepth, node.depth);
    const labelW = Math.min(216, Math.max(104, node.label.length * 6.8 + 26));
    const x = PAD_X + node.depth * COL_W;
    const me: PlacedMindNode = {
      id: nextId++,
      label: node.label.length > 32 ? `${node.label.slice(0, 30)}…` : node.label,
      depth: node.depth,
      x,
      y: 0,
      w: labelW,
      h: NODE_H,
      parent: parent ? { x: parent.x, y: parent.y, w: parent.w, h: parent.h } : undefined,
    };
    const idx = nodes.push(me) - 1;
    let cy: number;
    if (node.children.length === 0) {
      cy = PAD_Y + nextRow * ROW_H;
      nextRow += 1;
    } else {
      const childYs = node.children.map((ch) => place(ch, me));
      cy = (childYs[0] + childYs[childYs.length - 1]) / 2;
    }
    nodes[idx].y = cy;
    // Update children's parent reference Y after centering.
    for (const n of nodes) {
      if (n.parent && n.parent.x === me.x && n.depth === me.depth + 1 && n.parent.y === 0) {
        n.parent.y = cy;
      }
    }
    return cy;
  };

  place(root);
  return {
    nodes,
    width: Math.max(520, PAD_X * 2 + (maxDepth + 1) * COL_W),
    height: Math.max(200, PAD_Y * 2 + Math.max(1, nextRow) * ROW_H),
  };
}

function downloadSvgElement(svg: SVGSVGElement | null, filename: string) {
  if (!svg) return;
  const serialized = new XMLSerializer().serializeToString(svg);
  const blob = new Blob([serialized], { type: "image/svg+xml;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function MindmapBlock({
  raw,
  onOpenInStudio,
}: {
  raw: string;
  onOpenInStudio?: (code: string, lang: string) => void;
}) {
  const [showSource, setShowSource] = useState(false);
  const [zoom, setZoom] = useState(1);
  const [copied, setCopied] = useState(false);
  const svgRef = useRef<SVGSVGElement | null>(null);

  const layout = useMemo(() => layoutMindmap(parseMindmap(raw)), [raw]);

  return (
    <div className="overflow-hidden rounded-control border border-border bg-bg">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border/70 bg-elevated/50 px-3 py-1.5">
        <div className="flex items-center gap-1.5 font-mono text-[10px] uppercase tracking-wider text-accent">
          <Network className="h-3.5 w-3.5" />
          <span>Mindmap</span>
        </div>
        <div className="flex flex-wrap items-center gap-1">
          {!showSource && (
            <>
              <button
                type="button"
                onClick={() => setZoom((z) => Math.max(0.6, Number((z - 0.15).toFixed(2))))}
                className="rounded px-1.5 py-0.5 text-muted hover:bg-bg hover:text-text"
                title="Zoom out"
              >
                <ZoomOut className="h-3 w-3" />
              </button>
              <button
                type="button"
                onClick={() => setZoom((z) => Math.min(1.6, Number((z + 0.15).toFixed(2))))}
                className="rounded px-1.5 py-0.5 text-muted hover:bg-bg hover:text-text"
                title="Zoom in"
              >
                <ZoomIn className="h-3 w-3" />
              </button>
            </>
          )}
          <button
            type="button"
            onClick={() => setShowSource((v) => !v)}
            className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] text-muted hover:bg-bg hover:text-text"
          >
            <Code2 className="h-3 w-3" />
            <span>{showSource ? "Diagram" : "Source"}</span>
          </button>
          <button
            type="button"
            onClick={() => downloadSvgElement(svgRef.current, "warkam-mindmap.svg")}
            className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] text-muted hover:bg-bg hover:text-text"
            title="Download SVG"
          >
            <Download className="h-3 w-3" />
            <span className="hidden sm:inline">SVG</span>
          </button>
          <button
            type="button"
            onClick={() => {
              void navigator.clipboard.writeText(raw).then(() => {
                setCopied(true);
                window.setTimeout(() => setCopied(false), 1200);
              });
            }}
            className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] text-muted hover:bg-bg hover:text-text"
          >
            {copied ? <Check className="h-3 w-3 text-verified" /> : <Copy className="h-3 w-3" />}
            <span className="hidden sm:inline">{copied ? "Copied" : "Copy"}</span>
          </button>
          {onOpenInStudio && (
            <button
              type="button"
              onClick={() => onOpenInStudio(raw, "markdown")}
              className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] text-muted hover:bg-bg hover:text-text"
            >
              <ExternalLink className="h-3 w-3" />
              <span className="hidden sm:inline">Studio</span>
            </button>
          )}
        </div>
      </div>

      {showSource ? (
        <pre className="max-h-72 overflow-auto p-3 font-mono text-xs text-text">{raw}</pre>
      ) : (
        <div className="overflow-auto bg-[#0E0F12] p-2">
          <svg
            ref={svgRef}
            width={Math.round(layout.width * zoom)}
            height={Math.round(layout.height * zoom)}
            viewBox={`0 0 ${layout.width} ${layout.height}`}
            role="img"
            aria-label="Interactive Mindmap"
            className="mx-auto block"
          >
            {layout.nodes.map((n) => {
              if (!n.parent) return null;
              const x1 = n.parent.x + n.parent.w;
              const y1 = n.parent.y + n.parent.h / 2;
              const x2 = n.x;
              const y2 = n.y + n.h / 2;
              const cx = (x1 + x2) / 2;
              const stroke = n.depth === 1 ? "#A5BAFF" : "#56607B";
              return (
                <path
                  key={`e-${n.id}`}
                  d={`M ${x1} ${y1} C ${cx} ${y1}, ${cx} ${y2}, ${x2} ${y2}`}
                  fill="none"
                  stroke={stroke}
                  strokeWidth={n.depth === 1 ? 1.8 : 1.2}
                  strokeOpacity={n.depth === 1 ? 0.85 : 0.7}
                />
              );
            })}
            {layout.nodes.map((n) => {
              const fill = n.depth === 0 ? "#242D4A" : n.depth === 1 ? "#1B1D22" : "#14161A";
              const stroke = n.depth === 0 ? "#A5BAFF" : n.depth === 1 ? "#73CBA0" : "#3E4352";
              const textColor = n.depth === 0 ? "#FFFFFF" : "#E5E7EC";
              return (
                <g key={`n-${n.id}`}>
                  <rect
                    x={n.x}
                    y={n.y}
                    width={n.w}
                    height={n.h}
                    rx={n.depth === 0 ? 10 : 7}
                    fill={fill}
                    stroke={stroke}
                    strokeWidth={n.depth === 0 ? 1.8 : 1.1}
                  />
                  <text
                    x={n.x + n.w / 2}
                    y={n.y + n.h / 2 + 4}
                    textAnchor="middle"
                    fill={textColor}
                    fontSize={n.depth === 0 ? 12 : 11}
                    fontWeight={n.depth === 0 ? 600 : 500}
                    fontFamily="Inter, system-ui, sans-serif"
                  >
                    {n.label}
                  </text>
                </g>
              );
            })}
          </svg>
        </div>
      )}
    </div>
  );
}

interface FlowNode {
  id: string;
  label: string;
  shape: "rect" | "round" | "diamond";
}

interface FlowEdge {
  from: string;
  to: string;
  label?: string;
}

function parseNodeToken(token: string): FlowNode {
  const t = token.trim();
  const rect = t.match(/^([A-Za-z0-9_-]+)\s*\[([^\]]+)\]$/);
  if (rect) return { id: rect[1], label: rect[2].trim(), shape: "rect" };
  const dia = t.match(/^([A-Za-z0-9_-]+)\s*\{([^}]+)\}$/);
  if (dia) return { id: dia[1], label: dia[2].trim(), shape: "diamond" };
  const rnd = t.match(/^([A-Za-z0-9_-]+)\s*\(([^)]+)\)$/);
  if (rnd) return { id: rnd[1], label: rnd[2].trim(), shape: "round" };
  const cleanId = t.replace(/[^A-Za-z0-9_-]/g, "_").slice(0, 24) || "N";
  return { id: cleanId, label: t, shape: "rect" };
}

function parseFlowchart(raw: string): {
  horizontal: boolean;
  nodes: FlowNode[];
  edges: FlowEdge[];
} {
  const lines = raw
    .replace(/\r\n/g, "\n")
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l.length > 0 && !l.startsWith("%%"));

  let horizontal = false;
  let isSeq = false;
  const nodeMap = new Map<string, FlowNode>();
  const edges: FlowEdge[] = [];

  const register = (n: FlowNode) => {
    const prev = nodeMap.get(n.id);
    if (!prev || (prev.label === prev.id && n.label !== n.id)) {
      nodeMap.set(n.id, n);
    }
  };

  for (const line of lines) {
    if (/^(flowchart|graph)\s+LR/i.test(line) || /^(flowchart|graph)\s+RL/i.test(line)) {
      horizontal = true;
      continue;
    }
    if (/^(flowchart|graph)\b/i.test(line)) continue;
    if (/^sequenceDiagram/i.test(line)) {
      isSeq = true;
      horizontal = true;
      continue;
    }
    if (isSeq) {
      const seq = line.match(/^([A-Za-z0-9_]+)\s*->>?\s*([A-Za-z0-9_]+)\s*:\s*(.*)$/);
      if (seq) {
        register({ id: seq[1], label: seq[1], shape: "round" });
        register({ id: seq[2], label: seq[2], shape: "round" });
        edges.push({ from: seq[1], to: seq[2], label: seq[3].trim() });
      }
      continue;
    }
    const edgeMatch = line.match(/^(.+?)\s*(?:-->|==>|-.->|->)\s*(?:\|([^|]+)\|)?\s*(.+)$/);
    if (edgeMatch) {
      const left = parseNodeToken(edgeMatch[1]);
      const right = parseNodeToken(edgeMatch[3]);
      register(left);
      register(right);
      edges.push({ from: left.id, to: right.id, label: edgeMatch[2]?.trim() });
    } else if (/^[A-Za-z0-9_-]+[[({]/.test(line)) {
      register(parseNodeToken(line));
    }
  }

  return { horizontal, nodes: Array.from(nodeMap.values()), edges };
}

function layoutFlowchart(parsed: ReturnType<typeof parseFlowchart>) {
  const { horizontal, nodes, edges } = parsed;
  const layer = new Map<string, number>();
  nodes.forEach((n) => layer.set(n.id, 0));
  // Bounded relaxation handles cycles safely.
  for (let pass = 0; pass < Math.max(1, nodes.length); pass++) {
    let changed = false;
    for (const e of edges) {
      const fromL = layer.get(e.from) ?? 0;
      const toL = layer.get(e.to) ?? 0;
      if (toL <= fromL && fromL + 1 < nodes.length) {
        layer.set(e.to, fromL + 1);
        changed = true;
      }
    }
    if (!changed) break;
  }

  const buckets = new Map<number, FlowNode[]>();
  nodes.forEach((n) => {
    const l = layer.get(n.id) ?? 0;
    const arr = buckets.get(l) ?? [];
    arr.push(n);
    buckets.set(l, arr);
  });

  const maxLayer = Math.max(0, ...Array.from(buckets.keys()));
  const maxPerLayer = Math.max(1, ...Array.from(buckets.values()).map((a) => a.length));

  const NW = 216;
  const NH = 42;
  const GAP_X = horizontal ? 72 : 34;
  const GAP_Y = horizontal ? 32 : 42;
  const PAD = 28;

  const pos = new Map<string, { x: number; y: number; w: number; h: number; node: FlowNode }>();
  for (let l = 0; l <= maxLayer; l++) {
    const group = buckets.get(l) ?? [];
    group.forEach((node, idx) => {
      const span = group.length;
      const offset = (maxPerLayer - span) / 2 + idx;
      const x = horizontal ? PAD + l * (NW + GAP_X) : PAD + offset * (NW + GAP_X);
      const y = horizontal ? PAD + offset * (NH + GAP_Y) : PAD + l * (NH + GAP_Y);
      pos.set(node.id, { x, y, w: NW, h: NH, node });
    });
  }

  const width = Math.max(
    460,
    PAD * 2 + (horizontal ? (maxLayer + 1) * NW + maxLayer * GAP_X : maxPerLayer * NW + (maxPerLayer - 1) * GAP_X)
  );
  const height = Math.max(
    180,
    PAD * 2 + (horizontal ? maxPerLayer * NH + (maxPerLayer - 1) * GAP_Y : (maxLayer + 1) * NH + maxLayer * GAP_Y)
  );
  return { pos, edges, width, height, horizontal };
}

export function FlowchartBlock({
  raw,
  label = "Flowchart",
  onOpenInStudio,
}: {
  raw: string;
  label?: string;
  onOpenInStudio?: (code: string, lang: string) => void;
}) {
  const [showSource, setShowSource] = useState(false);
  const [zoom, setZoom] = useState(1);
  const [copied, setCopied] = useState(false);
  const svgRef = useRef<SVGSVGElement | null>(null);

  const parsed = useMemo(() => parseFlowchart(raw), [raw]);
  const layout = useMemo(() => layoutFlowchart(parsed), [parsed]);

  return (
    <div className="overflow-hidden rounded-control border border-border bg-bg">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border/70 bg-elevated/50 px-3 py-1.5">
        <div className="flex items-center gap-1.5 font-mono text-[10px] uppercase tracking-wider text-verified">
          <GitBranch className="h-3.5 w-3.5" />
          <span>{label}</span>
        </div>
        <div className="flex flex-wrap items-center gap-1">
          {!showSource && (
            <>
              <button
                type="button"
                onClick={() => setZoom((z) => Math.max(0.6, Number((z - 0.15).toFixed(2))))}
                className="rounded px-1.5 py-0.5 text-muted hover:bg-bg hover:text-text"
                title="Zoom out"
              >
                <ZoomOut className="h-3 w-3" />
              </button>
              <button
                type="button"
                onClick={() => setZoom((z) => Math.min(1.6, Number((z + 0.15).toFixed(2))))}
                className="rounded px-1.5 py-0.5 text-muted hover:bg-bg hover:text-text"
                title="Zoom in"
              >
                <ZoomIn className="h-3 w-3" />
              </button>
            </>
          )}
          <button
            type="button"
            onClick={() => setShowSource((v) => !v)}
            className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] text-muted hover:bg-bg hover:text-text"
          >
            <Code2 className="h-3 w-3" />
            <span>{showSource ? "Diagram" : "Source"}</span>
          </button>
          <button
            type="button"
            onClick={() => downloadSvgElement(svgRef.current, "warkam-flowchart.svg")}
            className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] text-muted hover:bg-bg hover:text-text"
            title="Download SVG"
          >
            <Download className="h-3 w-3" />
            <span className="hidden sm:inline">SVG</span>
          </button>
          <button
            type="button"
            onClick={() => {
              void navigator.clipboard.writeText(raw).then(() => {
                setCopied(true);
                window.setTimeout(() => setCopied(false), 1200);
              });
            }}
            className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] text-muted hover:bg-bg hover:text-text"
          >
            {copied ? <Check className="h-3 w-3 text-verified" /> : <Copy className="h-3 w-3" />}
            <span className="hidden sm:inline">{copied ? "Copied" : "Copy"}</span>
          </button>
          {onOpenInStudio && (
            <button
              type="button"
              onClick={() => onOpenInStudio(raw, "markdown")}
              className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px] text-muted hover:bg-bg hover:text-text"
            >
              <ExternalLink className="h-3 w-3" />
              <span className="hidden sm:inline">Studio</span>
            </button>
          )}
        </div>
      </div>

      {showSource || parsed.nodes.length === 0 ? (
        <pre className="max-h-72 overflow-auto p-3 font-mono text-xs text-text">{raw}</pre>
      ) : (
        <div className="overflow-auto bg-[#0E0F12] p-2">
          <svg
            ref={svgRef}
            width={Math.round(layout.width * zoom)}
            height={Math.round(layout.height * zoom)}
            viewBox={`0 0 ${layout.width} ${layout.height}`}
            role="img"
            aria-label="Interactive Flowchart"
            className="mx-auto block"
          >
            <defs>
              <marker id="wk-arrow" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto">
                <path d="M0,0 L8,4 L0,8 Z" fill="#A5BAFF" />
              </marker>
            </defs>
            {layout.edges.map((e, i) => {
              const a = layout.pos.get(e.from);
              const b = layout.pos.get(e.to);
              if (!a || !b) return null;
              const x1 = layout.horizontal ? a.x + a.w : a.x + a.w / 2;
              const y1 = layout.horizontal ? a.y + a.h / 2 : a.y + a.h;
              const x2 = layout.horizontal ? b.x : b.x + b.w / 2;
              const y2 = layout.horizontal ? b.y + b.h / 2 : b.y;
              const mx = (x1 + x2) / 2;
              const my = (y1 + y2) / 2;
              return (
                <g key={`fe-${i}`}>
                  <path
                    d={
                      layout.horizontal
                        ? `M ${x1} ${y1} C ${mx} ${y1}, ${mx} ${y2}, ${x2} ${y2}`
                        : `M ${x1} ${y1} C ${x1} ${my}, ${x2} ${my}, ${x2} ${y2}`
                    }
                    fill="none"
                    stroke="#A5BAFF"
                    strokeOpacity={0.8}
                    strokeWidth={1.5}
                    markerEnd="url(#wk-arrow)"
                  />
                  {e.label && (
                    <g>
                      <rect
                        x={mx - Math.min(48, e.label.length * 3.8 + 8)}
                        y={my - 9}
                        width={Math.min(96, e.label.length * 7.6 + 16)}
                        height={18}
                        rx={6}
                        fill="#15171C"
                        stroke="#303238"
                      />
                      <text
                        x={mx}
                        y={my + 4}
                        textAnchor="middle"
                        fill="#E5E7EC"
                        fontSize={10}
                        fontFamily="JetBrains Mono, monospace"
                      >
                        {e.label.slice(0, 14)}
                      </text>
                    </g>
                  )}
                </g>
              );
            })}
            {Array.from(layout.pos.values()).map(({ x, y, w, h, node }) => {
              const cx = x + w / 2;
              const cy = y + h / 2;
              const text = node.label.length > 30 ? `${node.label.slice(0, 28)}…` : node.label;
              return (
                <g key={`fn-${node.id}`}>
                  {node.shape === "diamond" ? (
                    <polygon
                      points={`${cx},${y - 4} ${x + w + 4},${cy} ${cx},${y + h + 4} ${x - 4},${cy}`}
                      fill="#23221A"
                      stroke="#E6B566"
                      strokeWidth={1.4}
                    />
                  ) : (
                    <rect
                      x={x}
                      y={y}
                      width={w}
                      height={h}
                      rx={node.shape === "round" ? h / 2 : 8}
                      fill="#1B1D22"
                      stroke="#A5BAFF"
                      strokeWidth={1.2}
                    />
                  )}
                  <text
                    x={cx}
                    y={cy + 4}
                    textAnchor="middle"
                    fill="#ECEDF0"
                    fontSize={11}
                    fontWeight={500}
                    fontFamily="Inter, system-ui, sans-serif"
                  >
                    {text}
                  </text>
                </g>
              );
            })}
          </svg>
        </div>
      )}
    </div>
  );
}

export function TimelineBlock({ raw }: { raw: string }) {
  const entries = useMemo(() => {
    return raw
      .replace(/\r\n/g, "\n")
      .split("\n")
      .map((l) => l.trim())
      .filter(Boolean)
      .map((line, i) => {
        const cleaned = line.replace(/^[-*•]\s*/, "");
        const parts = cleaned.split(/\s*(?:\||—|:)\s*/);
        if (parts.length >= 3) {
          return { n: i + 1, phase: parts[0], title: parts[1], detail: parts.slice(2).join(" — ") };
        }
        if (parts.length === 2) {
          return { n: i + 1, phase: parts[0], title: parts[1], detail: "" };
        }
        return { n: i + 1, phase: `Step ${i + 1}`, title: cleaned, detail: "" };
      });
  }, [raw]);

  return (
    <div className="rounded-control border border-border bg-surface/60 p-3">
      <div className="mb-2.5 text-[10px] font-semibold uppercase tracking-wider text-accent">
        Chronological Timeline ({entries.length})
      </div>
      <ol className="relative space-y-2.5 border-l border-accent/35 pl-4">
        {entries.map((e) => (
          <li key={e.n} className="relative">
            <span className="absolute -left-[22px] top-0.5 flex h-4 w-4 items-center justify-center rounded-full border border-accent bg-bg font-mono text-[9px] text-accent">
              {e.n}
            </span>
            <div className="text-[11px] font-mono text-muted">{e.phase}</div>
            <div className="text-xs font-medium text-text">{e.title}</div>
            {e.detail && <div className="text-[11.5px] text-muted">{e.detail}</div>}
          </li>
        ))}
      </ol>
    </div>
  );
}

export function ActionChecklistBlock({
  raw,
  onRunAction,
  onSaveMemory,
}: {
  raw: string;
  onRunAction?: (prompt: string) => void;
  onSaveMemory?: (title: string, content: string) => void;
}) {
  const initial = useMemo(() => {
    return raw
      .replace(/\r\n/g, "\n")
      .split("\n")
      .map((l) => l.trim())
      .filter(Boolean)
      .map((line) => {
        const done = /^[-*•]?\s*\[x\]/i.test(line);
        const text = line
          .replace(/^[-*•]\s*/, "")
          .replace(/^\[[ xX]\]\s*/, "")
          .replace(/^\d+[.)]\s*/, "")
          .trim();
        return { text, done };
      })
      .filter((i) => i.text.length > 0);
  }, [raw]);

  const [checked, setChecked] = useState<boolean[]>(() => initial.map((i) => i.done));
  const [saved, setSaved] = useState(false);

  const doneCount = checked.filter(Boolean).length;
  const pct = initial.length ? Math.round((doneCount / initial.length) * 100) : 0;
  const nextPending = initial.find((_, idx) => !checked[idx]);

  return (
    <div className="rounded-control border border-border bg-surface/65 p-3 text-xs">
      <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
        <div className="font-mono text-[10px] uppercase tracking-wider text-accent">
          Action Checklist · {doneCount}/{initial.length} ({pct}%)
        </div>
        <div className="flex flex-wrap items-center gap-1">
          {nextPending && onRunAction && (
            <button
              type="button"
              onClick={() => onRunAction(nextPending.text)}
              className="inline-flex items-center gap-1 rounded border border-accent/40 bg-accent/10 px-2 py-0.5 text-[10.5px] font-medium text-accent hover:bg-accent/20"
            >
              <Play className="h-2.5 w-2.5" /> Run next
            </button>
          )}
          {onSaveMemory && (
            <button
              type="button"
              onClick={() => {
                onSaveMemory(
                  `Action plan (${initial.length} items)`,
                  initial.map((it, i) => `${i + 1}. [${checked[i] ? "x" : " "}] ${it.text}`).join("\n")
                );
                setSaved(true);
                window.setTimeout(() => setSaved(false), 1800);
              }}
              className="inline-flex items-center gap-1 rounded border border-border bg-bg px-2 py-0.5 text-[10.5px] text-muted hover:text-text"
            >
              <Save className="h-2.5 w-2.5" /> {saved ? "Saved" : "Save"}
            </button>
          )}
        </div>
      </div>
      <div className="mb-2.5 h-1.5 overflow-hidden rounded-full bg-bg">
        <div className="h-full rounded-full bg-verified transition-all" style={{ width: `${pct}%` }} />
      </div>
      <ol className="space-y-1.5">
        {initial.map((it, i) => (
          <li key={i} className="flex items-start gap-2">
            <span className="mt-0.5 w-5 shrink-0 font-mono text-[10.5px] text-muted/70">
              {i + 1}.
            </span>
            <button
              type="button"
              onClick={() =>
                setChecked((prev) => prev.map((v, idx) => (idx === i ? !v : v)))
              }
              className="mt-0.5 shrink-0 text-accent"
              aria-label={`Toggle action ${i + 1}`}
            >
              {checked[i] ? (
                <CheckSquare className="h-3.5 w-3.5 text-verified" />
              ) : (
                <Square className="h-3.5 w-3.5 text-muted" />
              )}
            </button>
            <span
              className={cn(
                "flex-1 leading-snug",
                checked[i] ? "text-muted line-through" : "text-text"
              )}
            >
              {it.text}
            </span>
          </li>
        ))}
      </ol>
    </div>
  );
}
