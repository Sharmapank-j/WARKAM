//! Project-scoped lock-free read, SSE streaming, and mid-flight control handles.
//! The executor exclusively owns mutable kernel state while `Live` serves status,
//! SSE replay/live streaming, blackboard reads, cancellation, and directive injection without blocking.
use crate::api::{err_response, ApiResult};
use axum::{
    extract::{Path, Query},
    http::{HeaderMap, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    Extension, Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    convert::Infallible,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tokio::sync::{mpsc, watch};
use tokio_stream::wrappers::ReceiverStream;
use warkam_core::{EventKind, ExecutionEvent, ObserverDirective, TaskId, TaskStatus, WarkamError};
use warkam_kernel::{EventStreamHub, RunControl, WarkamKernel};
use warkam_state::{ArtifactBlackboard, EventStore, TaskStateStore};

type ActiveRun = (TaskId, RunControl, Option<warkam_inference::Preview>);

#[derive(Clone, Debug)]
pub struct Live {
    pub state_store: TaskStateStore,
    pub events: EventStore,
    pub event_bus: EventStreamHub,
    pub blackboard: ArtifactBlackboard,
    pub active_team: watch::Receiver<Option<TaskId>>,
    pub directive_tx: mpsc::Sender<(TaskId, ObserverDirective)>,
    pub status: Arc<Mutex<Value>>,
    pub count: Arc<AtomicUsize>,
    pub active: Arc<watch::Sender<Option<ActiveRun>>>,
    pub audit: warkam_security::AuditLedger,
}

impl Live {
    pub fn new(k: &WarkamKernel) -> Self {
        let count = k.state_store.list_tasks().map_or(0, |v| v.len());
        Self {
            state_store: k.state_store.clone(),
            events: k.events.clone(),
            event_bus: k.event_bus.clone(),
            blackboard: k.blackboard.clone(),
            active_team: k.active_team.subscribe(),
            directive_tx: k.directive_tx.clone(),
            status: Arc::new(Mutex::new(crate::api::snapshot(k))),
            count: Arc::new(AtomicUsize::new(count)),
            active: Arc::new(watch::channel(None).0),
            audit: k.audit.clone(),
        }
    }
    pub fn current(&self) -> Option<TaskId> {
        self.active.borrow().as_ref().map(|(id, _, _)| id.clone())
    }
    pub fn begin(
        &self,
        id: TaskId,
        control: RunControl,
        preview: Option<warkam_inference::Preview>,
    ) {
        self.count.fetch_add(1, Ordering::Relaxed);
        self.active.send_replace(Some((id, control, preview)));
    }
}

pub async fn cancel(Extension(live): Extension<Live>, Path(raw): Path<String>) -> ApiResult {
    let id = TaskId::from_raw(raw);
    live.state_store.load_task(&id).map_err(err_response)?;
    let mut changes = live.active.subscribe();
    let conflict = || {
        (
            StatusCode::CONFLICT,
            Json(json!({"error":"Task is already finished or finalizing."})),
        )
    };
    let Some((active, control, _)) = changes.borrow_and_update().clone() else {
        return Err(conflict());
    };
    if active != id || !control.cancel() {
        return Err(conflict());
    }
    if tokio::time::timeout(Duration::from_secs(4), changes.changed())
        .await
        .is_err()
    {
        return Err((
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"error":"Stop requested. Check the task for its final state."})),
        ));
    }
    let task = live.state_store.load_task(&id).map_err(err_response)?;
    if task.current_state != TaskStatus::Cancelled {
        return Err(conflict());
    }
    Ok((StatusCode::OK, Json(json!(task))))
}

