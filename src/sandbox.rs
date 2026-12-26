//! Container-based sandbox launcher mounting only the workspace folder with restricted networking.

use std::collections::HashMap;
use std::env;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub const DEFAULT_SANDBOX_IMAGE: &str = "vimai:prod";
pub const DEFAULT_SANDBOX_NETWORK: &str = "none";

/// Returns `true` when running inside the disposable VIMAI sandbox container (`VIMAI_SANDBOX=1`).
pub fn is_in_sandbox() -> bool {
    env::var("VIMAI_SANDBOX").is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
}

pub fn detect_container_runtime() -> Option<(String, bool)> {
    for bin in ["podman", "docker"] {
        if Command::new(bin)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
        {
            return Some((bin.to_string(), bin == "podman"));
        }
    }
    None
}

pub fn sandbox_image() -> String {
    env::var("VIMAI_SANDBOX_IMAGE")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_SANDBOX_IMAGE.to_string())
}

/// Resolves sandbox network mode (`none` by default). Rejects `host` to preserve isolation.
pub fn sandbox_network() -> Result<String, String> {
    let raw = env::var("VIMAI_SANDBOX_NETWORK")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_SANDBOX_NETWORK.to_string());
    if raw.eq_ignore_ascii_case("host") {
        return Err("VIMAI_SANDBOX_NETWORK=host is rejected in sandbox mode".to_string());
    }
    Ok(raw)
}

#[cfg(unix)]
fn current_uid_gid() -> (u32, u32) {
    // SAFETY: `getuid` and `getgid` are infallible libc getters with no preconditions.
    unsafe { (libc::getuid(), libc::getgid()) }
}

/// Builds strict container `run` args: workspace-only bind mount, no `$HOME`, no `--network=host`.
pub fn build_sandbox_args(
    cwd: &Path,
    is_podman: bool,
    image: &str,
    network: &str,
    command: &[String],
    env_vars: &HashMap<String, String>,
    interactive: bool,
) -> Vec<String> {
    let mut args = vec!["run".to_string(), "--rm".to_string()];
    if interactive {
        args.push("-it".to_string());
        args.push("--pids-limit=512".to_string());
    } else {
        args.push("-i".to_string());
        args.push("--pids-limit=256".to_string());
    }
    args.push(format!("--network={}", network));
    if is_podman {
        args.push("--userns=keep-id".to_string());
        args.push("--security-opt".to_string());
        args.push("label=disable".to_string());
    }
    #[cfg(unix)]
    {
        let (uid, gid) = current_uid_gid();
        args.push("--user".to_string());
        args.push(format!("{}:{}", uid, gid));
    }
    args.push("-e".to_string());
    args.push("HOME=/tmp/vimai-home".to_string());
    args.push("-e".to_string());
    args.push("VIMAI_SANDBOX=1".to_string());
    if interactive {
        args.push("-e".to_string());
        args.push("TERM=xterm-256color".to_string());
        args.push("-e".to_string());
        args.push("COLORTERM=truecolor".to_string());
    }
    let mut sorted_env: Vec<(&String, &String)> = env_vars.iter().collect();
    sorted_env.sort_by_key(|(k, _)| *k);
    for (k, v) in sorted_env {
        args.push("-e".to_string());
        args.push(format!("{}={}", k, v));
    }
    let cwd_str = cwd.to_string_lossy();
    let mount_suffix = if is_podman { ":z" } else { "" };
    args.push("-v".to_string());
    args.push(format!("{}:{}{}", cwd_str, cwd_str, mount_suffix));
    args.push("-w".to_string());
    args.push(cwd_str.to_string());
    args.push(image.to_string());
    args.extend(command.iter().cloned());
    args
}

/// Runs a shell command inside the isolated container sandbox with deadlock-free pipe handling.
pub fn run_sandboxed_shell(
    cwd: &Path,
    command: &str,
    env_vars: &HashMap<String, String>,
    stdin_bytes: Option<&[u8]>,
    timeout_secs: u64,
) -> Result<(i32, String, String), String> {
    let (runtime, is_podman) = detect_container_runtime()
        .ok_or("No container runtime found (install podman or docker for sandbox execution)")?;
    let network = sandbox_network()?;
    let image = sandbox_image();
    let cmd_vec = vec!["sh".to_string(), "-c".to_string(), command.to_string()];
    let args = build_sandbox_args(cwd, is_podman, &image, &network, &cmd_vec, env_vars, false);

    let mut child = Command::new(&runtime)
        .args(&args)
        .stdin(if stdin_bytes.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to start sandbox via {}: {}", runtime, e))?;

    let stdin_handle = stdin_bytes.and_then(|bytes| {
        let data = bytes.to_vec();
        child.stdin.take().map(|mut stdin| {
            thread::spawn(move || {
                let _ = stdin.write_all(&data);
            })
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
                if let Some(h) = stdin_handle { let _ = h.join(); }
                if let Some(h) = stdout_handle { let _ = h.join(); }
                if let Some(h) = stderr_handle { let _ = h.join(); }
                return Err(format!("Sandboxed command timed out after {}s", timeout_secs));
            }
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            Err(e) => return Err(format!("Sandbox wait error: {}", e)),
        }
    };

    if let Some(h) = stdin_handle { let _ = h.join(); }
    let stdout_bytes = stdout_handle.and_then(|h| h.join().ok()).unwrap_or_default();
    let stderr_bytes = stderr_handle.and_then(|h| h.join().ok()).unwrap_or_default();
    Ok((
        status.code().unwrap_or(-1),
        String::from_utf8_lossy(&stdout_bytes).trim().to_string(),
        String::from_utf8_lossy(&stderr_bytes).trim().to_string(),
    ))
}

/// Launches the full `vimai` TUI inside the isolated sandbox container (workspace-only, no `$HOME`).
pub fn launch_sandboxed_app(cwd: &Path, extra_args: &[String]) -> Result<(), String> {
    let (runtime, is_podman) = detect_container_runtime()
        .ok_or("No container runtime found (install podman or docker for --sandbox)")?;
    let network = sandbox_network()?;
    let image = sandbox_image();
    let mut cmd_vec = vec!["vimai".to_string()];
    cmd_vec.extend(extra_args.iter().cloned());
    let args = build_sandbox_args(cwd, is_podman, &image, &network, &cmd_vec, &HashMap::new(), true);

    let status = Command::new(&runtime)
        .args(&args)
        .status()
        .map_err(|e| format!("Failed to launch sandbox via {}: {}", runtime, e))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "Sandbox exited with status {:?} (build the image first with `make prod`)",
            status.code()
        ))
    }
}
