import { useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Eye, Cpu, Download, FileUp, HardDrive, PackageOpen, RefreshCw, Trash2, X } from "lucide-react";
import { create } from "zustand";
import { Button } from "@/components/ui/button";
import { project, transferResource, warkamApi, type EngineId } from "@/lib/api";
import { useWarkamStore } from "@/store/useWarkamStore";

const titles = { "llama-cpp": "llama.cpp", pocketnpu: "PocketNPU" };
const size = (bytes: number) => bytes >= 2 ** 30
  ? (bytes / 2 ** 30).toFixed(2) + " GB"
  : Math.max(.01, bytes / 2 ** 20).toFixed(2) + " MB";

// Transfer state is in memory only. A navigation change must never repeat an upload.
const useTransfer = create<{
  staged?: File; percent?: number; error?: string; cancel?: () => void; selected?: string;
}>(() => ({}));

export function ModelPicker({primary = false}: {primary?: boolean}) {
  const picker = useRef<HTMLInputElement>(null);
  const busy = useTransfer(s => s.percent !== undefined);
  function stage(file?: File) {
    if (!file || busy) return;
    useTransfer.setState({ staged: file, error: undefined });
    useWarkamStore.getState().setActiveView("models");
  }
  return <>
    <input ref={picker} type="file" hidden accept=".gguf" aria-label="Choose GGUF model"
      onChange={e => {stage(e.target.files?.[0]); e.target.value = "";}} />
    <Button type="button" className="wk-load-model rounded-full" variant={primary ? "default" : "secondary"}
      disabled={busy} onClick={() => picker.current?.click()}>
      <FileUp className="h-4 w-4"/>Load model file
    </Button>
  </>;
}

