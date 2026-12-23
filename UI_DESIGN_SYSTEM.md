# WARKAM UI Design System (`UI_DESIGN_SYSTEM.md`)

**Product identity:** `warkam` (`V1`, currently `v0.1.0`)  
**Philosophy:** *Simple outside. Intelligent inside.* Progressive disclosure keeps the default home screen calm while placing all observer, multi-agent, resource, and governance controls within one click or `Ctrl+K`.

---

## 1. Color Tokens (`web/src/styles/tokens.css`)

| Token | Dark (Obsidian, Default) | AMOLED | Light | Usage |
| --- | --- | --- | --- | --- |
| `--wk-bg` | `#101114` (Obsidian) | `#000000` | `#F4F5F7` (Light surface) | Primary app canvas |
| `--wk-surface` | `#1B1D22` (Graphite) | `#0B0C0F` | `#FFFFFF` | Cards, sidebar, header, composer |
| `--wk-elevated` | `#23262d` | `#14161B` | `#ECEEF2` | Active nav, hover states |
| `--wk-border` | `#303238` (Slate) | `#262930` | `#D6DAE2` | 1px hairlines, subtle separation |
| `--wk-accent` | `#A5BAFF` (Periwinkle) | `#A5BAFF` | `#3B5BBD` | Active focus, primary buttons, interactive highlights |
| `--wk-verified` | `#73CBA0` | `#73CBA0` | `#1F7A53` | Verified completion, healthy chain, local ready |
| `--wk-warn` | `#E6B566` | `#E6B566` | `#9A640E` | Experimental, probe-only, interface-only, offline |
| `--wk-danger` | `#E07A7A` | `#E07A7A` | `#A63434` | Failed, blocked, denied, Emergency Stop |

### Customizable Accent Presets
`periwinkle` (`#A5BAFF`), `mint` (`#73CBA0`), `ice` (`#82CFFF`), `amber` (`#E6B566`), `rose` (`#E7A1B3`) — adjusted for accessible foreground contrast in Light mode.

---

## 2. Typography & Iconography

- **Primary Sans:** `Inter` (bundled offline via `@fontsource/inter` — zero external font CDN calls), with `System` fallback option.
- **Monospace:** `JetBrains Mono` (bundled offline via `@fontsource/jetbrains-mono`) for hashes, IDs, code editors, console logs, and numerical telemetry.
- **Scale:** User-configurable `sm` (`13px`), `md` (`14px`), `lg` (`15px`).
- **Icons:** `lucide-react` uniform stroke set.
- **Visual restraint:** Zero excessive gradients, zero glassmorphism, zero decorative AI imagery, minimal crisp transitions.

---

## 3. Density & Adaptive Layouts

- **Density:** `compact` (`30px` rows), `comfortable` (`36px` rows), `spacious` (`42px` rows).
- **Three interchangeable workspace layouts:**
  1. **Conversational (`conversational`):** Default minimalist home view (stream + starter cards + universal composer + optional slide-over Observer drawer).
  2. **Professional (`professional`):** Resizable split chat alongside Monaco Code editor, Markdown document editor, and `xterm.js` read-only event console.
  3. **Control (`advanced`):** Split chat alongside live Resource Telemetry meters and active Observer evaluation panel.
- **Auto-workspace selection:** Optional keyword-based recommendation toggle in Settings, always overridable manually from the top bar.

---

## 4. Accessibility & UX States

- High-contrast `:focus-visible` outlines using `--wk-accent`.
- Keyboard shortcuts: `Ctrl/Cmd+K` (Command Palette), `Alt+1..8` (core views), `Enter`/`Shift+Enter` (send/newline).
- Explicit UI states across views: **Loading**, **Empty**, **Error** (with Retry), **Offline** (banner + disabled send), and **Permission / Safety Denied** (`403` / `423`).
- Mobile-first collapsible slide-over navigation drawer below `md` (`768px`).
- Honest data labels: `Live Backend`, `Local Only`, `Experimental`, `Interface-Only`, `Unavailable`, `Preview / Synthetic`.