/// Injects a live mid-flight operator/Observer directive without blocking on the kernel execution lock.
pub async fn inject_directive(
    Extension(live): Extension<Live>,
    Path(raw): Path<String>,
    Json(directive): Json<ObserverDirective>,
) -> ApiResult {
    let id = TaskId::from_raw(raw);
    live.state_store.load_task(&id).map_err(err_response)?;
    if live.current().as_ref() != Some(&id) || live.active_team.borrow().as_ref() != Some(&id) {
        return Err((
            StatusCode::CONFLICT,
            Json(json!({"error":"No team is running for this task."})),
        ));
    }
    let kind = directive.kind_label();
    live.directive_tx
        .try_send((id.clone(), directive))
        .map_err(|_| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({"error":"Team controls busy. Check the trace before retrying."})),
            )
        })?;
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({
            "accepted": true,
            "task_id": id,
            "directive_kind": kind,
        })),
    ))
}

/// Returns blackboard artifacts and cross-squad path conflicts for a task without acquiring the kernel lock.
pub async fn blackboard(Extension(live): Extension<Live>, Path(raw): Path<String>) -> ApiResult {
    let id = TaskId::from_raw(raw);
    live.state_store.load_task(&id).map_err(err_response)?;
    let artifacts = live.blackboard.list_for_task(&id).map_err(err_response)?;
    let conflicts = live
        .blackboard
        .detect_cross_squad_conflicts(&id)
        .map_err(err_response)?;
    Ok((
        StatusCode::OK,
        Json(json!({
            "task_id": id,
            "artifacts": artifacts,
            "conflicts": conflicts,
        })),
    ))
}

pub fn step(sequence: u64, e: &ExecutionEvent) -> Value {
    let mut v = json!({
        "sequence": sequence,
        "kind": e.kind,
        "source": e.source_subsystem,
        "timestamp": e.timestamp,
        "severity": e.severity,
    });
    if let Some(sq) = &e.squad_id {
        v["squad_id"] = json!(sq);
    }
    if let Some(wku) = &e.work_unit_id {
        v["work_unit_id"] = json!(wku);
    }
    if e.kind == EventKind::InferenceRouted {
        for key in ["role", "model", "calls", "limit"] {
            v[key] = e.payload[key].clone();
        }
        v["message"] = json!(e.message.chars().take(160).collect::<String>());
    } else if matches!(
        e.kind,
        EventKind::ResourceInspected
            | EventKind::HarnessCompiled
            | EventKind::ContextVirtualized
            | EventKind::KnowledgeIntegrityChecked
            | EventKind::KnowledgeRetrieved
            | EventKind::ToolInvoked
            | EventKind::ToolCompleted
            | EventKind::ToolFailed
            | EventKind::ObserverCreated
            | EventKind::ObserverIntervention
            | EventKind::ReasoningSelected
            | EventKind::ProofIssued
            | EventKind::TaskStateChanged
    ) {
        // Expose concise human-readable progress labels (never raw secret keys or file contents).
        v["message"] = json!(e.message.chars().take(200).collect::<String>());
    } else if matches!(
        e.kind,
        EventKind::WorkDivided
            | EventKind::SquadCreated
            | EventKind::WorkUnitCompleted
            | EventKind::WorkUnitFailed
            | EventKind::ArtifactProduced
            | EventKind::BranchConflictDetected
            | EventKind::ProductivitySampled
            | EventKind::ObserverDirectiveIssued
            | EventKind::MasterDirectiveApplied
            | EventKind::MasterDirectiveRejected
    ) {
        // Keep messages, paths, provider output and error details off the stream.
        let mut payload = json!({});
        for key in [
            "squads",
            "work_units",
            "max_parallel_workers",
            "max_concurrent_local_inference",
            "token_budget",
            "tokens",
            "verified",
            "completed_units",
            "failed_units",
            "active_workers",
            "applied",
        ] {
            if e.payload[key].is_number() || e.payload[key].is_boolean() {
                payload[key] = e.payload[key].clone();
            }
        }
        v["payload"] = payload;
    }
    v
}

