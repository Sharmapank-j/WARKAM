import { useState } from "react";
import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import { warkamApi } from "@/lib/api";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Button } from "@/components/ui/button";

export function LocalRouting({names}: {names: string[]}) {
  const qc = useQueryClient();
  const { setPreferredProvider, setActiveView } = useWarkamStore();
  const [file, setFile] = useState("");
  const [slots, setSlots] = useState(["", ""]);
  const files = useQuery({queryKey: ["gguf"], queryFn: warkamApi.gguf});
  const load = useMutation({mutationFn: warkamApi.loadGGUF, onSuccess: () => {
    setPreferredProvider("pocketnpu");
    void qc.invalidateQueries({queryKey: ["status"]});
  }});
  const pair = useMutation({mutationFn: warkamApi.specialists, onSuccess: result => {
    if (result.models.length) setPreferredProvider("ollama-local");
    else setSlots(["",""]);
  }});
  const select = "min-w-0 max-w-full rounded-control border border-border bg-bg p-2";
  return <div className="grid gap-3 text-sm lg:grid-cols-2">
    <section className="space-y-3 rounded-card border border-border bg-surface p-4">
      <h2 className="font-semibold">Local GGUF</h2>
      <p className="text-muted">Place trusted GGUF files in the project data directory under models. PocketNPU loads weights on demand. Large models can exhaust device memory.</p>
      {!files.data?.ready && <p>Set WARKAM_POCKETNPU_BIN to an installed executable and enable the provider.</p>}
      <div className="flex flex-wrap gap-2">
        <select className={select} aria-label="Local GGUF file" value={file} onChange={e => {setFile(e.target.value);load.reset();}}>
          <option value="">Select GGUF</option>
          {files.data?.models.map(m => <option key={m}>{m}</option>)}
        </select>
        <Button disabled={load.isPending} onClick={() => void files.refetch()}>Rescan</Button>
        <Button disabled={!file || !files.data?.ready || load.isPending} onClick={() => load.mutate(file)}>{load.isPending ? "Testing…" : "Test GGUF"}</Button>
      </div>
      <div role="status">{files.error?.message || load.error?.message || (load.data && <Button onClick={() => setActiveView("chat")}>Chat with {load.data.model}</Button>)}</div>
    </section>
    <section className="space-y-3 rounded-card border border-border bg-surface p-4">
      <h2 className="font-semibold">Specialist models</h2>
      <p className="text-muted">Deep and Maximum can send the first two disciplines to separate local Ollama models. Reviews run sequentially. The primary model combines them. Choices last for this runtime.</p>
      <div className="grid grid-cols-2 gap-2">
        {slots.map((value,i) => <select key={i} className={select} aria-label={`Specialist ${i+1}`} value={value}
          onChange={e => {pair.reset(); setSlots(slots.map((old,j) => j === i ? e.target.value : old));}}>
          <option value="">Specialist {i+1}</option>
          {names.map(m => <option key={m} disabled={m === slots[1-i]}>{m}</option>)}
        </select>)}
      </div>
      <div className="flex flex-wrap gap-2">
        <Button disabled={pair.isPending || !slots.every(s => names.includes(s))} onClick={() => pair.mutate(slots)}>Use pair</Button>
        <Button disabled={pair.isPending} onClick={() => pair.mutate([])}>Use primary only</Button>
      </div>
      <div role="status">{pair.error?.message || (pair.data && (pair.data.models.join(" + ") || "Using primary model"))}</div>
    </section>
  </div>;
}
