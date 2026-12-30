export interface SlideDeckItem {
  title: string;
  bullets: string[];
}

export function parseWatMetadata(wat: string): {
  exportName: string;
  defaultArgs: number[];
} {
  const expMatch = wat.match(/\(export\s+"([^"\s]{1,128})"/);
  const exportName = expMatch?.[1] || "main";

  // Count params on the line/block declaring that export or the first func.
  let paramCount = 0;
  const paramMatches = wat.match(/\(param\b([^)]*)\)/g);
  if (paramMatches && paramMatches.length > 0) {
    // Only inspect the first function's param declarations to avoid overcounting multi-func modules.
    const firstFuncIdx = wat.search(/\(func\b/);
    const slice = firstFuncIdx >= 0 ? wat.slice(firstFuncIdx, firstFuncIdx + 400) : wat;
    const localMatch = slice.match(/\(\s*param\b([^)]*)\)/g) ?? [];
    for (const seg of localMatch) {
      const types = seg.match(/\b(?:i32|i64|f32|f64)\b/g);
      paramCount += types ? types.length : 0;
    }
  }
  const safeCount = Math.max(0, Math.min(8, paramCount));
  return {
    exportName,
    defaultArgs: Array.from({ length: safeCount }, (_, i) => i + 1),
  };
}

function escapeLiteralControlCharsInJsonStrings(raw: string): string {
  let out = "";
  let inString = false;
  let escaped = false;
  for (let i = 0; i < raw.length; i++) {
    const ch = raw[i];
    if (!inString) {
      if (ch === '"') inString = true;
      out += ch;
      continue;
    }
    if (escaped) {
      escaped = false;
      out += ch;
      continue;
    }
    if (ch === "\\") {
      escaped = true;
      out += ch;
      continue;
    }
    if (ch === '"') {
      inString = false;
      out += ch;
      continue;
    }
    if (ch === "\n") {
      out += "\\n";
    } else if (ch === "\r") {
      out += "\\r";
    } else if (ch === "\t") {
      out += "\\t";
    } else {
      out += ch;
    }
  }
  return out;
}

export function parseSlideDeckJson(raw: string): {
  slides: SlideDeckItem[];
  normalizedControlChars: boolean;
} | null {
  const trimmed = raw.trim();
  if (!trimmed.startsWith("[")) return null;
  let parsed: unknown;
  let normalizedControlChars = false;
  try {
    parsed = JSON.parse(trimmed);
  } catch {
    try {
      parsed = JSON.parse(escapeLiteralControlCharsInJsonStrings(trimmed));
      normalizedControlChars = true;
    } catch {
      return null;
    }
  }
  if (!Array.isArray(parsed) || parsed.length === 0 || parsed.length > 40) return null;
  const slides: SlideDeckItem[] = [];
  for (const item of parsed) {
    if (!item || typeof item !== "object") return null;
    const obj = item as Record<string, unknown>;
    if (typeof obj.title !== "string" || !obj.title.trim()) return null;
    let bullets: string[] = [];
    if (typeof obj.bullets === "string") {
      bullets = obj.bullets
        .split(/\r?\n/)
        .map((line) => line.trim())
        .filter(Boolean);
    } else if (Array.isArray(obj.bullets)) {
      bullets = obj.bullets
        .filter((b): b is string => typeof b === "string" && b.trim().length > 0)
        .map((b) => b.trim());
    } else {
      return null;
    }
    slides.push({ title: obj.title.trim(), bullets });
  }
  return { slides, normalizedControlChars };
}
