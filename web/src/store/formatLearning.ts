import { create } from "zustand";
import { persist } from "zustand/middleware";
import { project } from "@/lib/api";
import type { OutputFormat } from "@/types/contracts";

const formats: OutputFormat[] = ["markdown", "structured_report", "json", "code", "summary"];

export function suggestion(history: OutputFormat[]): OutputFormat {
  const ranked = formats.map(format => ({
    format, count: history.filter(v => v === format).length,
  })).sort((a,b) => b.count - a.count);
  return ranked[0].count >= 3 && ranked[0].count > ranked[1].count ? ranked[0].format : "auto";
}

type FormatLearning = {
  enabled: boolean;
  history: OutputFormat[];
  toggle: () => void;
  record: (format: OutputFormat) => void;
  undo: () => void;
  clear: () => void;
};

export const useFormatLearning = create<FormatLearning>()(persist((set) => ({
  enabled: false,
  history: [],
  toggle: () => set(state => ({ enabled: !state.enabled })),
  record: format => set(state => state.enabled && formats.includes(format)
    ? { history: [...state.history, format].slice(-12) } : {}),
  undo: () => set(state => ({history: state.history.slice(0,-1)})),
  clear: () => set({history: [], enabled: false}),
}), {name: "warkam_format_v1_" + project}));