#[derive(Debug, Default, Deserialize)]
pub struct StreamQuery {
    #[serde(default)]
    pub after_sequence: Option<u64>,
    #[serde(default)]
    pub preview: bool,
}

pub async fn stream(
    Extension(live): Extension<Live>,
    Path(raw): Path<String>,
    Query(query): Query<StreamQuery>,
    headers: HeaderMap,
) -> Response {
    let id = TaskId::from_raw(raw);
    if let Err(e) = live.state_store.load_task(&id) {
        return err_response(e).into_response();
    }
    let header_cursor = match headers.get("last-event-id") {
        None => None,
        Some(v) => match v.to_str().ok().and_then(|s| s.parse::<u64>().ok()) {
            Some(n) => Some(n),
            None => return StatusCode::BAD_REQUEST.into_response(),
        },
    };
    let mut cursor = header_cursor.or(query.after_sequence).unwrap_or(0);

    let max_seq = match live.events.count(&id) {
        Ok(count) => count as u64,
        Err(e) => return err_response(e).into_response(),
    };
    if cursor > max_seq {
        return StatusCode::GONE.into_response();
    }

    // Reconnects replay only the current task's in-memory preview. Offsets are
    // independent of durable milestone IDs. EventSource history stays metadata-only.
    let preview = if query.preview && headers.contains_key("x-warkam-project") {
        live.active
            .borrow()
            .as_ref()
            .filter(|(running, _, _)| running == &id)
            .and_then(|(_, _, v)| v.clone())
    } else {
        None
    };
    let mut sent = 0;
    let mut bus_rx = live.event_bus.subscribe();
    let (tx, rx) = mpsc::channel::<std::result::Result<Event, Infallible>>(32);
    tokio::spawn(async move {
        // Durable replay + live event_bus delivery with monotonic cursor deduplication.
        loop {
            let running = live.current().as_ref() == Some(&id);
            let page = match live.events.for_task_since(&id, cursor, 32) {
                Ok(v) => v,
                Err(_) => return,
            };
            let full = page.len() == 32;
            for e in page {
                cursor += 1;
                let seq = cursor;
                let event = Event::default()
                    .id(seq.to_string())
                    .data(step(seq, &e).to_string());
                if tx.send(Ok(event)).await.is_err() {
                    return;
                }
            }
            if full {
                continue;
            }
            if running {
                if let Some(delta) = preview.as_ref().and_then(|v| v.after(sent)) {
                    let data = json!({"task_id": id, "delta":delta});
                    sent += delta.len();
                    if tx
                        .send(Ok(Event::default().event("preview").data(data.to_string())))
                        .await
                        .is_err()
                    {
                        return;
                    }
                }
            }
            if !running {
                if let Ok(task) = live.state_store.load_task(&id) {
                    let data = json!({"state":task.current_state,"task_id":id});
                    let _ = tx
                        .send(Ok(Event::default().event("end").data(data.to_string())))
                        .await;
                }
                return;
            }
            tokio::select! {
                _ = tx.closed() => return,
                // The bus only wakes the reader. Always deliver committed journal
                // rows, even when broadcasts are skipped, duplicated or delayed.
                _ = bus_rx.recv() => {}
                _ = tokio::time::sleep(Duration::from_millis(if preview.is_some() {50} else {150})) => {}
            }
        }
    });
    Sse::new(ReceiverStream::new(rx))
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(10)))
        .into_response()
}

