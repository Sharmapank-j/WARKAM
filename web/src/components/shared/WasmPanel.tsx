import { useState } from "react";
import { Lock, Play, ScanSearch } from "lucide-react";
import { numericArgs } from "@/lib/previewHelpers";
import { warkamApi } from "@/lib/api";
import { Button } from "@/components/ui/button";

type Signature = Awaited<ReturnType<typeof warkamApi.inspectWat>>["exports"][number];

// The parent keys this panel by source. Replacing a code block invalidates old results.
export function WasmPanel({wat}: {wat:string}) {
  const [functions, setFunctions] = useState<Signature[]>([]);
  const [index, setIndex] = useState(0);
  const [args, setArgs] = useState("[]");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [result, setResult] = useState("");
  const selected = functions[index];

  function choose(list: Signature[], next: number) {
    setIndex(next);
    setArgs(JSON.stringify(list[next].params.map((_, i) => i + 1)));
    setError("");
    setResult("");
  }

  async function submit() {
    if (busy) return;
    setBusy(true);
    setError("");
    setResult("");
    try {
      if (!selected) {
        const {exports} = await warkamApi.inspectWat(wat);
        if (!exports.length) throw Error("No functions available.");
        setFunctions(exports);
        choose(exports, Math.max(0, exports.findIndex(f => f.name === "main")));
        return;
      }
      const data = await warkamApi.runWasmSandbox({
        wat, export: selected.name, args: numericArgs(args, selected.params), fuel_limit: 50000,
      });
      setResult(data.export + " returned " + JSON.stringify(data.results) +
        " · " + data.fuel_consumed + "/" + data.fuel_limit + " fuel · " + data.duration_ms + " ms");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Sandbox request failed.");
    } finally {
      setBusy(false);
    }
  }
  return <section aria-label="WebAssembly sandbox" className="space-y-2 border-b border-border bg-surface p-3 text-xs">
    <div className="flex flex-wrap items-center gap-2 text-muted">
      <Lock className="h-4 w-4 text-verified"/><strong>Local sandbox</strong>
      <span>16 MiB · 50,000 fuel · No host imports</span>
    </div>
    {!selected && <p className="text-muted">Inspect the module to see its functions before running code.</p>}
    <div className="flex flex-wrap items-end gap-2">
      {selected && <>
        <label className="min-w-0 flex-1 basis-40">Function
          <select className="mt-1 h-10 w-full rounded-lg border border-border bg-bg px-2"
            value={index} disabled={busy} onChange={e => choose(functions, Number(e.target.value))}>
            {functions.map((fn, i) => <option key={fn.name} value={i}>
              {fn.name}({fn.params.join(", ")}) → {fn.results.join(", ") || "void"}
            </option>)}
          </select>
        </label>
        <label className="min-w-0 flex-1 basis-28">Arguments
          <input className="mt-1 h-10 w-full rounded-lg border border-border bg-bg px-2 font-mono" disabled={busy}
            aria-label="WASM JSON arguments" value={args} onChange={e => {setArgs(e.target.value); setError(""); setResult("");}}/>
        </label>
      </>}
      <Button type="button" disabled={busy} onClick={() => void submit()}>
        {selected ? <Play className="h-4 w-4"/> : <ScanSearch className="h-4 w-4"/>}
        {busy ? "Working…" : selected ? "Run WASM" : "Inspect WASM"}
      </Button>
    </div>
    {error && <p role="alert" className="break-words text-danger">{error}</p>}
    {result && <p role="status" className="break-all font-mono text-verified">{result}</p>}
  </section>;
}
