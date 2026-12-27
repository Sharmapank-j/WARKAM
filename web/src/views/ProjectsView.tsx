import { useState } from "react";
import { useQuery, useMutation } from "@tanstack/react-query";
import { project, warkamApi, type SavedMessage } from "@/lib/api";
import { useWarkamStore, type ChatTurn } from "@/store/useWarkamStore";
import { Button } from "@/components/ui/button";

export function ProjectsView() {
  const [name, setName] = useState("");
  const { turns, resetSession, setTurns, setSelectedTaskId } = useWarkamStore();
  const busy = turns.some(t => t.pending);
  const projects = useQuery({queryKey: ["projects"], queryFn: warkamApi.projects});
  const history = useQuery({queryKey: ["conversations"], queryFn: warkamApi.history, staleTime: 0});
  const open = (id: string) => {
    if (!useWarkamStore.getState().turns.some(t => t.pending)) {
      location.assign("/?project=" + encodeURIComponent(id));
    }
  };
  const create = useMutation({
    mutationFn: warkamApi.createProject,
    onSuccess: result => open(result.name),
  });
  const groups = new Map<string, SavedMessage[]>();
  for (const message of history.data?.messages ?? []) {
    if (!groups.has(message.session)) groups.set(message.session, []);
    groups.get(message.session)!.push(message);
  }
  function resume(messages: SavedMessage[]) {
    if (busy) return;
    const restored = messages.flatMap<ChatTurn>(m => [
      { role: "user", id: m.id + "-q", text: m.objective, createdAt: m.created },
      { role: "assistant", id: m.id, text: m.answer, createdAt: m.created, saved: m },
    ]);
    resetSession();
    setTurns(restored);
    setSelectedTaskId(messages[messages.length - 1].id);
  }
  return (
    <div className="mx-auto max-w-3xl space-y-6 p-5 sm:p-8">
      <h1 className="text-2xl font-semibold">Projects</h1>
      <p className="text-sm text-muted">Each project keeps its own chats, tasks, knowledge and audit history on this device. Anyone with access to this runtime can open a project. Switching clears unsent drafts.</p>
      <div className="flex flex-wrap gap-2">
        {projects.data?.names.map(id =>
          <Button key={id} disabled={busy || project === id} onClick={() => open(id)}>
            {project === id ? "✓ " : ""}{id}
          </Button>)}
      </div>
      <form className="flex flex-wrap gap-2" onSubmit={e => {e.preventDefault(); create.mutate(name);}}>
        <input aria-label="Project name" className="min-w-0 flex-1 rounded-control border border-border bg-surface p-2"
          required pattern="[a-z0-9\-]{1,40}" placeholder="new-project" value={name} onChange={e => setName(e.target.value)} />
        <Button type="submit" disabled={busy || create.isPending}>Create project</Button>
      </form>
      <div role="alert" className="text-sm text-danger">{create.error?.message || projects.error?.message || history.error?.message}</div>
      <section className="space-y-2">
        <h2 className="text-lg font-medium">Saved conversations</h2>
        <p className="text-xs text-muted">Restored from local task records, including any attached text sent in the objective.</p>
        {history.isLoading ? "Loading…" : !groups.size && !history.isError && "No completed messages yet."}
        {Array.from(groups, ([id, messages]) => {
          const ordered = [...messages].sort((a,b) => a.created.localeCompare(b.created));
          return <button key={id} disabled={busy} onClick={() => resume(ordered)}
            className="flex w-full items-center gap-3 rounded-card border border-border bg-surface p-4 text-left hover:border-accent">
            <span className="min-w-0 flex-1 truncate">{ordered[0].objective}</span>
            <span className="text-xs text-muted">{ordered.length} · {new Date(messages[0].created).toLocaleDateString()}</span>
          </button>;
        })}
      </section>
    </div>
  );
}
