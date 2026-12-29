import { Suspense, lazy, useEffect, useRef, useState } from "react";
import { LoadingState } from "@/components/shared/StateBlocks";
import { useWarkamStore } from "@/store/useWarkamStore";
import "@xterm/xterm/css/xterm.css";

const MonacoEditor = lazy(async () => {
  const [
    reactMonaco,
    monaco,
    { default: EditorWorker },
    { default: JsonWorker },
    { default: CssWorker },
    { default: HtmlWorker },
    { default: TsWorker },
  ] = await Promise.all([
    import("@monaco-editor/react"),
    import("monaco-editor"),
    import("monaco-editor/esm/vs/editor/editor.worker?worker"),
    import("monaco-editor/esm/vs/language/json/json.worker?worker"),
    import("monaco-editor/esm/vs/language/css/css.worker?worker"),
    import("monaco-editor/esm/vs/language/html/html.worker?worker"),
    import("monaco-editor/esm/vs/language/typescript/ts.worker?worker"),
  ]);
  const g = self as typeof self & {
    MonacoEnvironment?: { getWorker: (_moduleId: string, label: string) => Worker };
  };
  if (!g.MonacoEnvironment) {
    g.MonacoEnvironment = {
      getWorker(_moduleId: string, label: string) {
        if (label === "json") return new JsonWorker();
        if (label === "css" || label === "scss" || label === "less") return new CssWorker();
        if (label === "html" || label === "handlebars" || label === "razor") return new HtmlWorker();
        if (label === "typescript" || label === "javascript") return new TsWorker();
        return new EditorWorker();
      },
    };
  }
  reactMonaco.loader.config({ monaco });
  return { default: reactMonaco.default };
});

function useResolvedTheme(): string {
  const theme = useWarkamStore((s) => s.theme);
  if (theme === "system" && typeof document !== "undefined") {
    return document.documentElement.dataset.theme ?? "dark";
  }
  return theme;
}

export function CodeArtifactEditor({
  value,
  language,
  onChange,
  height = "380px",
}: {
  value: string;
  language: string;
  onChange: (next: string) => void;
  height?: string;
}) {
  const resolved = useResolvedTheme();
  const monacoTheme = resolved === "light" ? "light" : "vs-dark";

  return (
    <Suspense fallback={<LoadingState label="Loading offline Monaco code editor…" />}>
      <div className="min-h-[280px] overflow-hidden rounded-control border border-border bg-bg" style={{ height }}>
        <MonacoEditor
          height="100%"
          language={language}
          theme={monacoTheme}
          value={value}
          onChange={(v) => onChange(v ?? "")}
          options={{
            minimap: { enabled: false },
            fontSize: 13,
            fontFamily: "JetBrains Mono, ui-monospace, monospace",
            automaticLayout: true,
            scrollBeyondLastLine: false,
            wordWrap: "on",
            padding: { top: 10 },
          }}
        />
      </div>
    </Suspense>
  );
}

/**
 * xterm.js read-only event & audit terminal console.
 * Honestly renders real `/api/events` & `/api/audit` streams without claiming shell access.
 */
export function KernelEventTerminal({ lines }: { lines: string[] }) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const termRef = useRef<import("@xterm/xterm").Terminal | null>(null);
  const linesRef = useRef<string[]>(lines);
  linesRef.current = lines;
  const lastCountRef = useRef(0);
  const [readyTick, setReadyTick] = useState(0);
  const resolved = useResolvedTheme();
  const isLight = resolved === "light";

  useEffect(() => {
    let disposed = false;
    let resizeObs: ResizeObserver | null = null;

    (async () => {
      if (!containerRef.current) return;
      const [{ Terminal }, { FitAddon }] = await Promise.all([
        import("@xterm/xterm"),
        import("@xterm/addon-fit"),
      ]);
      if (disposed || !containerRef.current) return;
      const term = new Terminal({
        fontFamily: "JetBrains Mono, ui-monospace, monospace",
        fontSize: 12,
        disableStdin: true,
        convertEol: true,
        theme: isLight
          ? {
              background: "#FFFFFF",
              foreground: "#101114",
              cursor: "#3B5BBD",
            }
          : {
              background: resolved === "amoled" ? "#000000" : resolved === "midnight" ? "#0D1117" : "#101114",
              foreground: "#ECEDF0",
              cursor: "#A5BAFF",
            },
      });
      const fit = new FitAddon();
      term.loadAddon(fit);
      term.open(containerRef.current);
      fit.fit();
      term.writeln(
        isLight
          ? "\x1b[38;2;59;91;189mwarkam kernel event console\x1b[0m (read-only stream from /api/events)"
          : "\x1b[38;2;165;186;255mwarkam kernel event console\x1b[0m (read-only stream from /api/events)"
      );
      term.writeln("");
      termRef.current = term;
      lastCountRef.current = 0;
      const initialLines = linesRef.current;
      for (const line of initialLines) {
        term.writeln(line);
      }
      lastCountRef.current = initialLines.length;
      setReadyTick((t) => t + 1);

      resizeObs = new ResizeObserver(() => fit.fit());
      resizeObs.observe(containerRef.current);
    })();

    return () => {
      disposed = true;
      resizeObs?.disconnect();
      termRef.current?.dispose();
      termRef.current = null;
    };
  }, [resolved, isLight]);

  useEffect(() => {
    const term = termRef.current;
    if (!term) return;
    if (lines.length < lastCountRef.current) {
      term.clear();
      term.writeln(
        isLight
          ? "\x1b[38;2;59;91;189mwarkam kernel event console\x1b[0m (read-only stream from /api/events)"
          : "\x1b[38;2;165;186;255mwarkam kernel event console\x1b[0m (read-only stream from /api/events)"
      );
      term.writeln("");
      lastCountRef.current = 0;
    }
    for (let i = lastCountRef.current; i < lines.length; i++) {
      term.writeln(lines[i]);
    }
    lastCountRef.current = lines.length;
  }, [lines, readyTick, isLight]);

  return (
    <div
      ref={containerRef}
      className="h-72 w-full overflow-hidden rounded-control border border-border bg-bg p-2"
      aria-label="Read-only kernel event console"
    />
  );
}
