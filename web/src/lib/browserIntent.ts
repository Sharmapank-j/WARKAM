export type ChatBrowserIntent =
  | {
      kind: "navigate";
      url: string;
      followUpSearch?: string;
      followUpScroll?: "up" | "down" | "top" | "bottom";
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
      kind: "read_page";
      actionLabel: string;
    }
  | {
      kind: "fullscreen";
      enabled: boolean;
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

function extractFollowUpScroll(lower: string): "up" | "down" | "top" | "bottom" | undefined {
  if (/\band\s+scroll\s+(?:to\s+)?(?:the\s+)?bottom\b/.test(lower)) return "bottom";
  if (/\band\s+scroll\s+(?:to\s+)?(?:the\s+)?top\b/.test(lower)) return "top";
  if (/\band\s+scroll\s+up\b/.test(lower)) return "up";
  if (/\band\s+scroll\s+down\b/.test(lower)) return "down";
  return undefined;
}

export function parseChatBrowserIntent(
  rawText: string,
  browserOpenOrRunning: boolean
): ChatBrowserIntent | null {
  // Accept direct commands only. Never search a paragraph for an actionable verb.
  const trimmed = rawText.trim().replace(/^(?:(?:can|could|would) you\s+)?(?:please[,\s]+)?/i, "").trim();
  const lower = trimmed.toLowerCase().replace(/[’‘]/g, "'").replace(/[.!?]+$/, "");
  if (!lower || /[\r\n]/.test(trimmed)) return null;
  if (/\b(?:no|not|never|without|avoid|cancel|dont|cannot|skip|mat|nahi|nahin)\b|n['’]t\b|(?:मत|नहीं)/u.test(lower)) return null;

  // Stop / close browser
  if (/^(close|stop|exit|quit)\s+(the\s+)?(inbuilt\s+|built[- ]?in\s+)?browser$/.test(lower)) {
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
    /^(open|browse|visit|surf|launch|go\s+to|navigate\s+to|watch|play)\s+/.test(lower) ||
    /^use\s+(the\s+)?(inbuilt|built[- ]?in)\s+browser\b/.test(lower);
  if (hasLaunchVerb) {
    const explicitUrl = extractExplicitUrl(trimmed);
    const followUpScroll = extractFollowUpScroll(lower);
    if (explicitUrl) {
      const followUp = followUpScroll ? undefined : extractSearchAfterSite(lower, trimmed);
      return {
        kind: "navigate",
        url: explicitUrl,
        followUpSearch: followUp,
        followUpScroll,
        actionLabel: followUp
          ? `Open ${explicitUrl} and search "${followUp}"`
          : followUpScroll
            ? `Open ${explicitUrl} and scroll ${followUpScroll}`
            : `Open ${explicitUrl}`,
      };
    }
    for (const site of KNOWN_SITES) {
      if (site.pattern.test(lower)) {
        const followUp = followUpScroll ? undefined : extractSearchAfterSite(lower, trimmed);
        const isYtSearch = site.label === "YouTube" && followUp;
        return {
          kind: "navigate",
          url: isYtSearch
            ? `https://www.youtube.com/results?search_query=${encodeURIComponent(followUp)}`
            : site.url,
          followUpSearch: isYtSearch ? undefined : followUp,
          followUpScroll,
          actionLabel: isYtSearch
            ? `Open YouTube & search "${followUp}"`
            : followUp
              ? `Open ${site.label} & search "${followUp}"`
              : followUpScroll
                ? `Open ${site.label} & scroll ${followUpScroll}`
                : `Open ${site.label} (${site.url})`,
        };
      }
    }
  }

  // Follow-up commands when side-by-side browser is open or running
  if (!browserOpenOrRunning) return null;
  if (/^(exit|leave|close) fullscreen$/.test(lower)) {
    return { kind: "fullscreen", enabled: false, actionLabel: "Exit browser fullscreen" };
  }
  if (/^(player|video) fullscreen$/.test(lower)) {
    return { kind: "key", key: "f", actionLabel: "Toggle player fullscreen (F)" };
  }
  if (/^(?:(?:go|enter|open|make it|toggle) )?fullscreen$/.test(lower)) {
    return { kind: "fullscreen", enabled: true, actionLabel: "Open browser fullscreen" };
  }
  if (/^(?:un)?mute(?: video| audio)?$/.test(lower)) {
    return { kind: "key", key: "m", actionLabel: "Toggle mute (M)" };
  }
  if (/^(?:pause|resume)(?: video)?$/.test(lower)) {
    return { kind: "key", key: "k", actionLabel: "Toggle play/pause (K)" };
  }
  if (/^(read|summarize|describe) (this|the|current) (page|screen|tab)$/.test(lower)) {
    return { kind: "read_page", actionLabel: "Read current browser page" };
  }
  const scroll = lower.match(/^scroll(?:\s+(?:to\s+)?(?:the\s+)?(top|bottom|left|right|up|down))?$/);
  if (scroll || lower === "up" || lower === "down") {
    const direction = (scroll ? scroll[1] ?? "down" : lower) as Extract<ChatBrowserIntent, {kind:"scroll"}>["direction"];
    return { kind: "scroll", direction, actionLabel: "Scroll " + direction };
  }
  if (/^(?:go )?(back|forward)$/.test(lower)) {
    const action = lower.endsWith("back") ? "back" : "forward";
    return { kind: "nav_history", action, actionLabel: "Go " + action };
  }
  if (/^(reload|refresh)( (the )?page)?$/.test(lower)) {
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

  const keyMatch = lower.match(
    /^press\s+(enter|escape|esc|tab|backspace|space|arrowup|arrowdown|pageup|pagedown|f|k|m|j|l)$/
  );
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
      f: "f",
      k: "k",
      m: "m",
      j: "j",
      l: "l",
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

export function routeBrowserCommand(text: string, open: boolean, allowed: boolean) {
  const intent = parseChatBrowserIntent(text, open);
  if (!intent) return null;
  return {intent, execute: intent.kind === "stop" || (open && allowed)};
}
