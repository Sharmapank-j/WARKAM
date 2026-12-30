export type ChatBrowserIntent =
  | {
      kind: "navigate";
      url: string;
      followUpSearch?: string;
      actionLabel: string;
    }
  | {
      kind: "scroll";
      direction: "up" | "down" | "left" | "right" | "top" | "bottom";
      actionLabel: string;
    }
  | {
      kind: "search";
      query: string;
      actionLabel: string;
    }
  | {
      kind: "click_ref";
      ref: number;
      actionLabel: string;
    }
  | {
      kind: "hover_ref";
      ref: number;
      actionLabel: string;
    }
  | {
      kind: "click_text";
      text: string;
      actionLabel: string;
    }
  | {
      kind: "key";
      key: string;
      actionLabel: string;
    }
  | {
      kind: "nav_history";
      action: "back" | "forward" | "reload";
      actionLabel: string;
    }
  | {
      kind: "stop";
      actionLabel: string;
    }
  | {
      kind: "agent_step";
      goal: string;
      actionLabel: string;
    };

const KNOWN_SITES: Array<{ pattern: RegExp; url: string; label: string }> = [
  { pattern: /\byoutube\b/i, url: "https://www.youtube.com", label: "YouTube" },
  { pattern: /\bwikipedia\b/i, url: "https://en.wikipedia.org/wiki/Main_Page", label: "Wikipedia" },
  { pattern: /\bgithub\b/i, url: "https://github.com", label: "GitHub" },
  { pattern: /\bmdn\b/i, url: "https://developer.mozilla.org/en-US/", label: "MDN Docs" },
  { pattern: /\bexample\.com\b/i, url: "https://example.com", label: "example.com" },
  { pattern: /\brust-lang\b/i, url: "https://www.rust-lang.org/", label: "Rust Lang" },
];