pub fn interrupted(
    kernel: &WarkamKernel,
    id: &TaskId,
    control: &RunControl,
    err: &WarkamError,
) -> warkam_core::Result<()> {
    let mut task = kernel.state_store.load_task(id)?;
    if control.cancelled()
        || kernel.emergency_stop.is_active()
        || task.current_state == TaskStatus::Cancelled
    {
        kernel.cancel_task(id)?;
    } else {
        task.current_state = TaskStatus::Failed;
        task.verified_result = None;
        task.touch();
        kernel.state_store.save_task(&task)?;
    }
    let reason = match err {
        WarkamError::BudgetExhausted(_) => "budget",
        WarkamError::EmergencyStop(_) => "stopped",
        _ => "execution",
    };
    kernel.emit(ExecutionEvent::new(
        Some(id.clone()),
        warkam_core::EventSeverity::Warn,
        EventKind::WorkUnitFailed,
        "warkam-kernel",
        "Execution interrupted",
        json!({"reason":reason}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::build_router;
    use crate::projects::Projects;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use warkam_core::{EventSeverity, WarkamConfig};
    use warkam_security::EmergencyStop;

    async fn http_get(addr: std::net::SocketAddr, path: &str, extra_headers: &str) -> String {
        let mut stream = TcpStream::connect(addr).await.expect("connect");
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n{extra_headers}\r\n"
        );
        stream.write_all(req.as_bytes()).await.expect("write");
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await.expect("read");
        String::from_utf8_lossy(&buf).into_owned()
    }

    #[tokio::test]
    async fn sse_stream_project_demo_replays_after_last_event_id_while_status_stays_nonblocking() {
        let temp = std::env::temp_dir().join(format!("warkam_sse_{}", uuid::Uuid::new_v4()));
        let base_data = temp.join("data");
        let demo_dir = base_data.join("projects").join("p-demo");
        std::fs::create_dir_all(&demo_dir).expect("create demo project");

        let cfg = WarkamConfig {
            data_dir: base_data,
            workspace_root: temp.join("ws"),
            ..WarkamConfig::default()
        };
        let stop = EmergencyStop::new();
        let base_kernel = WarkamKernel::with_stop(cfg.clone(), Default::default(), stop.clone())
            .await
            .expect("base kernel");
        let base_live = Live::new(&base_kernel);
        let projects = Projects::new(
            (Arc::new(tokio::sync::Mutex::new(base_kernel)), base_live),
            cfg,
            stop.clone(),
        );

        // Prepare a task with 3 monotonically sequenced events inside project "demo".
        let (demo_kernel_arc, _demo_live) = projects.select("demo").await.expect("select demo");
        let task_id = {
            let demo_k = demo_kernel_arc.lock().await;
            let req = warkam_kernel::TaskRequest::simple(
                "SSE replay test",
                demo_k.config.workspace_root.clone(),
            );
            let task = demo_k.prepare_task(&req).expect("prepare task");
            demo_k
                .emit(ExecutionEvent::new(
                    Some(task.id.clone()),
                    EventSeverity::Info,
                    EventKind::WorkerProgress,
                    "warkam-kernel",
                    "step 2",
                    json!({}),
                ))
                .expect("emit 2");
            demo_k
                .emit(ExecutionEvent::new(
                    Some(task.id.clone()),
                    EventSeverity::Info,
                    EventKind::WorkUnitCompleted,
                    "warkam-kernel",
                    "step 3",
                    json!({}),
                ))
                .expect("emit 3");
            task.id
        };

        let app = build_router(projects).layer(Extension(stop));
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        // Hold the demo kernel execution lock to prove SSE stream & /api/status are non-blocking!
        let _held_lock = demo_kernel_arc.lock().await;

        let sse_path = format!("/api/tasks/{}/stream?project=demo", task_id.as_str());
        let (sse_resp, status_resp) = tokio::join!(
            http_get(addr, &sse_path, "Last-Event-ID: 1\r\n"),
            http_get(addr, "/api/status", "x-warkam-project: demo\r\n"),
        );

        assert!(
            status_resp.starts_with("HTTP/1.1 200 OK"),
            "concurrent /api/status must respond 200 without blocking: {status_resp}"
        );
        assert!(
            sse_resp.starts_with("HTTP/1.1 200 OK"),
            "SSE stream must respond 200: {sse_resp}"
        );
        // Sequence 1 was skipped by Last-Event-ID: 1; sequences 2 and 3 must be replayed.
        assert!(
            !sse_resp.contains("id: 1\n"),
            "should not replay sequence 1: {sse_resp}"
        );
        assert!(
            sse_resp.contains("id: 2"),
            "should replay sequence 2: {sse_resp}"
        );
        assert!(
            sse_resp.contains("id: 3"),
            "should replay sequence 3: {sse_resp}"
        );

        drop(_held_lock);
        server.abort();
        let _ = std::fs::remove_dir_all(&temp);
    }

    async fn http_post_json(
        addr: std::net::SocketAddr,
        path: &str,
        body: &str,
        extra_headers: &str,
    ) -> String {
        let mut stream = TcpStream::connect(addr).await.expect("connect");
        let req = format!(
            "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{extra_headers}\r\n{body}",
            body.len()
        );
        stream.write_all(req.as_bytes()).await.expect("write");
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await.expect("read");
        String::from_utf8_lossy(&buf).into_owned()
    }

    #[tokio::test]
    async fn http_async_run_directives_blackboard_and_sse_end_to_end() {
        let temp = std::env::temp_dir().join(format!("warkam_e2e_{}", uuid::Uuid::new_v4()));
        let cfg = WarkamConfig {
            data_dir: temp.join("data"),
            workspace_root: temp.join("ws"),
            ..WarkamConfig::default()
        };
        let stop = EmergencyStop::new();
        let base_kernel = WarkamKernel::with_stop(cfg.clone(), Default::default(), stop.clone())
            .await
            .expect("base kernel");
        let base_live = Live::new(&base_kernel);
        let projects = Projects::new(
            (Arc::new(tokio::sync::Mutex::new(base_kernel)), base_live),
            cfg,
            stop.clone(),
        );
        let app = build_router(projects).layer(Extension(stop));
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let post_resp = http_post_json(
            addr,
            "/api/tasks",
            r#"{"objective":"Calculate 9 * 7 deterministically","async_run":true}"#,
            "",
        )
        .await;
        assert!(
            post_resp.starts_with("HTTP/1.1 202 Accepted"),
            "async_run should return 202 Accepted: {post_resp}"
        );
        let json_body = post_resp.split("\r\n\r\n").nth(1).expect("body");
        let parsed: Value = serde_json::from_str(json_body).expect("json");
        let task_id = parsed["task_id"].as_str().expect("task_id");

        let dir_resp = http_post_json(
            addr,
            &format!("/api/tasks/{task_id}/directives"),
            r#"{"kind":"throttle_concurrency","max_workers":1,"max_local_inference":1,"reason":"e2e_test"}"#,
            "",
        )
        .await;
        assert!(
            dir_resp.starts_with("HTTP/1.1 409 Conflict"),
            "a calculator has no team to steer: {dir_resp}"
        );

        let sse_resp = http_get(
            addr,
            &format!("/api/tasks/{task_id}/stream?project=default&after_sequence=0"),
            "",
        )
        .await;
        assert!(
            sse_resp.starts_with("HTTP/1.1 200 OK"),
            "SSE should return 200: {sse_resp}"
        );
        assert!(
            sse_resp.contains("event: end"),
            "SSE should terminate with event: end: {sse_resp}"
        );

        let bb_resp = http_get(addr, &format!("/api/tasks/{task_id}/blackboard"), "").await;
        assert!(
            bb_resp.starts_with("HTTP/1.1 200 OK"),
            "blackboard should return 200: {bb_resp}"
        );
        let bb_body = bb_resp.split("\r\n\r\n").nth(1).expect("bb body");
        let bb_json: Value = serde_json::from_str(bb_body).expect("bb json");
        assert!(bb_json["artifacts"].is_array());
        assert!(bb_json["conflicts"].is_array());

        server.abort();
        let _ = std::fs::remove_dir_all(&temp);
    }
}
