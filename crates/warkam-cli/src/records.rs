use crate::api::{err_response, ApiResult, SharedKernel};
use axum::{extract::Path, http::StatusCode, Extension, Json};
use serde::Deserialize;
use serde_json::json;
use warkam_core::{TaskId, WarkamError};

fn invalid(reason: &str) -> (StatusCode, Json<serde_json::Value>) {
    err_response(WarkamError::Validation(reason.into()))
}

pub async fn history(Extension(k): Extension<SharedKernel>) -> ApiResult {
    let kernel = k.lock().await;
    let tasks = kernel.state_store.list_tasks().map_err(err_response)?;
    let messages: Vec<_> = tasks
        .iter()
        .filter(|t| t.output_summary.is_some())
        .map(|t| {
            json!({
                "session": t.session_id,
                "id": t.id,
                "objective": t.objective,
                "answer": t.output_summary,
                "created": t.created_at,
                "state": t.current_state,
            })
        })
        .collect();
    Ok((StatusCode::OK, Json(json!({"messages": messages}))))
}

#[derive(Deserialize)]
pub struct Review {
    reviewer: String,
    decision: String,
    basis: String,
    attestation: String,
}

pub async fn review(
    Extension(k): Extension<SharedKernel>,
    Path(id): Path<String>,
    Json(body): Json<Review>,
) -> ApiResult {
    let kernel = k.lock().await;
    kernel
        .emergency_stop
        .check("review")
        .map_err(err_response)?;
    if !matches!(body.decision.as_str(), "concur" | "revise" | "reject")
        || !(2..=96).contains(&body.reviewer.trim().len())
        || !(12..=2000).contains(&body.basis.trim().len())
    {
        return Err(invalid(
            "Provide reviewer, decision and evidence or rationale",
        ));
    }
    let task = kernel
        .state_store
        .list_tasks()
        .map_err(err_response)?
        .into_iter()
        .find(|t| t.id.as_str() == id)
        .ok_or_else(|| invalid("Unknown task"))?;
    let proof = task
        .verified_result
        .ok_or_else(|| invalid("Task has no proof"))?;
    if proof.attestation_sha256 != body.attestation || body.attestation.is_empty() {
        return Err(invalid("Stale proof. Refresh the task before review"));
    }
    kernel.audit.verify_chain().map_err(err_response)?;
    let entry = kernel
        .audit
        .record(
            Some(task.id),
            "local-reviewer-unverified",
            "human.review",
            body.decision,
            json!({"reviewer": body.reviewer, "basis": body.basis, "proof": body.attestation}),
        )
        .map_err(err_response)?;
    Ok((StatusCode::OK, Json(json!(entry))))
}

pub async fn reviews(Extension(k): Extension<SharedKernel>, Path(id): Path<String>) -> ApiResult {
    let kernel = k.lock().await;
    kernel.audit.verify_chain().map_err(err_response)?;
    let task = TaskId::from_raw(id);
    let entries: Vec<_> = kernel
        .audit
        .read_all()
        .map_err(err_response)?
        .into_iter()
        .filter(|e| e.task_id.as_ref() == Some(&task) && e.action == "human.review")
        .collect();
    Ok((StatusCode::OK, Json(json!({"entries": entries}))))
}