function extractExplicitUrl(text: string): string | null {
  const m = text.match(/https?:\/\/[^\s)>"']+/i);
  if (!m) return null;
  return m[0].replace(/[.,;]+$/, "");
}

function extractSearchAfterSite(lower: string, raw: string): string | undefined {
  const m = raw.match(/\b(?:and\s+)?(?:search|find|look\s+up|play)\s+(?:for\s+)?["']?([^"'\n]{2,100})["']?/i);
  if (!m) return undefined;
  const cleaned = m[1]
    .replace(/\b(?:on|in)\s+(?:the\s+)?(?:inbuilt|built[- ]?in|browser|youtube|wikipedia|github|mdn)\b.*$/i, "")
    .trim();
  if (!cleaned || lower.startsWith("search youtube") && cleaned === "youtube") return undefined;
  return cleaned;
}

export function parseChatBrowserIntent(
  rawText: string,
  browserOpenOrRunning: boolean
): ChatBrowserIntent | null {
  const trimmed = rawText.trim();
  if (!trimmed) return null;
  const lower = trimmed.toLowerCase();

  // Do not hijack educational/explanatory questions.
  if (/^(what|why|how|when|who|explain|describe|compare|write|code)\b/.test(lower)) {
    return null;
  }

  // Stop / close browser
  if (/\b(close|stop|exit|quit)\s+(the\s+)?(inbuilt\s+|built[- ]?in\s+)?browser\b/.test(lower)) {
    return { kind: "stop", actionLabel: "Stop built-in browser" };
  }

  // Direct "search youtube for X" shortcut
  const ytSearch = trimmed.match(/^(?:please\s+)?(?:search|look\s+up|play)\s+(?:on\s+)?youtube\s+(?:for\s+)?(.{2,100})$/i);
  if (ytSearch) {
    const q = ytSearch[1].trim();
    return {
      kind: "navigate",
      url: `https://www.youtube.com/results?search_query=${encodeURIComponent(q)}`,
      actionLabel: `Search YouTube for "${q}"`,
    };
  }

  // Explicit URL or well-known site with launch/surf verb
  const hasLaunchVerb =
    /\b(open|browse|visit|surf|launch|go\s+to|navigate\s+to|watch|play)\b/.test(lower) ||
    /\buse\s+(the\s+)?(inbuilt|built[- ]?in)\s+browser\b/.test(lower);
  if (hasLaunchVerb) {
    const explicitUrl = extractExplicitUrl(trimmed);
    if (explicitUrl) {
      const followUp = extractSearchAfterSite(lower, trimmed);
      return {
        kind: "navigate",
        url: explicitUrl,
        followUpSearch: followUp,
        actionLabel: followUp
          ? `Open ${explicitUrl} and search "${followUp}"`
          : `Open ${explicitUrl}`,
      };
    }
    for (const site of KNOWN_SITES) {
      if (site.pattern.test(lower)) {
        const followUp = extractSearchAfterSite(lower, trimmed);
        const isYtSearch = site.label === "YouTube" && followUp;
        return {
          kind: "navigate",
          url: isYtSearch
            ? `https://www.youtube.com/results?search_query=${encodeURIComponent(followUp)}`
            : site.url,
          followUpSearch: isYtSearch ? undefined : followUp,
          actionLabel: isYtSearch
            ? `Open YouTube & search "${followUp}"`
            : followUp
              ? `Open ${site.label} & search "${followUp}"`
              : `Open ${site.label} (${site.url})`,
        };
      }
    }
  }

  // Follow-up commands when side-by-side browser is open or running
  if (!browserOpenOrRunning) return null;

  if (/\bscroll\s+(?:to\s+)?(?:the\s+)?top\b/.test(lower)) {
    return { kind: "scroll", direction: "top", actionLabel: "Scroll to top" };
  }
  if (/\bscroll\s+(?:to\s+)?(?:the\s+)?bottom\b/.test(lower)) {
    return { kind: "scroll", direction: "bottom", actionLabel: "Scroll to bottom" };
  }
  if (/\bscroll\s+up\b|^up$/.test(lower)) {
    return { kind: "scroll", direction: "up", actionLabel: "Scroll up" };
  }
  if (/\bscroll\s+left\b/.test(lower)) {
    return { kind: "scroll", direction: "left", actionLabel: "Scroll left" };
  }
  if (/\bscroll\s+right\b/.test(lower)) {
    return { kind: "scroll", direction: "right", actionLabel: "Scroll right" };
  }
  if (/\bscroll\s+down\b|\bscroll\b|^down$/.test(lower)) {
    return { kind: "scroll", direction: "down", actionLabel: "Scroll down" };
  }
  if (/\b(?:go\s+)?back\b/.test(lower)) {
    return { kind: "nav_history", action: "back", actionLabel: "Go back" };
  }
  if (/\b(?:go\s+)?forward\b/.test(lower)) {
    return { kind: "nav_history", action: "forward", actionLabel: "Go forward" };
  }
  if (/\b(?:reload|refresh)\b/.test(lower)) {
    return { kind: "nav_history", action: "reload", actionLabel: "Reload page" };
  }

  const hoverRef = lower.match(/^(?:hover|move\s+(?:cursor\s+)?to)\s+\[?(\d{1,3})\]?$/);
  if (hoverRef) {
    const r = Number(hoverRef[1]);
    return { kind: "hover_ref", ref: r, actionLabel: `Hover cursor on [${r}]` };
  }

  const clickRef = lower.match(/^(?:click|press|open|tap)\s+\[?(\d{1,3})\]?$/);
  if (clickRef) {
    const r = Number(clickRef[1]);
    return { kind: "click_ref", ref: r, actionLabel: `Click [${r}]` };
  }

  const keyMatch = lower.match(/^press\s+(enter|escape|esc|tab|backspace|space|arrowup|arrowdown|pageup|pagedown)$/);
  if (keyMatch) {
    const raw = keyMatch[1];
    const map: Record<string, string> = {
      enter: "Enter",
      escape: "Escape",
      esc: "Escape",
      tab: "Tab",
      backspace: "Backspace",
      space: "Space",
      arrowup: "ArrowUp",
      arrowdown: "ArrowDown",
      pageup: "PageUp",
      pagedown: "PageDown",
    };
    return { kind: "key", key: map[raw] ?? "Enter", actionLabel: `Press ${map[raw] ?? raw}` };
  }

  const searchMatch = trimmed.match(/^(?:search|find|type)\s+(?:for\s+)?["']?([^"'\n]{2,100})["']?$/i);
  if (searchMatch) {
    const q = searchMatch[1].trim();
    return { kind: "search", query: q, actionLabel: `Search "${q}" on current page` };
  }

  const clickTextMatch = trimmed.match(/^(?:click|open|select)\s+(?:on\s+|the\s+)?["']?([^"'\n]{2,60})["']?$/i);
  if (clickTextMatch) {
    const t = clickTextMatch[1].trim();
    return { kind: "click_text", text: t, actionLabel: `Click "${t}"` };
  }

  return null;
}
