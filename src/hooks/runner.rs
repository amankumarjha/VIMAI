use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use super::HookOutcome;
use crate::trust::TrustMode;

pub(super) fn run_command_with_mode(
    cwd: &Path,
    cmd_str: &str,
    event_name: &str,
    payload: &Value,
    timeout_secs: u64,
    mode: TrustMode,
) -> Result<(i32, String, String), String> {
    match mode {
        TrustMode::Restricted => Err(
            "Workspace not trusted (Restricted mode) — shell hook skipped".to_string(),
        ),
        TrustMode::Sandbox => {
            let mut env_vars = HashMap::new();
            env_vars.insert("CLAUDE_PROJECT_DIR".to_string(), cwd.to_string_lossy().to_string());
            env_vars.insert("VIMAI_HOOK_EVENT".to_string(), event_name.to_string());
            env_vars.insert("VIMAI_WORKSPACE".to_string(), cwd.to_string_lossy().to_string());
            if let Some(prompt) = payload.get("prompt").and_then(Value::as_str) {
                env_vars.insert("VIMAI_PROMPT".to_string(), prompt.to_string());
            }
            let bytes = serde_json::to_vec(payload).unwrap_or_default();
            crate::sandbox::run_sandboxed_shell(cwd, cmd_str, &env_vars, Some(&bytes), timeout_secs)
        }
        TrustMode::Trusted => run_single_command(cwd, cmd_str, event_name, payload, timeout_secs),
    }
}

pub(super) fn matcher_matches(matcher: Option<&str>, target: Option<&str>) -> bool {
    let Some(pattern) = matcher.map(str::trim).filter(|s| !s.is_empty() && *s != "*") else {
        return true;
    };
    let Some(subject) = target else {
        return true;
    };
    static CACHE: OnceLock<Mutex<HashMap<String, Option<Regex>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut map) = cache.lock() {
        let compiled = map
            .entry(pattern.to_string())
            .or_insert_with(|| Regex::new(pattern).ok());
        return match compiled {
            Some(re) => re.is_match(subject),
            None => pattern.split('|').any(|p| p.trim() == subject),
        };
    }
    pattern.split('|').any(|p| p.trim() == subject)
}

/// Runs a hook command with concurrent stdin/stdout/stderr threads so large payloads never deadlock pipes.
pub(super) fn run_single_command(
    cwd: &Path,
    cmd_str: &str,
    event_name: &str,
    payload: &Value,
    timeout_secs: u64,
) -> Result<(i32, String, String), String> {
    let mut cmd = Command::new("sh");
    cmd.arg("-c")
        .arg(cmd_str)
        .current_dir(cwd)
        .env("CLAUDE_PROJECT_DIR", cwd)
        .env("VIMAI_HOOK_EVENT", event_name)
        .env("VIMAI_WORKSPACE", cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(prompt) = payload.get("prompt").and_then(Value::as_str) {
        cmd.env("VIMAI_PROMPT", prompt);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("hook '{}': {}", cmd_str, e))?;

    let stdin_handle = child.stdin.take().map(|mut stdin| {
        let bytes = serde_json::to_vec(payload).unwrap_or_default();
        thread::spawn(move || {
            let _ = stdin.write_all(&bytes);
        })
    });
    let stdout_handle = child.stdout.take().map(|mut stdout| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = stdout.read_to_end(&mut buf);
            buf
        })
    });
    let stderr_handle = child.stderr.take().map(|mut stderr| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = stderr.read_to_end(&mut buf);
            buf
        })
    });

    let deadline = Instant::now() + Duration::from_secs(timeout_secs.clamp(1, 300));
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                if let Some(h) = stdin_handle {
                    let _ = h.join();
                }
                if let Some(h) = stdout_handle {
                    let _ = h.join();
                }
                if let Some(h) = stderr_handle {
                    let _ = h.join();
                }
                return Err(format!("hook '{}' timed out after {}s", cmd_str, timeout_secs));
            }
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            Err(err) => return Err(format!("hook '{}': {}", cmd_str, err)),
        }
    };

    if let Some(h) = stdin_handle {
        let _ = h.join();
    }
    let stdout_bytes = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let stderr_bytes = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    Ok((
        status.code().unwrap_or(-1),
        String::from_utf8_lossy(&stdout_bytes).trim().to_string(),
        String::from_utf8_lossy(&stderr_bytes).trim().to_string(),
    ))
}

pub(super) fn apply_hook_json(stdout: &str, outcome: &mut HookOutcome) {
    let Ok(val) = serde_json::from_str::<Value>(stdout) else {
        return;
    };
    if val.get("continue").and_then(Value::as_bool) == Some(false) {
        outcome.blocked = true;
        outcome.reason = val
            .get("stopReason")
            .or_else(|| val.get("reason"))
            .and_then(Value::as_str)
            .map(str::to_string);
    }
    if val.get("decision").and_then(Value::as_str) == Some("block") {
        outcome.blocked = true;
        outcome.reason = val.get("reason").and_then(Value::as_str).map(str::to_string);
    }
    if let Some(specific) = val.get("hookSpecificOutput") {
        if specific.get("permissionDecision").and_then(Value::as_str) == Some("deny") {
            outcome.blocked = true;
            outcome.reason = specific
                .get("permissionDecisionReason")
                .and_then(Value::as_str)
                .map(str::to_string);
        }
        if let Some(updated) = specific.get("updatedInput") {
            outcome.updated_input = Some(updated.clone());
        }
        if let Some(ctx) = specific.get("additionalContext").and_then(Value::as_str) {
            if !ctx.trim().is_empty() {
                outcome.additional_context = Some(ctx.to_string());
            }
        }
    }
}
