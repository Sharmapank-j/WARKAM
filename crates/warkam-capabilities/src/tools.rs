//! Sandboxed Universal Tool Engine (15) and Programmatic Execution Engine (16).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use warkam_core::{PermissionScope, Result, WarkamError};
use warkam_security::{PathGuard, PermissionEngine};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecutionResult {
    pub capability_id: String,
    pub succeeded: bool,
    pub output: Value,
    pub evidence_digest: String,
    pub summary: String,
}

#[derive(Debug, Clone)]
pub struct ToolExecutor {
    pub permission_engine: PermissionEngine,
    flaky_attempts: Arc<Mutex<HashMap<String, u32>>>,
}

impl ToolExecutor {
    pub fn new(permission_engine: PermissionEngine) -> Self {
        Self {
            permission_engine,
            flaky_attempts: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn execute(
        &self,
        capability_id: &str,
        args: &Value,
        workspace_root: &Path,
        granted: &[PermissionScope],
    ) -> Result<ToolExecutionResult> {
        let output = match capability_id {
            "fs.list" => {
                let rel = args.get("path").and_then(Value::as_str).unwrap_or(".");
                let target = PathGuard::contain(workspace_root, Path::new(rel))?;
                self.permission_engine
                    .enforce(granted, &PermissionScope::FsRead(target.clone()))?;
                let mut entries = Vec::new();
                for entry in fs::read_dir(&target)? {
                    let entry = entry?;
                    entries.push(entry.file_name().to_string_lossy().to_string());
                }
                entries.sort();
                json!({"path": target, "entries": entries})
            }
            "fs.read" => {
                let rel = args.get("path").and_then(Value::as_str).ok_or_else(|| {
                    WarkamError::Validation("fs.read requires 'path'".to_string())
                })?;
                let target = PathGuard::contain(workspace_root, Path::new(rel))?;
                self.permission_engine
                    .enforce(granted, &PermissionScope::FsRead(target.clone()))?;
                let content = fs::read_to_string(&target)?;
                json!({"path": target, "bytes": content.len(), "content": content})
            }
            "fs.write" => {
                let rel = args.get("path").and_then(Value::as_str).ok_or_else(|| {
                    WarkamError::Validation("fs.write requires 'path'".to_string())
                })?;
                let content = args.get("content").and_then(Value::as_str).ok_or_else(|| {
                    WarkamError::Validation("fs.write requires 'content'".to_string())
                })?;
                let target = PathGuard::contain(workspace_root, Path::new(rel))?;
                self.permission_engine
                    .enforce(granted, &PermissionScope::FsWrite(target.clone()))?;
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(&target, content.as_bytes())?;
                json!({"path": target, "bytes_written": content.len()})
            }
            "fs.delete" => {
                let rel = args.get("path").and_then(Value::as_str).ok_or_else(|| {
                    WarkamError::Validation("fs.delete requires 'path'".to_string())
                })?;
                let target = PathGuard::contain(workspace_root, Path::new(rel))?;
                self.permission_engine
                    .enforce(granted, &PermissionScope::FsDelete(target.clone()))?;
                if target.exists() {
                    fs::remove_file(&target)?;
                }
                json!({"path": target, "deleted": true})
            }
            "compute.sha256" => {
                let text = args.get("text").and_then(Value::as_str).unwrap_or("");
                let mut h = Sha256::new();
                h.update(text.as_bytes());
                json!({"sha256": hex::encode(h.finalize()), "bytes": text.len()})
            }
            "compute.eval_math" => {
                let expr = args.get("expr").and_then(Value::as_str).ok_or_else(|| {
                    WarkamError::Validation("eval_math requires 'expr'".to_string())
                })?;
                let result = eval_safe_arith(expr)?;
                json!({"expr": expr, "result": result})
            }
            "json.inspect" => {
                let raw = args.get("json").and_then(Value::as_str).unwrap_or("{}");
                let parsed: Value = serde_json::from_str(raw)?;
                let keys: Vec<String> = parsed
                    .as_object()
                    .map(|m| m.keys().cloned().collect())
                    .unwrap_or_default();
                json!({"valid": true, "top_level_keys": keys})
            }
            "text.analyze" => {
                let text = args.get("text").and_then(Value::as_str).unwrap_or("");
                let words = text.split_whitespace().count();
                let lines = text.lines().count();
                let numbers: Vec<String> = text
                    .split_whitespace()
                    .filter(|w| w.chars().any(|c| c.is_ascii_digit()))
                    .map(str::to_string)
                    .collect();
                json!({"words": words, "lines": lines, "chars": text.len(), "numeric_tokens": numbers})
            }
            "env.probe_os" => {
                self.permission_engine
                    .enforce(granted, &PermissionScope::EnvironmentDiscover)?;
                json!({
                    "os": std::env::consts::OS,
                    "arch": std::env::consts::ARCH,
                    "family": std::env::consts::FAMILY,
                })
            }
            "sim.flaky_probe" => {
                let key = args
                    .get("key")
                    .and_then(Value::as_str)
                    .unwrap_or("default")
                    .to_string();
                let fail_times = args.get("fail_times").and_then(Value::as_u64).unwrap_or(1) as u32;
                let mut map = self.flaky_attempts.lock().map_err(|_| {
                    WarkamError::CapabilityFailed("flaky lock poisoned".to_string())
                })?;
                let count = map.entry(key.clone()).or_insert(0);
                *count += 1;
                if *count <= fail_times {
                    return Err(WarkamError::CapabilityFailed(format!(
                        "transient simulated failure on attempt {count}/{fail_times} for '{key}'"
                    )));
                }
                json!({"key": key, "recovered_on_attempt": *count})
            }
            other => {
                return Err(WarkamError::CapabilityMissing(format!(
                    "tool '{other}' is not registered in Universal Tool Engine"
                )));
            }
        };

        let serialized = serde_json::to_vec(&output)?;
        let mut h = Sha256::new();
        h.update(&serialized);
        let evidence_digest = hex::encode(h.finalize());

        Ok(ToolExecutionResult {
            capability_id: capability_id.to_string(),
            succeeded: true,
            summary: format!(
                "tool '{capability_id}' succeeded (digest {}..)",
                &evidence_digest[..12]
            ),
            output,
            evidence_digest,
        })
    }
}

/// Deterministic compiled pipeline eliminating unnecessary LLM inference calls (Subsystem 16).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineStep {
    pub id: String,
    pub capability_id: String,
    pub args: Value,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProgrammaticPipeline {
    pub name: String,
    pub steps: Vec<PipelineStep>,
}

impl ProgrammaticPipeline {
    pub fn execute_all(
        &self,
        executor: &ToolExecutor,
        workspace_root: &Path,
        granted: &[PermissionScope],
    ) -> Result<Vec<ToolExecutionResult>> {
        let mut results = Vec::new();
        for step in &self.steps {
            let res = executor.execute(&step.capability_id, &step.args, workspace_root, granted)?;
            results.push(res);
        }
        Ok(results)
    }
}

fn eval_safe_arith(expr: &str) -> Result<f64> {
    let bytes = expr.as_bytes();
    let mut pos = 0usize;
    fn skip(b: &[u8], p: &mut usize) {
        while *p < b.len() && b[*p].is_ascii_whitespace() {
            *p += 1;
        }
    }
    fn parse_e(b: &[u8], p: &mut usize) -> Result<f64> {
        let mut v = parse_t(b, p)?;
        loop {
            skip(b, p);
            match b.get(*p) {
                Some(b'+') => {
                    *p += 1;
                    v += parse_t(b, p)?;
                }
                Some(b'-') => {
                    *p += 1;
                    v -= parse_t(b, p)?;
                }
                _ => return Ok(v),
            }
        }
    }
    fn parse_t(b: &[u8], p: &mut usize) -> Result<f64> {
        let mut v = parse_f(b, p)?;
        loop {
            skip(b, p);
            match b.get(*p) {
                Some(b'*') => {
                    *p += 1;
                    v *= parse_f(b, p)?;
                }
                Some(b'/') => {
                    *p += 1;
                    let r = parse_f(b, p)?;
                    if r == 0.0 {
                        return Err(WarkamError::Validation("division by zero".to_string()));
                    }
                    v /= r;
                }
                _ => return Ok(v),
            }
        }
    }
    fn parse_f(b: &[u8], p: &mut usize) -> Result<f64> {
        skip(b, p);
        if b.get(*p) == Some(&b'(') {
            *p += 1;
            let v = parse_e(b, p)?;
            skip(b, p);
            if b.get(*p) != Some(&b')') {
                return Err(WarkamError::Validation("missing ')'".to_string()));
            }
            *p += 1;
            return Ok(v);
        }
        let s = *p;
        while *p < b.len()
            && (b[*p].is_ascii_digit() || b[*p] == b'.' || (s == *p && b[*p] == b'-'))
        {
            *p += 1;
        }
        let tok = std::str::from_utf8(&b[s..*p])
            .map_err(|_| WarkamError::Validation("invalid number utf8".to_string()))?;
        tok.parse::<f64>()
            .map_err(|_| WarkamError::Validation(format!("invalid number '{tok}'")))
    }
    let val = parse_e(bytes, &mut pos)?;
    skip(bytes, &mut pos);
    if pos != bytes.len() {
        return Err(WarkamError::Validation(format!(
            "unexpected token in '{expr}'"
        )));
    }
    Ok(val)
}

#[cfg(test)]
mod tests {
    use super::*;
    use warkam_security::{EmergencyStop, ProtectedPolicyKernel};

    #[test]
    fn sandboxed_fs_tools_allow_inside_and_reject_outside() {
        let dir = std::env::temp_dir().join(format!("warkam_tools_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let engine = PermissionEngine::new(ProtectedPolicyKernel::default(), EmergencyStop::new());
        let exec = ToolExecutor::new(engine);
        let granted = vec![PermissionScope::FsWrite(dir.clone())];

        let wr = exec
            .execute(
                "fs.write",
                &json!({"path": "note.txt", "content": "hello warkam"}),
                &dir,
                &granted,
            )
            .unwrap();
        assert!(wr.succeeded);
        let rd = exec
            .execute("fs.read", &json!({"path": "note.txt"}), &dir, &granted)
            .unwrap();
        assert_eq!(rd.output["content"], "hello warkam");

        // Attempt path escape — MUST be rejected.
        assert!(exec
            .execute(
                "fs.read",
                &json!({"path": "../../secret.txt"}),
                &dir,
                &granted
            )
            .is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
