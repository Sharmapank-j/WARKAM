import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Image as ImageIcon, KeyRound, Trash2 } from "lucide-react";
import { warkamApi } from "@/lib/api";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input, NativeSelect } from "@/components/ui/input";

export function ImageGenPanel({ emergencyStopActive }: { emergencyStopActive?: boolean }) {
  const qc = useQueryClient();
  const q = useQuery({ queryKey: ["image-config"], queryFn: warkamApi.imageConfig });
  const presets = q.data?.presets ?? [];
  const backend = q.data?.backend ?? null;

  const [preset, setPreset] = useState("sd-server");
  const [displayName, setDisplayName] = useState("Local sd-server (stable-diffusion.cpp)");
  const [endpoint, setEndpoint] = useState("http://127.0.0.1:7860/v1");
  const [model, setModel] = useState("sd-local");
  const [apiKeyEnv, setApiKeyEnv] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);

  useEffect(() => {
    if (!presets.length) return;
    if (!presets.some((p) => p.id === preset)) {
      const p = presets[0];
      setPreset(p.id);
      setDisplayName(p.display_name);
      setEndpoint(p.endpoint);
      setModel(p.default_model);
      setApiKeyEnv(p.default_api_key_env);
    }
  }, [presets, preset]);

  const applyPreset = (id: string) => {
    setPreset(id);
    setMsg(null);
    const p = presets.find((item) => item.id === id);
    if (!p) return;
    setDisplayName(p.display_name);
    setEndpoint(p.endpoint);
    setModel(p.default_model);
    setApiKeyEnv(p.default_api_key_env);
    setApiKey("");
  };

  const saveMut = useMutation({
    mutationFn: () =>
      warkamApi.saveImageConfig({
        preset,
        display_name: displayName.trim(),
        endpoint: endpoint.trim(),
        model: model.trim(),
        api_key_env: apiKeyEnv.trim() || undefined,
        api_key: apiKey.trim() || undefined,
      }),
    onSuccess: (next) => {
      qc.setQueryData(["image-config"], next);
      setApiKey("");
      setMsg({
        ok: true,
        text: next.backend?.available
          ? "Image backend saved and ready in Studio -> Multimedia."
          : "Saved. Remote HTTPS backends require 'Allow cloud API calls' above.",
      });
    },
    onError: (e: Error) => setMsg({ ok: false, text: e.message }),
  });

  const removeMut = useMutation({
    mutationFn: warkamApi.removeImageConfig,
    onSuccess: (next) => {
      qc.setQueryData(["image-config"], next);
      setMsg({ ok: true, text: "Removed image backend configuration." });
    },
    onError: (e: Error) => setMsg({ ok: false, text: e.message }),
  });

  const clearKeyMut = useMutation({
    mutationFn: warkamApi.clearImageKey,
    onSuccess: (next) => {
      qc.setQueryData(["image-config"], next);
      setMsg({ ok: true, text: "Cleared in-memory image API key." });
    },
    onError: (e: Error) => setMsg({ ok: false, text: e.message }),
  });

  return (
    <Card aria-label="Raster image generation backend">
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <ImageIcon className="h-4 w-4 text-accent" />
          <span>Image Generation Backend</span>
        </CardTitle>
        <Badge variant={backend?.available ? "verified" : "outline"}>
          {backend ? (backend.available ? "ready" : "cloud locked") : "unconfigured"}
        </Badge>
      </CardHeader>
      <CardContent className="space-y-3 text-xs">
        <p className="text-muted">
          Connect a local OpenAI-compatible raster server (<code className="font-mono">sd-server</code>, LocalAI, ComfyUI bridge) or opt-in cloud API. API keys stay only in server RAM or env vars. WARKAM never fabricates fake images when unconfigured.
        </p>

        <div className="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
          <div className="space-y-1">
            <label htmlFor="img-preset" className="text-[11px] text-muted">Preset</label>
            <NativeSelect id="img-preset" value={preset} onChange={(e) => applyPreset(e.target.value)} className="h-9 w-full text-xs">
              {presets.map((p) => (
                <option key={p.id} value={p.id}>{p.display_name}</option>
              ))}
            </NativeSelect>
          </div>
          <div className="space-y-1">
            <label htmlFor="img-name" className="text-[11px] text-muted">Display Name</label>
            <Input id="img-name" value={displayName} onChange={(e) => setDisplayName(e.target.value)} className="h-9 text-xs" />
          </div>
          <div className="space-y-1">
            <label htmlFor="img-model" className="text-[11px] text-muted">Model ID</label>
            <Input id="img-model" value={model} onChange={(e) => setModel(e.target.value)} className="h-9 font-mono text-xs" />
          </div>
          <div className="space-y-1 md:col-span-2">
            <label htmlFor="img-ep" className="text-[11px] text-muted">Base Endpoint URL (/v1/images/generations)</label>
            <Input id="img-ep" value={endpoint} onChange={(e) => setEndpoint(e.target.value)} placeholder="http://127.0.0.1:7860/v1" className="h-9 font-mono text-xs" />
          </div>
          <div className="space-y-1">
            <label htmlFor="img-env" className="text-[11px] text-muted">API Key Env Var (optional)</label>
            <Input id="img-env" value={apiKeyEnv} onChange={(e) => setApiKeyEnv(e.target.value)} placeholder="OPENAI_API_KEY" className="h-9 font-mono text-xs" />
          </div>
          <div className="space-y-1 md:col-span-2">
            <label htmlFor="img-key" className="text-[11px] text-muted">Session API Key (RAM only)</label>
            <Input id="img-key" type="password" autoComplete="off" value={apiKey} onChange={(e) => setApiKey(e.target.value)} placeholder="Leave blank for local servers or env vars" className="h-9 font-mono text-xs" />
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Button
            size="sm"
            variant="default"
            disabled={!displayName.trim() || !endpoint.trim() || !model.trim() || saveMut.isPending || !!emergencyStopActive}
            onClick={() => saveMut.mutate()}
          >
            {saveMut.isPending ? "Saving…" : "Save Image Backend"}
          </Button>
          {backend?.key_source === "session" && (
            <Button size="sm" variant="secondary" onClick={() => clearKeyMut.mutate()}>
              <KeyRound className="h-3.5 w-3.5" /> Clear RAM key
            </Button>
          )}
          {backend && (
            <Button size="sm" variant="ghost" onClick={() => removeMut.mutate()} className="text-muted hover:text-danger">
              <Trash2 className="h-3.5 w-3.5" /> Remove
            </Button>
          )}
        </div>

        {backend && (
          <div className="rounded-control border border-border bg-bg p-2.5 font-mono text-[11px] text-muted">
            Active: {backend.display_name} · {backend.model} · {backend.is_local ? "local" : "remote"} · key={backend.key_source}
          </div>
        )}
        {msg && (
          <div role="status" className={`rounded-control border p-2 text-xs ${msg.ok ? "border-verified/40 bg-verified/10 text-verified" : "border-danger/40 bg-danger/10 text-danger"}`}>
            {msg.text}
          </div>
        )}
      </CardContent>
    </Card>
  );
}
