import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Lock, Maximize2, Minimize2, Monitor, Pause, Play, RotateCcw, Smartphone, Square, Tablet } from "lucide-react";
import { buildPreviewDoc, PREVIEW_LIMIT, previewKind, previewLog, type PreviewLog } from "@/lib/livePreview";

type Props = {language: string; code: string; streaming?: boolean; studio?: boolean};
const widths = [
  {pixels:0, label:"Fit", Icon:Monitor},
  {pixels:768, label:"Tablet", Icon:Tablet},
  {pixels:390, label:"Phone", Icon:Smartphone},
];

// Hold back intermediate keystrokes without starving continuous generation.
function useLiveSource(code: string, paused: boolean) {
  const [snapshot, setSnapshot] = useState(code);
  const latest = useRef(code);
  const pending = snapshot !== code;
  useEffect(() => { latest.current = code; }, [code]);
  useEffect(() => {
    if (!pending || paused) return;
    const timer = window.setTimeout(() => setSnapshot(latest.current), 260);
    return () => window.clearTimeout(timer);
  }, [paused, pending, snapshot]);
  return {snapshot, setSnapshot};
}

export function LivePreview({language, code, streaming = false, studio = false}: Props) {
  const [width, setWidth] = useState(0);
  const [fit, setFit] = useState(0);
  const [paused, setPaused] = useState(false);
  const [approved, setApproved] = useState<string | null>(null);
  const [revision, setRevision] = useState(0);
  const [expanded, setExpanded] = useState(false);
  const [logs, setLogs] = useState<PreviewLog[]>([]);
  const frame = useRef<HTMLIFrameElement>(null);
  const area = useRef<HTMLDivElement>(null);
  const shell = useRef<HTMLElement>(null);
  const {snapshot, setSnapshot} = useLiveSource(code, paused);
  const kind = previewKind(language, snapshot);
  const canRun = (kind === "html" || kind === "js") && !streaming;
  const running = canRun && approved === code && snapshot === code;
  const large = code.length > PREVIEW_LIMIT;
  const source = useMemo(() => large ? "" : buildPreviewDoc(language, snapshot, running), [language, snapshot, running, large]);

  useEffect(() => {
    if (approved !== null && (approved !== code || !canRun)) {
      setApproved(null);
      setLogs([]);
    }
  }, [approved, code, canRun]);
  useEffect(() => {
    const el = area.current;
    if (!el) return;
    const observer = new ResizeObserver(([entry]) => setFit(Math.round(entry.contentRect.width)));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);
  useLayoutEffect(() => {
    if (!running) return;
    const onMessage = (event: MessageEvent) => {
      if (!frame.current || event.source !== frame.current.contentWindow || event.origin !== "null") return;
      const row = previewLog(event.data);
      if (row) setLogs(list => list.length < 60 ? [...list, row] : list);
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, [running, revision]);
  useEffect(() => {
    const sync = () => setExpanded(document.fullscreenElement === shell.current && !!shell.current);
    document.addEventListener("fullscreenchange", sync);
    return () => document.removeEventListener("fullscreenchange", sync);
  }, []);

  function reset(play: boolean) {
    setSnapshot(code);
    setLogs([]);
    setApproved(play ? code : null);
    setRevision(n => n + 1);
  }
  async function expand() {
    if (document.fullscreenElement === shell.current && document.fullscreenElement) {
      await document.exitFullscreen();
    } else if (document.fullscreenEnabled && shell.current?.requestFullscreen) {
      try { await shell.current.requestFullscreen(); } catch { setExpanded(v => !v); }
    } else setExpanded(v => !v);
  }
  const scale = width && fit ? Math.min(1, fit / width) : 1;
  return <section ref={shell} className={"wk-live-preview" + (expanded ? " is-expanded" : "") + (studio ? " is-studio" : "")}
    aria-label="Live preview sandbox">
    <div className="wk-preview-bar">
      <div className="wk-viewports" role="group" aria-label="Preview width">
        {widths.map(({pixels,label,Icon}) =>
          <button type="button" key={pixels} aria-label={label + " preview"} aria-pressed={width === pixels}
            title={label + (pixels ? " · " + pixels + " px" : "")} onClick={() => setWidth(pixels)}>
            <Icon/><span>{label}</span>
          </button>)}
      </div>
      <div className="wk-preview-actions">
        {canRun && <button type="button" disabled={large || !code.trim()} className="wk-run"
          onClick={() => {setPaused(false); reset(!running);}}>
          {running ? <Square/> : <Play/>}{running ? "Stop JS" : "Run JS"}
        </button>}
        {!running && <button type="button" aria-label={paused ? "Resume live preview" : "Pause live preview"}
          title={paused ? "Resume updates" : "Pause updates"} onClick={() => setPaused(p => !p)}>
          {paused ? <Play/> : <Pause/>}
        </button>}
        <button type="button" title="Reset preview" aria-label="Reset preview" onClick={() => reset(running)}><RotateCcw/></button>
        <button type="button" title="Expand preview" aria-label={expanded ? "Shrink preview" : "Expand preview"}
          onClick={() => void expand()}>{expanded ? <Minimize2/> : <Maximize2/>}</button>
      </div>
    </div>
    <div ref={area} className="wk-preview-stage">
      {large || !source ? <p role="status">Preview unavailable for this source. Use a smaller snippet.</p> :
        kind === "js" && !running ? <p role="status">{streaming ? "Waiting for the complete script…" : "Choose Run JS to see the page and console."}</p> :
        <iframe key={revision + (running ? "-run" : "-static")} ref={frame}
          title="WARKAM live preview" sandbox={running ? "allow-scripts" : ""}
          allow="camera 'none'; microphone 'none'; geolocation 'none'; display-capture 'none'; clipboard-read 'none'; clipboard-write 'none'; payment 'none'"
          referrerPolicy="no-referrer" srcDoc={source}
          style={{width:width || "100%",height:(100 / scale) + "%",transform:"scale(" + scale + ")"}}/>}
    </div>
    <footer className="wk-preview-status">
      <Lock aria-hidden="true"/><span>{running ? "JS running" : paused ? "Paused" : streaming ? "Generating · scripts off" : "Live · scripts off"}</span>
      <span>{width || fit} px{scale < 1 ? " · " + Math.round(scale * 100) + "%" : ""}</span>
    </footer>
    {running && <details className="wk-preview-log" open={!!logs.length}>
      <summary>Console ({logs.length})</summary>
      <div role="log">{logs.map(({message,level},i) =>
        <div key={i} className={level === "error" ? "text-danger" : level === "warn" ? "text-warn" : ""}>{message}</div>)}</div>
    </details>}
  </section>;
}
