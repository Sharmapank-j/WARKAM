import { useEffect, useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { AlertTriangle, CheckCircle2, Code2, Download, Eye, Image as ImageIcon, Monitor, Play, ShieldCheck, Smartphone, Tablet, Trash2 } from "lucide-react";
import { warkamApi } from "@/lib/api";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { Input, NativeSelect, Textarea } from "@/components/ui/input";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/controls";
import {
  buildSafePreviewDoc,
  CapabilityTag,
  downloadFilenameForLang,
  PageHeading,
  SafeProse,
} from "@/components/shared/StateBlocks";
import { CodeArtifactEditor } from "@/components/editors/LazyEditors";
import { downloadTextFile } from "@/lib/utils";

const STUDIO_TEMPLATES: Record<string, { label: string; lang: string; code: string }> = {
  landing: {
    label: "Responsive Landing",
    lang: "html",
    code: `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>PulseFlow — Minimal Focus</title>
  <style>
    :root { --bg: #101114; --surface: #1b1d22; --border: #303238; --text: #ecedf0; --muted: #9aa0ab; --accent: #a5baff; --ok: #73cba0; }
    * { box-sizing: border-box; }
    body { margin: 0; font-family: system-ui, -apple-system, sans-serif; background: var(--bg); color: var(--text); line-height: 1.5; }
    .wrap { max-width: 960px; margin: 0 auto; padding: 32px 20px; }
    header { display: flex; align-items: center; justify-content: space-between; gap: 16px; border-bottom: 1px solid var(--border); padding-bottom: 16px; }
    .brand { font-weight: 700; letter-spacing: -0.02em; }
    .pill { font-size: 12px; color: var(--ok); border: 1px solid rgba(115,203,160,0.4); border-radius: 999px; padding: 3px 10px; }
    .hero { padding: 48px 0 32px; display: grid; gap: 16px; }
    h1 { margin: 0; font-size: clamp(28px, 5vw, 44px); letter-spacing: -0.03em; }
    p { margin: 0; color: var(--muted); max-width: 58ch; }
    .timer { margin-top: 8px; background: var(--surface); border: 1px solid var(--border); border-radius: 14px; padding: 20px; display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 16px; }
    .clock { font-family: ui-monospace, SFMono-Regular, monospace; font-size: 36px; font-weight: 700; color: var(--accent); font-variant-numeric: tabular-nums; }
    .btns { display: flex; flex-wrap: wrap; gap: 8px; }
    button { border: 1px solid var(--border); background: var(--bg); color: var(--text); padding: 8px 14px; border-radius: 8px; cursor: pointer; font-weight: 600; font-size: 13px; }
    button.primary { background: var(--accent); color: #101114; border-color: var(--accent); }
    .grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 14px; margin-top: 24px; }
    .card { background: var(--surface); border: 1px solid var(--border); border-radius: 12px; padding: 16px; }
    .card h3 { margin: 0 0 6px; font-size: 14px; }
    @media (max-width: 720px) { .grid { grid-template-columns: 1fr; } .wrap { padding: 20px 16px; } }
  </style>
</head>
<body>
  <div class="wrap">
    <header><span class="brand">PulseFlow</span><span class="pill">Zero-CDN · Local Sandbox</span></header>
    <section class="hero">
      <h1>Deep focus without distractions.</h1>
      <p>A self-contained responsive starter tested across Desktop, Tablet, and Mobile inside WARKAM&apos;s CSP-isolated preview.</p>
      <div class="timer">
        <div>
          <div class="clock" id="clock">25:00</div>
          <div id="status" style="font-size:12px;color:var(--muted)">Ready</div>
        </div>
        <div class="btns">
          <button class="primary" id="startBtn">Start</button>
          <button id="pauseBtn">Pause</button>
          <button id="resetBtn">Reset</button>
        </div>
      </div>
    </section>
    <section class="grid">
      <div class="card"><h3>Offline First</h3><p>No external fonts, trackers, or third-party scripts.</p></div>
      <div class="card"><h3>Responsive Grid</h3><p>Collapses cleanly below 720px for phones.</p></div>
      <div class="card"><h3>Interactive JS</h3><p>Enable Run Interactive to test live countdown controls.</p></div>
    </section>
  </div>
  <script>
    let remaining = 25 * 60;
    let timerId = null;
    const clock = document.getElementById("clock");
    const statusEl = document.getElementById("status");
    const render = () => {
      const m = String(Math.floor(remaining / 60)).padStart(2, "0");
      const s = String(remaining % 60).padStart(2, "0");
      clock.textContent = m + ":" + s;
    };
    document.getElementById("startBtn").addEventListener("click", () => {
      if (timerId !== null) return;
      statusEl.textContent = "Focusing";
      timerId = setInterval(() => {
        if (remaining <= 0) { clearInterval(timerId); timerId = null; statusEl.textContent = "Session complete"; return; }
        remaining -= 1;
        render();
      }, 1000);
    });
    document.getElementById("pauseBtn").addEventListener("click", () => {
      if (timerId !== null) { clearInterval(timerId); timerId = null; statusEl.textContent = "Paused"; }
    });
    document.getElementById("resetBtn").addEventListener("click", () => {
      if (timerId !== null) { clearInterval(timerId); timerId = null; }
      remaining = 25 * 60;
      statusEl.textContent = "Ready";
      render();
    });
  </script>
</body>
</html>`,
  },
  svg: {
    label: "SVG Badge",
    lang: "xml",
    code: `<svg xmlns="http://www.w3.org/2000/svg" width="480" height="220" viewBox="0 0 480 220">
  <rect width="480" height="220" rx="20" fill="#1b1d22" stroke="#303238" stroke-width="2"/>
  <circle cx="96" cy="110" r="44" fill="none" stroke="#a5baff" stroke-width="6"/>
  <circle cx="96" cy="110" r="14" fill="#73cba0"/>
  <text x="168" y="102" fill="#ecedf0" font-family="system-ui, sans-serif" font-size="28" font-weight="700">warkam</text>
  <text x="168" y="132" fill="#9aa0ab" font-family="ui-monospace, monospace" font-size="14">observer-governed · local-first</text>
</svg>`,
  },
  python: {
    label: "Python CLI",
    lang: "python",
    code: `"""Safe unit converter CLI using stdlib argparse and explicit dispatch."""
import argparse

CONVERTERS = {
    "c-to-f": lambda v: (v * 9 / 5) + 32,
    "f-to-c": lambda v: (v - 32) * 5 / 9,
    "km-to-mi": lambda v: v * 0.621371,
    "mi-to-km": lambda v: v / 0.621371,
    "kg-to-lb": lambda v: v * 2.20462,
    "lb-to-kg": lambda v: v / 2.20462,
}

def main() -> None:
    parser = argparse.ArgumentParser(description="Unit conversion CLI")
    parser.add_argument("--mode", required=True, choices=sorted(CONVERTERS))
    parser.add_argument("--value", required=True, type=float)
    args = parser.parse_args()
    print(f"{CONVERTERS[args.mode](args.value):.2f}")

if __name__ == "__main__":
    main()
`,
  },
};

export function StudioView() {
  const {
    studioCode,
    studioLanguage,
    setStudioCode,
    setStudioLanguage,
    studioMarkdown,
    setStudioMarkdown,
    pythonSyntaxCheck,
  } = useWarkamStore();

  const [cells, setCells] = useState<string[][]>([
    ["Component", "Power (mW)", "Status"],
    ["MCU", "12", "verified"],
    ["BLE Radio", "8", "planned"],
    ["Sensor AFE", "3.5", "verified"],
  ]);

  const [slides, setSlides] = useState<Array<{ title: string; bullets: string }>>([
    { title: "WARKAM Architecture", bullets: "Unified Rust kernel\nObserver-governed execution\nLocal-first privacy" },
    { title: "Resource Adaptation", bullets: "RAKE L0-L5 hierarchy\nHot / Warm / Cold tiers\nMandatory gates never dropped" },
  ]);

  const [mediaInfo, setMediaInfo] = useState<{ name: string; type: string; size: number; url: string } | null>(null);
  const [ingestResult, setIngestResult] = useState<Awaited<ReturnType<typeof warkamApi.ingestMultimodal>> | null>(null);
  const [ingestError, setIngestError] = useState<string | null>(null);
  const [imgPrompt, setImgPrompt] = useState("");
  const [imgSize, setImgSize] = useState("512x512");
  const imgCfgQuery = useQuery({ queryKey: ["image-config"], queryFn: warkamApi.imageConfig });
  const imgGenMut = useMutation({
    mutationFn: (estimated_usd: number) => warkamApi.generateImage({
      prompt: imgPrompt.trim(), size: imgSize, estimated_usd, confirmed_endpoint: imgCfgQuery.data?.backend?.endpoint,
    }),
  });
  const ingestMut = useMutation({
    mutationFn: async (file: File) => {
      const buf = new Uint8Array(await file.arrayBuffer());
      let bin = "";
      for (let i = 0; i < buf.length; i += 0x8000) {
        bin += String.fromCharCode(...buf.subarray(i, i + 0x8000));
      }
      return warkamApi.ingestMultimodal({
        filename: file.name,
        mime_type: file.type || undefined,
        data_base64: btoa(bin),
      });
    },
    onSuccess: (res) => {
      setIngestError(null);
      setIngestResult(res);
    },
    onError: (e: Error) => {
      setIngestResult(null);
      setIngestError(e.message);
    },
  });
  const [previewMode, setPreviewMode] = useState<"edit" | "static" | "interactive">("edit");
  const [viewport, setViewport] = useState<"desktop" | "tablet" | "mobile">("desktop");
  const codeCheckMut = useMutation({
    mutationFn: () =>
      warkamApi.checkCode({
        code: studioCode,
        language: studioLanguage === "xml" && /<svg[\s>]/i.test(studioCode) ? "svg" : studioLanguage,
        python_ast: pythonSyntaxCheck && studioLanguage === "python",
      }),
  });
  const isHtml = studioLanguage === "html";
  const canPreviewCode =
    isHtml || (studioLanguage === "xml" && /<svg[\s>]/i.test(studioCode));
  const viewportWidthClass =
    viewport === "mobile"
      ? "mx-auto w-[390px] max-w-full"
      : viewport === "tablet"
        ? "mx-auto w-[768px] max-w-full"
        : "w-full";

  useEffect(() => {
    return () => {
      if (mediaInfo?.url) URL.revokeObjectURL(mediaInfo.url);
    };
  }, [mediaInfo]);

  const exportCsv = () => {
    const csv = cells.map((row) => row.map((c) => `"${c.replace(/"/g, '""')}"`).join(",")).join("\n");
    downloadTextFile("warkam-sheet.csv", csv, "text/csv;charset=utf-8");
  };

  return (
    <div className="mx-auto max-w-6xl p-4 sm:p-6">
      <PageHeading
        title="Studio & Artifacts"
        description="Local client-side authoring for code (Monaco), documents, spreadsheets, presentation outlines, and multimedia inspection."
        badge={<CapabilityTag kind="local" text="Client-Side Editor" />}
      />

      <Tabs defaultValue="code" className="space-y-4">
        <TabsList>
          <TabsTrigger value="code">Code</TabsTrigger>
          <TabsTrigger value="doc">Document</TabsTrigger>
          <TabsTrigger value="sheet">Spreadsheet</TabsTrigger>
          <TabsTrigger value="slides">Presentation</TabsTrigger>
          <TabsTrigger value="media">Multimedia</TabsTrigger>
        </TabsList>

        <TabsContent value="code">
          <Card>
            <CardHeader>
              <CardTitle>Code Editor (Monaco)</CardTitle>
              <div className="flex flex-wrap items-center gap-2">
                <NativeSelect
                  value=""
                  aria-label="Load starter template"
                  onChange={(e) => {
                    const tpl = STUDIO_TEMPLATES[e.target.value];
                    if (!tpl) return;
                    setStudioLanguage(tpl.lang);
                    setStudioCode(tpl.code);
                    codeCheckMut.reset();
                    setPreviewMode(tpl.lang === "html" || tpl.lang === "xml" ? "static" : "edit");
                  }}
                  className="h-7 w-auto text-xs"
                >
                  <option value="">Load starter…</option>
                  {Object.entries(STUDIO_TEMPLATES).map(([id, tpl]) => (
                    <option key={id} value={id}>{tpl.label}</option>
                  ))}
                </NativeSelect>
                <NativeSelect
                  value={studioLanguage}
                  onChange={(e) => {
                    setStudioLanguage(e.target.value);
                    setPreviewMode("edit");
                  }}
                  className="h-7 text-xs"
                >
                  {["typescript", "javascript", "rust", "python", "json", "markdown", "html", "xml", "css"].map((l) => (
                    <option key={l} value={l}>{l === "xml" ? "xml / svg" : l}</option>
                  ))}
                </NativeSelect>
                {canPreviewCode && (
                  <Button
                    size="sm"
                    variant={previewMode === "static" ? "default" : "secondary"}
                    onClick={() => setPreviewMode((m) => (m === "static" ? "edit" : "static"))}
                  >
                    {previewMode === "static" ? <Code2 className="h-3.5 w-3.5" /> : <Eye className="h-3.5 w-3.5" />}
                    {previewMode === "static" ? "Editor" : "Static"}
                  </Button>
                )}
                {isHtml && (
                  <Button
                    size="sm"
                    variant={previewMode === "interactive" ? "verified" : "secondary"}
                    onClick={() =>
                      setPreviewMode((m) => (m === "interactive" ? "static" : "interactive"))
                    }
                    title="Opt-in isolated script sandbox (no network, cookies, or storage)"
                  >
                    <Play className="h-3.5 w-3.5" />
                    {previewMode === "interactive" ? "Stop JS" : "Run Interactive"}
                  </Button>
                )}
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={codeCheckMut.isPending || !studioCode.trim()}
                  onClick={() => codeCheckMut.mutate()}
                  title="Run zero-execution static checks via WARKAM Observer (plus isolated Python AST parse when enabled in Settings)"
                >
                  <ShieldCheck className="h-3.5 w-3.5" />
                  {codeCheckMut.isPending ? "Checking…" : "Check Code"}
                </Button>
                <Button
                  size="sm"
                  onClick={() =>
                    downloadTextFile(
                      downloadFilenameForLang(studioLanguage, studioCode),
                      studioCode
                    )
                  }
                >
                  <Download className="h-3.5 w-3.5" /> Export
                </Button>
              </div>
            </CardHeader>
            <CardContent className="space-y-3">
              {codeCheckMut.isError && (
                <div role="alert" className="rounded-control border border-danger/40 bg-danger/10 px-3 py-2 text-xs text-danger">
                  Code check failed: {(codeCheckMut.error as Error).message}
                </div>
              )}
              {codeCheckMut.data && (
                <div
                  role="status"
                  className={`space-y-1.5 rounded-control border px-3 py-2 text-xs ${
                    codeCheckMut.data.ok
                      ? "border-verified/40 bg-verified/10 text-verified"
                      : "border-warn/40 bg-warn/10 text-warn"
                  }`}
                >
                  <div className="flex flex-wrap items-center gap-2 font-medium">
                    {codeCheckMut.data.ok ? (
                      <CheckCircle2 className="h-3.5 w-3.5" />
                    ) : (
                      <AlertTriangle className="h-3.5 w-3.5" />
                    )}
                    <span>
                      {codeCheckMut.data.ok
                        ? "Static check passed — zero issues detected"
                        : `Observer flagged ${codeCheckMut.data.warnings.length} issue(s)`}
                    </span>
                    <span className="ml-auto font-mono text-[10.5px] opacity-80">
                      {codeCheckMut.data.language}
                      {codeCheckMut.data.ast_checked ? " · AST checked (isolated)" : " · zero-execution"}
                    </span>
                  </div>
                  {codeCheckMut.data.warnings.length > 0 && (
                    <ul className="list-disc space-y-0.5 pl-5 text-[11px] text-text/90">
                      {codeCheckMut.data.warnings.map((w, idx) => (
                        <li key={idx}>{w}</li>
                      ))}
                    </ul>
                  )}
                </div>
              )}
              {canPreviewCode && previewMode !== "edit" ? (
                <div className="space-y-2">
                  <div className="flex flex-wrap items-center justify-between gap-2 text-[11px]">
                    <div className="inline-flex items-center gap-1 rounded-control border border-border bg-bg p-0.5">
                      {([
                        { id: "desktop", label: "Desktop", icon: Monitor },
                        { id: "tablet", label: "Tablet (768px)", icon: Tablet },
                        { id: "mobile", label: "Mobile (390px)", icon: Smartphone },
                      ] as const).map(({ id, label, icon: Icon }) => (
                        <button
                          key={id}
                          type="button"
                          onClick={() => setViewport(id)}
                          aria-pressed={viewport === id}
                          className={`inline-flex items-center gap-1 rounded px-2 py-1 text-[11px] font-medium transition-colors ${
                            viewport === id
                              ? "bg-elevated text-accent"
                              : "text-muted hover:text-text"
                          }`}
                        >
                          <Icon className="h-3 w-3" />
                          <span>{label}</span>
                        </button>
                      ))}
                    </div>
                    <span className={previewMode === "interactive" ? "text-verified" : "text-muted"}>
                      {previewMode === "interactive"
                        ? "Interactive isolated sandbox · JS allowed, network/cookies/storage blocked"
                        : "Static sandbox · scripts, network & storage disabled"}
                    </span>
                  </div>
                  <div className="overflow-x-auto rounded-control border border-border bg-bg/60 p-2">
                    <iframe
                      key={`${previewMode}-${viewport}`}
                      title={`Sandboxed Studio ${previewMode} preview`}
                      sandbox={previewMode === "interactive" ? "allow-scripts" : ""}
                      referrerPolicy="no-referrer"
                      srcDoc={buildSafePreviewDoc(
                        studioLanguage === "xml" ? "svg" : "html",
                        studioCode,
                        previewMode === "interactive",
                        false
                      )}
                      className={`block h-[460px] rounded border border-border bg-[#101114] ${viewportWidthClass}`}
                    />
                  </div>
                </div>
              ) : (
                <CodeArtifactEditor
                  value={studioCode}
                  language={studioLanguage}
                  onChange={setStudioCode}
                  height="440px"
                />
              )}
            </CardContent>
          </Card>
        </TabsContent>

        <TabsContent value="doc">
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            <Card className="min-w-0">
              <CardHeader>
                <CardTitle>Markdown Source</CardTitle>
                <Button size="sm" onClick={() => downloadTextFile("warkam-doc.md", studioMarkdown)}>
                  <Download className="h-3.5 w-3.5" /> Export .md
                </Button>
              </CardHeader>
              <CardContent>
                <Textarea
                  rows={16}
                  value={studioMarkdown}
                  onChange={(e) => setStudioMarkdown(e.target.value)}
                  className="font-mono text-xs"
                />
              </CardContent>
            </Card>
            <Card className="min-w-0">
              <CardHeader>
                <CardTitle>Live Preview</CardTitle>
              </CardHeader>
              <CardContent className="min-w-0 overflow-x-auto">
                <SafeProse content={studioMarkdown} />
              </CardContent>
            </Card>
          </div>
        </TabsContent>

        <TabsContent value="sheet">
          <Card>
            <CardHeader>
              <CardTitle>Spreadsheet Grid</CardTitle>
              <div className="flex flex-wrap gap-2">
                <Button
                  size="sm"
                  onClick={() => setCells((prev) => [...prev, prev[0].map(() => "")])}
                >
                  Add Row
                </Button>
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => setCells((prev) => prev.map((rw, idx) => [...rw, idx === 0 ? `Col ${rw.length + 1}` : ""]))}
                >
                  Add Column
                </Button>
                <Button size="sm" onClick={exportCsv}>
                  <Download className="h-3.5 w-3.5" /> Export CSV
                </Button>
              </div>
            </CardHeader>
            <CardContent className="overflow-x-auto">
              <table className="w-full border-collapse text-xs">
                <tbody>
                  {cells.map((row, r) => (
                    <tr key={r}>
                      {row.map((val, c) => (
                        <td key={c} className="border border-border p-1">
                          <input
                            value={val}
                            onChange={(e) => {
                              const next = cells.map((rw) => [...rw]);
                              next[r][c] = e.target.value;
                              setCells(next);
                            }}
                            className={`w-full bg-transparent px-1.5 py-1 text-text focus:outline-none ${r === 0 ? "font-semibold" : ""}`}
                          />
                        </td>
                      ))}
                      <td className="w-8 border border-border p-0.5 text-center">
                        {r > 0 && (
                          <button
                            type="button"
                            aria-label={`Remove row ${r}`}
                            onClick={() => setCells((prev) => prev.filter((_, idx) => idx !== r))}
                            className="rounded p-1 text-muted hover:text-danger"
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </CardContent>
          </Card>
        </TabsContent>

        <TabsContent value="slides">
          <Card>
            <CardHeader>
              <CardTitle>Presentation Outline</CardTitle>
              <div className="flex gap-2">
                <Button
                  size="sm"
                  onClick={() => setSlides((s) => [...s, { title: `Slide ${s.length + 1}`, bullets: "Key point" }])}
                >
                  Add Slide
                </Button>
                <Button
                  size="sm"
                  onClick={() => downloadTextFile("warkam-deck.json", JSON.stringify(slides, null, 2), "application/json")}
                >
                  <Download className="h-3.5 w-3.5" /> Export JSON
                </Button>
              </div>
            </CardHeader>
            <CardContent className="grid grid-cols-1 gap-3 md:grid-cols-2">
              {slides.map((sl, i) => (
                <div key={i} className="space-y-2 rounded-control border border-border bg-bg p-3">
                  <div className="flex items-center gap-2">
                    <Input
                      value={sl.title}
                      onChange={(e) => {
                        const next = [...slides];
                        next[i] = { ...next[i], title: e.target.value };
                        setSlides(next);
                      }}
                      className="font-semibold"
                    />
                    {slides.length > 1 && (
                      <Button
                        size="icon"
                        variant="ghost"
                        aria-label={`Remove slide ${i + 1}`}
                        onClick={() => setSlides((prev) => prev.filter((_, idx) => idx !== i))}
                      >
                        <Trash2 className="h-3.5 w-3.5 text-muted hover:text-danger" />
                      </Button>
                    )}
                  </div>
                  <Textarea
                    rows={4}
                    value={sl.bullets}
                    onChange={(e) => {
                      const next = [...slides];
                      next[i] = { ...next[i], bullets: e.target.value };
                      setSlides(next);
                    }}
                    className="text-xs"
                  />
                </div>
              ))}
            </CardContent>
          </Card>
        </TabsContent>

        <TabsContent value="media" className="space-y-4">
          <Card>
            <CardHeader>
              <CardTitle>Multimodal Inspector (Local + Pure-Rust Backend Parser)</CardTitle>
              <CapabilityTag kind="local" text="PDF / Image / Audio / Video" />
            </CardHeader>
            <CardContent className="space-y-3 text-xs">
              <input
                type="file"
                accept="image/*,audio/*,video/*,application/pdf,.pdf"
                onChange={(e) => {
                  const f = e.target.files?.[0];
                  if (!f) return;
                  if (mediaInfo?.url) URL.revokeObjectURL(mediaInfo.url);
                  setMediaInfo({ name: f.name, type: f.type, size: f.size, url: URL.createObjectURL(f) });
                  setIngestResult(null);
                  setIngestError(null);
                  if (f.size <= 10 * 1024 * 1024) ingestMut.mutate(f);
                }}
              />
              {mediaInfo ? (
                <div className="space-y-2">
                  <div className="font-mono text-muted">
                    {mediaInfo.name} · {mediaInfo.type || "unknown"} · {mediaInfo.size} bytes
                  </div>
                  {mediaInfo.type.startsWith("image/") && (
                    <img src={mediaInfo.url} alt={mediaInfo.name} className="max-h-72 rounded-control border border-border" />
                  )}
                  {mediaInfo.type.startsWith("audio/") && <audio controls src={mediaInfo.url} className="w-full" />}
                  {mediaInfo.type.startsWith("video/") && <video controls src={mediaInfo.url} className="max-h-72 w-full rounded-control border border-border" />}
                </div>
              ) : (
                <p className="text-muted">Select a PDF, image, audio, or video file (≤ 10 MiB) to inspect headers and extract PDF text locally.</p>
              )}
              {ingestMut.isPending && <div className="text-muted">Inspecting file metadata on backend…</div>}
              {ingestError && <div role="alert" className="rounded-control border border-danger/40 bg-danger/10 p-2 text-danger">{ingestError}</div>}
              {ingestResult && (
                <div className="space-y-2 rounded-control border border-border bg-bg p-3">
                  <div className="font-mono text-[11px] text-accent">
                    {ingestResult.artifact.modality} · {ingestResult.artifact.mime_type} · sha256={ingestResult.artifact.sha256_digest.slice(0, 16)}…
                  </div>
                  <pre className="overflow-x-auto font-mono text-[11px] text-muted">
                    {JSON.stringify(ingestResult.artifact.metadata, null, 2)}
                  </pre>
                  {ingestResult.notes.map((n, i) => (
                    <div key={i} className="text-[11px] text-warn">{n}</div>
                  ))}
                  {ingestResult.extracted_text && (
                    <pre className="max-h-56 overflow-auto whitespace-pre-wrap rounded border border-border p-2 font-mono text-[11px] text-text">
                      {ingestResult.extracted_text}
                    </pre>
                  )}
                </div>
              )}
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <CardTitle className="flex items-center gap-2">
                <ImageIcon className="h-4 w-4 text-accent" />
                <span>Generate Raster Image</span>
              </CardTitle>
              <CapabilityTag
                kind={imgCfgQuery.data?.backend?.available ? "live" : "unavailable"}
                text={imgCfgQuery.data?.backend?.available ? imgCfgQuery.data.backend.model : "No Backend Configured"}
              />
            </CardHeader>
            <CardContent className="space-y-3 text-xs">
              <div className="flex flex-wrap gap-2">
                <Input
                  value={imgPrompt}
                  onChange={(e) => setImgPrompt(e.target.value)}
                  placeholder="Describe the raster image to generate…"
                  className="min-w-0 flex-1 text-xs"
                />
                <NativeSelect value={imgSize} onChange={(e) => setImgSize(e.target.value)} className="h-9 w-32 text-xs">
                  {(imgCfgQuery.data?.allowed_sizes ?? ["512x512", "1024x1024"]).map((s) => (
                    <option key={s} value={s}>{s}</option>
                  ))}
                </NativeSelect>
                <Button
                  size="sm"
                  variant="default"
                  disabled={!imgPrompt.trim() || imgGenMut.isPending || !imgCfgQuery.data?.backend?.available}
                  onClick={() => {
                    const backend = imgCfgQuery.data?.backend;
                    if (!backend?.available) return;
                    if (backend.is_local) return imgGenMut.mutate(0);
                    const estimate = Number(window.prompt("Send to " + backend.endpoint + "? Enter estimated price in USD for one image."));
                    if (Number.isFinite(estimate) && estimate > 0) imgGenMut.mutate(estimate);
                  }}
                  className="h-9"
                >
                  {imgGenMut.isPending ? "Generating…" : "Generate"}
                </Button>
              </div>
              {!imgCfgQuery.data?.backend?.available && (
                <p className="text-muted">
                  No local or cloud image backend is active. Configure <code className="font-mono">sd-server</code>, LocalAI, or an opt-in cloud endpoint under <strong>Models → Image Generation Backend</strong>.
                </p>
              )}
              {imgGenMut.isError && (
                <div role="alert" className="rounded-control border border-danger/40 bg-danger/10 p-2 text-danger">
                  {(imgGenMut.error as Error).message}
                </div>
              )}
              {imgGenMut.data && (
                <div className="space-y-2">
                  <img
                    src={`data:${imgGenMut.data.mime_type};base64,${imgGenMut.data.image_base64}`}
                    alt={imgPrompt}
                    className="max-h-96 rounded-control border border-border"
                  />
                  <div className="flex flex-wrap items-center gap-2 font-mono text-[11px] text-muted">
                    <span>{imgGenMut.data.provider} · {imgGenMut.data.model} · {imgGenMut.data.latency_ms}ms</span>
                    <a
                      download="warkam-generated.png"
                      href={`data:${imgGenMut.data.mime_type};base64,${imgGenMut.data.image_base64}`}
                      className="text-accent hover:underline"
                    >
                      Download image
                    </a>
                  </div>
                </div>
              )}
            </CardContent>
          </Card>
        </TabsContent>
      </Tabs>
    </div>
  );
}
