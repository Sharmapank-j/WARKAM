//! Shared atomic JSON persistence and bounded-timeout subprocess execution helpers.

use crate::error::{Result, WarkamError};
use serde::Serialize;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// Atomic write helper (UUID temp file, fsync, rename) to prevent partial snapshot corruption.
/// Cleans up the temp file if writing, syncing, or renaming fails.
pub fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp.{}", uuid::Uuid::new_v4()));
    let bytes = serde_json::to_vec_pretty(value)?;
    let write_res = (|| -> std::io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_data()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(WarkamError::Io(err));
    }
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(WarkamError::Io(err));
    }
    Ok(())
}

/// Runs an external command with a hard wall-clock timeout and temp-file stdout/stderr capture.
/// Using temp files instead of inherited OS pipes prevents Windows daemons (e.g. `adb`) from
/// holding parent stdout/stderr handles open indefinitely.
pub fn run_command_with_timeout(cmd: &mut Command, timeout: Duration) -> Option<Output> {
    let dir = std::env::temp_dir();
    let id = uuid::Uuid::new_v4();
    let out_path = dir.join(format!("warkam_cmd_out_{id}.tmp"));
    let err_path = dir.join(format!("warkam_cmd_err_{id}.tmp"));

    let out_file = fs::File::create(&out_path).ok()?;
    let err_file = fs::File::create(&err_path).ok()?;

    let mut child = match cmd
        .stdin(Stdio::null())
        .stdout(Stdio::from(out_file))
        .stderr(Stdio::from(err_file))
        .spawn()
    {
        Ok(c) => c,
        Err(_) => {
            let _ = fs::remove_file(&out_path);
            let _ = fs::remove_file(&err_path);
            return None;
        }
    };

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };

    let stdout = fs::read(&out_path).unwrap_or_default();
    let stderr = fs::read(&err_path).unwrap_or_default();
    let _ = fs::remove_file(&out_path);
    let _ = fs::remove_file(&err_path);

    status.map(|st| Output {
        status: st,
        stdout,
        stderr,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_json_roundtrips_without_leftover_tmp() {
        let dir = std::env::temp_dir().join(format!("warkam_atomic_{}", uuid::Uuid::new_v4()));
        let target = dir.join("sample.json");
        let val = serde_json::json!({ "ok": true, "n": 42 });
        atomic_write_json(&target, &val).unwrap();
        let read: serde_json::Value = serde_json::from_slice(&fs::read(&target).unwrap()).unwrap();
        assert_eq!(read, val);
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
            .collect();
        assert!(leftovers.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
