/* WARKAM Frontend Client — Consumes Rust Axum Backend REST API (/api/*) */
(function () {
  "use strict";

  const out = document.getElementById("output");
  const execView = document.getElementById("executionView");
  const inspectorView = document.getElementById("inspectorView");
  const inspectorRaw = document.getElementById("inspectorRaw");
  const knowledgeView = document.getElementById("knowledgeView");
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
  const objInput = document.getElementById("objective");
  const knwInput = document.getElementById("knwQuery");

  let estopActive = false;
  let cachedMemories = [];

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

  function activateTab(tabName) {
    document.querySelectorAll(".tab-btn").forEach((btn) => {
      const match = btn.getAttribute("data-tab") === tabName;
      btn.classList.toggle("active", match);
      btn.setAttribute("aria-selected", match ? "true" : "false");
    });
    document.querySelectorAll(".tab-panel").forEach((panel) => {
      const match = panel.id === `tab-${tabName}`;
      panel.classList.toggle("active", match);
      panel.hidden = !match;
    });
  }

  async function apiFetch(path, options) {
    const res = await fetch(path, options);
    const data = await res.json().catch(() => ({}));
    if (!res.ok) {
      throw new Error(data.error || `HTTP ${res.status} on ${path}`);
    }
    return data;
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

  function renderTaskOutcome(data) {
    const proof = data.proof || {};
    const task = data.task || {};
    const meta = data.meta_assessment || {};
    const reports = task.grading_reports || [];
    const latestReport = reports.length ? reports[reports.length - 1] : {};
    const scores = latestReport.scores || [];
    const disciplines = (task.relevant_disciplines || []).map(
      (d) => `<span class="pill">${esc(d)}</span>`
    );
    const agents = task.agents || [];
    const criteriaText = proof.criteria_total != null
      ? `${proof.criteria_verified ?? 0}/${proof.criteria_total} criteria`
      : "unverified";

    execView.innerHTML = `
      <div class="proof-banner">
        <div class="proof-meta">
          <span class="pill ${statusClass(proof.status)}">${esc(proof.status || "unknown")}</span>
          <span class="pill">${esc(data.inference_provider || "none")} · ${esc(data.inference_model || "")}</span>
          <span class="pill">Risk: ${esc(task.risk_classification || "low")}</span>
          <span class="pill ${meta.grade_justified === false ? "warn" : "ok"}">Meta-Observer: ${meta.grade_justified === false ? "flagged" : "justified"}</span>
        </div>
        <span class="pill">Score ${pct(latestReport.aggregate_score)}% · ${esc(criteriaText)}</span>
      </div>
      <div class="answer-box">${esc(data.output_text || "(no text output)")}</div>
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
          <div class="metric-top"><span>Safety / Verify Gates</span><strong>${proof.safety_gate_passed ? "PASS" : "BLOCK"} / ${proof.verification_gate_passed ? "PASS" : "HOLD"}</strong></div>
          <div class="stat-sub">${esc((data.reused_experience_id && "Reused experience " + data.reused_experience_id) || "Attestation " + String(proof.attestation_sha256 || "").slice(0, 12))}</div>
        </div>
        <div class="metric-item">
          <div class="metric-top"><span>Tool Calls</span><strong>${(data.tool_outputs || []).length}</strong></div>
          <div class="stat-sub">Knowledge integrity: ${data.knowledge_integrity_healthy ? "healthy" : "check"}</div>
        </div>
      </div>
    `;
  }

  function renderMilestoneSuite(data) {
    const scenarios = data.scenarios || [];
    execView.innerHTML = `
      <div class="proof-banner">
        <div class="proof-meta">
          <span class="pill ${data.passed === data.total ? "ok" : "err"}">${esc(data.passed)}/${esc(data.total)} scenarios passed</span>
          <span class="pill ok">Audit Chain: ${esc(data.audit_chain_entries)} entries</span>
        </div>
      </div>
      <div class="table-scroll">
        <table class="data-table">
          <thead><tr><th>#</th><th>Scenario</th><th>Status</th><th>Evidence</th></tr></thead>
          <tbody>
            ${scenarios
              .map(
                (s) => `
              <tr>
                <td>${esc(s.id)}</td>
                <td><strong>${esc(s.name)}</strong></td>
                <td><span class="pill ${s.passed ? "ok" : "err"}">${esc(s.status)}</span></td>
                <td>${esc(s.evidence)}</td>
              </tr>`
              )
              .join("")}
          </tbody>
        </table>
      </div>
    `;
  }

  function renderInspector(url, data) {
    inspectorRaw.textContent = JSON.stringify(data, null, 2);

    if (url === "/api/status") {
      const a = data.pocketnpu_audit || {};
      const checks = [
        ["Public Repo (`Sharmapank-j/pocketnpu`)", a.public_repo_verified],
        ["GGUF Support (`llama/qwen2/qwen3/mistral3`)", a.gguf_support_verified],
        ["Android Support (JNI/AAR/APK)", a.android_support_verified],
        ["CPU Execution (AVX2/NEON DotProd)", a.cpu_backend_verified],
        ["GPU End-to-End (Vulkan Prefill Exp.)", a.gpu_backend_verified],
        ["NPU Kernels (Hexagon QNN/HTP)", a.npu_backend_verified],
        ["Streaming (C ABI / SSE / JNI)", a.streaming_verified],
        ["Embeddings (`/v1/embeddings`)", a.embedding_verified],
        ["License (`Apache-2.0 OR MIT`)", a.license_verified],
      ];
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
            <thead><tr><th>PocketNPU Audit Verification Check</th><th>Verified</th></tr></thead>
            <tbody>
              ${checks
                .map(
                  ([label, val]) => `<tr><td>${esc(label)}</td><td><span class="pill ${val ? "ok" : "warn"}">${val ? "verified" : "probe-only / unverified"}</span></td></tr>`
                )
                .join("")}
            </tbody>
          </table>
        </div>
        <div class="empty-state">${esc(a.notes || "")}</div>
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

  function updateEstopUi(active) {
    estopActive = Boolean(active);
    estopBtn.textContent = estopActive ? "E-Stop: ACTIVE" : "E-Stop: OFF";
    estopBtn.className = estopActive ? "btn primary" : "btn danger";
  }

  function renderPocketNpuBox(audit) {
    const box = document.getElementById("pocketnpuBox");
    if (!audit) {
      box.innerHTML = "";
      return;
    }
    const flags = [
      ["Repo + Apache/MIT", audit.public_repo_verified && audit.license_verified],
      ["GGUF + Android", audit.gguf_support_verified && audit.android_support_verified],
      ["CPU AVX2/DotProd", audit.cpu_backend_verified],
      ["SSE + Embed", audit.streaming_verified && audit.embedding_verified],
      ["GPU (Exp. Vulkan)", audit.gpu_backend_verified],
      ["NPU (QNN Probe-Only)", audit.npu_backend_verified],
    ];
    box.innerHTML = `
      <div class="subcard-title">PocketNPU Audit (v0.1.1)</div>
      <div class="badge-grid">
        ${flags
          .map(
            ([label, ok]) =>
              `<span class="pill ${ok ? "ok" : "warn"}">${ok ? "✓" : "○"} ${esc(label)}</span>`
          )
          .join("")}
      </div>
    `;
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

      document.getElementById("kpiAudit").textContent = `${s.audit_chain_entries ?? 0} verified`;
      document.getElementById("kpiTasks").textContent = `${s.tasks_count ?? 0} tasks · ${s.skills_count ?? 0} skills`;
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

      const provs = (s.providers || [])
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
      document.getElementById("providers").innerHTML = provs;
      renderPocketNpuBox(s.pocketnpu_audit);

      const gaps = [];
      const pnpu = (s.providers || []).find((p) => p.id === "pocketnpu");
      if (s.pocketnpu_audit && !s.pocketnpu_audit.public_repo_verified) {
        gaps.push(["PocketNPU", "warn", "awaiting repo path"]);
      } else if (pnpu && pnpu.available) {
        gaps.push(["PocketNPU Runtime", "ok", `connected (${pnpu.model_name})`]);
      } else {
        gaps.push(["PocketNPU NPU/QNN", "warn", "probe-only · HTTP/CLI ready"]);
      }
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
      const tasks = (tasksRes.tasks || []).slice(0, 8);
      tasksBox.innerHTML = tasks.length
        ? tasks
            .map(
              (t) => `<div class="list-item">
                <div class="meta"><span class="pill ${statusClass(t.state)}">${esc(t.state)}</span> ${esc((t.objective || "").slice(0, 75))}</div>
                <div class="actions">
                  <button type="button" data-task-view="${esc(t.id)}">Inspect</button>
                  <button type="button" data-task-rollback="${esc(t.id)}">Rollback</button>
                </div>
              </div>`
            )
            .join("")
        : '<div class="list-item"><span class="meta">No tasks recorded yet.</span></div>';

      const memBox = document.getElementById("memoryBox");
      cachedMemories = memRes.entries || [];
      const entries = cachedMemories.slice(-8).reverse();
      memBox.innerHTML = entries.length
        ? entries
            .map(
              (m) => `<div class="list-item">
                <div class="meta"><strong>${esc(m.title)}</strong> <span class="pill">${esc(m.kind)}</span> · ${esc((m.content || "").slice(0, 80))}</div>
                <div class="actions">
                  <button type="button" data-mem-del="${esc(m.id)}">Delete</button>
                </div>
              </div>`
            )
            .join("")
        : '<div class="list-item"><span class="meta">No memories stored yet.</span></div>';
    } catch (_) {
      // Handled by main status check
    }
  }

  async function executeObjective() {
    st.textContent = "running";
    st.className = "pill warn";
    activateTab("execution");
    execView.innerHTML = `<div class="empty-state">Compiling harness and running objective...</div>`;
    const objective = objInput.value;
    const mode = document.getElementById("mode").value;
    try {
      const data = await apiFetch("/api/tasks", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ objective, mode }),
      });
      out.textContent = JSON.stringify(data, null, 2);
      renderTaskOutcome(data);
      const ok = data.proof && data.proof.status === "verified_complete";
      st.textContent = data.proof ? data.proof.status : "error";
      st.className = ok ? "pill ok" : "pill warn";
      refresh();
    } catch (err) {
      st.textContent = "error";
      st.className = "pill err";
      execView.innerHTML = `<div class="empty-state">Execution error: ${esc(err.message)}</div>`;
      out.textContent = "Backend request failed: " + err.message;
    }
  }

  async function runMilestoneDemo() {
    st.textContent = "verifying 7 scenarios";
    st.className = "pill warn";
    activateTab("execution");
    execView.innerHTML = `<div class="empty-state">Running all 7 mandatory milestone scenarios...</div>`;
    try {
      const data = await apiFetch("/api/demo", { method: "POST" });
      out.textContent = JSON.stringify(data, null, 2);
      renderMilestoneSuite(data);
      st.textContent = `${data.passed}/${data.total} passed`;
      st.className = data.passed === data.total ? "pill ok" : "pill err";
      refresh();
    } catch (err) {
      st.textContent = "error";
      st.className = "pill err";
      execView.innerHTML = `<div class="empty-state">Demo failed: ${esc(err.message)}</div>`;
      out.textContent = "Demo run failed: " + err.message;
    }
  }

  async function runHybridSearch() {
    const q = knwInput.value.trim();
    activateTab("knowledge");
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
                    const rawId = String(docId).slice(4);
                    const n = nodes.find((x) => x.id === rawId);
                    if (n) preview = `${n.subject} · ${n.predicate}: ${String(n.content || "").slice(0, 90)}`;
                  } else if (String(docId).startsWith("mem:")) {
                    const rawId = String(docId).slice(4);
                    const m = cachedMemories.find((x) => x.id === rawId);
                    if (m) preview = `${m.title}: ${String(m.content || "").slice(0, 90)}`;
                  }
                  return `<tr><td><code>${esc(docId)}</code></td><td>${esc(preview || "(indexed entry)")}</td><td><strong>${Number(rrf).toFixed(4)}</strong></td></tr>`;
                })
                .join("")}</tbody></table></div>`
            : `<div class="table-scroll"><table class="data-table"><thead><tr><th>Subject</th><th>Predicate</th><th>Fact / Content</th><th>Epistemic</th></tr></thead><tbody>${nodes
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
  themeBtn.addEventListener("click", toggleTheme);
  runBtn.addEventListener("click", executeObjective);
  demoBtn.addEventListener("click", runMilestoneDemo);
  refreshBtn.addEventListener("click", refresh);
  loadStateBtn.addEventListener("click", loadTasksAndMemory);
  knwSearchBtn.addEventListener("click", runHybridSearch);

  objInput.addEventListener("keydown", (ev) => {
    if ((ev.ctrlKey || ev.metaKey) && ev.key === "Enter") {
      executeObjective();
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
      out.textContent = JSON.stringify(res, null, 2);
    } catch (err) {
      out.textContent = "Emergency stop toggle failed: " + err.message;
    }
  });

  addMemBtn.addEventListener("click", async () => {
    const title = document.getElementById("memTitle").value.trim();
    const content = document.getElementById("memContent").value.trim();
    const kind = document.getElementById("memKind").value;
    try {
      const created = await apiFetch("/api/memory", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ title, content, kind }),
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
    if (btn.hasAttribute("data-tab")) {
      const tab = btn.getAttribute("data-tab");
      activateTab(tab);
      if (tab === "inspector" && inspectorRaw.textContent === "{}") {
        await loadPanel("/api/status");
      } else if (tab === "knowledge") {
        await runHybridSearch();
      } else if (tab === "state") {
        await loadTasksAndMemory();
      }
    } else if (btn.hasAttribute("data-preset")) {
      objInput.value = btn.getAttribute("data-preset");
    } else if (btn.hasAttribute("data-panel")) {
      activateTab("inspector");
      await loadPanel(btn.getAttribute("data-panel"));
    } else if (btn.hasAttribute("data-task-view")) {
      activateTab("execution");
      const data = await apiFetch(`/api/tasks/${encodeURIComponent(btn.getAttribute("data-task-view"))}`);
      out.textContent = JSON.stringify(data, null, 2);
      execView.innerHTML = `<div class="answer-box">Task <strong>${esc(data.id)}</strong> (${esc(data.current_state)}): ${esc(data.objective)}</div>`;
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
