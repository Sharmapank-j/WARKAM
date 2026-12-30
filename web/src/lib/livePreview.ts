export const PREVIEW_LIMIT = 256 * 1024;

export function previewKind(lang: string | undefined, source: string) {
  switch (lang?.toLowerCase()) {
    case "html": case "htm": return "html";
    case "css": return "css";
    case "js": case "javascript": return "js";
    case "svg": return "svg";
    case "xml": return /<svg[\s>]/i.test(source) ? "svg" : null;
    default: return null;
  }
}

// The frame can only report text. It never requests operations on application state.
const consoleBridge = String.raw`<script>
(() => {
  let count = 0;
  function send(level, parts) {
    if (++count > 60) return;
    const message = parts.slice(0, 8).map(v => {
      try { return String(v).slice(0, 500); } catch { return "[value]"; }
    }).join(" ").slice(0, 1000);
    parent.postMessage({type:"wk-preview-log", level, message}, "*");
  }
  for (const level of ["log","info","warn","error"]) {
    console[level] = (...args) => send(level, args);
  }
  addEventListener("error", e => send("error", [e.message || "Preview error"]));
  addEventListener("unhandledrejection", e => send("error", [e.reason]));
})();
</script>`;

export type PreviewLog = {level: "log" | "info" | "warn" | "error"; message: string};
export function previewLog(data: unknown): PreviewLog | null {
  const row = data as Partial<PreviewLog> & {type?: string} | null;
  if (row?.type !== "wk-preview-log" || typeof row.message !== "string") return null;
  const level = row.level;
  if (level !== "log" && level !== "info" && level !== "warn" && level !== "error") return null;
  return {level, message: row.message.slice(0, 1000)};
}

const baseStyles = "html{color-scheme:light}body{font:16px/1.5 system-ui,sans-serif;color:#162842;margin:0}*,*::before,*::after{box-sizing:border-box}img,video,svg{max-width:100%}";

// Only inert, detached markup is inspected here. Never attach a generated node to the app.
function markup(code: string, interactive: boolean) {
  const page = document.implementation.createHTMLDocument("");
  page.documentElement.innerHTML = code;
  for (const node of page.querySelectorAll("base,meta,link,iframe,frame,object,embed,portal")) node.remove();
  for (const node of page.querySelectorAll("script")) {
    if (!interactive || node.hasAttribute("src")) node.remove();
  }
  for (const node of page.querySelectorAll("a,area")) {
    if (!node.getAttribute("href")?.startsWith("#")) node.removeAttribute("href");
    node.removeAttribute("xlink:href");
    node.removeAttribute("target");
    node.removeAttribute("download");
    node.removeAttribute("ping");
  }
  return page.head.innerHTML + "</head>" + page.body.outerHTML;
}

export function previewPolicy(interactive: boolean) {
  return [
    "default-src 'none'", "base-uri 'none'", "form-action 'none'", "connect-src 'none'",
    "object-src 'none'", "frame-src 'none'", "worker-src 'none'", "img-src data: blob:",
    "media-src data: blob:", "font-src data:", "style-src 'unsafe-inline'",
    "script-src " + (interactive ? "'unsafe-inline'" : "'none'"),
  ].join("; ");
}

export function buildPreviewDoc(language: string, code: string, run: boolean) {
  const kind = previewKind(language, code);
  if (!kind || code.length > PREVIEW_LIMIT) return "";
  const interactive = run && (kind === "html" || kind === "js");
  const header = '<!doctype html><html><head><meta charset="utf-8">' +
    '<meta http-equiv="Content-Security-Policy" content="' + previewPolicy(interactive) + '">' +
    '<meta name="referrer" content="no-referrer"><meta name="viewport" content="width=device-width,initial-scale=1">' +
    '<style>' + baseStyles + '</style>' + (interactive ? consoleBridge : "");
  if (kind === "js") {
    const script = interactive ? "<script>" + code.replace(/<\/script/gi, "<\\/script") + "</script>" : "";
    return header + '</head><body><main id="app"></main>' + script + '</body></html>';
  }
  if (kind === "css") {
    return header + "<style>body{padding:24px}</style><style>" + code.replace(/<\/style/gi, "<\\/style") +
      '</style></head><body><main class="container"><article class="card"><h1>Live preview</h1>' +
      '<p>Sample text for your stylesheet.</p><button class="btn">Continue</button></article></main></body></html>';
  }
  const svg = kind === "svg" ? "<style>body{min-height:100vh;display:grid;place-items:center;padding:12px}svg{max-height:92vh;height:auto}</style>" : "";
  return header + svg + markup(code, interactive) + "</html>";
}
