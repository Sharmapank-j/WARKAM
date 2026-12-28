//! Project-scoped read and control handles. The executor exclusively owns mutable engine state.
use crate::api::{err_response, ApiResult};
use axum::{
    extract::Path,
    http::{HeaderMap, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    Extension, Json,
};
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
use warkam_core::{EventKind, ExecutionEvent, TaskId, TaskStatus, WarkamError};
use warkam_kernel::{RunControl, WarkamKernel};
use warkam_state::{EventStore, TaskStateStore};

#[derive(Clone, Debug)]
pub struct Live {
    pub state_store: TaskStateStore,
    pub events: EventStore,
    pub status: Arc<Mutex<Value>>,
    pub count: Arc<AtomicUsize>,
    pub active: Arc<watch::Sender<Option<(TaskId, RunControl)>>>,
    pub audit: warkam_security::AuditLedger,
}

impl Live {
    pub fn new(k: &WarkamKernel) -> Self {
        let count = k.state_store.list_tasks().map_or(0, |v| v.len());
        Self {
            state_store: k.state_store.clone(),
            events: k.events.clone(),
            status: Arc::new(Mutex::new(crate::api::snapshot(k))),
            count: Arc::new(AtomicUsize::new(count)),
            active: Arc::new(watch::channel(None).0),
            audit: k.audit.clone(),
        }
    }
    pub fn current(&self) -> Option<TaskId> {
        self.active.borrow().as_ref().map(|(id, _)| id.clone())
    }
    pub fn begin(&self, id: TaskId, control: RunControl) {
        self.count.fetch_add(1, Ordering::Relaxed);
        self.active.send_replace(Some((id, control)));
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
    let Some((active, control)) = changes.borrow_and_update().clone() else {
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

pub fn step(sequence: usize, e: &ExecutionEvent) -> Value {
    let mut v = json!({"sequence":sequence,"kind":e.kind,"source":e.source_subsystem,"timestamp":e.timestamp,"severity":e.severity});
    if e.kind == EventKind::InferenceRouted {
        for key in ["role", "model", "calls", "limit"] {
            v[key] = e.payload[key].clone();
        }
    }
    v
}

pub async fn stream(
    Extension(live): Extension<Live>,
    Path(raw): Path<String>,
    headers: HeaderMap,
) -> Response {
    let id = TaskId::from_raw(raw);
    if let Err(e) = live.state_store.load_task(&id) {
        return err_response(e).into_response();
    }
    let mut cursor = match headers.get("last-event-id") {
        None => 0,
        Some(v) => match v.to_str().ok().and_then(|s| s.parse::<usize>().ok()) {
            Some(n) => n,
            None => return StatusCode::BAD_REQUEST.into_response(),
        },
    };
    match live.events.count(&id) {
        Ok(n) if cursor > n => return StatusCode::GONE.into_response(),
        Err(e) => return err_response(e).into_response(),
        _ => (),
    }
    let (tx, rx) = mpsc::channel::<std::result::Result<Event, Infallible>>(16);
    tokio::spawn(async move {
        // A single durable cursor serves replay and live delivery. No subscribe/replay gap.
        loop {
            let running = live.current().as_ref() == Some(&id);
            let page = match live.events.for_task_since(&id, cursor, 32) {
                Ok(v) => v,
                Err(_) => return,
            };
            let full = page.len() == 32;
            for e in page {
                cursor += 1;
                let event = Event::default()
                    .id(cursor.to_string())
                    .data(step(cursor, &e).to_string());
                if tx.send(Ok(event)).await.is_err() {
                    return;
                }
            }
            if full {
                continue;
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
            tokio::select! { _=tx.closed()=>return, _=tokio::time::sleep(Duration::from_millis(150))=>{} }
        }
    });
    Sse::new(ReceiverStream::new(rx))
        .keep_alive(KeepAlive::default())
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
    kernel.events.append(&ExecutionEvent::new(
        Some(id.clone()),
        warkam_core::EventSeverity::Warn,
        EventKind::WorkUnitFailed,
        "warkam-kernel",
        "Execution interrupted",
        json!({"reason":reason}),
    ))
}