export function ModelLibrary() {
  const qc = useQueryClient();
  const lib = useQuery({queryKey:["gguf"], queryFn:warkamApi.gguf});
  const info = lib.data;
  const {staged, percent, error, cancel, selected} = useTransfer();
  const [runtime, setRuntime] = useState<EngineId>();
  const [pair, setPair] = useState<{model: string; value: string}>();
  const [message, setMessage] = useState("");
  const {setPreferredProvider, preferredProvider, setActiveView} = useWarkamStore();
  const chosen = info?.engines.find(e => !e.disabled && e.id === runtime)
    ?? info?.engines.find(e => !e.disabled && e.ready && e.id === preferredProvider)
    ?? info?.engines.find(e => !e.disabled && e.ready)
    ?? info?.engines.find(e => !e.disabled);
  const file = info?.models.find(m => m === selected)
    ?? info?.models.find(m => m === chosen?.active)
    ?? info?.models.find(m => !info.projectors?.includes(m)) ?? info?.models[0];
  const isProjector = Boolean(file && info?.projectors?.includes(file));
  const matchedProjector = file ? info?.projector_pairs?.[file] : undefined;
  const pairing = pair && pair.model === file && (pair.value === "off" || info?.projectors?.includes(pair.value))
    ? pair.value : "auto";
  const projector = pairing === "auto" ? matchedProjector : pairing === "off" ? undefined : pairing;
  const visionConfigured = Boolean(info?.mtmd_ready && projector && !isProjector);
  const refresh = () => Promise.all(["gguf","status","vision"].map(key => qc.invalidateQueries({queryKey:[key]})));
  const action = useMutation({
    mutationFn: (fn: () => Promise<void>) => fn(),
    onMutate: () => {setMessage(""); useTransfer.setState({error:undefined});},
    onSuccess: refresh,
  });
  const busy = percent !== undefined || action.isPending;
  async function send(input: File, engine?: EngineId) {
    if (busy) return;
    action.reset();
    setMessage("");
    if (!engine && !input.name.toLowerCase().endsWith(".gguf")) {
      useTransfer.setState({error:"Choose a .gguf file."}); return;
    }
    const transfer = transferResource(input, engine, n => useTransfer.setState({percent:n}));
    useTransfer.setState({cancel:transfer.cancel, percent:0, error:undefined});
    try {
      await transfer.done;
      if (engine) { setRuntime(engine); setMessage(titles[engine] + " package verified and installed."); }
      else {
        const companion = /^(?:mmproj[-_])|-mmproj-/i.test(input.name);
        useTransfer.setState({staged:undefined, selected:companion ? file : input.name});
        setPair(undefined);
        setMessage(companion ? "Projector imported. Check the model pairing below." : "File copied. Select an engine and test it.");
      }
    } catch (e) {
      useTransfer.setState({error:(e as Error).message});
    } finally {
      useTransfer.setState({percent:undefined,cancel:undefined});
      void refresh();
    }
  }
  function remove(kind:"models"|"runtimes"|"active", name:string) {
    if (kind !== "active" && !window.confirm("Delete " + name + " from this project? This cannot be undone.")) return;
    action.mutate(async () => {
      await warkamApi.remove(kind,name);
      if (kind === "active" && preferredProvider === name) setPreferredProvider("auto");
      setMessage(kind === "active" ? "Model unloaded. Files are still available." : "Removed from this project.");
    });
  }
  const issue = error || action.error?.message || lib.error?.message;
  return <section className="wk-library space-y-4 rounded-2xl border border-border bg-surface p-4 sm:p-6">
    <header className="flex flex-wrap items-center justify-between gap-4">
      <div><h1 className="text-xl font-semibold tracking-tight">Model library</h1>
      <p className="mt-1 text-xs text-muted">Project {project} · {info?.platform ?? "Checking device…"}</p></div>
      <ModelPicker primary />
    </header>
    <ol aria-label="Local model setup steps" className="flex items-start gap-2 text-xs">
      {[
        {label:"Model file", ready:Boolean(file && !isProjector)},
        {label:"Local engine", ready:Boolean(chosen?.ready)},
        {label:"Active model", ready:Boolean(file && chosen?.active === file)},
      ].map(({label,ready}, index) =>
        <li key={label} className={"flex-1 border-t-2 pt-2 " + (ready ? "border-verified text-verified" : "border-border text-muted")}>
          <span aria-hidden="true">{ready ? "✓ " : (index + 1) + ". "}</span>
          {label}<span className="sr-only">{ready ? " ready" : " pending"}</span>
        </li>)}
    </ol>
    {staged && <div className="wk-staged flex flex-wrap items-center gap-3 rounded-xl border border-accent/30 bg-accent/5 p-3">
      <HardDrive className="h-5 w-5 text-accent" />
      <div className="min-w-0 flex-1 basis-44"><p className="break-all font-medium">{staged.name}</p>
      <p className="text-xs text-muted">{size(staged.size)} · Copies the file into this project. Only import trusted models.</p></div>
      <Button disabled={busy} variant="default" onClick={() => void send(staged)}>Import GGUF</Button>
      <Button disabled={busy} aria-label="Discard selection" size="icon" onClick={() => useTransfer.setState({staged:undefined,error:undefined})}><X className="h-4 w-4"/></Button>
    </div>}
    {percent !== undefined && <div role="status" className="flex items-center gap-3 text-xs">
      <progress max="100" value={percent} className="min-w-0 flex-1 accent-[var(--wk-accent)]"/>
      {percent === 100 ? "Verifying…" : percent + "%"}<Button size="sm" onClick={cancel}>Cancel</Button>
    </div>}
    <div className="wk-model-files flex flex-wrap items-center gap-2">
      <select aria-label="Local GGUF file" className="h-10 min-w-0 max-w-full flex-1 basis-52 truncate rounded-xl border border-border bg-bg px-3" disabled={busy || !file}
        value={file ?? ""} onChange={e => { useTransfer.setState({selected:e.target.value}); action.reset(); setMessage(""); }}>
        {!file && <option value="">No GGUF files imported</option>}
        {info?.models.map(m => <option key={m} value={m}>{m} · {size(info.sizes[m])}{info.projectors?.includes(m) ? " (vision projector)" : ""}</option>)}
      </select>
      <Button aria-label="Rescan files" size="icon" disabled={busy} onClick={() => void refresh()}><RefreshCw className="h-4 w-4"/></Button>
      {file && !busy && <a className="inline-flex min-h-10 items-center gap-1 rounded-lg px-2 text-xs font-medium text-accent hover:bg-accent/10"
        href={`/api/models/download/${encodeURIComponent(file)}?project=${encodeURIComponent(project)}`} download={file}>
        <Download className="h-4 w-4" aria-hidden="true"/>Download copy
      </a>}
      {file && <Button variant="ghost" size="icon" aria-label="Delete model file" disabled={busy} onClick={() => remove("models",file)}><Trash2 className="h-4 w-4"/></Button>}
    </div>
    {isProjector && <p role="status" className="text-xs text-muted">This is a vision projector. Select its base GGUF to configure images.</p>}
    {!file && !staged && info && <p className="text-sm text-muted">Choose a GGUF model from your files. WARKAM will ask before copying it into this project.</p>}
    <h2 className="text-base font-semibold">Choose an engine</h2>
    <div className="grid gap-3 md:grid-cols-2">
      {info?.engines.map(e => <div key={e.id} className={"min-w-0 rounded-xl border p-4 " + (chosen?.id === e.id ? "border-accent/60 bg-accent/5" : "border-border bg-bg/50")}>
        <button className="wk-engine flex w-full flex-wrap items-center gap-2 text-left" aria-pressed={chosen?.id===e.id}
          disabled={busy || e.disabled} onClick={() => {setRuntime(e.id); action.reset(); setMessage("");}}>
          <Cpu className="h-4 w-4 text-accent"/><strong>{titles[e.id]}</strong>
          <span className="text-xs text-muted">
            {e.id === "llama-cpp" && visionConfigured ? "Image setup available" : "Text only"}
          </span>
          <span className={"wk-engine-status ml-auto text-xs " + (e.ready ? "text-verified" : "text-muted")}>{e.disabled ? "Disabled by policy" : e.ready ? "Ready" : "Setup required"}</span>
        </button>
        {e.active && <div className="mt-2 flex items-center gap-1 text-xs"><span className="min-w-0 flex-1 truncate text-verified">{e.active} · {e.vision ? "Vision configured" : "Text"}</span>
          <Button size="sm" disabled={busy} onClick={() => remove("active",e.id)}>Unload</Button></div>}
        {!e.disabled && <div className="mt-3 space-y-2 text-xs leading-relaxed text-muted">
          {e.installed ? <Button size="sm" variant="danger" disabled={busy || !!e.active} onClick={() => remove("runtimes",e.id)}>Remove package</Button>
          : e.ready ? <p>Configured on this device. External files stay under your control.</p>
          : e.package ? <>
            <p>Download the official {size(e.package.size)} archive, then select it here. WARKAM checks the release checksum before extraction.</p>
            <div className="flex flex-wrap items-center gap-3">
              <a className="inline-flex min-h-9 items-center gap-1 font-medium text-accent" target="_blank" rel="noopener noreferrer" href={e.package.url}><Download className="h-4 w-4"/>Download</a>
              <Button size="sm" disabled={busy} onClick={() => document.getElementById("pkg-"+e.id)?.click()}><PackageOpen className="h-4 w-4"/>Install archive</Button>
              <input hidden type="file" id={"pkg-"+e.id} aria-label={"Install "+titles[e.id]} onChange={ev => {const f=ev.target.files?.[0];if(f)void send(f,e.id);ev.target.value="";}}/>
            </div>
          </> : info.platform.startsWith("android") ? <p>Use the ARM64 Android build with bundled engines.</p> : <p>No packaged CLI for this platform. Configure {e.id==="llama-cpp" ? "WARKAM_LLAMA_CPP_BIN with llama-completion" : "WARKAM_POCKETNPU_BIN with pocketnpu"} and restart.</p>}
        </div>}
      </div>)}
    </div>
    {chosen?.id === "llama-cpp" && file && !isProjector && info &&
      <section aria-label="Image setup" className="space-y-2 rounded-xl border border-border bg-bg/50 p-3">
        <label htmlFor="wk-projector" className="flex items-center gap-2 text-sm font-medium">
          <Eye className="h-4 w-4 text-accent"/>Image input
        </label>
        <select id="wk-projector" value={pairing} disabled={busy}
          onChange={e => {setPair({model:file, value:e.target.value}); setMessage(""); action.reset();}}
          className="h-10 w-full min-w-0 truncate rounded-xl border border-border bg-surface px-3 text-sm">
          <option value="auto">Auto · {matchedProjector ?? "No unique match"}</option>
          <option value="off">Text only</option>
          {info.projectors?.map(name => <option key={name} value={name}>{name}</option>)}
        </select>
        <p role="status" className="break-words text-xs leading-relaxed text-muted">
          {pairing === "off" ? "The next load will skip the projector." :
            !info.mtmd_ready ? "Text only. Image input needs llama-mtmd-cli beside the text runner, or a local Ollama vision model." :
            !projector ? "Use Load model file to import the matching mmproj GGUF, then select it here." :
            "Selected " + projector + ". A text test does not verify image quality. Try an image in chat after loading."}
        </p>
      </section>}
    <div className="wk-model-action flex flex-wrap items-center gap-3">
      <Button variant="default" disabled={busy || !file || isProjector || !chosen?.ready} onClick={() => {
        if (!file || isProjector || !chosen) return;
        action.mutate(async () => {
          const res = await warkamApi.loadGGUF(file, chosen.id, chosen.id === "llama-cpp" && visionConfigured ? projector : undefined, !visionConfigured);
          setPreferredProvider(chosen.id);
          setMessage(
            file + " passed the text test with " + titles[chosen.id] +
            (res.vision && res.mmproj ? ` (vision paired: ${res.mmproj}).` : ".")
          );
        });
      }}>{action.isPending ? "Working…" : isProjector ? "Projector only" : "Test & use " + (chosen ? titles[chosen.id] : "model")}</Button>
      {chosen && chosen.active === file && file && <Button onClick={() => {setPreferredProvider(chosen.id); setActiveView("chat");}}>Chat with model</Button>}
      <span className="text-xs text-muted">{!file ? "Import a model to start a local test." : !chosen?.ready ? "Set up an engine to test this model." : isProjector ? "Vision projector (mmproj) files pair with a vision model and cannot run standalone as text." : "Runs a short local test before switching. Weights load on each call."}</span>
    </div>
    {(issue || message) && <p role={issue ? "alert" : "status"} className={"[overflow-wrap:anywhere] text-sm "+(issue?"text-danger":"text-verified")}>{issue || message}</p>}
  </section>;
}
