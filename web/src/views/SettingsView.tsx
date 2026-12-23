import { NAV_ITEMS } from "@/lib/navigation";
import {
  useWarkamStore,
  type AccentPreset,
  type DensityMode,
  type FontChoice,
  type TextSize,
  type ThemeMode,
} from "@/store/useWarkamStore";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/controls";
import { PageHeading } from "@/components/shared/StateBlocks";
import type { WorkspaceLayout } from "@/types/contracts";

const ACCENTS: Array<{ id: AccentPreset; label: string; swatch: string }> = [
  { id: "periwinkle", label: "Periwinkle", swatch: "#A5BAFF" },
  { id: "mint", label: "Mint", swatch: "#73CBA0" },
  { id: "ice", label: "Ice", swatch: "#82CFFF" },
  { id: "amber", label: "Amber", swatch: "#E6B566" },
  { id: "rose", label: "Rose", swatch: "#E7A1B3" },
];

export function SettingsView() {
  const {
    theme,
    setTheme,
    accent,
    setAccent,
    density,
    setDensity,
    font,
    setFont,
    textSize,
    setTextSize,
    workspaceLayout,
    setWorkspaceLayout,
    autoWorkspace,
    setAutoWorkspace,
    hiddenNavIds,
    toggleNavVisibility,
    resetPreferences,
  } = useWarkamStore();

  return (
    <div className="mx-auto max-w-5xl space-y-4 p-4 sm:p-6">
      <PageHeading
        title="Settings & Customization"
        description="Themes (Light, Dark Obsidian, AMOLED, System), accent palette, density, typography, adaptive workspace layout, and navigation visibility."
        actions={
          <Button size="sm" variant="secondary" onClick={resetPreferences}>
            Reset defaults
          </Button>
        }
      />

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Theme &amp; Accent</CardTitle>
          </CardHeader>
          <CardContent className="space-y-4 text-xs">
            <div className="space-y-1.5">
              <div className="text-muted">Theme mode</div>
              <div className="flex flex-wrap gap-1.5">
                {(["dark", "amoled", "light", "system"] as ThemeMode[]).map((t) => (
                  <Button
                    key={t}
                    size="sm"
                    variant={theme === t ? "default" : "secondary"}
                    onClick={() => setTheme(t)}
                    className="capitalize"
                  >
                    {t}
                  </Button>
                ))}
              </div>
            </div>

            <div className="space-y-1.5">
              <div className="text-muted">Accent color</div>
              <div className="flex flex-wrap gap-1.5">
                {ACCENTS.map((a) => (
                  <Button
                    key={a.id}
                    size="sm"
                    variant={accent === a.id ? "default" : "secondary"}
                    onClick={() => setAccent(a.id)}
                  >
                    <span
                      className="h-2.5 w-2.5 rounded-full border border-black/20"
                      style={{ backgroundColor: a.swatch }}
                    />
                    {a.label}
                  </Button>
                ))}
              </div>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Density &amp; Typography</CardTitle>
          </CardHeader>
          <CardContent className="space-y-4 text-xs">
            <div className="space-y-1.5">
              <div className="text-muted">Density</div>
              <div className="flex flex-wrap gap-1.5">
                {(["compact", "comfortable", "spacious"] as DensityMode[]).map((d) => (
                  <Button key={d} size="sm" variant={density === d ? "default" : "secondary"} onClick={() => setDensity(d)} className="capitalize">
                    {d}
                  </Button>
                ))}
              </div>
            </div>
            <div className="flex flex-wrap gap-6">
              <div className="space-y-1.5">
                <div className="text-muted">Font family</div>
                <div className="flex gap-1.5">
                  {(["inter", "system", "mono"] as FontChoice[]).map((f) => (
                    <Button key={f} size="sm" variant={font === f ? "default" : "secondary"} onClick={() => setFont(f)} className="capitalize">
                      {f}
                    </Button>
                  ))}
                </div>
              </div>
              <div className="space-y-1.5">
                <div className="text-muted">Scale</div>
                <div className="flex gap-1.5">
                  {(["sm", "md", "lg"] as TextSize[]).map((s) => (
                    <Button key={s} size="sm" variant={textSize === s ? "default" : "secondary"} onClick={() => setTextSize(s)} className="uppercase">
                      {s}
                    </Button>
                  ))}
                </div>
              </div>
            </div>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Adaptive Workspace Layout</CardTitle>
        </CardHeader>
        <CardContent className="space-y-3 text-xs">
          <div className="flex flex-wrap gap-1.5">
            {(["conversational", "professional", "advanced"] as WorkspaceLayout[]).map((l) => (
              <Button key={l} size="sm" variant={workspaceLayout === l ? "default" : "secondary"} onClick={() => setWorkspaceLayout(l)} className="capitalize">
                {l}
              </Button>
            ))}
          </div>
          <div className="flex items-center justify-between pt-1">
            <div>
              <div className="font-medium text-text">Automatic layout selection</div>
              <div className="text-muted">Switches between Conversational, Professional, and Control based on objective keywords.</div>
            </div>
            <Switch checked={autoWorkspace} onCheckedChange={setAutoWorkspace} aria-label="Auto workspace selection" />
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Customize Pinned Navigation ({NAV_ITEMS.length} Core Views)</CardTitle>
          <Badge variant="outline">Chat &amp; Settings always pinned</Badge>
        </CardHeader>
        <CardContent className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
          {NAV_ITEMS.map((item) => {
            const locked = item.id === "chat" || item.id === "settings";
            const pinned = locked || !hiddenNavIds.includes(item.id);
            return (
              <div
                key={item.id}
                className="flex items-center justify-between rounded-control border border-border bg-bg px-3 py-2 text-xs"
              >
                <span className="font-medium text-text">{item.label}</span>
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
