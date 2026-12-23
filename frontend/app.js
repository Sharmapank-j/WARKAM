/* WARKAM Frontend Client — Consumes Rust Axum Backend REST API (/api/*) */
(function () {
  "use strict";

  const out = document.getElementById("output");
  const st = document.getElementById("runStatus");
  const apiStatus = document.getElementById("apiStatus");
  const estopBtn = document.getElementById("estopBtn");
  const themeBtn = document.getElementById("themeBtn");
  const runBtn = document.getElementById("runBtn");
  const demoBtn = document.getElementById("demoBtn");
  const refreshBtn = document.getElementById("refreshBtn");
  const knwSearchBtn = document.getElementById("knwSearchBtn");
  const addMemBtn = document.getElementById("addMemBtn");
  const loadStateBtn = document.getElementById("loadStateBtn");

  let estopActive = false;

  function esc(str) {
    return String(str)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function toggleTheme() {
    const root = document.documentElement;
    const prefersDark =
      window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches;
    const current = root.dataset.theme || (prefersDark ? "dark" : "light");
    root.dataset.theme = current === "dark" ? "light" : "dark";
  }

  async function apiFetch(path, options) {
    const res = await fetch(path, options);
    const data = await res.json().catch(() => ({}));
    if (!res.ok) {
      throw new Error(data.error || `HTTP ${res.status} on ${path}`);
    }
    return data;
  }

  async function loadPanel(url) {
    out.textContent = "Loading " + url + " ...";
    try {
      const data = await apiFetch(url);
      out.textContent = JSON.stringify(data, null, 2);
    } catch (err) {
      out.textContent = "Backend request failed: " + err.message;
    }
  }

  function updateEstopUi(active) {
    estopActive = Boolean(active);
    estopBtn.textContent = estopActive ? "Emergency Stop: ACTIVE" : "Emergency Stop: OFF";
    estopBtn.className = estopActive ? "primary" : "danger";
  }

  async function refresh() {
    try {
      const s = await apiFetch("/api/status");
      apiStatus.textContent = "connected";
      apiStatus.className = "pill ok";
      updateEstopUi(s.emergency_stop_active);

      document.getElementById("summary").innerHTML = `
        <div class="stat"><span>Backend Engine</span><strong>${esc(s.backend || "rust-axum")}</strong></div>
        <div class="stat"><span>Version</span><strong>${esc(s.version)} (${esc(s.generation)})</strong></div>
        <div class="stat"><span>Audit Chain</span><span class="pill ok">${esc(s.audit_chain_entries)} verified</span></div>
        <div class="stat"><span>Tasks</span><strong>${esc(s.tasks_count ?? 0)}</strong></div>
        <div class="stat"><span>Capabilities</span><strong>${esc(s.capabilities_count)}</strong></div>
        <div class="stat"><span>Knowledge Nodes</span><strong>${esc(s.knowledge_nodes ?? 0)}</strong></div>
        <div class="stat"><span>Memories</span><strong>${esc(s.memory_count)}</strong></div>
        <div class="stat"><span>Experiences / Skills</span><strong>${esc(s.experience_count)} / ${esc(s.skills_count ?? 0)}</strong></div>
      `;

      const provs = (s.providers || [])
        .map(
          (p) =>
            `<div class="stat"><span>${esc(p.display_name)}</span><span class="pill ${
              p.available ? "ok" : "warn"
            }">${p.available ? "ready" : esc(p.status)}</span></div>`
        )
        .join("");
      document.getElementById("providers").innerHTML = provs;

      const gaps = [];
      if (s.pocketnpu_audit && !s.pocketnpu_audit.public_repo_verified) {
        gaps.push(["PocketNPU", "interface-only (awaiting repo path)"]);
      }
      const ollama = (s.providers || []).find((p) => p.id === "ollama-local");
      if (ollama && !ollama.available) {
        gaps.push(["Ollama Local Model", "no model pulled yet"]);
      }
      gaps.push(["UltraLink Mesh", "interface-only (awaiting spec)"]);
      document.getElementById("blockers").innerHTML = gaps
        .map(
          ([label, note]) =>
            `<div class="stat"><span>${esc(label)}</span><span class="pill warn">${esc(note)}</span></div>`
        )
        .join("");

      await loadTasksAndMemory();
    } catch (err) {
      apiStatus.textContent = "offline";
      apiStatus.className = "pill err";
      out.textContent = "Unable to reach WARKAM backend: " + err.message;
    }
  }

  async function loadTasksAndMemory() {
    try {
      const [tasksRes, memRes] = await Promise.all([
        apiFetch("/api/tasks"),
        apiFetch("/api/memory"),
      ]);
      const tasksBox = document.getElementById("tasksBox");
      const tasks = (tasksRes.tasks || []).slice(0, 6);
      tasksBox.innerHTML = tasks.length
        ? tasks
            .map(
              (t) => `<div class="list-item">
                <div class="meta"><strong>${esc(t.state)}</strong> · ${esc(t.objective.slice(0, 70))}</div>
                <div class="actions">
                  <button type="button" data-task-view="${esc(t.id)}">Inspect</button>
                  <button type="button" data-task-rollback="${esc(t.id)}">Rollback</button>
                </div>
              </div>`
            )
            .join("")
        : '<div class="list-item"><span class="meta">No tasks recorded yet.</span></div>';

      const memBox = document.getElementById("memoryBox");
      const entries = (memRes.entries || []).slice(-6).reverse();
      memBox.innerHTML = entries.length
        ? entries
            .map(
              (m) => `<div class="list-item">
                <div class="meta"><strong>${esc(m.title)}</strong> · ${esc(m.content.slice(0, 70))}</div>
                <div class="actions">
                  <button type="button" data-mem-del="${esc(m.id)}">Delete</button>
                </div>
              </div>`
            )
            .join("")
        : '<div class="list-item"><span class="meta">No memories stored yet.</span></div>';
    } catch (_) {
      // Ignore transient refresh failure; main status banner handles offline notice.
    }
  }

  async function executeObjective() {
    st.textContent = "running";
    st.className = "pill warn";
    const objective = document.getElementById("objective").value;
    const mode = document.getElementById("mode").value;
    try {
      const data = await apiFetch("/api/tasks", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ objective, mode }),
      });
      out.textContent = JSON.stringify(data, null, 2);
      const ok = data.proof && data.proof.status === "verified_complete";
      st.textContent = data.proof ? data.proof.status : "error";
      st.className = ok ? "pill ok" : "pill warn";
      refresh();
    } catch (err) {
      st.textContent = "error";
      st.className = "pill err";
      out.textContent = "Backend request failed: " + err.message;
    }
  }

  async function runMilestoneDemo() {
    st.textContent = "verifying 7 scenarios";
    st.className = "pill warn";
    try {
      const data = await apiFetch("/api/demo", { method: "POST" });
      out.textContent = JSON.stringify(data, null, 2);
      st.textContent = `${data.passed}/${data.total} passed`;
      st.className = data.passed === data.total ? "pill ok" : "pill err";
      refresh();
    } catch (err) {
      st.textContent = "error";
      st.className = "pill err";
      out.textContent = "Demo run failed: " + err.message;
    }
  }

  themeBtn.addEventListener("click", toggleTheme);
  runBtn.addEventListener("click", executeObjective);
  demoBtn.addEventListener("click", runMilestoneDemo);
  refreshBtn.addEventListener("click", refresh);
  loadStateBtn.addEventListener("click", loadTasksAndMemory);

  estopBtn.addEventListener("click", async () => {
    try {
      const res = await apiFetch("/api/security/emergency-stop", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ active: !estopActive }),
      });
      updateEstopUi(res.active);
      out.textContent = JSON.stringify(res, null, 2);
    } catch (err) {
      out.textContent = "Emergency stop toggle failed: " + err.message;
    }
  });

  knwSearchBtn.addEventListener("click", async () => {
    const q = document.getElementById("knwQuery").value.trim();
    await loadPanel("/api/knowledge" + (q ? `?q=${encodeURIComponent(q)}` : ""));
  });

  addMemBtn.addEventListener("click", async () => {
    const title = document.getElementById("memTitle").value.trim();
    const content = document.getElementById("memContent").value.trim();
    try {
      const created = await apiFetch("/api/memory", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ title, content }),
      });
      document.getElementById("memTitle").value = "";
      document.getElementById("memContent").value = "";
      out.textContent = JSON.stringify(created, null, 2);
      refresh();
    } catch (err) {
      out.textContent = "Add memory failed: " + err.message;
    }
  });

  document.addEventListener("click", async (ev) => {
    const btn = ev.target.closest("button");
    if (!btn) return;
    if (btn.hasAttribute("data-panel")) {
      await loadPanel(btn.getAttribute("data-panel"));
    } else if (btn.hasAttribute("data-task-view")) {
      await loadPanel(`/api/tasks/${encodeURIComponent(btn.getAttribute("data-task-view"))}`);
    } else if (btn.hasAttribute("data-task-rollback")) {
      const id = btn.getAttribute("data-task-rollback");
      try {
        const res = await apiFetch(`/api/tasks/${encodeURIComponent(id)}/rollback`, { method: "POST" });
        out.textContent = JSON.stringify(res, null, 2);
        refresh();
      } catch (err) {
        out.textContent = "Rollback failed: " + err.message;
      }
    } else if (btn.hasAttribute("data-mem-del")) {
      const id = btn.getAttribute("data-mem-del");
      try {
        const res = await apiFetch(`/api/memory/${encodeURIComponent(id)}`, { method: "DELETE" });
        out.textContent = JSON.stringify(res, null, 2);
        refresh();
      } catch (err) {
        out.textContent = "Delete memory failed: " + err.message;
      }
    }
  });

  refresh();
})();
