import {
  Activity,
  Bot,
  Boxes,
  Clock,
  Cpu,
  Eye,
  FlaskConical,
  FolderKanban,
  GitBranch,
  Globe,
  History,
  Layers,
  ListChecks,
  MessageSquare,
  MonitorSmartphone,
  PenTool,
  Settings,
  ShieldCheck,
  TerminalSquare,
  type LucideIcon,
} from "lucide-react";
import type { NavId } from "@/types/contracts";

export interface NavItem {
  id: NavId;
  label: string;
  group: "core" | "intelligence" | "create" | "system";
  icon: LucideIcon;
  description: string;
  shortcut?: string;
}

export const NAV_ITEMS: NavItem[] = [
  { id: "chat", label: "Chat", group: "core", icon: MessageSquare, description: "Universal conversational workspace", shortcut: "1" },
  { id: "projects", label: "Projects", group: "core", icon: FolderKanban, description: "Your projects & grouped conversations", shortcut: "2" },
  { id: "history", label: "History", group: "core", icon: History, description: "Search & organize all chat conversations", shortcut: "3" },
  { id: "tasks", label: "Tasks", group: "core", icon: ListChecks, description: "Durable execution queue & checkpoints", shortcut: "4" },
  { id: "observer", label: "Observer", group: "intelligence", icon: Eye, description: "Grading dimensions, gates & proofs", shortcut: "5" },
  { id: "agents", label: "Agents", group: "intelligence", icon: Bot, description: "Dynamic roles & execution graph", shortcut: "6" },
  { id: "knowledge", label: "Knowledge", group: "intelligence", icon: Layers, description: "Memory, graphs, provenance & RRF search", shortcut: "7" },
  { id: "research", label: "Research", group: "intelligence", icon: FlaskConical, description: "Hypotheses & scientific workflow", shortcut: "8" },
  { id: "studio", label: "Studio", group: "create", icon: PenTool, description: "Artifacts: code, docs, sheets, slides" },
  { id: "developer", label: "Developer", group: "create", icon: TerminalSquare, description: "Console events, API & architecture map" },
  { id: "browser", label: "Browser", group: "create", icon: Globe, description: "Sandboxed preview frame" },
  { id: "devices", label: "Devices", group: "system", icon: MonitorSmartphone, description: "Host OS, ADB Android & UltraLink stub" },
  { id: "resources", label: "Resources", group: "system", icon: Activity, description: "Live CPU, GPU, RAM, disk & elastic plan" },
  { id: "models", label: "Models", group: "system", icon: Cpu, description: "Inference engines & routing policy" },
  { id: "capabilities", label: "Capabilities", group: "system", icon: Boxes, description: "Typed manifests & MCP tools" },
  { id: "automation", label: "Automation", group: "system", icon: Clock, description: "Persistent objectives & schedules" },
  { id: "evolution", label: "Evolution", group: "system", icon: GitBranch, description: "Experiences, skills & guarded proposals" },
  { id: "security", label: "Security", group: "system", icon: ShieldCheck, description: "Permissions, E-Stop & audit ledger" },
  { id: "settings", label: "Settings", group: "system", icon: Settings, description: "Themes, tokens, layout & nav prefs" },
];

export const NAV_GROUPS: Array<{ id: NavItem["group"]; label: string }> = [
  { id: "core", label: "Workspace" },
  { id: "intelligence", label: "Intelligence" },
  { id: "create", label: "Create" },
  { id: "system", label: "System" },
];

export function navItemById(id: NavId): NavItem {
  return NAV_ITEMS.find((i) => i.id === id) ?? NAV_ITEMS[0];
}
