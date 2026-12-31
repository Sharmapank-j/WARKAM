import { useEffect, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Check, Download, Mic, Pencil, Plus, RotateCcw, Trash2, Upload, UserRound, Volume2, X } from "lucide-react";
import { warkamApi } from "@/lib/api";
import {
  DEFAULT_VOICE_SETTINGS,
  isSttSupported,
  isTtsSupported,
  listSpeechVoices,
  pauseSpeaking,
  resumeSpeaking,
  speakText,
  stopSpeaking,
  VOICE_LANGUAGES,
} from "@/lib/voice";
import { NAV_ITEMS } from "@/lib/navigation";
import {
  useWarkamStore,
  type AccentPreset,
  type ContentWidth,
  type DensityMode,
  type FontChoice,
  type RadiusPreset,
  type TextSize,
  type ThemeMode,
} from "@/store/useWarkamStore";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/controls";
import { Input, NativeSelect } from "@/components/ui/input";
import { PageHeading, ErrorState } from "@/components/shared/StateBlocks";
import { cn } from "@/lib/utils";
import type { WorkspaceLayout } from "@/types/contracts";

const THEMES: Array<{ id: ThemeMode; label: string; bg: string; surface: string; accent: string }> = [
  { id: "dark", label: "Obsidian", bg: "#101114", surface: "#1B1D22", accent: "#A5BAFF" },
  { id: "midnight", label: "Midnight", bg: "#0D1117", surface: "#151B23", accent: "#8AB4FF" },
  { id: "amoled", label: "AMOLED", bg: "#000000", surface: "#0B0C0F", accent: "#A5BAFF" },
  { id: "light", label: "Light", bg: "#F4F5F7", surface: "#FFFFFF", accent: "#3B5BBD" },
  { id: "system", label: "System", bg: "#101114", surface: "#F4F5F7", accent: "#73CBA0" },
];

const ACCENTS: Array<{ id: AccentPreset; label: string; swatch: string }> = [
  { id: "periwinkle", label: "Periwinkle", swatch: "#A5BAFF" },
  { id: "mint", label: "Mint", swatch: "#73CBA0" },
  { id: "ice", label: "Ice", swatch: "#82CFFF" },
  { id: "amber", label: "Amber", swatch: "#E6B566" },
  { id: "rose", label: "Rose", swatch: "#E7A1B3" },
];

