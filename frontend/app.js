/* WARKAM Frontend Client — Consumes Rust Axum Backend REST API (/api/*) */
(function () {
  "use strict";

  const out = document.getElementById("output");
  const st = document.getElementById("runStatus");
  const apiStatus = document.getElementById("apiStatus");
  const themeBtn = document.getElementById("themeBtn");
  const runBtn = document.getElementById("runBtn");
  const refreshBtn = document.getElementById("refreshBtn");

  function toggleTheme() {
    const root = document.documentElement;
    const prefersDark =
      window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches;
    const current = root.dataset.theme || (prefersDark ? "dark" : "light");
    root.dataset.theme = current === "dark" ? "light" : "dark";
  }

  async function apiGet(path) {
    const res = await fetch(path);
    if (!res.ok) {
      throw new Error(`HTTP ${res.status} on ${path}`);
    }
    return res.json();
  }

  async function loadPanel(url) {
    out.textContent = "Loading " + url + " ...";
    try {
      const data = await apiGet(url);
      out.textContent = JSON.stringify(data, null, 2);
    } catch (err) {
      out.textContent = "Backend request failed: " + err.message;
    }
  }

  async function refresh() {
    try {
      const s = await apiGet("/api/status");
      apiStatus.textContent = "connected";
      apiStatus.className = "pill ok";
      document.getElementById("summary").innerHTML = `
        <div class="stat"><span>Backend Engine</span><strong>${s.backend || "rust-axum"}</strong></div>
        <div class="stat"><span>Version</span><strong>${s.version} (${s.generation})</strong></div>
        <div class="stat"><span>Audit Chain</span><span class="pill ok">${s.audit_chain_entries} verified</span></div>
        <div class="stat"><span>Capabilities</span><strong>${s.capabilities_count}</strong></div>
        <div class="stat"><span>Memories</span><strong>${s.memory_count}</strong></div>
        <div class="stat"><span>Experiences</span><strong>${s.experience_count}</strong></div>
      `;
      const provs = (s.providers || [])
        .map(
          (p) =>
            `<div class="stat"><span>${p.display_name}</span><span class="pill ${
              p.available ? "ok" : "warn"
            }">${p.available ? "ready" : p.status}</span></div>`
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
            `<div class="stat"><span>${label}</span><span class="pill warn">${note}</span></div>`
        )
        .join("");
    } catch (err) {
      apiStatus.textContent = "offline";
      apiStatus.className = "pill err";
      out.textContent = "Unable to reach WARKAM backend: " + err.message;
    }
  }

  async function executeObjective() {
    st.textContent = "running";
    st.className = "pill warn";
    const objective = document.getElementById("objective").value;
    const mode = document.getElementById("mode").value;
    try {
      const res = await fetch("/api/tasks", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ objective, mode }),
      });
      const data = await res.json();
      out.textContent = JSON.stringify(data, null, 2);
      const ok = data.proof && data.proof.status === "verified_complete";
      st.textContent = data.proof ? data.proof.status : "error";
      st.className = ok ? "pill ok" : "pill err";
      refresh();
    } catch (err) {
      st.textContent = "error";
      st.className = "pill err";
      out.textContent = "Backend request failed: " + err.message;
    }
  }

  themeBtn.addEventListener("click", toggleTheme);
  runBtn.addEventListener("click", executeObjective);
  refreshBtn.addEventListener("click", refresh);
  document.querySelectorAll("[data-panel]").forEach((btn) => {
    btn.addEventListener("click", () => loadPanel(btn.getAttribute("data-panel")));
  });

  refresh();
})();
