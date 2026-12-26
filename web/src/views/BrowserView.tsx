import { useState } from "react";
import { ExternalLink, ShieldAlert } from "lucide-react";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { CapabilityTag, PageHeading } from "@/components/shared/StateBlocks";

export function BrowserView() {
  const [urlInput, setUrlInput] = useState("/api/health");
  const [activeUrl, setActiveUrl] = useState("/api/health");
  const [warning, setWarning] = useState<string | null>(null);

  const navigate = () => {
    const trimmed = urlInput.trim();
    let candidate: URL;
    try { candidate = new URL(trimmed, window.location.href); }
    catch { setWarning("Enter a valid local address."); return; }
    if (candidate.origin === window.location.origin && !candidate.username && !candidate.password) {
      setWarning(null);
      setActiveUrl(candidate.href);
    } else {
      setWarning("Only the current local runtime can be previewed. External Playwright browser automation requires an authorized backend connector.");
    }
  };

  return (
    <div className="mx-auto max-w-6xl space-y-4 p-4 sm:p-6">
      <PageHeading
        title="Browser Sandbox"
        description="Local sandboxed preview panel. External headless browser automation (Playwright/CDP) is not yet attached."
        badge={<CapabilityTag kind="interface-only" text="Local Preview Only" />}
      />

      <Card>
        <CardHeader>
          <CardTitle>Sandboxed Local Frame</CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          <div className="flex flex-wrap gap-2">
            <Input
              value={urlInput}
              onChange={(e) => setUrlInput(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && navigate()}
              placeholder="/api/health or http://127.0.0.1:..."
              className="flex-1 font-mono text-xs"
            />
            <Button variant="default" onClick={navigate}>Load</Button>
            <Button variant="secondary" asChild>
              <a href={activeUrl} target="_blank" rel="noreferrer">
                <ExternalLink className="h-3.5 w-3.5" /> Open
              </a>
            </Button>
          </div>
          {warning && (
            <div className="flex items-start gap-2 rounded-control border border-warn/40 bg-warn/10 p-2.5 text-xs text-warn">
              <ShieldAlert className="mt-0.5 h-3.5 w-3.5 shrink-0" />
              <span>{warning}</span>
            </div>
          )}
          <iframe
            title="warkam local sandbox preview"
            src={activeUrl}
            sandbox="allow-same-origin"
            className="h-[460px] w-full rounded-control border border-border bg-bg"
          />
        </CardContent>
      </Card>
    </div>
  );
}
