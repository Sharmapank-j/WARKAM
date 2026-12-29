/* WARKAM Interactive Conversational Workspace & Diagnostics Client */
(function () {
  "use strict";

  const chatFeed = document.getElementById("chatFeed");
  const welcomeHero = document.getElementById("welcomeHero");
  const objInput = document.getElementById("objective");
  const runBtn = document.getElementById("runBtn");
  const st = document.getElementById("runStatus");
  const apiStatus = document.getElementById("apiStatus");
  const estopHeaderBadge = document.getElementById("estopHeaderBadge");
  const modeSelect = document.getElementById("mode");
  const themeBtn = document.getElementById("themeBtn");
  const sessionsRail = document.getElementById("sessionsRail");
  const toggleSessionsBtn = document.getElementById("toggleSessionsBtn");
  const newSessionBtn = document.getElementById("newSessionBtn");
  const sessionTaskList = document.getElementById("sessionTaskList");
  const railEngineHint = document.getElementById("railEngineHint");
  const observerDrawer = document.getElementById("observerDrawer");
  const drawerBody = document.getElementById("drawerBody");
  const closeDrawerBtn = document.getElementById("closeDrawerBtn");
  const fileAttachInput = document.getElementById("fileAttachInput");
  const attachmentPreview = document.getElementById("attachmentPreview");
  const voiceBtn = document.getElementById("voiceBtn");
  const openSettingsQuickBtn = document.getElementById("openSettingsQuickBtn");

  // Settings & Knowledge View elements
  const estopBtn = document.getElementById("estopBtn");
  const demoBtn = document.getElementById("demoBtn");
  const refreshBtn = document.getElementById("refreshBtn");
  const loadStateBtn = document.getElementById("loadStateBtn");
  const demoResultBanner = document.getElementById("demoResultBanner");
  const inspectorView = document.getElementById("inspectorView");
  const inspectorRaw = document.getElementById("inspectorRaw");
  const knwInput = document.getElementById("knwQuery");
  const knwSearchBtn = document.getElementById("knwSearchBtn");
  const knowledgeView = document.getElementById("knowledgeView");
  const addMemBtn = document.getElementById("addMemBtn");

  let estopActive = false;
  let cachedMemories = [];
  let cachedOutcomes = new Map();
  let activeTurns = [];
  let pendingAttachment = null;
  let inspectorLoadedOnce = false;
  async function followAnswer(id, turn) {
    const project = new URLSearchParams(location.search).get("project") || "default";
    const path = "/api/tasks/" + encodeURIComponent(id);
    const response = await fetch(path + "/stream?preview=true&project=" + encodeURIComponent(project), {
      headers: {"X-Warkam-Project":project, Accept:"text/event-stream"}, cache:"no-store"
    });
    if (!response.ok || !response.body) throw new Error("Live updates unavailable. Check Tasks.");
    const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
    let stash = "";
    try {
      for (;;) {
        const {value, done} = await reader.read();
        if (done) throw new Error("Connection interrupted. Check Tasks.");
        const frames = (stash + value).replace(/\r\n/g,"\n").split("\n\n");
        stash = frames.pop();
        for (const frame of frames) {
          const row = frame.split("\n").find(line => line.startsWith("data:"));
          if (!row) continue;
          const data = JSON.parse(row.slice(5));
          if (data.task_id !== id) continue;
          if (/^event: *end$/m.test(frame)) {
            const task = await apiFetch(path);
            if (!task.verified_result) throw new Error(task.current_state === "cancelled" ? "Task stopped." : "Task interrupted. Check Observer.");
            return {task, proof:task.verified_result, output_text:task.output_summary,
              inference_provider:task.inference_config.selected_provider, inference_model:task.inference_config.selected_model};
          }
          if (/^event: *preview$/m.test(frame) && typeof data.delta === "string") {
            turn.draft = (turn.draft || "") + data.delta;
            if (activeTurns.includes(turn)) renderChatFeed();
          }
        }
      }
    } finally { await reader.cancel().catch(() => {}); }
  }

  function esc(str) {
    return String(str ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function formatDimName(dim) {
    return String(dim || "")
      .replace(/_/g, " ")
      .replace(/\b\w/g, (c) => c.toUpperCase());
  }

  function renderSafeProse(raw) {
    const escaped = esc(raw || "(no output)");
    // Safe fenced code blocks & inline code + bold formatting on already-escaped HTML
    let html = escaped.replace(/```([\s\S]*?)```/g, (_, code) => `<pre><code>${code.trim()}</code></pre>`);
    html = html.replace(/`([^`\n]+)`/g, "<code>$1</code>");
    html = html.replace(/\*\*([^*\n]+)\*\*/g, "<strong>$1</strong>");
    return html
      .split(/\n{2,}/)
      .map((para) => (para.startsWith("<pre>") ? para : `<p>${para.replace(/\n/g, "<br />")}</p>`))
      .join("");
  }

  function initTheme() {
    const saved = localStorage.getItem("warkam_theme");
    if (saved === "light" || saved === "dark") {
      document.documentElement.dataset.theme = saved;
    }
  }

  function toggleTheme() {
    const root = document.documentElement;
    const prefersDark =
      window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches;
    const current = root.dataset.theme || (prefersDark ? "dark" : "light");
    const next = current === "dark" ? "light" : "dark";
    root.dataset.theme = next;
    localStorage.setItem("warkam_theme", next);
  }

  function switchView(viewName) {
    document.querySelectorAll(".nav-pill[data-view]").forEach((btn) => {
      const match = btn.getAttribute("data-view") === viewName;
      btn.classList.toggle("active", match);
      btn.setAttribute("aria-selected", match ? "true" : "false");
    });
    document.querySelectorAll(".app-view").forEach((view) => {
      const match = view.id === `view-${viewName}`;
      view.classList.toggle("active", match);
      view.hidden = !match;
    });
    if (viewName === "knowledge") {
      runHybridSearch();
      loadTasksAndMemory();
    } else if (viewName === "settings") {
      refresh();
      if (!inspectorLoadedOnce) {
        loadPanel("/api/status");
        inspectorLoadedOnce = true;
      }
    }
  }

  async function apiFetch(path, options) {
    const headers = new Headers(options?.headers);
    headers.set("X-Warkam-Project", new URLSearchParams(location.search).get("project") || "default");
    const res = await fetch(path, {...options, headers});
    const data = await res.json().catch(() => ({}));
    if (!res.ok) {
      throw new Error(data.error || `HTTP ${res.status} on ${path}`);
    }
    return data;
  }

  const chooser = document.getElementById("ggufFile");
  const library = document.getElementById("ggufModel");
  const engine = document.getElementById("ggufEngine");
  const modelStatus = document.getElementById("ggufMsg");
  let fileProvider;
  const loadFiles = async (name) => {
    const info = await apiFetch("/api/models/gguf");
    library.replaceChildren(...info.models.map(m => new Option(m,m)));
    if (name) library.value = name;
    if (!info.engines.find(e => e.id === engine.value)?.ready) {
      engine.value = info.engines.find(e => e.ready)?.id || "llama-cpp";
    }
  };
  const modelError = e => {modelStatus.textContent = e.message;};
  document.querySelector(".model-tools").ontoggle = e => {
    if (e.target.open) loadFiles().catch(modelError);
  };
  chooser.onchange = async () => {
    const file = chooser.files[0];
    if (!file) return;
    chooser.value = "";
    modelStatus.textContent = "Copying to this project…";
    try {
      await apiFetch("/api/resources/models?name=" + encodeURIComponent(file.name), {
        method:"POST",headers:{"Content-Type":"application/octet-stream"},body:file,
      });
      await loadFiles(file.name);
      modelStatus.textContent = "Imported. Choose a configured engine and test the file.";
    } catch(e) {modelError(e);}
  };
  document.getElementById("ggufSave").onclick = () => {
    if (!library.value) return;
    const link = document.createElement("a");
    link.href = "/api/models/download/" + encodeURIComponent(library.value) + "?project=" + encodeURIComponent(new URLSearchParams(location.search).get("project") || "default");
    link.download = library.value;
    link.click();
  };
  for (const action of ["Test","Unload","Delete"]) {
    document.getElementById("gguf" + action).onclick = async () => {
      const name = library.value, id = engine.value;
      const test = action === "Test", unload = action === "Unload";
      if (action === "Delete" && !confirm("Delete this project copy of " + name + "?")) return;
      modelStatus.textContent = "Working…";
      try {
        await apiFetch(test ? "/api/models/gguf" : "/api/resources/" + (unload ? "active" : "models"), {
          method:test ? "POST" : "DELETE",headers:{"Content-Type":"application/json"},
          body:JSON.stringify({name:unload ? id : name,engine:id}),
        });
        if (test) fileProvider = id;
        if (unload && id === fileProvider) fileProvider = undefined;
        modelStatus.textContent = test ? name + " ready" : unload ? "Unloaded" : "Copy removed";
        await loadFiles(test ? name : undefined);
      } catch(e) {modelError(e);}
    };
  }

  function statusClass(status) {
    const s = String(status || "").toLowerCase();
    if (s === "verified_complete" || s === "tested" || s === "validated" || s === "ok") {
      return "ok";
    }
    if (s === "failed" || s === "blocked" || s === "err") {
      return "err";
    }
    return "warn";
  }

  function pct(val) {
    const n = Number(val);
    if (!Number.isFinite(n)) return 0;
    return Math.max(0, Math.min(100, Math.round(n * 100)));
  }

  function buildObserverHtml(data) {
    const proof = data.proof || data.verified_result || {};
    const task = data.task || data;
    const meta = data.meta_assessment || {};
    const reports = task.grading_reports || [];
    const latestReport = reports.length ? reports[reports.length - 1] : {};
    const scores = latestReport.scores || [];
    const disciplines = (task.relevant_disciplines || []).map(
      (d) => `<span class="pill">${esc(d)}</span>`
    );
    const agents = task.agents || [];
    const criteriaText =
      proof.criteria_total != null
        ? `${proof.criteria_verified ?? 0}/${proof.criteria_total} criteria`
        : "unverified";

    return `
      <div class="proof-banner">
        <div class="proof-meta">
          <span class="pill ${statusClass(proof.status)}">${esc(proof.status || task.current_state || "unknown")}</span>
          <span class="pill">Risk: ${esc(task.risk_classification || "low")}</span>
          <span class="pill ${meta.grade_justified === false ? "warn" : "ok"}">Score: ${pct(latestReport.aggregate_score)}%</span>
        </div>
        <span class="stat-sub">${esc(criteriaText)}</span>
      </div>
      ${disciplines.length ? `<div class="badge-grid">${disciplines.join("")}</div>` : ""}
      ${
        scores.length
          ? `<div class="metrics-grid">
        ${scores
          .map(
            (item) => `
          <div class="metric-item">
            <div class="metric-top"><span>${esc(formatDimName(item.dimension))}</span><strong>${pct(item.score)}%</strong></div>
            <div class="meter"><div class="meter-fill" style="width:${pct(item.score)}%"></div></div>
          </div>`
          )
          .join("")}
      </div>`
          : ""
      }
      <div class="metrics-grid">
        <div class="metric-item">
          <div class="metric-top"><span>Dynamic Agents</span><strong>${agents.length}</strong></div>
          <div class="stat-sub">${agents.map((a) => esc(a.role_name || a.id)).join(", ") || "Minimal deterministic"}</div>
        </div>
        <div class="metric-item">
          <div class="metric-top"><span>Gates (Safety / Verify)</span><strong>${proof.safety_gate_passed ? "PASS" : "BLOCK"} / ${proof.verification_gate_passed ? "PASS" : "HOLD"}</strong></div>
          <div class="stat-sub">${esc(String(proof.attestation_sha256 || "").slice(0, 14))}</div>
        </div>
      </div>
      <div class="metrics-grid">
        <div class="metric-item">
          <div class="metric-top"><span>Team Tier / Squads</span><strong>${esc(task.team_tier || "small_group")} (${(task.squads || []).length})</strong></div>
          <div class="stat-sub">Directives: ${(task.directive_history || []).length} · Tokens: ${task.total_tokens_spent ?? 0}</div>
        </div>
      </div>
      <details class="raw-json-wrap">
        <summary>Raw JSON Payload</summary>
        <pre>${esc(JSON.stringify(data, null, 2))}</pre>
      </details>
    `;
  }

  function openObserverDrawer(turnKey) {
    const data = cachedOutcomes.get(turnKey);
    if (!data) return;
    drawerBody.innerHTML = buildObserverHtml(data);
    observerDrawer.hidden = false;
  }

  function renderChatFeed() {
    if (!activeTurns.length) {
      chatFeed.innerHTML = "";
      chatFeed.appendChild(welcomeHero);
      welcomeHero.hidden = false;
      return;
    }
    welcomeHero.hidden = true;
    chatFeed.innerHTML = activeTurns
      .map((turn) => {
        if (turn.role === "user") {
          return `<div class="msg-row user"><div class="msg-bubble user">${esc(turn.text)}</div></div>`;
        }
        if (turn.pending) {
          return `
            <div class="msg-row assistant">
              <div class="msg-bubble assistant">
                <div class="assistant-head">
                  <strong>WARKAM</strong>
                  <span class="pill warn">${turn.draft ? "Generating · draft" : "Starting " + esc(turn.mode)}</span>
                </div>
                <div class="assistant-body"><p>${esc(turn.draft || "Waiting for the model…")}</p></div>
              </div>
            </div>`;
        }
        if (turn.error) {
          return `
            <div class="msg-row assistant">
              <div class="msg-bubble assistant">
                <div class="assistant-head">
                  <strong>WARKAM</strong>
                  <span class="pill err">blocked / error</span>
                </div>
                <div class="assistant-body"><p>${esc(turn.error)}</p></div>
              </div>
            </div>`;
        }
        const d = turn.data;
        const proof = d.proof || d.verified_result || {};
        const reports = (d.task && d.task.grading_reports) || d.grading_reports || [];
        const latest = reports.length ? reports[reports.length - 1] : {};
        const score = pct(latest.aggregate_score);
        const provider = d.inference_provider || (d.task?.inference_config?.selected_provider) || "deterministic-local";
        const model = d.inference_model || (d.task?.inference_config?.selected_model) || "";
        const bodyText = d.output_text || d.output_summary || "(verified task without text output)";
        const taskId = d.task ? d.task.id : d.id;

        return `
          <div class="msg-row assistant">
            <div class="msg-bubble assistant">
              <div class="assistant-head">
                <strong>WARKAM</strong>
                <div class="assistant-tags">
                  <span class="pill ${statusClass(proof.status)}">${esc(proof.status || "complete")}</span>
                  <span class="pill">${esc(provider)}${model ? " · " + esc(model) : ""}</span>
                </div>
              </div>
              <div class="assistant-body">${renderSafeProse(bodyText)}</div>
              <div class="assistant-foot">
                <div class="assistant-tags">
                  <button type="button" class="btn sm" data-inspect-turn="${esc(turn.key)}">Observer Proof (${score}%)</button>
                  ${taskId ? `<button type="button" class="btn sm" data-task-rollback="${esc(taskId)}">Rollback</button>` : ""}
                </div>
                <span class="stat-sub">${(d.task?.relevant_disciplines || d.relevant_disciplines || []).join(" · ")}</span>
              </div>
            </div>
          </div>`;
      })
      .join("");
    chatFeed.scrollTop = chatFeed.scrollHeight;
  }

  async function submitObjective() {
    let raw = objInput.value.trim();
    if (!raw && !pendingAttachment) return;
    const mode = modeSelect.value;

    const displayPrompt = pendingAttachment
      ? `${raw || "Inspect attached file"}\n[Attached: ${pendingAttachment.name}]`
      : raw;
    const images = pendingAttachment?.image ? [pendingAttachment.image] : [];
    const submitObjectiveText = images.length ? raw || "Describe the attached image." : pendingAttachment
      ? `${raw ? raw + "\n\n" : ""}[Attached File: ${pendingAttachment.name} (${pendingAttachment.size} bytes)]\n${pendingAttachment.content}`
      : raw;

    objInput.value = "";
    objInput.style.height = "auto";
    clearAttachment();

    st.textContent = "running";
    st.className = "pill warn";

    const pendingTurn = { role: "assistant", pending: true, mode };
    activeTurns.push({ role: "user", text: displayPrompt }, pendingTurn);
    renderChatFeed();

    try {
      const accepted = await apiFetch("/api/tasks", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ objective: submitObjectiveText, mode, preferred_provider:fileProvider, images, async_run:true, preview:true }),
      });
      const data = await followAnswer(accepted.task_id, pendingTurn);
      const turnKey = data.task ? data.task.id : `turn_${Date.now()}`;
      cachedOutcomes.set(turnKey, data);
      const idx = activeTurns.indexOf(pendingTurn);
      if (idx !== -1) {
        activeTurns[idx] = { role: "assistant", key: turnKey, data };
      }
      const ok = data.proof && data.proof.status === "verified_complete";
      st.textContent = data.proof ? data.proof.status : "done";
      st.className = ok ? "pill ok" : "pill warn";
      renderChatFeed();
      loadTasksAndMemory();
    } catch (err) {
      const idx = activeTurns.indexOf(pendingTurn);
      if (idx !== -1) {
        activeTurns[idx] = { role: "assistant", error: err.message };
      }
      st.textContent = "error";
      st.className = "pill err";
      renderChatFeed();
    }
  }

  async function loadSavedTaskIntoChat(taskId) {
    try {
      const task = await apiFetch(`/api/tasks/${encodeURIComponent(taskId)}`);
      const key = task.id || taskId;
      cachedOutcomes.set(key, {
        task,
        proof: task.verified_result,
        output_text: task.output_summary || task.verified_result?.summary || "(no summary)",
        inference_provider: task.inference_config?.selected_provider,
        inference_model: task.inference_config?.selected_model,
      });
      activeTurns = [
        { role: "user", text: task.objective || "" },
        { role: "assistant", key, data: cachedOutcomes.get(key) },
      ];
      switchView("workspace");
      renderChatFeed();
      if (window.innerWidth <= 960) {
        sessionsRail.classList.remove("force-open");
      }
    } catch (err) {
      st.textContent = "error";
      st.className = "pill err";
    }
  }

  function clearAttachment() {
    pendingAttachment = null;
    fileAttachInput.value = "";
    attachmentPreview.innerHTML = "";
    attachmentPreview.hidden = true;
  }

  fileAttachInput.addEventListener("change", () => {
    const file = fileAttachInput.files && fileAttachInput.files[0];
    if (!file) return;
    const isText =
      file.type.startsWith("text/") ||
      /\.(txt|md|json|rs|py|js|ts|html|css|toml|yaml|yml|csv|log)$/i.test(file.name);
    if (isText && file.size <= 32768) {
      const reader = new FileReader();
      reader.onload = () => {
        pendingAttachment = {
          name: file.name,
          size: file.size,
          content: String(reader.result || "").slice(0, 6000),
        };
        attachmentPreview.innerHTML = `<span class="pill ok">Attached: ${esc(file.name)} (${esc(file.size)} B)</span><button type="button" class="btn sm" id="removeAttachBtn">Remove</button>`;
        attachmentPreview.hidden = false;
      };
      reader.readAsText(file);
    } else if (["image/png","image/jpeg"].includes(file.type) && file.size <= 4 * 1024 * 1024) {
      const reader = new FileReader();
      reader.onload = () => {
        pendingAttachment = {name:file.name, size:file.size, image:String(reader.result).split(",")[1]};
        attachmentPreview.innerHTML = `<span class="pill">Image · ${esc(file.name)} · Requires local Ollama vision</span><button type="button" class="btn sm" id="removeAttachBtn">Remove</button>`;
        attachmentPreview.hidden = false;
      };
      reader.readAsDataURL(file);
    } else {
      clearAttachment();
      attachmentPreview.textContent = "Select a small text file or a PNG or JPEG up to 4 MB.";
      attachmentPreview.hidden = false;
    }
  });

  function setupVoice() {
    const SpeechRec = window.SpeechRecognition || window.webkitSpeechRecognition;
    if (!SpeechRec) {
      voiceBtn.disabled = true;
      voiceBtn.title = "Web Speech Recognition is unavailable in this browser";
      return;
    }
    voiceBtn.addEventListener("click", () => {
      const rec = new SpeechRec();
      rec.lang = "en-US";
      voiceBtn.textContent = "Listening...";
      rec.onresult = (ev) => {
        const transcript = ev.results?.[0]?.[0]?.transcript || "";
        objInput.value = (objInput.value ? objInput.value + " " : "") + transcript;
        voiceBtn.textContent = "Voice";
      };
      rec.onerror = () => {
        voiceBtn.textContent = "Voice";
      };
      rec.onend = () => {
        voiceBtn.textContent = "Voice";
      };
      rec.start();
    });
  }

  function updateEstopUi(active) {
    estopActive = Boolean(active);
    estopHeaderBadge.hidden = !estopActive;
    estopBtn.textContent = estopActive ? "Emergency Stop: ACTIVE" : "Emergency Stop: OFF";
    estopBtn.className = estopActive ? "btn primary" : "btn danger";
  }

  function renderInspector(url, data) {
    inspectorRaw.textContent = JSON.stringify(data, null, 2);

    if (url === "/api/status") {
      const providers = data.providers || [];
      inspectorView.innerHTML = `
        <div class="proof-banner">
          <div class="proof-meta">
            <span class="pill ok">${esc(data.product)} ${esc(data.generation)} v${esc(data.version)}</span>
            <span class="pill">${esc(data.backend)}</span>
            <span class="pill ok">Audit: ${esc(data.audit_chain_entries)} entries</span>
          </div>
        </div>
        <div class="table-scroll">
          <table class="data-table">
            <thead><tr><th>Inference Engine</th><th>Scope</th><th>Model</th><th>Status</th></tr></thead>
            <tbody>
              ${providers
                .map(
                  (p) =>
                    `<tr><td>${esc(p.display_name)}</td><td>${p.local ? "local" : "remote"}</td><td>${esc(p.model_name)}</td><td><span class="pill ${p.available ? "ok" : statusClass(p.status)}">${esc(p.available ? "ready" : p.status)}</span></td></tr>`
                )
                .join("")}
            </tbody>
          </table>
        </div>
      `;
      return;
    }

    if (url === "/api/hardware" && data.snapshot) {
      const snap = data.snapshot;
      const plan = data.elastic_plan || {};
      const ramPct = snap.total_ram_mb
        ? Math.round(((snap.total_ram_mb - snap.free_ram_mb) / snap.total_ram_mb) * 100)
        : 0;
      const cpuPct = Math.round(snap.cpu_usage_pct || 0);
      const diskGb = snap.disk_free_mb != null ? (snap.disk_free_mb / 1024).toFixed(1) : "?";
      inspectorView.innerHTML = `
        <div class="proof-banner">
          <div class="proof-meta">
            <span class="pill ok">Profile: ${esc(plan.resource_profile || snap.profile || "balanced")}</span>
            <span class="pill">Model Tier: ${esc(plan.preferred_model_tier || "auto")}</span>
            <span class="pill">Observer Depth: ${esc(plan.observer_depth || "standard")}</span>
            <span class="pill">Knowledge Tier: ${esc(plan.knowledge_tier || "hot")}</span>
          </div>
        </div>
        <div class="metrics-grid">
          <div class="metric-item">
            <div class="metric-top"><span>CPU Usage</span><strong>${cpuPct}% (${esc(snap.cpu_cores_logical)} cores)</strong></div>
            <div class="meter"><div class="meter-fill" style="width:${Math.min(100, cpuPct)}%"></div></div>
          </div>
          <div class="metric-item">
            <div class="metric-top"><span>RAM Used</span><strong>${esc((snap.total_ram_mb || 0) - (snap.free_ram_mb || 0))} / ${esc(snap.total_ram_mb || 0)} MB</strong></div>
            <div class="meter"><div class="meter-fill" style="width:${ramPct}%"></div></div>
          </div>
          <div class="metric-item">
            <div class="metric-top"><span>GPU / VRAM</span><strong>${esc(snap.gpu_name || "none")}</strong></div>
            <div class="stat-sub">${snap.free_vram_mb != null ? esc(snap.free_vram_mb) + " MB free / " + esc(snap.total_vram_mb) + " MB" : "No discrete GPU telemetry"}</div>
          </div>
          <div class="metric-item">
            <div class="metric-top"><span>NPU &amp; Storage</span><strong>${snap.npu_detected ? "NPU detected" : "No host NPU"}</strong></div>
            <div class="stat-sub">${esc(snap.npu_details || "")} · Disk free: ${esc(diskGb)} GB</div>
          </div>
        </div>
      `;
      return;
    }

    if (url === "/api/subsystems" && Array.isArray(data)) {
      inspectorView.innerHTML = `
        <div class="table-scroll">
          <table class="data-table">
            <thead><tr><th>#</th><th>Subsystem</th><th>Crate</th><th>Status</th><th>Summary</th></tr></thead>
            <tbody>
              ${data
                .map(
                  (s) => `
                <tr>
                  <td>${esc(s.index)}</td>
                  <td><strong>${esc(s.name)}</strong></td>
                  <td><code>${esc(s.crate_name)}</code></td>
                  <td><span class="pill ${statusClass(s.status)}">${esc(s.status)}</span></td>
                  <td>${esc(s.summary)}</td>
                </tr>`
                )
                .join("")}
            </tbody>
          </table>
        </div>
      `;
      return;
    }

    if (url === "/api/capabilities" && Array.isArray(data)) {
      inspectorView.innerHTML = `
        <div class="table-scroll">
          <table class="data-table">
            <thead><tr><th>ID</th><th>Description</th><th>Risk</th><th>Platforms</th></tr></thead>
            <tbody>
              ${data
                .map(
                  (c) => `
                <tr>
                  <td><code>${esc(c.id)}</code></td>
                  <td>${esc(c.description)}</td>
                  <td><span class="pill">${esc(c.risk_level)}</span></td>
                  <td>${esc((c.supported_platforms || []).join(", "))}</td>
                </tr>`
                )
                .join("")}
            </tbody>
          </table>
        </div>
      `;
      return;
    }

    if (url === "/api/audit") {
      const entries = data.recent || [];
      inspectorView.innerHTML = `
        <div class="proof-banner">
          <div class="proof-meta">
            <span class="pill ${data.chain_verified ? "ok" : "err"}">${data.chain_verified ? "Hash chain intact" : "Verification failed"}</span>
            <span class="pill">Total Entries: ${esc(data.total_entries)}</span>
          </div>
        </div>
        <div class="table-scroll">
          <table class="data-table">
            <thead><tr><th>#</th><th>Time</th><th>Actor</th><th>Action</th><th>Outcome</th><th>Hash</th></tr></thead>
            <tbody>
              ${entries
                .slice(0, 15)
                .map(
                  (e) => `
                <tr>
                  <td>${esc(e.sequence)}</td>
                  <td>${esc((e.timestamp || "").slice(11, 19))}</td>
                  <td><code>${esc(e.actor)}</code></td>
                  <td>${esc(e.action)}</td>
                  <td><span class="pill ${e.outcome === "denied" || e.outcome === "blocked" ? "err" : "ok"}">${esc(e.outcome)}</span></td>
                  <td><code>${esc((e.entry_hash || "").slice(0, 12))}</code></td>
                </tr>`
                )
                .join("")}
            </tbody>
          </table>
        </div>
      `;
      return;
    }

    if (url === "/api/env") {
      const apps = data.ecosystem_contracts || [];
      const env = data.environment || {};
      inspectorView.innerHTML = `
        <div class="proof-banner">
          <div class="proof-meta">
            <span class="pill ok">OS: ${esc(env.os)} / ${esc(env.arch)}</span>
            <span class="pill">WSL2: ${env.wsl2_available ? "yes" : "no"}</span>
            <span class="pill ${env.ollama_present ? "ok" : "warn"}">Ollama: ${env.ollama_present ? "yes" : "no"}</span>
            <span class="pill ${env.adb_present ? "ok" : ""}">ADB: ${env.adb_present ? (env.connected_android_devices || []).length + " device(s)" : "no"}</span>
          </div>
        </div>
        <div class="table-scroll">
          <table class="data-table">
            <thead><tr><th>App</th><th>Domain</th><th>Namespace</th><th>Status</th></tr></thead>
            <tbody>
              ${apps
                .map(
                  (a) => `
                <tr>
                  <td><strong>${esc(a.display_name)}</strong></td>
                  <td>${esc(a.domain)}</td>
                  <td><code>${esc(a.isolated_data_namespace)}</code></td>
                  <td><span class="pill ${statusClass(a.integration_status)}">${esc(a.integration_status)}</span></td>
                </tr>`
                )
                .join("")}
            </tbody>
          </table>
        </div>
      `;
      return;
    }

    inspectorView.innerHTML = `<div class="empty-state">Loaded <code>${esc(url)}</code> — expand "Raw Panel JSON" below for full payload.</div>`;
  }

  async function loadPanel(url) {
    inspectorView.innerHTML = `<div class="empty-state">Loading <code>${esc(url)}</code>...</div>`;
    document.querySelectorAll(".subnav .pill-btn").forEach((b) => {
      b.classList.toggle("active", b.getAttribute("data-panel") === url);
    });
    try {
      const data = await apiFetch(url);
      renderInspector(url, data);
    } catch (err) {
      inspectorView.innerHTML = `<div class="empty-state">Request failed: ${esc(err.message)}</div>`;
    }
  }

  async function refresh() {
    try {
      const [s, hw] = await Promise.all([
        apiFetch("/api/status"),
        apiFetch("/api/hardware").catch(() => null),
      ]);
      apiStatus.textContent = "connected";
      apiStatus.className = "pill ok";
      updateEstopUi(s.emergency_stop_active);

      const readyProvider = (s.providers || []).find((p) => p.available && p.id !== "deterministic-local")
        || (s.providers || []).find((p) => p.available);
      if (readyProvider) {
        railEngineHint.textContent = `${readyProvider.model_name} · $0.00 local`;
      }

      document.getElementById("kpiAudit").textContent = `${s.audit_chain_entries ?? 0} verified`;
      document.getElementById("kpiTasks").textContent = `${s.tasks_count ?? 0} tasks · ${s.builtin_skills_count ?? 0} built-in skills · ${s.skills_count ?? 0} promoted`;
      document.getElementById("kpiExp").textContent = `${s.experience_count ?? 0} experiences recorded`;
      document.getElementById("kpiCaps").textContent = `${s.capabilities_count ?? 0} tools · ${s.knowledge_nodes ?? 0} nodes`;
      document.getElementById("kpiKnw").textContent = `${s.memory_count ?? 0} memories stored`;

      if (hw && hw.snapshot) {
        const snap = hw.snapshot;
        const plan = hw.elastic_plan || {};
        const cpuStr = snap.cpu_usage_pct != null ? `${Math.round(snap.cpu_usage_pct)}%` : `${snap.cpu_cores_logical} cores`;
        document.getElementById("hwSummary").innerHTML = `
          <div class="stat"><span class="stat-label">Profile / Tier</span><span class="pill ok">${esc(plan.resource_profile || snap.profile)} · ${esc(plan.preferred_model_tier || "auto")}</span></div>
          <div class="stat"><span class="stat-label">CPU / RAM Free</span><strong>${esc(cpuStr)} · ${esc(snap.free_ram_mb)}/${esc(snap.total_ram_mb)} MB</strong></div>
          <div class="stat"><span class="stat-label">GPU</span><span class="stat-label"><strong>${esc(snap.gpu_name || "none")}</strong>${snap.free_vram_mb != null ? `<span class="stat-sub">${esc(snap.free_vram_mb)} MB free VRAM</span>` : ""}</span></div>
        `;
      }

      document.getElementById("summary").innerHTML = `
        <div class="stat"><span class="stat-label">Backend</span><strong>${esc(s.backend || "rust-axum")}</strong></div>
        <div class="stat"><span class="stat-label">Audit Chain</span><span class="pill ok">${esc(s.audit_chain_entries)} verified</span></div>
        <div class="stat"><span class="stat-label">Capabilities / Memory</span><strong>${esc(s.capabilities_count)} / ${esc(s.memory_count)}</strong></div>
      `;

      document.getElementById("providers").innerHTML = (s.providers || [])
        .map((p) => {
          const badge = p.available ? "ready" : p.status;
          const cls = p.available ? "ok" : statusClass(p.status);
          return `
            <div class="stat">
              <div class="stat-label">
                <strong>${esc(p.display_name)}</strong>
                <span class="stat-sub">${esc(p.model_name)} · ${p.local ? "local" : "remote"} · $${Number(p.cost_per_1k_tokens_usd || 0).toFixed(2)}</span>
              </div>
              <span class="pill ${cls}">${esc(badge)}</span>
            </div>`;
        })
        .join("");
      const gaps = [];
      const ollama = (s.providers || []).find((p) => p.id === "ollama-local");
      if (ollama && ollama.available) {
        gaps.push(["Ollama Local", "ok", `ready (${ollama.model_name})`]);
      } else {
        gaps.push(["Ollama Local Model", "warn", "no model pulled"]);
      }
      gaps.push(["UltraLink Mesh", "warn", "interface-only (awaiting spec)"]);

      document.getElementById("blockers").innerHTML = gaps
        .map(
          ([label, cls, note]) =>
            `<div class="stat"><span class="stat-label">${esc(label)}</span><span class="pill ${cls}">${esc(note)}</span></div>`
        )
        .join("");

      await loadTasksAndMemory();
    } catch (err) {
      apiStatus.textContent = "offline";
      apiStatus.className = "pill err";
    }
  }

  async function loadTasksAndMemory() {
    try {
      const [tasksRes, memRes] = await Promise.all([
        apiFetch("/api/tasks"),
        apiFetch("/api/memory"),
      ]);
      const tasks = tasksRes.tasks || [];

      // Populate left workspace session list cleanly
      sessionTaskList.innerHTML = tasks.length
        ? tasks
            .slice(0, 14)
            .map(
              (t) => `<button type="button" class="session-item" data-load-task="${esc(t.id)}">
                <span class="session-title">${esc(t.objective)}</span>
                <span class="session-meta">${esc(t.state)} · ${esc(t.provider || "det")}</span>
              </button>`
            )
            .join("")
        : '<div class="rail-empty">No past tasks yet. Start a conversation!</div>';

      // Populate Settings Durable Tasks box
      const tasksBox = document.getElementById("tasksBox");
      tasksBox.innerHTML = tasks.length
        ? tasks
            .slice(0, 10)
            .map(
              (t) => `<div class="list-item">
                <div class="meta"><span class="pill ${statusClass(t.state)}">${esc(t.state)}</span> ${esc((t.objective || "").slice(0, 75))}</div>
                <div class="actions">
                  <button type="button" class="btn sm" data-load-task="${esc(t.id)}">Open in Workspace</button>
                  <button type="button" class="btn sm" data-task-rollback="${esc(t.id)}">Rollback</button>
                </div>
              </div>`
            )
            .join("")
        : '<div class="list-item"><span class="meta">No tasks recorded yet.</span></div>';

      // Populate Knowledge Memory box
      const memBox = document.getElementById("memoryBox");
      cachedMemories = memRes.entries || [];
      const entries = cachedMemories.slice(-12).reverse();
      memBox.innerHTML = entries.length
        ? entries
            .map(
              (m) => `<div class="list-item">
                <div class="meta"><strong>${esc(m.title)}</strong> <span class="pill">${esc(m.kind)}</span> · ${esc((m.content || "").slice(0, 90))}</div>
                <div class="actions">
                  <button type="button" class="btn sm" data-mem-del="${esc(m.id)}">Delete</button>
                </div>
              </div>`
            )
            .join("")
        : '<div class="list-item"><span class="meta">No memories stored yet.</span></div>';
    } catch (_) {
      // Main status check handles offline notice
    }
  }

  async function runMilestoneDemo() {
    demoBtn.disabled = true;
    demoBtn.textContent = "Running 7 scenarios...";
    try {
      const data = await apiFetch("/api/demo", { method: "POST" });
      const scenarios = data.scenarios || [];
      demoResultBanner.hidden = false;
      demoResultBanner.innerHTML = `
        <div class="proof-banner">
          <div class="proof-meta">
            <span class="pill ${data.passed === data.total ? "ok" : "err"}">Milestone: ${esc(data.passed)}/${esc(data.total)} passed</span>
            <span class="pill ok">Audit Chain: ${esc(data.audit_chain_entries)} entries</span>
          </div>
          <button type="button" class="btn sm" id="closeDemoBannerBtn">Dismiss</button>
        </div>
        <div class="table-scroll mt-sm">
          <table class="data-table">
            <thead><tr><th>#</th><th>Scenario</th><th>Status</th><th>Evidence</th></tr></thead>
            <tbody>
              ${scenarios
                .map(
                  (s) => `<tr><td>${esc(s.id)}</td><td><strong>${esc(s.name)}</strong></td><td><span class="pill ${s.passed ? "ok" : "err"}">${esc(s.status)}</span></td><td>${esc(s.evidence)}</td></tr>`
                )
                .join("")}
            </tbody>
          </table>
        </div>`;
      refresh();
    } catch (err) {
      demoResultBanner.hidden = false;
      demoResultBanner.innerHTML = `<div class="empty-state">Demo run failed: ${esc(err.message)}</div>`;
    } finally {
      demoBtn.disabled = false;
      demoBtn.textContent = "Run 7-Scenario Milestone";
    }
  }

  async function runHybridSearch() {
    const q = knwInput.value.trim();
    try {
      const data = await apiFetch("/api/knowledge" + (q ? `?q=${encodeURIComponent(q)}` : ""));
      const hits = data.hybrid_hits || [];
      const nodes = data.nodes || [];
      const contradictions = data.contradictions || [];
      knowledgeView.innerHTML = `
        <div class="proof-banner">
          <div class="proof-meta">
            <span class="pill ok">Total Nodes: ${esc(data.total_nodes)}</span>
            <span class="pill ${data.integrity?.healthy ? "ok" : "warn"}">Integrity: ${data.integrity?.healthy ? "healthy" : "check"}</span>
            <span class="pill ${contradictions.length ? "warn" : "ok"}">Contradictions: ${contradictions.length}</span>
          </div>
        </div>
        ${
          hits.length
            ? `<div class="table-scroll"><table class="data-table"><thead><tr><th>Document ID</th><th>Resolved Content</th><th>RRF Score</th></tr></thead><tbody>${hits
                .map((h) => {
                  const docId = Array.isArray(h) ? h[0] : (h.id || "");
                  const rrf = Array.isArray(h) ? h[1] : (h.rrf_score || h.score || 0);
                  let preview = "";
                  if (String(docId).startsWith("knw:")) {
                    const n = nodes.find((x) => x.id === String(docId).slice(4));
                    if (n) preview = `${n.subject} · ${n.predicate}: ${String(n.content || "").slice(0, 90)}`;
                  } else if (String(docId).startsWith("mem:")) {
                    const m = cachedMemories.find((x) => x.id === String(docId).slice(4));
                    if (m) preview = `${m.title}: ${String(m.content || "").slice(0, 90)}`;
                  }
                  return `<tr><td><code>${esc(docId)}</code></td><td>${esc(preview || "(indexed entry)")}</td><td><strong>${Number(rrf).toFixed(4)}</strong></td></tr>`;
                })
                .join("")}</tbody></table></div>`
            : `<div class="table-scroll"><table class="data-table"><thead><tr><th>Subject</th><th>Predicate</th><th>Content</th><th>Epistemic</th></tr></thead><tbody>${nodes
                .slice(0, 12)
                .map(
                  (n) => `<tr><td><strong>${esc(n.subject)}</strong></td><td>${esc(n.predicate)}</td><td>${esc((n.content || "").slice(0, 90))}</td><td><span class="pill">${esc(n.epistemic_status)}</span></td></tr>`
                )
                .join("")}</tbody></table></div>`
        }
      `;
    } catch (err) {
      knowledgeView.innerHTML = `<div class="empty-state">Search error: ${esc(err.message)}</div>`;
    }
  }

  initTheme();
  setupVoice();
  themeBtn.addEventListener("click", toggleTheme);
  runBtn.addEventListener("click", submitObjective);
  demoBtn.addEventListener("click", runMilestoneDemo);
  refreshBtn.addEventListener("click", refresh);
  loadStateBtn.addEventListener("click", loadTasksAndMemory);
  knwSearchBtn.addEventListener("click", runHybridSearch);
  closeDrawerBtn.addEventListener("click", () => {
    observerDrawer.hidden = true;
  });
  openSettingsQuickBtn.addEventListener("click", () => switchView("settings"));
  document.getElementById("brandHomeLink").addEventListener("click", (ev) => {
    ev.preventDefault();
    switchView("workspace");
  });

  toggleSessionsBtn.addEventListener("click", () => {
    if (window.innerWidth <= 960) {
      sessionsRail.classList.toggle("force-open");
    } else {
      sessionsRail.classList.toggle("collapsed");
    }
  });

  newSessionBtn.addEventListener("click", () => {
    activeTurns = [];
    observerDrawer.hidden = true;
    clearAttachment();
    st.textContent = "ready";
    st.className = "pill";
    renderChatFeed();
    objInput.focus();
  });

  objInput.addEventListener("input", () => {
    objInput.style.height = "auto";
    objInput.style.height = Math.min(160, Math.max(44, objInput.scrollHeight)) + "px";
  });

  objInput.addEventListener("keydown", (ev) => {
    if (ev.key === "Enter" && !ev.shiftKey) {
      ev.preventDefault();
      submitObjective();
    }
  });

  knwInput.addEventListener("keydown", (ev) => {
    if (ev.key === "Enter") {
      runHybridSearch();
    }
  });

  estopBtn.addEventListener("click", async () => {
    try {
      const res = await apiFetch("/api/security/emergency-stop", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ active: !estopActive }),
      });
      updateEstopUi(res.active);
    } catch (_) {
      // Ignore toggle error gracefully
    }
  });

  addMemBtn.addEventListener("click", async () => {
    const title = document.getElementById("memTitle").value.trim();
    const content = document.getElementById("memContent").value.trim();
    const kind = document.getElementById("memKind").value;
    if (!title || !content) return;
    try {
      await apiFetch("/api/memory", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ title, content, kind }),
      });
      document.getElementById("memTitle").value = "";
      document.getElementById("memContent").value = "";
      await loadTasksAndMemory();
    } catch (_) {
      // handled cleanly
    }
  });

  document.addEventListener("click", async (ev) => {
    const btn = ev.target.closest("button");
    if (!btn) return;

    if (btn.id === "removeAttachBtn") {
      clearAttachment();
    } else if (btn.id === "closeDemoBannerBtn") {
      demoResultBanner.hidden = true;
    } else if (btn.hasAttribute("data-view")) {
      switchView(btn.getAttribute("data-view"));
    } else if (btn.hasAttribute("data-starter")) {
      objInput.value = btn.getAttribute("data-starter");
      await submitObjective();
    } else if (btn.hasAttribute("data-inspect-turn")) {
      openObserverDrawer(btn.getAttribute("data-inspect-turn"));
    } else if (btn.hasAttribute("data-load-task")) {
      await loadSavedTaskIntoChat(btn.getAttribute("data-load-task"));
    } else if (btn.hasAttribute("data-panel")) {
      await loadPanel(btn.getAttribute("data-panel"));
    } else if (btn.hasAttribute("data-task-rollback")) {
      const id = btn.getAttribute("data-task-rollback");
      try {
        const res = await apiFetch(`/api/tasks/${encodeURIComponent(id)}/rollback`, { method: "POST" });
        activeTurns.push({
          role: "assistant",
          key: `rb_${Date.now()}`,
          data: {
            task: res,
            proof: res.verified_result,
            output_text: `Rolled back task \`${res.id}\` to previous verified checkpoint (${res.current_state}).`,
            inference_provider: "durable-state",
          },
        });
        renderChatFeed();
        refresh();
      } catch (err) {
        activeTurns.push({ role: "assistant", error: "Rollback failed: " + err.message });
        renderChatFeed();
      }
    } else if (btn.hasAttribute("data-mem-del")) {
      const id = btn.getAttribute("data-mem-del");
      try {
        await apiFetch(`/api/memory/${encodeURIComponent(id)}`, { method: "DELETE" });
        await loadTasksAndMemory();
      } catch (_) {
        // Ignore
      }
    }
  });

  // Initial lightweight status + task history bootstrap
  refresh();
})();
