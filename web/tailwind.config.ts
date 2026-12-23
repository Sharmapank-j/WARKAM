import type { Config } from "tailwindcss";

const config: Config = {
  darkMode: ["class"],
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      fontFamily: {
        sans: ["var(--wk-font-sans)"],
        mono: ["var(--wk-font-mono)"],
      },
      colors: {
        bg: "var(--wk-bg)",
        surface: "var(--wk-surface)",
        elevated: "var(--wk-elevated)",
        border: "var(--wk-border)",
        text: "var(--wk-text)",
        muted: "var(--wk-muted)",
        accent: "var(--wk-accent)",
        "accent-ink": "var(--wk-accent-ink)",
        verified: "var(--wk-verified)",
        warn: "var(--wk-warn)",
        danger: "var(--wk-danger)",
      },
      borderRadius: {
        card: "12px",
        control: "8px",
      },
    },
  },
  plugins: [],
};

export default config;
