import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  CheckCircle2,
  Cloud,
  KeyRound,
  RefreshCw,
  ShieldCheck,
  Trash2,
  Zap,
} from "lucide-react";
import { warkamApi } from "@/lib/api";
import { useWarkamStore } from "@/store/useWarkamStore";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input, NativeSelect } from "@/components/ui/input";
import { Switch } from "@/components/ui/controls";
import type { CloudPreset, CloudProtocol } from "@/types/contracts";

export function CloudModelsPanel({ emergencyStopActive }: { emergencyStopActive?: boolean }) {
  const qc = useQueryClient();
  const { preferredProvider, setPreferredProvider, setActiveView } = useWarkamStore();
  const cloudQuery = useQuery({ queryKey: ["cloud-models"], queryFn: warkamApi.cloudModels });

  const [budget, setBudget] = useState("");
  const presets: CloudPreset[] = cloudQuery.data?.presets ?? [];
  const providers = cloudQuery.data?.providers ?? [];
  const allowCloud = cloudQuery.data?.allow_cloud ?? false;

  const [presetId, setPresetId] = useState("openai");
  const [displayName, setDisplayName] = useState("OpenAI");
  const [protocol, setProtocol] = useState<CloudProtocol>("open_ai_compat");
  const [endpoint, setEndpoint] = useState("https://api.openai.com/v1");
  const [model, setModel] = useState("gpt-4o-mini");
  const [apiKeyEnv, setApiKeyEnv] = useState("OPENAI_API_KEY");
  const [apiKey, setApiKey] = useState("");
  const [remoteModels, setRemoteModels] = useState<string[]>([]);
  const [notice, setNotice] = useState<{ kind: "ok" | "err"; text: string } | null>(null);

  useEffect(() => {
    if (!presets.length) return;
    const match = presets.find((p) => p.id === presetId);
    if (!match) {
      const first = presets[0];
      setPresetId(first.id);
      setDisplayName(first.display_name);
      setProtocol(first.protocol);
      setEndpoint(first.endpoint);
      setModel(first.default_model);
      setApiKeyEnv(first.default_api_key_env);
    }
  }, [presets, presetId]);

  const applyPreset = (id: string) => {
    setPresetId(id);
    setNotice(null);
    setRemoteModels([]);
    const p = presets.find((item) => item.id === id);
    if (!p) return;
    setDisplayName(p.display_name);
    setProtocol(p.protocol);
    setEndpoint(p.endpoint);
    setModel(p.default_model);
    setApiKeyEnv(p.default_api_key_env);
    setApiKey("");
  };

  const refreshAll = () => {
    void qc.invalidateQueries({ queryKey: ["cloud-models"] });
    void qc.invalidateQueries({ queryKey: ["status"] });
  };

  const policyMut = useMutation({
    mutationFn: (enabled: boolean) => warkamApi.setCloudPolicy(enabled, enabled ? Number(budget) : 0),
    onSuccess: (next) => {
      qc.setQueryData(["cloud-models"], next);
      void qc.invalidateQueries({ queryKey: ["image-config"] });
      void qc.invalidateQueries({ queryKey: ["status"] });
      setNotice({
        kind: "ok",
        text: next.allow_cloud
          ? "Cloud API calls are enabled for providers you explicitly select. Auto mode still prefers local engines."
          : "Cloud API calls disabled. Runtime is back to local-only mode.",
      });
    },
    onError: (err: Error) => setNotice({ kind: "err", text: err.message }),
  });

  const saveMut = useMutation({
    mutationFn: () =>
      warkamApi.saveCloudModel({
        preset: presetId,
        protocol,
        display_name: displayName.trim(),
        endpoint: endpoint.trim(),
        model: model.trim(),
        api_key_env: apiKeyEnv.trim() || undefined,
        api_key: apiKey.trim() || undefined,
        enabled: true,
      }),
    onSuccess: (res) => {
      qc.setQueryData(["cloud-models"], res.state);
      void qc.invalidateQueries({ queryKey: ["status"] });
      setApiKey("");
      setNotice({
        kind: "ok",
        text: `Saved ${res.id}. ${allowCloud ? "Ready to select below or in Chat." : "Toggle 'Allow cloud API calls' above to enable remote routing."}`,
      });
    },
    onError: (err: Error) => setNotice({ kind: "err", text: err.message }),
  });

  const testDraftMut = useMutation({
    mutationFn: () =>
      warkamApi.testCloudModel({
        preset: presetId,
        protocol,
        endpoint: endpoint.trim(),
        model: model.trim(),
        api_key_env: apiKeyEnv.trim() || undefined,
        api_key: apiKey.trim() || undefined,
      }),
    onSuccess: (res) =>
      setNotice({
        kind: "ok",
        text: `Connection OK (${res.model} · ${res.latency_ms} ms): ${res.reply}`,
      }),
    onError: (err: Error) => setNotice({ kind: "err", text: err.message }),
  });

  const testSavedMut = useMutation({
    mutationFn: (id: string) => warkamApi.testCloudModel({ id }),
    onSuccess: (res) =>
      setNotice({
        kind: "ok",
        text: `Test OK (${res.model} · ${res.latency_ms} ms): ${res.reply}`,
      }),
    onError: (err: Error) => setNotice({ kind: "err", text: err.message }),
  });

  const listModelsMut = useMutation({
    mutationFn: () =>
      warkamApi.fetchCloudRemoteModels({
        preset: presetId,
        protocol,
        endpoint: endpoint.trim(),
        api_key_env: apiKeyEnv.trim() || undefined,
        api_key: apiKey.trim() || undefined,
      }),
    onSuccess: (res) => {
      setRemoteModels(res.models);
      if (res.models.length && !model.trim()) setModel(res.models[0]);
      setNotice({ kind: "ok", text: `Fetched ${res.models.length} model(s) from endpoint.` });
    },
    onError: (err: Error) => setNotice({ kind: "err", text: err.message }),
  });

  const removeMut = useMutation({
    mutationFn: warkamApi.removeCloudModel,
    onSuccess: (next, removedId) => {
      qc.setQueryData(["cloud-models"], next);
      if (preferredProvider === removedId) setPreferredProvider("auto");
      refreshAll();
    },
    onError: (err: Error) => setNotice({ kind: "err", text: err.message }),
  });

  const clearKeyMut = useMutation({
    mutationFn: warkamApi.clearCloudKey,
    onSuccess: (next) => {
      qc.setQueryData(["cloud-models"], next);
      refreshAll();
      setNotice({ kind: "ok", text: "Cleared in-memory API key from server RAM." });
    },
    onError: (err: Error) => setNotice({ kind: "err", text: err.message }),
  });

  return (
    <Card aria-label="Cloud models and APIs">
      <CardHeader className="flex-wrap">
        <CardTitle className="flex items-center gap-2">
          <Cloud className="h-4 w-4 text-accent" />
          <span>Cloud Models &amp; APIs</span>
        </CardTitle>
        <div className="flex w-full flex-wrap items-center justify-between gap-x-3 gap-y-1 sm:w-auto">
          <Badge variant={allowCloud ? "warn" : "verified"}>
            {allowCloud ? "Cloud Opt-In Enabled" : "Local-Only Default"}
          </Badge>
          <label className="inline-flex min-h-11 cursor-pointer items-center gap-2 text-sm text-muted">
            <span>Allow cloud API calls</span>
            <Switch
              checked={allowCloud}
              disabled={policyMut.isPending || !!emergencyStopActive || (!allowCloud && (cloudQuery.data?.privacy_strict || !Number.isFinite(Number(budget)) || Number(budget) <= 0))}
              onCheckedChange={(checked) => policyMut.mutate(checked)}
              aria-label="Allow cloud API calls"
            />
          </label>
        </div>
      </CardHeader>

      <CardContent className="space-y-4 text-xs">
        <div className="grid gap-2 sm:grid-cols-[10rem_1fr] sm:items-center">
          <label className="space-y-1">
            <span>Task budget (USD)</span>
            <Input type="number" min="0" step="any" inputMode="decimal" placeholder="0.00"
              disabled={allowCloud || policyMut.isPending}
              value={allowCloud ? String(cloudQuery.data?.cost_limit_usd ?? 0) : budget}
              onChange={e => setBudget(e.target.value)} />
          </label>
          <p className="text-muted">
            {cloudQuery.data?.privacy_strict ? "Strict privacy keeps this project local." :
              "Enter a positive budget to enable remote calls for this session. Limits use estimated rates. Your provider controls actual charges."}
          </p>
        </div>
        <div className="flex items-start gap-2 rounded-control border border-border/80 bg-bg p-3 text-muted">
          <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-verified" />
          <div className="space-y-0.5">
            <div className="font-medium text-text">Explicit Opt-In &amp; Zero-Disk Secrets</div>
            <p>
              {cloudQuery.data?.key_storage_notice ??
                "API keys are never written to disk, Git, or logs. Keys entered here stay only in server RAM until cleared or restarted; use environment variable names for persistent local setup."}
            </p>
          </div>
        </div>

        <div className="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
          <div className="space-y-1">
            <label htmlFor="cloud-preset" className="text-[11px] font-medium text-muted">
              Provider Preset
            </label>
            <NativeSelect
              id="cloud-preset"
              value={presetId}
              onChange={(e) => applyPreset(e.target.value)}
              className="h-9 w-full text-xs"
            >
              {presets.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.display_name}
                </option>
              ))}
            </NativeSelect>
          </div>

          <div className="space-y-1">
            <label htmlFor="cloud-name" className="text-[11px] font-medium text-muted">
              Display Name
            </label>
            <Input
              id="cloud-name"
              value={displayName}
              onChange={(e) => setDisplayName(e.target.value)}
              placeholder="e.g. OpenAI GPT-4o mini"
              className="h-9 text-xs"
            />
          </div>

          <div className="space-y-1">
            <label htmlFor="cloud-proto" className="text-[11px] font-medium text-muted">
              Wire Protocol
            </label>
            <NativeSelect
              id="cloud-proto"
              value={protocol}
              onChange={(e) => setProtocol(e.target.value as CloudProtocol)}
              className="h-9 w-full text-xs"
            >
              <option value="open_ai_compat">OpenAI-Compatible (/chat/completions)</option>
              <option value="anthropic">Anthropic Messages (/messages)</option>
            </NativeSelect>
          </div>

          <div className="space-y-1 md:col-span-2">
            <label htmlFor="cloud-endpoint" className="text-[11px] font-medium text-muted">
              Base Endpoint URL (HTTPS or loopback HTTP)
            </label>
            <Input
              id="cloud-endpoint"
              value={endpoint}
              onChange={(e) => setEndpoint(e.target.value)}
              placeholder="https://api.openai.com/v1"
              className="h-9 font-mono text-xs"
            />
          </div>

          <div className="space-y-1">
            <div className="flex items-center justify-between">
              <label htmlFor="cloud-model" className="text-[11px] font-medium text-muted">
                Model ID
              </label>
              <button
                type="button"
                disabled={!endpoint.trim() || listModelsMut.isPending}
                onClick={() => listModelsMut.mutate()}
                className="inline-flex items-center gap-1 text-[10.5px] text-accent hover:underline disabled:opacity-45"
              >
                <RefreshCw className={`h-3 w-3 ${listModelsMut.isPending ? "animate-spin" : ""}`} />
                Fetch list
              </button>
            </div>
            <Input
              id="cloud-model"
              list="cloud-model-suggestions"
              value={model}
              onChange={(e) => setModel(e.target.value)}
              placeholder="gpt-4o-mini"
              className="h-9 font-mono text-xs"
            />
            {remoteModels.length > 0 && (
              <datalist id="cloud-model-suggestions">
                {remoteModels.map((m) => (
                  <option key={m} value={m} />
                ))}
              </datalist>
            )}
          </div>

          <div className="space-y-1">
            <label htmlFor="cloud-key-env" className="text-[11px] font-medium text-muted">
              API Key Env Var (optional, recommended)
            </label>
            <Input
              id="cloud-key-env"
              value={apiKeyEnv}
              onChange={(e) => setApiKeyEnv(e.target.value)}
              placeholder="OPENAI_API_KEY"
              className="h-9 font-mono text-xs"
            />
          </div>

          <div className="space-y-1 md:col-span-2">
            <label htmlFor="cloud-key" className="text-[11px] font-medium text-muted">
              Session API Key (kept in server RAM only, never saved to disk)
            </label>
            <Input
              id="cloud-key"
              type="password"
              autoComplete="off"
              value={apiKey}
              onChange={(e) => setApiKey(e.target.value)}
              placeholder="sk-… (leave blank if using env var)"
              className="h-9 font-mono text-xs"
            />
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Button
            size="sm"
            variant="default"
            disabled={!displayName.trim() || !endpoint.trim() || !model.trim() || saveMut.isPending || !!emergencyStopActive}
            onClick={() => saveMut.mutate()}
          >
            {saveMut.isPending ? "Saving…" : "Save Cloud Model"}
          </Button>
          <Button
            size="sm"
            variant="secondary"
            disabled={!endpoint.trim() || !model.trim() || testDraftMut.isPending || !!emergencyStopActive}
            onClick={() => testDraftMut.mutate()}
          >
            <Zap className="h-3.5 w-3.5" />
            {testDraftMut.isPending ? "Testing…" : "Test Connection"}
          </Button>
        </div>

        {notice && (
          <div
            role="status"
            className={`rounded-control border p-2.5 text-xs ${
              notice.kind === "ok"
                ? "border-verified/40 bg-verified/10 text-verified"
                : "border-danger/40 bg-danger/10 text-danger"
            }`}
          >
            {notice.text}
          </div>
        )}

        {providers.length > 0 && (
          <div className="space-y-2 border-t border-border/70 pt-3">
            <div className="text-[11px] font-semibold uppercase tracking-wide text-muted">
              Configured APIs ({providers.length})
            </div>
            <div className="grid grid-cols-1 gap-2 md:grid-cols-2">
              {providers.map((p) => {
                const selected = preferredProvider === p.id;
                return (
                  <div
                    key={p.id}
                    className={`flex flex-col gap-2 rounded-control border bg-bg p-3 ${
                      selected ? "border-accent" : "border-border"
                    }`}
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div className="min-w-0">
                        <div className="flex items-center gap-1.5 font-medium text-text">
                          {selected && <CheckCircle2 className="h-3.5 w-3.5 text-accent" />}
                          <span className="truncate">{p.display_name}</span>
                        </div>
                        <div className="truncate font-mono text-[11px] text-muted">
                          {p.model} · {p.host || p.endpoint}
                        </div>
                      </div>
                      <Badge variant={p.available ? "verified" : "outline"}>
                        {p.available ? "ready" : p.is_local ? "disabled" : "locked"}
                      </Badge>
                    </div>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <Badge variant="outline">
                        {p.is_local ? "self-hosted" : "remote"}
                      </Badge>
                      <Badge variant="outline">
                        {p.protocol === "anthropic" ? "Anthropic" : "OpenAI-compat"}
                      </Badge>
                      <Badge variant={p.key_configured ? "accent" : "warn"}>
                        <KeyRound className="mr-1 h-2.5 w-2.5" />
                        {p.key_source === "session"
                          ? "RAM key"
                          : p.key_source === "env"
                            ? `env:${p.api_key_env}`
                            : p.api_key_env
                              ? `env missing (${p.api_key_env})`
                              : "no key"}
                      </Badge>
                    </div>
                    <div className="flex flex-wrap items-center gap-1.5 pt-1">
                      <Button
                        size="sm"
                        aria-pressed={selected} variant={selected ? "default" : "secondary"}
                        disabled={!p.available && !selected}
                        onClick={() => {
                          setPreferredProvider(selected ? "auto" : p.id);
                        }}
                      >
                        {selected ? "Selected" : "Use in Chat"}
                      </Button>
                      {selected && (
                        <Button size="sm" variant="ghost" onClick={() => setActiveView("chat")}>
                          Open chat
                        </Button>
                      )}
                      <Button
                        size="sm"
                        variant="ghost"
                        disabled={testSavedMut.isPending}
                        onClick={() => testSavedMut.mutate(p.id)}
                      >
                        Test
                      </Button>
                      {p.key_source === "session" && (
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => clearKeyMut.mutate(p.id)}
                        >
                          Clear key
                        </Button>
                      )}
                      <Button
                        size="sm"
                        variant="ghost"
                        aria-label={`Remove ${p.display_name}`}
                        onClick={() => removeMut.mutate(p.id)}
                        className="ml-auto text-muted hover:text-danger"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </Button>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        )}
      </CardContent>
    </Card>
  );
}
