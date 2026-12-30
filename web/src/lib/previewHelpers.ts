export interface SlideDeckItem {
  title: string;
  bullets: string[];
}

export function numericArgs(input: string, params?: string[]): number[] {
  const values: unknown = JSON.parse(input || "[]");
  if (!Array.isArray(values) || values.some(v => typeof v !== "number" || !Number.isFinite(v))) {
    throw Error("Use a JSON array of finite numbers.");
  }
  if (params) {
    if (params.length !== values.length) throw Error("Expected " + params.length + " arguments.");
    params.forEach((type, index) => {
      const v = values[index];
      if (!["i32", "i64", "f32", "f64"].includes(type)) throw Error("Unsupported parameter " + type);
      if (type.startsWith("i") && !Number.isSafeInteger(v)) throw Error("Use a safe integer for " + type);
      if (type === "i32" && (v < -2147483648 || v > 2147483647)) throw Error("Integer outside i32 range.");
      if (type === "f32" && !Number.isFinite(Math.fround(v))) throw Error("Number outside f32 range.");
    });
  }
  return values;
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