export function SettingsView() {
  const {
    userDisplayName,
    setUserDisplayName,
    theme,
    setTheme,
    accent,
    setAccent,
    customAccentHex,
    setCustomAccentHex,
    density,
    setDensity,
    radiusPreset,
    setRadiusPreset,
    contentWidth,
    setContentWidth,
    font,
    setFont,
    textSize,
    setTextSize,
    showStarterCards,
    setShowStarterCards,
    showShortcutsHints,
    setShowShortcutsHints,
    showRecentHistory,
    setShowRecentHistory,
    reduceMotion,
    setReduceMotion,
    pythonSyntaxCheck,
    setPythonSyntaxCheck,
    voiceSettings,
    updateVoiceSettings,
    customStarters,
    addStarter,
    removeStarter,
    resetStarters,
    workspaceLayout,
    setWorkspaceLayout,
    autoWorkspace,
    setAutoWorkspace,
    hiddenNavIds,
    toggleNavVisibility,
    savedSessions,
    clearSavedSessions,
    importPreferences,
    resetPreferences,
  } = useWarkamStore();

  const qc = useQueryClient();
  const [hexDraft, setHexDraft] = useState(customAccentHex ?? "#A5BAFF");
  const [starterTitle, setStarterTitle] = useState("");
  const [starterSub, setStarterSub] = useState("");
  const [starterPrompt, setStarterPrompt] = useState("");
  const [profileCategory, setProfileCategory] = useState("interest");
  const [profileValue, setProfileValue] = useState("");
  const [profileEpistemic, setProfileEpistemic] = useState("user_preference");
  const [editingItem, setEditingItem] = useState<{
    category: string;
    key: string;
    value: string;
    epistemic_status: string;
  } | null>(null);
  const [roleDraft, setRoleDraft] = useState<string | null>(null);
  const [langDraft, setLangDraft] = useState<string | null>(null);
  const [toneDraft, setToneDraft] = useState<string | null>(null);
  const [styleDraft, setStyleDraft] = useState<string | null>(null);
  const [instructionsDraft, setInstructionsDraft] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [speechVoices, setSpeechVoices] = useState<SpeechSynthesisVoice[]>(() => listSpeechVoices());
  const [ttsState, setTtsState] = useState<"idle" | "speaking" | "paused">("idle");
  const [ttsError, setTtsError] = useState<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (!isTtsSupported()) return;
    const sync = () => setSpeechVoices(listSpeechVoices());
    sync();
    window.speechSynthesis.addEventListener?.("voiceschanged", sync);
    return () => {
      window.speechSynthesis.removeEventListener?.("voiceschanged", sync);
      stopSpeaking();
    };
  }, []);

  const userProfileQuery = useQuery({
    queryKey: ["user-profile"],
    queryFn: warkamApi.userProfile,
  });

  const addProfileMut = useMutation({
    mutationFn: warkamApi.upsertUserProfile,
    onSuccess: () => {
      setProfileValue("");
      setEditingItem(null);
      qc.invalidateQueries({ queryKey: ["user-profile"] });
      qc.invalidateQueries({ queryKey: ["context-preview"] });
      flash("Saved to your local profile (active in chat immediately)");
    },
  });

  const delProfileMut = useMutation({
    mutationFn: ({ category, key }: { category: string; key: string }) =>
      warkamApi.deleteUserProfile(category, key),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["user-profile"] });
      qc.invalidateQueries({ queryKey: ["context-preview"] });
    },
  });

  const profileItems = userProfileQuery.data?.items ?? [];
  const CORE_CATEGORIES = new Set([
    "name",
    "display_name",
    "role",
    "occupation",
    "language",
    "tone",
    "response_style",
    "style",
    "custom_instructions",
    "instructions",
  ]);
  const getCoreVal = (cat: string) =>
    profileItems.find((i) => i.category === cat)?.value ?? "";

  const saveCorePref = async (category: string, key: string, raw: string, epistemic = "user_preference") => {
    const val = raw.trim();
    if (!val) {
      if (profileItems.some((i) => i.category === category && i.key === key)) {
        await delProfileMut.mutateAsync({ category, key });
      }
      return;
    }
    await addProfileMut.mutateAsync({ category, key, value: val, epistemic_status: epistemic });
  };

  const handleSaveIdentityAndStyle = async () => {
    try {
      if (userDisplayName.trim()) {
        await saveCorePref("name", "display_name", userDisplayName, "verified_fact");
      } else {
        await saveCorePref("name", "display_name", "");
      }
      await saveCorePref("role", "default", roleDraft ?? getCoreVal("role"), "verified_fact");
      await saveCorePref("language", "default", langDraft ?? getCoreVal("language"));
      await saveCorePref("tone", "default", toneDraft ?? getCoreVal("tone"));
      await saveCorePref("response_style", "default", styleDraft ?? getCoreVal("response_style"));
      await saveCorePref(
        "custom_instructions",
        "default",
        instructionsDraft ?? getCoreVal("custom_instructions")
      );
      flash("Profile & response style saved and active in Chat");
    } catch (e) {
      flash(`Failed to save profile: ${(e as Error).message}`);
    }
  };

  const handleExportProfile = async () => {
    const data = await warkamApi.exportUserProfile();
    const blob = new Blob([JSON.stringify(data, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "warkam-user-profile.json";
    a.click();
    URL.revokeObjectURL(url);
    flash("Exported warkam-user-profile.json");
  };

  const handleAddProfileItem = () => {
    const val = profileValue.trim();
    if (!val) return;
    const key = val
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "_")
      .replace(/^_|_$/g, "")
      .slice(0, 40) || `item_${Date.now()}`;
    addProfileMut.mutate({
      category: profileCategory,
      key,
      value: val,
      epistemic_status: profileEpistemic,
    });
  };

  const flash = (msg: string) => {
    setNotice(msg);
    window.setTimeout(() => setNotice((cur) => (cur === msg ? null : cur)), 2500);
  };

  const handleExport = () => {
    const payload = {
      schema: "warkam-ui-prefs-v1",
      userDisplayName,
      theme,
      accent,
      customAccentHex,
      density,
      radiusPreset,
      contentWidth,
      font,
      textSize,
      showStarterCards,
      showShortcutsHints,
      showRecentHistory,
      reduceMotion,
      workspaceLayout,
      autoWorkspace,
      hiddenNavIds,
      customStarters,
    };
    const blob = new Blob([JSON.stringify(payload, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "warkam-preferences.json";
    a.click();
    URL.revokeObjectURL(url);
    flash("Exported warkam-preferences.json");
  };

  const handleImportFile = (file: File | undefined) => {
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      try {
        const parsed = JSON.parse(String(reader.result)) as Record<string, unknown>;
        const applied = importPreferences(parsed);
        flash(applied > 0 ? `Imported ${applied} preference field(s)` : "No valid preferences found");
      } catch {
        flash("Invalid JSON preference file");
      }
    };
    reader.readAsText(file);
  };

  const handleAddStarter = () => {
    if (!starterTitle.trim() || !starterPrompt.trim()) return;
    addStarter({ title: starterTitle, sub: starterSub, prompt: starterPrompt });
    setStarterTitle("");
    setStarterSub("");
    setStarterPrompt("");
    flash("Added custom starter prompt");
  };

  return (
    <div className="wk-settings mx-auto max-w-5xl space-y-4 p-4 sm:p-6">
      <PageHeading
        title="Settings & Personalization"
        description="Personal identity, themes, custom accents, geometry, typography, starter prompts, backup/restore, and navigation visibility."
        actions={
          <div className="flex flex-wrap items-center gap-1.5">
            <input
              ref={fileInputRef}
              type="file"
              accept="application/json,.json"
              className="hidden"
              onChange={(e) => {
                handleImportFile(e.target.files?.[0]);
                e.target.value = "";
              }}
            />
            <Button size="sm" variant="secondary" onClick={() => fileInputRef.current?.click()}>
              <Upload className="h-3.5 w-3.5" /> Import
            </Button>
            <Button size="sm" variant="secondary" onClick={handleExport}>
              <Download className="h-3.5 w-3.5" /> Export
            </Button>
            <Button
              size="sm"
              variant="secondary"
              onClick={() => {
                resetPreferences();
                flash("Reset personalization defaults");
              }}
            >
              <RotateCcw className="h-3.5 w-3.5" /> Reset
            </Button>
          </div>
        }
      />

      {notice && (
        <div className="rounded-control border border-verified/40 bg-verified/10 px-3 py-2 text-xs text-verified">
          {notice}
        </div>
      )}

      {/* Live Preview Strip */}
      <Card>
        <CardContent className="flex flex-wrap items-center justify-between gap-3 p-4">
          <div className="flex items-center gap-3">
            <img src="/logo.svg" alt="warkam preview" className="h-9 w-9 shrink-0 object-contain" />
            <div>
              <div className="text-sm font-semibold text-text">
                {userDisplayName.trim() ? `Welcome back, ${userDisplayName.trim()}` : "Live Workspace Preview"}
              </div>
              <div className="text-xs text-muted">
                {theme} · {customAccentHex ?? accent} · {density} · {radiusPreset} · {contentWidth}
              </div>
            </div>
          </div>
          <div className="flex items-center gap-2">
            <Badge variant="verified">verified_complete</Badge>
            <Button size="sm" variant="default" type="button">
              Accent Action
            </Button>
          </div>
        </CardContent>
      </Card>

      {/* About You — Real User Knowledge Profile driving Home Screen & Chat Responses */}
      <Card>
        <CardHeader>
          <div className="flex items-center gap-2">
            <UserRound className="h-4 w-4 text-accent" />
            <CardTitle>Profile, Response Style &amp; About You</CardTitle>
          </div>
          <div className="flex items-center gap-2">
            <Badge variant="outline">
              {profileItems.length} saved locally
            </Badge>
            <Button size="sm" variant="ghost" onClick={() => void handleExportProfile()}>
              <Download className="h-3.5 w-3.5" /> Export
            </Button>
          </div>
        </CardHeader>
        <CardContent className="space-y-4 text-xs">
          <p className="text-muted">
            Saved locally in <code className="font-mono text-text">user_knowledge.json</code> and injected into every non-greeting chat response (keeping facts, preferences, beliefs, and hypotheses strictly separate).
          </p>

          {/* Identity & Response Personalization */}
          <div className="space-y-3 rounded-control border border-border bg-bg/70 p-3">
            <div className="text-[11px] font-semibold uppercase tracking-wide text-accent">
              Identity &amp; Personalized Response Controls
            </div>
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-4">
              <div className="space-y-1">
                <label className="text-[11px] text-muted">Display name</label>
                <Input
                  value={userDisplayName}
                  onChange={(e) => setUserDisplayName(e.target.value)}
                  placeholder="Your preferred name"
                  className="text-xs"
                />
              </div>
              <div className="space-y-1">
                <label className="text-[11px] text-muted">Role / Focus</label>
                <Input
                  value={roleDraft ?? getCoreVal("role")}
                  onChange={(e) => setRoleDraft(e.target.value)}
                  placeholder="e.g. Medical student & builder"
                  className="text-xs"
                />
              </div>
              <div className="space-y-1">
                <label className="text-[11px] text-muted">Preferred language</label>
                <Input
                  value={langDraft ?? getCoreVal("language")}
                  onChange={(e) => setLangDraft(e.target.value)}
                  placeholder="e.g. English"
                  className="text-xs"
                />
              </div>
              <div className="space-y-1">
                <label className="text-[11px] text-muted">Tone</label>
                <NativeSelect
                  value={toneDraft ?? getCoreVal("tone")}
                  onChange={(e) => setToneDraft(e.target.value)}
                  className="text-xs"
                >
                  <option value="">Default balanced</option>
                  <option value="concise and direct">Concise &amp; direct</option>
                  <option value="warm and collaborative">Warm &amp; collaborative</option>
                  <option value="rigorous and technical">Rigorous &amp; technical</option>
                  <option value="step-by-step teacher">Step-by-step teacher</option>
                  <option value="critical reviewer">Critical reviewer</option>
                </NativeSelect>
              </div>
            </div>
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
              <div className="space-y-1">
                <label className="text-[11px] text-muted">Response style</label>
                <NativeSelect
                  value={styleDraft ?? getCoreVal("response_style")}
                  onChange={(e) => setStyleDraft(e.target.value)}
                  className="text-xs"
                >
                  <option value="">Adaptive default</option>
                  <option value="bullet points first, minimal fluff">Bullets first, minimal fluff</option>
                  <option value="structured sections with tables when comparing">Structured sections &amp; tables</option>
                  <option value="deep first-principles explanation with examples">Deep first-principles &amp; examples</option>
                  <option value="code-first with short usage notes">Code-first with short notes</option>
                </NativeSelect>
              </div>
              <div className="space-y-1">
                <label className="text-[11px] text-muted">Custom instructions (applied to every chat)</label>
                <Input
                  value={instructionsDraft ?? getCoreVal("custom_instructions")}
                  onChange={(e) => setInstructionsDraft(e.target.value)}
                  placeholder="e.g. Always cite exact units, flag uncertainty honestly..."
                  className="text-xs"
                />
              </div>
            </div>
            <div className="flex justify-end">
              <Button
                size="sm"
                variant="default"
                disabled={addProfileMut.isPending || delProfileMut.isPending}
                onClick={() => void handleSaveIdentityAndStyle()}
              >
                <Check className="h-3.5 w-3.5" /> Save profile &amp; response style
              </Button>
            </div>
          </div>

          {/* Background knowledge items */}
          <div className="space-y-2">
            <div className="text-[11px] font-semibold uppercase tracking-wide text-muted">
              Background Context (Interests, Projects, Goals, Beliefs)
            </div>
            <div className="flex flex-wrap gap-2">
              <NativeSelect
                value={profileCategory}
                onChange={(e) => setProfileCategory(e.target.value)}
                aria-label="Profile category"
                className="w-40 text-xs"
              >
                <option value="project">Project</option>
                <option value="interest">Interest</option>
                <option value="knowledge_gap">Want to learn</option>
                <option value="research">Research focus</option>
                <option value="goal">Goal</option>
                <option value="expertise">Expertise</option>
                <option value="preference">Preference</option>
              </NativeSelect>
              <NativeSelect
                value={profileEpistemic}
                onChange={(e) => setProfileEpistemic(e.target.value)}
                aria-label="Epistemic status"
                className="w-40 text-xs"
              >
                <option value="user_preference">preference</option>
                <option value="user_belief">belief</option>
                <option value="verified_fact">verified fact</option>
                <option value="hypothesis">hypothesis</option>
                <option value="assumption">assumption</option>
              </NativeSelect>
              <Input
                value={profileValue}
                onChange={(e) => setProfileValue(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") handleAddProfileItem();
                }}
                placeholder="e.g. Embedded Rust, Pharmacology, Mobile UI…"
                className="min-w-[200px] flex-1 text-xs"
              />
              <Button
                size="sm"
                variant="secondary"
                disabled={!profileValue.trim() || addProfileMut.isPending}
                onClick={handleAddProfileItem}
              >
                <Plus className="h-3.5 w-3.5" /> Add
              </Button>
            </div>
            {(addProfileMut.isError || delProfileMut.isError) && (
              <ErrorState
                message={((addProfileMut.error ?? delProfileMut.error) as Error).message}
              />
            )}
            {profileItems.length > 0 && (
              <div className="space-y-1.5 pt-1">
                {profileItems.map((item) => {
                  const isEditing =
                    editingItem?.category === item.category && editingItem?.key === item.key;
                  const isCore = CORE_CATEGORIES.has(item.category);
                  return (
                    <div
                      key={`${item.category}:${item.key}`}
                      className="flex flex-wrap items-center justify-between gap-2 rounded-control border border-border bg-bg px-2.5 py-1.5 text-xs"
                    >
                      {isEditing ? (
                        <div className="flex flex-1 flex-wrap items-center gap-2">
                          <Badge variant="outline">{item.category.replace("_", " ")}</Badge>
                          <Input
                            value={editingItem.value}
                            onChange={(e) =>
                              setEditingItem({ ...editingItem, value: e.target.value })
                            }
                            className="min-w-[180px] flex-1 text-xs"
                          />
                          <NativeSelect
                            value={editingItem.epistemic_status}
                            onChange={(e) =>
                              setEditingItem({
                                ...editingItem,
                                epistemic_status: e.target.value,
                              })
                            }
                            className="w-36 text-xs"
                          >
                            <option value="user_preference">preference</option>
                            <option value="user_belief">belief</option>
                            <option value="verified_fact">verified fact</option>
                            <option value="hypothesis">hypothesis</option>
                            <option value="assumption">assumption</option>
                          </NativeSelect>
                          <Button
                            size="sm"
                            variant="default"
                            disabled={!editingItem.value.trim()}
                            onClick={() => addProfileMut.mutate(editingItem)}
                          >
                            <Check className="h-3 w-3" />
                          </Button>
                          <Button
                            size="sm"
                            variant="ghost"
                            onClick={() => setEditingItem(null)}
                          >
                            <X className="h-3 w-3" />
                          </Button>
                        </div>
                      ) : (
                        <>
                          <div className="flex min-w-0 flex-wrap items-center gap-1.5">
                            <span className="text-[10px] font-semibold uppercase tracking-wide text-accent">
                              {item.category.replace("_", " ")}
                            </span>
                            <span className="break-words text-text">{item.value}</span>
                            <Badge variant="outline" className="text-[10px]">
                              {item.epistemic_status.replace("_", " ")}
                            </Badge>
                            {isCore && (
                              <Badge variant="verified" className="text-[10px]">
                                always injected
                              </Badge>
                            )}
                          </div>
                          <div className="flex items-center gap-1">
                            <button
                              type="button"
                              aria-label={`Edit ${item.value}`}
                              onClick={() =>
                                setEditingItem({
                                  category: item.category,
                                  key: item.key,
                                  value: item.value,
                                  epistemic_status: item.epistemic_status,
                                })
                              }
                              className="p-1 text-muted hover:text-accent"
                            >
                              <Pencil className="h-3 w-3" />
                            </button>
                            <button
                              type="button"
                              aria-label={`Remove ${item.value}`}
                              onClick={() =>
                                delProfileMut.mutate({ category: item.category, key: item.key })
                              }
                              className="p-1 text-muted hover:text-danger"
                            >
                              <Trash2 className="h-3 w-3" />
                            </button>
                          </div>
                        </>
                      )}
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </CardContent>
      </Card>

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Theme &amp; Accent</CardTitle>
          </CardHeader>
          <CardContent className="space-y-4 text-xs">
            <div className="space-y-1.5">
              <div className="text-muted">Theme mode</div>
              <div className="flex flex-wrap gap-1.5">
                {THEMES.map((t) => (
                  <Button
                    key={t.id}
                    size="sm"
                    aria-pressed={theme === t.id} variant={theme === t.id ? "default" : "secondary"}
                    onClick={() => setTheme(t.id)}
                  >
                    <span
                      className="inline-flex h-3 w-3 overflow-hidden rounded-full border border-white/30"
                      style={{
                        background:
                          t.id === "system"
                            ? "linear-gradient(135deg, #101114 50%, #F4F5F7 50%)"
                            : t.bg,
                      }}
                    />
                    {t.label}
                  </Button>
                ))}
              </div>
            </div>

            <div className="space-y-1.5">
              <div className="text-muted">Accent preset</div>
              <div className="flex flex-wrap gap-1.5">
                {ACCENTS.map((a) => {
                  const active = !customAccentHex && accent === a.id;
                  return (
                    <Button
                      key={a.id}
                      size="sm"
                      aria-pressed={active} variant={active ? "default" : "secondary"}
                      onClick={() => {
                        setAccent(a.id);
                        setHexDraft(a.swatch);
                      }}
                    >
                      <span
                        className={cn(
                          "h-3 w-3 rounded-full",
                          active
                            ? "ring-2 ring-accent-ink/80 ring-offset-1 ring-offset-accent"
                            : "border border-border"
                        )}
                        style={{ backgroundColor: a.swatch }}
                      />
                      {a.label}
                    </Button>
                  );
                })}
              </div>
            </div>

            <div className="space-y-1.5">
              <div className="text-muted">Custom accent hex</div>
              <div className="flex items-center gap-2">
                <input
                  type="color"
                  aria-label="Pick custom accent color"
                  value={/^#[0-9a-fA-F]{6}$/.test(hexDraft) ? hexDraft : "#A5BAFF"}
                  onChange={(e) => {
                    const next = e.target.value.toUpperCase();
                    setHexDraft(next);
                    setCustomAccentHex(next);
                  }}
                  className="h-8 w-10 cursor-pointer rounded-control border border-border bg-bg p-0.5"
                />
                <Input
                  value={hexDraft}
                  onChange={(e) => {
                    const next = e.target.value;
                    setHexDraft(next);
                    if (/^#[0-9a-fA-F]{6}$/.test(next)) setCustomAccentHex(next);
                  }}
                  placeholder="#A5BAFF"
                  className="max-w-[120px] font-mono text-xs"
                />
                {customAccentHex && (
                  <Button size="sm" variant="ghost" onClick={() => setCustomAccentHex(null)}>
                    Use preset
                  </Button>
                )}
              </div>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Personalization &amp; Profile</CardTitle>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <div className="space-y-1.5">
              <label htmlFor="wk-display-name" className="text-muted">
                Display name (used in Chat greeting)
              </label>
              <Input
                id="wk-display-name"
                value={userDisplayName}
                onChange={(e) => setUserDisplayName(e.target.value)}
                placeholder="Your preferred name"
                className="text-xs"
              />
            </div>

            <div className="flex items-center justify-between pt-1">
              <div>
                <div className="font-medium text-text">Show personalized home options</div>
                <div className="text-muted">Show tailored options from your profile and custom shortcuts.</div>
              </div>
              <Switch
                checked={showStarterCards}
                onCheckedChange={setShowStarterCards}
                aria-label="Show starter cards"
              />
            </div>

            <div className="flex items-center justify-between">
              <div>
                <div className="font-medium text-text">Show shortcut badges</div>
                <div className="text-muted">Show Alt+1..8 digits next to sidebar items.</div>
              </div>
              <Switch
                checked={showShortcutsHints}
                onCheckedChange={setShowShortcutsHints}
                aria-label="Show shortcut badges"
              />
            </div>

            <div className="flex items-center justify-between">
              <div>
                <div className="font-medium text-text">Show recent chats in sidebar</div>
                <div className="text-muted">Keep sidebar free of chat history when off.</div>
              </div>
              <Switch
                checked={showRecentHistory}
                onCheckedChange={setShowRecentHistory}
                aria-label="Show recent chats in sidebar"
              />
            </div>

            <div className="flex items-center justify-between">
              <div>
                <div className="font-medium text-text">Reduce motion</div>
                <div className="text-muted">Minimize animations and sidebar transitions.</div>
              </div>
              <Switch
                checked={reduceMotion}
                onCheckedChange={setReduceMotion}
                aria-label="Reduce motion"
              />
            </div>

            <div className="flex items-center justify-between">
              <div>
                <div className="font-medium text-text">Isolated Python AST syntax check (opt-in)</div>
                <div className="text-muted">
                  Parses generated Python via <code className="font-mono">python -I -S -B</code> <code className="font-mono">ast.parse</code> with zero code execution, cleared env, and 3s limit so Observer catches SyntaxErrors before returning.
                </div>
              </div>
              <Switch
                checked={pythonSyntaxCheck}
                onCheckedChange={setPythonSyntaxCheck}
                aria-label="Isolated Python AST syntax check"
              />
            </div>

            {savedSessions.length > 0 && (
              <div className="flex items-center justify-between border-t border-border pt-2.5">
                <span className="text-muted">{savedSessions.length} saved local session(s)</span>
                <Button size="sm" variant="ghost" onClick={clearSavedSessions}>
                  <Trash2 className="h-3.5 w-3.5" /> Clear history
                </Button>
              </div>
            )}
          </CardContent>
        </Card>
      </div>

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Layout, Density &amp; Radius</CardTitle>
          </CardHeader>
          <CardContent className="space-y-4 text-xs">
            <div className="space-y-1.5">
              <div className="text-muted">Density</div>
              <div className="flex flex-wrap gap-1.5">
                {(["compact", "comfortable", "spacious"] as DensityMode[]).map((d) => (
                  <Button key={d} size="sm" aria-pressed={density === d} variant={density === d ? "default" : "secondary"} onClick={() => setDensity(d)} className="capitalize">
                    {d}
                  </Button>
                ))}
              </div>
            </div>
            <div className="space-y-1.5">
              <div className="text-muted">Corner radius</div>
              <div className="flex flex-wrap gap-1.5">
                {(["sharp", "balanced", "rounded"] as RadiusPreset[]).map((r) => (
                  <Button key={r} size="sm" aria-pressed={radiusPreset === r} variant={radiusPreset === r ? "default" : "secondary"} onClick={() => setRadiusPreset(r)} className="capitalize">
                    {r}
                  </Button>
                ))}
              </div>
            </div>
            <div className="space-y-1.5">
              <div className="text-muted">Chat content width</div>
              <div className="flex flex-wrap gap-1.5">
                {(["focused", "wide", "full"] as ContentWidth[]).map((w) => (
                  <Button key={w} size="sm" aria-pressed={contentWidth === w} variant={contentWidth === w ? "default" : "secondary"} onClick={() => setContentWidth(w)} className="capitalize">
                    {w}
                  </Button>
                ))}
              </div>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Typography &amp; Adaptive Layout</CardTitle>
          </CardHeader>
          <CardContent className="space-y-4 text-xs">
            <div className="flex flex-wrap gap-6">
              <div className="space-y-1.5">
                <div className="text-muted">Font family</div>
                <div className="flex gap-1.5">
                  {(["inter", "system", "mono"] as FontChoice[]).map((f) => (
                    <Button key={f} size="sm" aria-pressed={font === f} variant={font === f ? "default" : "secondary"} onClick={() => setFont(f)} className="capitalize">
                      {f}
                    </Button>
                  ))}
                </div>
              </div>
              <div className="space-y-1.5">
                <div className="text-muted">Scale</div>
                <div className="flex gap-1.5">
                  {(["sm", "md", "lg"] as TextSize[]).map((s) => (
                    <Button key={s} size="sm" aria-pressed={textSize === s} variant={textSize === s ? "default" : "secondary"} onClick={() => setTextSize(s)} className="uppercase">
                      {s}
                    </Button>
                  ))}
                </div>
              </div>
            </div>
            <div className="space-y-1.5">
              <div className="text-muted">Default workspace layout</div>
              <div className="flex flex-wrap gap-1.5">
                {(["conversational", "professional", "advanced"] as WorkspaceLayout[]).map((l) => (
                  <Button key={l} size="sm" aria-pressed={workspaceLayout === l} variant={workspaceLayout === l ? "default" : "secondary"} onClick={() => setWorkspaceLayout(l)} className="capitalize">
                    {l}
                  </Button>
                ))}
              </div>
            </div>
            <div className="flex items-center justify-between pt-1">
              <div>
                <div className="font-medium text-text">Automatic layout selection</div>
                <div className="text-muted">Switches layout based on objective keywords.</div>
              </div>
              <Switch checked={autoWorkspace} onCheckedChange={setAutoWorkspace} aria-label="Auto workspace selection" />
            </div>
          </CardContent>
        </Card>
      </div>

      {/* Custom Starter Prompts */}
      <Card>
        <CardHeader>
          <CardTitle>Custom Home Shortcuts ({customStarters.length}/8)</CardTitle>
          {customStarters.length > 0 && (
            <Button size="sm" variant="ghost" onClick={resetStarters}>
              Clear all
            </Button>
          )}
        </CardHeader>
        <CardContent className="space-y-3 text-xs">
          {customStarters.length === 0 ? (
            <p className="text-muted">
              No custom shortcuts yet. Leave empty for a minimal home screen, or add reusable prompts below.
            </p>
          ) : (
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
              {customStarters.map((s) => (
                <div
                  key={s.id}
                  className="flex items-start justify-between gap-2 rounded-control border border-border bg-bg p-2.5"
                >
                  <div className="min-w-0">
                    <div className="truncate font-medium text-text">{s.title}</div>
                    {s.sub && <div className="truncate text-muted">{s.sub}</div>}
                  </div>
                  <Button
                    size="icon"
                    variant="ghost"
                    aria-label={`Remove starter ${s.title}`}
                    onClick={() => removeStarter(s.id)}
                    className="h-7 w-7 shrink-0"
                  >
                    <Trash2 className="h-3.5 w-3.5 text-muted hover:text-danger" />
                  </Button>
                </div>
              ))}
            </div>
          )}

          {customStarters.length < 8 && (
            <div className="grid grid-cols-1 gap-2 border-t border-border pt-3 sm:grid-cols-3">
              <Input
                value={starterTitle}
                onChange={(e) => setStarterTitle(e.target.value)}
                placeholder="Card title"
                className="text-xs"
              />
              <Input
                value={starterSub}
                onChange={(e) => setStarterSub(e.target.value)}
                placeholder="Short subtitle (optional)"
                className="text-xs"
              />
              <div className="flex gap-2">
                <Input
                  value={starterPrompt}
                  onChange={(e) => setStarterPrompt(e.target.value)}
                  placeholder="Objective prompt…"
                  className="text-xs"
                />
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={handleAddStarter}
                  disabled={!starterTitle.trim() || !starterPrompt.trim()}
                >
                  <Plus className="h-3.5 w-3.5" /> Add
                </Button>
              </div>
            </div>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <div className="flex items-center gap-2">
            <Mic className="h-4 w-4 text-accent" />
            <CardTitle>Voice &amp; Speech (Free Browser API)</CardTitle>
          </div>
          <div className="flex items-center gap-1.5">
            <Badge variant={isSttSupported() ? "verified" : "outline"}>
              STT: {isSttSupported() ? "Ready" : "Unavailable"}
            </Badge>
            <Badge variant={isTtsSupported() ? "verified" : "outline"}>
              TTS: {isTtsSupported() ? "Ready" : "Unavailable"}
            </Badge>
          </div>
        </CardHeader>
        <CardContent className="space-y-4 text-xs">
          <p className="text-muted">
            Zero paid APIs or cloud keys. Read-aloud uses local browser{" "}
            <code className="font-mono">speechSynthesis</code>; dictation uses the browser&apos;s
            built-in <code className="font-mono">SpeechRecognition</code> engine (may route audio
            through your browser/OS speech service).
          </p>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <label className="flex items-center justify-between rounded-control border border-border bg-bg px-3 py-2">
              <span className="font-medium text-text">Enable Voice Controls</span>
              <Switch
                checked={voiceSettings.enabled}
                onCheckedChange={(v) => updateVoiceSettings({ enabled: v })}
                aria-label="Enable voice controls"
              />
            </label>
            <label className="flex items-center justify-between rounded-control border border-border bg-bg px-3 py-2">
              <span className="font-medium text-text">Auto-speak Replies (Local TTS)</span>
              <Switch
                checked={voiceSettings.autoSpeak}
                onCheckedChange={(v) => updateVoiceSettings({ autoSpeak: v })}
                aria-label="Auto-speak replies"
              />
            </label>
            <label className="flex items-center justify-between rounded-control border border-border bg-bg px-3 py-2">
              <span className="font-medium text-text">Continuous Listening</span>
              <Switch
                checked={voiceSettings.continuous}
                onCheckedChange={(v) => updateVoiceSettings({ continuous: v })}
                aria-label="Continuous voice listening"
              />
            </label>
            <label className="flex items-center justify-between rounded-control border border-border bg-bg px-3 py-2">
              <span className="font-medium text-text">Auto-send Voice Commands</span>
              <Switch
                checked={voiceSettings.autoSend}
                onCheckedChange={(v) => updateVoiceSettings({ autoSend: v })}
                aria-label="Auto-send voice commands"
              />
            </label>
            <label className="flex items-center justify-between rounded-control border border-border bg-bg px-3 py-2 sm:col-span-2">
              <span className="font-medium text-text">Skip One-Time Dictation Consent Prompt</span>
              <Switch
                checked={voiceSettings.consentGranted}
                onCheckedChange={(v) => updateVoiceSettings({ consentGranted: v })}
                aria-label="Voice dictation consent"
              />
            </label>
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <div className="space-y-1">
              <label className="block text-[11px] font-medium text-muted">Language</label>
              <NativeSelect
                value={voiceSettings.language}
                onChange={(e) => updateVoiceSettings({ language: e.target.value })}
                aria-label="Voice language"
                className="w-full"
              >
                {VOICE_LANGUAGES.map((l) => (
                  <option key={l.code} value={l.code}>
                    {l.label} ({l.code})
                  </option>
                ))}
              </NativeSelect>
            </div>
            <div className="space-y-1">
              <label className="block text-[11px] font-medium text-muted">TTS Voice (Local OS)</label>
              <NativeSelect
                value={voiceSettings.voiceURI}
                onChange={(e) => updateVoiceSettings({ voiceURI: e.target.value })}
                aria-label="TTS voice"
                className="w-full"
              >
                <option value="">System Default</option>
                {speechVoices.map((v) => (
                  <option key={v.voiceURI} value={v.voiceURI}>
                    {v.name} ({v.lang})
                  </option>
                ))}
              </NativeSelect>
            </div>
            <div className="space-y-1">
              <label className="block text-[11px] font-medium text-muted">
                Optional Wake Phrase (continuous)
              </label>
              <Input
                value={voiceSettings.wakePhrase}
                onChange={(e) => updateVoiceSettings({ wakePhrase: e.target.value })}
                placeholder="e.g. hey warkam"
                className="text-xs"
              />
            </div>
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <label className="space-y-1">
              <span className="flex justify-between text-[11px] text-muted">
                <span>Speech Rate</span>
                <span className="font-mono">{voiceSettings.rate.toFixed(1)}×</span>
              </span>
              <input
                type="range"
                aria-label="Speech rate"
                min="0.7"
                max="1.8"
                step="0.1"
                value={voiceSettings.rate}
                onChange={(e) => updateVoiceSettings({ rate: Number(e.target.value) })}
                className="w-full accent-[var(--wk-accent)]"
              />
            </label>
            <label className="space-y-1">
              <span className="flex justify-between text-[11px] text-muted">
                <span>Pitch</span>
                <span className="font-mono">{voiceSettings.pitch.toFixed(1)}</span>
              </span>
              <input
                type="range"
                aria-label="Speech pitch"
                min="0.7"
                max="1.4"
                step="0.1"
                value={voiceSettings.pitch}
                onChange={(e) => updateVoiceSettings({ pitch: Number(e.target.value) })}
                className="w-full accent-[var(--wk-accent)]"
              />
            </label>
            <label className="space-y-1">
              <span className="flex justify-between text-[11px] text-muted">
                <span>Volume</span>
                <span className="font-mono">{Math.round(voiceSettings.volume * 100)}%</span>
              </span>
              <input
                type="range"
                aria-label="Speech volume"
                min="0"
                max="1"
                step="0.05"
                value={voiceSettings.volume}
                onChange={(e) => updateVoiceSettings({ volume: Number(e.target.value) })}
                className="w-full accent-[var(--wk-accent)]"
              />
            </label>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <Button
              size="sm"
              variant="secondary"
              disabled={!isTtsSupported() || !voiceSettings.enabled}
              onClick={() => {
                setTtsError(null);
                const ok = speakText(
                  "WARKAM free local voice is ready. You can dictate browser commands in Chat.",
                  voiceSettings,
                  () => setTtsState("idle"),
                  () => setTtsState("speaking"),
                  (reason) => {
                    setTtsState("idle");
                    setTtsError(`Browser speech synthesis reported: ${reason}`);
                  }
                );
                if (ok) setTtsState("speaking");
              }}
            >
              <Volume2 className="h-3.5 w-3.5" /> Test Voice
            </Button>
            {ttsState === "speaking" && (
              <Button
                size="sm"
                variant="secondary"
                onClick={() => {
                  if (pauseSpeaking()) setTtsState("paused");
                }}
              >
                Pause
              </Button>
            )}
            {ttsState === "paused" && (
              <Button
                size="sm"
                variant="secondary"
                onClick={() => {
                  if (resumeSpeaking()) setTtsState("speaking");
                }}
              >
                Resume
              </Button>
            )}
            <Button
              size="sm"
              variant="ghost"
              onClick={() => {
                stopSpeaking();
                setTtsState("idle");
                setTtsError(null);
              }}
            >
              Stop Audio
            </Button>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => {
                stopSpeaking();
                setTtsState("idle");
                setTtsError(null);
                updateVoiceSettings(DEFAULT_VOICE_SETTINGS);
                flash("Reset voice settings to defaults");
              }}
            >
              <RotateCcw className="h-3.5 w-3.5" /> Reset Voice Defaults
            </Button>
            <Badge variant={ttsState === "idle" ? "outline" : "accent"} className="ml-auto capitalize">
              Audio: {ttsState}
            </Badge>
          </div>
          {ttsError && (
            <div role="alert" className="rounded-control border border-warn/40 bg-warn/10 px-3 py-2 text-[11px] text-warn">
              {ttsError}
            </div>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Customize Pinned Navigation ({NAV_ITEMS.length} Core Views)</CardTitle>
          <Badge variant="outline">Chat &amp; Settings always pinned</Badge>
        </CardHeader>
        <CardContent className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const locked = item.id === "chat" || item.id === "settings";
            const pinned = locked || !hiddenNavIds.includes(item.id);
            return (
              <div
                key={item.id}
                className="flex items-center justify-between rounded-control border border-border bg-bg px-3 py-2 text-xs"
              >
                <span className="flex items-center gap-2 font-medium text-text">
                  <Icon className="h-3.5 w-3.5 text-muted" />
                  {item.label}
                </span>
                <Switch
                  disabled={locked}
                  checked={pinned}
                  onCheckedChange={() => toggleNavVisibility(item.id)}
                  aria-label={`Pin ${item.label}`}
                />
              </div>
            );
          })}
        </CardContent>
      </Card>
    </div>
  );
}
