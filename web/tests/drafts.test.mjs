import assert from "node:assert/strict";
import test from "node:test";

const saved = new Map();
globalThis.location = { search: "" };
globalThis.window = {
  localStorage: {
    getItem: key => saved.get(key) ?? null,
    setItem: (key, value) => saved.set(key, value),
    removeItem: key => saved.delete(key),
  },
};
const { useWarkamStore } = await import("../src/store/useWarkamStore.ts");
const state = useWarkamStore.getState;

function prepareDraft() {
  state().draft.setState({ text: "Unsent example" });
  state().addAttachment({ id: "attachment", name: "sample.txt", textContent: "Unsent attachment" });
}

function expectEmpty() {
  assert.equal(state().draft.getState().text, "");
  assert.equal(state().attachments.length, 0);
}

test("switching workspace screens retains a draft without writing it to local storage", () => {
  state().resetSession();
  prepareDraft();
  for (const view of ["models", "chat", "settings", "chat"]) {
    state().setActiveView(view);
    assert.equal(state().draft.getState().text, "Unsent example");
    assert.equal(state().attachments.length, 1);
  }
  assert.ok(saved.size);
  assert.ok(![...saved.values()].some(value => value.includes("Unsent")));
});

test("changing or deleting a chat clears its draft and attachments", () => {
  state().resetSession();
  expectEmpty();
  state().addTurn({ id: "turn", role: "user", text: "Example", createdAt: new Date().toISOString() });
  const session = state().activeSessionId;
  prepareDraft();
  state().startNewChatInProject("studio");
  expectEmpty();
  prepareDraft();
  state().loadSession(session);
  expectEmpty();
  prepareDraft();
  state().deleteSavedSession(session);
  expectEmpty();
});

test("deleting an unrelated project leaves this draft alone", () => {
  const id = state().createProject({ name: "Current" });
  state().startNewChatInProject(id);
  prepareDraft();
  const oldDraft = state().draft;
  const other = state().createProject({ name: "Other" });
  state().deleteProject(other, true);
  assert.equal(state().draft, oldDraft);
  assert.equal(state().attachments.length, 1);
  state().deleteProject(id, true);
  oldDraft.setState({ text: "Late dictation" });
  expectEmpty();
});

test("clearing history does not revive an old turn on the next send", () => {
  state().resetSession();
  state().addTurn({ id: "turn", role: "user", text: "Example", createdAt: new Date().toISOString() });
  prepareDraft();
  state().clearSavedSessions();
  expectEmpty();
  assert.equal(state().activeSessionId, null);
  assert.equal(state().turns.length, 0);
});
