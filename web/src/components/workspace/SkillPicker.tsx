import { useQuery } from "@tanstack/react-query";
import { Check, Layers3, Plus, Search, X } from "lucide-react";
import { useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { type Skill, warkamApi } from "@/lib/api";

type Props = {
  value: Skill[] | undefined;
  onChange: (skills: Skill[] | undefined) => void;
  disabled: boolean;
  ready: boolean;
};

const stages = ["Plan", "Analyze", "Create", "Verify"];
const bundles = [
  { label: "Fix a bug", ids: ["code-review", "debug", "test-design"] },
  { label: "Build a feature", ids: ["coding", "code-review", "test-design"] },
  { label: "Design a page", ids: ["ui-design", "coding", "accessibility"] },
  { label: "Research brief", ids: ["literature", "synthesis", "report", "fact-check"] },
  { label: "Study from images", ids: ["ocr", "study-notes", "quiz"] },
];

export function SkillPicker({ value, onChange, disabled, ready }: Props) {
  const searchBox = useRef<HTMLInputElement>(null);
  const [open, setOpen] = useState(false);
  const [search, setSearch] = useState("");
  const catalog = useQuery({
    queryKey: ["skills"],
    queryFn: warkamApi.skills,
    enabled: open,
    staleTime: Infinity,
    retry: false,
  });
  const data = catalog.data;
  const selected = value ?? [];
  const limit = data?.limit ?? 4;
  const status = value === undefined ? "Auto" : value.length || "Off";
  const term = search.trim().toLowerCase();
  const toggle = (skill: Skill) => {
    if (selected.some(s => s.id === skill.id)) {
      const next = selected.filter(s => s.id !== skill.id);
      onChange(next.length ? next : undefined);
    } else if (selected.length < limit) {
      onChange([...selected, skill]);
    }
  };
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <Button type="button" variant={selected.length ? "secondary" : "ghost"} size="sm"
        disabled={disabled} aria-label="Choose skills" aria-haspopup="dialog" aria-expanded={open}
        className="wk-skills h-9 rounded-full px-2 text-xs" onClick={() => { setSearch(""); setOpen(true); }}>
        <Layers3 className="h-4 w-4" /> Skills<span> · {status}</span>
      </Button>
      <DialogContent className="wk-skill-sheet flex max-h-[88dvh] flex-col gap-3 overflow-hidden p-4 sm:p-5">
        <DialogHeader className="mb-0">
          <DialogTitle>Skills for this message</DialogTitle>
          <DialogDescription>
            Let WARKAM choose automatically or select up to {limit} for this reply.
          </DialogDescription>
        </DialogHeader>
        <div role="group" aria-label="Skill selection" className="wk-segments">
          <button type="button" aria-pressed={!value} onClick={() => onChange(undefined)}>Auto</button>
          <button type="button" aria-pressed={selected.length > 0}
            onClick={() => searchBox.current?.focus()}>Choose · {selected.length}/{limit}</button>
          <button type="button" aria-pressed={value?.length === 0} onClick={() => onChange([])}>Off</button>
        </div>
        <div className="wk-selected-skills flex flex-wrap items-center gap-1.5 empty:hidden">
          {selected.map(skill => (
            <Button key={skill.id} size="sm" variant="secondary" className="border-accent/40 bg-accent/10 text-accent" aria-label={`Remove ${skill.name}`}
              onClick={() => toggle(skill)}>{skill.name}<X className="h-3 w-3" /></Button>
          ))}
        </div>
        <label className="flex shrink-0 items-center gap-2 rounded-xl border border-border bg-bg px-3 py-2">
          <Search className="h-4 w-4 shrink-0 text-muted" />
          <input ref={searchBox} type="search" value={search} aria-label="Search skills"
            placeholder={data ? `Search ${data.skills.length} skills` : "Search skills"}
            onChange={e => setSearch(e.target.value)} className="w-full bg-transparent text-base outline-none" />
        </label>
        <div className="wk-skill-list min-h-0 space-y-3 overflow-y-auto overscroll-contain pr-1">
          {catalog.isError ? <Button onClick={() => void catalog.refetch()}>Retry loading skills</Button>
            : !data ? <p role="status">Loading skills…</p> : <>
              {!term && <div className="flex flex-wrap gap-1.5">
                {bundles.map(bundle => {
                  const items = bundle.ids.flatMap(id => data.skills.filter(s => s.id === id));
                  return items.length === bundle.ids.length && items.length <= limit &&
                    <Button key={bundle.label} size="sm" className="rounded-full"
                      aria-pressed={items.length === selected.length && items.every(i => selected.some(s => s.id === i.id))}
                      onClick={() => onChange(items)}>{bundle.label}</Button>;
                })}
              </div>}
              {stages.map(stage => {
                const items = data.skills.filter(s => s.stage === stage &&
                  [s.name, s.id, s.stage].some(t => t.toLowerCase().includes(term)));
                return items.length > 0 && <section key={stage}>
                  <h3 className="mb-1 text-xs font-semibold text-muted">{stage}</h3>
                  <div className="grid gap-1 sm:grid-cols-2">
                    {items.map(skill => {
                      const active = selected.some(s => s.id === skill.id);
                      return <Button key={skill.id} variant={active ? "secondary" : "ghost"}
                        className="h-11 justify-between px-2 text-xs sm:h-10" aria-pressed={active}
                        disabled={!active && selected.length >= limit} onClick={() => toggle(skill)}>
                        {skill.name}{active ? <Check className="h-4 w-4 text-accent" /> : <Plus className="h-3 w-3" />}
                      </Button>;
                    })}
                  </div>
                </section>;
              })}
              {!data.skills.some(s => [s.name,s.id,s.stage].some(t => t.toLowerCase().includes(term))) &&
                <p className="text-sm text-muted">No matching skills. Try another term.</p>}
            </>}
        </div>
        <div className="flex items-center gap-3 border-t border-border pt-3">
          <p className="flex-1 text-xs text-muted" role="status">
            {!ready ? "Select a language model in Models to use skills." :
              "Observer shows which skills fit the available context."}
          </p>
          <Button variant="default" onClick={() => setOpen(false)}>Done</Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
