//! Opt-in, zero-execution isolated Python AST syntax checker for Observer verification.
//!
//! Runs `python -I -S -B -c "import ast,sys; ast.parse(sys.stdin.read())"` with:
//! - cleared environment (`env_clear()`) so secrets/API keys are never exposed
//! - isolated mode (`-I`), no `site` (`-S`), no `.pyc` bytecode writes (`-B`)
//! - strict stdin-only input (never writes temp files, never imports, executes, or evaluates code)
//! - 128 KiB input limit and hard 3-second deadline with process kill on timeout.
//!
//! Callers must only invoke this when the user explicitly opted in.

use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const MAX_PYTHON_BYTES: usize = 128 * 1024;
const AST_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_STDERR_BYTES: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum PythonAstStatus {
    Ok,
    SyntaxError { message: String },
    Unavailable,
    SkippedTooLarge,
    TimedOut,
}

fn find_python_bin() -> Option<&'static str> {
    for bin in ["python", "python3"] {
        let ok = Command::new(bin)
            .args(["-I", "-S", "-B", "-c", "pass"])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if ok {
            return Some(bin);
        }
    }
    None
}

/// Parses Python source strictly into an AST inside an isolated subprocess with zero code execution.
pub fn check_python_ast(code: &str) -> PythonAstStatus {
    if code.len() > MAX_PYTHON_BYTES {
        return PythonAstStatus::SkippedTooLarge;
    }
    let Some(bin) = find_python_bin() else {
        return PythonAstStatus::Unavailable;
    };

    let script = "import ast,sys; ast.parse(sys.stdin.read(), filename='<generated>')";
    let mut child = match Command::new(bin)
        .args(["-I", "-S", "-B", "-c", script])
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return PythonAstStatus::Unavailable,
    };

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(code.as_bytes());
        // Drop stdin immediately to signal EOF.
    }

    let start = Instant::now();
    let exit_status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if start.elapsed() >= AST_TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    return PythonAstStatus::TimedOut;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return PythonAstStatus::Unavailable;
            }
        }
    };

    match exit_status {
        Some(st) if st.success() => PythonAstStatus::Ok,
        Some(_) => {
            let mut buf = Vec::with_capacity(MAX_STDERR_BYTES);
            if let Some(mut stderr) = child.stderr.take() {
                let mut limited = stderr.by_ref().take(MAX_STDERR_BYTES as u64);
                let _ = limited.read_to_end(&mut buf);
            }
            let raw = String::from_utf8_lossy(&buf);
            let msg = raw
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("Python SyntaxError")
                .trim()
                .chars()
                .take(240)
                .collect::<String>();
            let line_hint = raw
                .lines()
                .find(|l| l.contains("<generated>") && l.contains("line "))
                .or_else(|| raw.lines().rev().find(|l| l.contains("line ")))
                .map(|l| l.trim().chars().take(120).collect::<String>());
            let full = match line_hint {
                Some(lh) if !msg.contains("line ") => format!("{msg} ({lh})"),
                _ => msg,
            };
            PythonAstStatus::SyntaxError { message: full }
        }
        None => PythonAstStatus::Unavailable,
    }
}

/// Extracts closed Python fenced blocks and validates each with `check_python_ast`.
pub fn inspect_python_blocks_ast(text: &str) -> Vec<String> {
    let mut warnings = Vec::new();
    let mut in_fence = false;
    let mut lang = String::new();
    let mut body = String::new();
    let mut block_idx = 0usize;

    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("```") {
            if !in_fence {
                in_fence = true;
                lang = rest
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                body.clear();
            } else {
                if lang == "python" || lang == "py" {
                    block_idx += 1;
                    if let PythonAstStatus::SyntaxError { message } = check_python_ast(&body) {
                        warnings.push(format!("Python block #{block_idx}: {message}"));
                    }
                }
                in_fence = false;
                lang.clear();
                body.clear();
            }
        } else if in_fence {
            body.push_str(line);
            body.push('\n');
        }
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_good_python_and_catches_syntax_error() {
        let ok = check_python_ast("def add(a, b):\n    return a + b\n");
        if ok == PythonAstStatus::Unavailable {
            return;
        }
        assert_eq!(ok, PythonAstStatus::Ok);

        let broken = "from collections import Counter\nx = sorted((p, c) for (p, c) in Counter(p for _, _, p, _, _).most_common(5))\n";
        match check_python_ast(broken) {
            PythonAstStatus::SyntaxError { message } => {
                assert!(
                    message.to_ascii_lowercase().contains("syntaxerror"),
                    "{message}"
                );
                assert!(message.contains("line 2"), "{message}");
            }
            other => panic!("expected SyntaxError, got {other:?}"),
        }
    }

    #[test]
    fn never_executes_side_effects_during_ast_parse() {
        let stamp = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
        let sentinel = std::env::temp_dir().join(format!(
            "warkam_ast_must_not_exist_{}_{}.txt",
            std::process::id(),
            stamp
        ));
        let payload = format!("open(r'{}', 'w').write('executed')\n", sentinel.display());
        let res = check_python_ast(&payload);
        assert!(matches!(
            res,
            PythonAstStatus::Ok | PythonAstStatus::Unavailable
        ));
        assert!(!sentinel.exists(), "AST check must NEVER execute code!");
    }

    #[test]
    fn inspects_fenced_python_blocks_only() {
        let md = "Text\n```html\n<div>ok</div>\n```\n```python\ndef broken(:\n    pass\n```\n";
        let warns = inspect_python_blocks_ast(md);
        if find_python_bin().is_some() {
            assert_eq!(warns.len(), 1);
            assert!(warns[0].contains("Python block #1"));
        }
    }
}
