import { ApiError, project, warkamApi } from "./api";

export type Milestone = {
  sequence: number;
  kind: string;
  source?: string;
  timestamp?: string;
  severity?: string;
  role?: string;
  model?: string;
  calls?: number;
  limit?: number;
  message?: string;
  squad_id?: string;
  work_unit_id?: string;
  payload?: Record<string, unknown>;
};

export async function followTask(id: string, signal: AbortSignal, update: (step: Milestone) => void, onPreview?: (text: string) => void) {
  let cursor = 0;
  for (let retries = 0; !signal.aborted; retries++) {
    try {
      const qs = new URLSearchParams({ project });
      if (onPreview) qs.set("preview","true");
      if (cursor > 0) qs.set("after_sequence", String(cursor));
      const response = await fetch(`/api/tasks/${encodeURIComponent(id)}/stream?${qs.toString()}`, {
        signal, cache: "no-store",
        headers: {"X-Warkam-Project":project, "Last-Event-ID":String(cursor), Accept:"text/event-stream"},
      });
      if (response.status === 410 && cursor) { cursor = 0; continue; }
      if (!response.ok || !response.body || !response.headers.get("content-type")?.includes("text/event-stream")) {
        throw new ApiError("Cannot open this task. Check the project and runtime.",response.status);
      }
      const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
      let stash = "";
      let draft = "";
      try {
        for (;;) {
          const {value,done} = await reader.read();
          if (done) break;
          stash = (stash + value).replace(/\r\n/g,"\n");
          const frames = stash.split("\n\n");
          stash = frames.pop() ?? "";
          for (const frame of frames) {
            const row = frame.split("\n").find(line => line.startsWith("data:"));
            if (!row) continue;
            const data = JSON.parse(row.slice(5));
            if (/^event: *preview$/m.test(frame)) {
              if (data.task_id === id && typeof data.delta === "string") {
                draft += data.delta;
                onPreview?.(draft);
              }
              continue;
            }
            if (/^event: *end$/m.test(frame) && data.task_id === id) {
              return await warkamApi.task(id);
            }
            if (!Number.isSafeInteger(data.sequence) || data.sequence <= cursor) continue;
            if (data.sequence !== cursor + 1) throw new Error("Missing task step");
            cursor = data.sequence;
            update(data);
          }
        }
      } finally { await reader.cancel().catch(() => {}); }
    } catch (e) {
      if (signal.aborted) return;
      if (e instanceof ApiError && e.status < 500) throw e;
    }
    if (retries >= 4) throw new Error("Live updates interrupted. Open Tasks to check this run before retrying.");
    await new Promise(resolve => setTimeout(resolve, 400 * (retries + 1)));
  }
}
