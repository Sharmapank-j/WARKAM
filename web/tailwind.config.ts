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
        bg: "rgb(var(--wk-bg-rgb) / <alpha-value>)",
        surface: "rgb(var(--wk-surface-rgb) / <alpha-value>)",
        elevated: "rgb(var(--wk-elevated-rgb) / <alpha-value>)",
        border: "rgb(var(--wk-border-rgb) / <alpha-value>)",
        text: "rgb(var(--wk-text-rgb) / <alpha-value>)",
        muted: "rgb(var(--wk-muted-rgb) / <alpha-value>)",
        accent: "rgb(var(--wk-accent-rgb) / <alpha-value>)",
        "accent-ink": "rgb(var(--wk-accent-ink-rgb) / <alpha-value>)",
        verified: "rgb(var(--wk-verified-rgb) / <alpha-value>)",
        warn: "rgb(var(--wk-warn-rgb) / <alpha-value>)",
        danger: "rgb(var(--wk-danger-rgb) / <alpha-value>)",
      },
      borderRadius: {
        card: "var(--wk-radius-card)",
        control: "var(--wk-radius-control)",
      },
    },
  },
  plugins: [],
};

export default config;
