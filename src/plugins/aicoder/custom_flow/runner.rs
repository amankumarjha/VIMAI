use std::io::Read;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const DEFAULT_FLOW_COMMAND_TIMEOUT_SECS: u64 = 60;
const MAX_FLOW_OUTPUT_BYTES: usize = 1024 * 1024;
const READER_JOIN_GRACE: Duration = Duration::from_millis(500);

struct LimitedOutput {
    status: Option<ExitStatus>,
    stdout: String,
    stderr: String,
    timed_out: bool,
}

fn configured_flow_timeout() -> Duration {
    let secs = std::env::var("VIMAI_FLOW_TIMEOUT_SECS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(|s| s.clamp(1, 600))
        .unwrap_or(DEFAULT_FLOW_COMMAND_TIMEOUT_SECS);
    Duration::from_secs(secs)
}

fn spawn_bounded_reader<R: Read + Send + 'static>(
    mut reader: R,
    max_bytes: usize,
) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut collected = Vec::new();
        let mut truncated = false;
        let mut buf = [0u8; 8192];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            if collected.len() < max_bytes {
                let remaining = max_bytes - collected.len();
                let take = remaining.min(n);
                collected.extend_from_slice(&buf[..take]);
                if take < n {
                    truncated = true;
                }
            } else {
                truncated = true;
            }
        }
        let mut text = String::from_utf8_lossy(&collected).trim().to_string();
        if truncated {
            text.push_str(&format!("\n... [output truncated at {} bytes]", max_bytes));
        }
        let _ = tx.send(text);
    });
    rx
}

fn run_command_with_limits(
    cmd: &mut Command,
    timeout: Duration,
    max_bytes: usize,
) -> std::io::Result<LimitedOutput> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }

    let mut child = cmd.spawn()?;
    let stdout_rx = child
        .stdout
        .take()
        .map(|r| spawn_bounded_reader(r, max_bytes));
    let stderr_rx = child
        .stderr
        .take()
        .map(|r| spawn_bounded_reader(r, max_bytes));

    let start = Instant::now();
    let (status, timed_out) = loop {
        match child.try_wait()? {
            Some(status) => break (Some(status), false),
            None if start.elapsed() >= timeout => {
                #[cfg(unix)]
                {
                    let _ = Command::new("kill")
                        .args(["-9", &format!("-{}", child.id())])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
                let _ = child.kill();
                let _ = child.wait();
                break (None, true);
            }
            None => thread::sleep(Duration::from_millis(20)),
        }
    };

    let stdout = stdout_rx
        .and_then(|rx| rx.recv_timeout(READER_JOIN_GRACE).ok())
        .unwrap_or_default();
    let stderr = stderr_rx
        .and_then(|rx| rx.recv_timeout(READER_JOIN_GRACE).ok())
        .unwrap_or_default();

    Ok(LimitedOutput {
        status,
        stdout,
        stderr,
        timed_out,
    })
}

fn format_command_output(output: &LimitedOutput, label: &str, timeout: Duration) -> Result<String, String> {
    let combined = match (output.stdout.is_empty(), output.stderr.is_empty()) {
        (false, false) => format!("{}\n{}", output.stdout, output.stderr),
        (false, true) => output.stdout.clone(),
        (true, false) => output.stderr.clone(),
        (true, true) => String::new(),
    };

    if output.timed_out {
        return Err(if combined.is_empty() {
            format!("`{}` timed out after {}s", label, timeout.as_secs().max(1))
        } else {
            format!(
                "`{}` timed out after {}s\n{}",
                label,
                timeout.as_secs().max(1),
                combined
            )
        });
    }

    let Some(status) = output.status else {
        return Err(format!("`{}` exited without status", label));
    };

    if status.success() {
        Ok(if combined.is_empty() {
            "Execution finished successfully (exit 0)".to_string()
        } else {
            combined
        })
    } else if combined.is_empty() {
        Err(format!("`{}` failed with exit code {:?}", label, status.code()))
    } else {
        Err(combined)
    }
}

/// Executes any terminal command via the system shell.
pub fn execute_terminal_command(command: &str) -> Result<String, String> {
    execute_terminal_command_in(command, None)
}

pub(super) fn execute_terminal_command_in(
    command: &str,
    cwd: Option<&Path>,
) -> Result<String, String> {
    execute_terminal_command_with_limits(command, cwd, configured_flow_timeout(), MAX_FLOW_OUTPUT_BYTES)
}

fn execute_terminal_command_with_limits(
    command: &str,
    cwd: Option<&Path>,
    timeout: Duration,
    max_bytes: usize,
) -> Result<String, String> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Ok("Execution completed (empty command, exit 0)".to_string());
    }

    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(trimmed);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }

    let output = run_command_with_limits(&mut cmd, timeout, max_bytes)
        .map_err(|e| format!("Failed to execute command `{}`: {}", trimmed, e))?;
    format_command_output(&output, trimmed, timeout)
}

fn try_run_file_bins(
    file: &str,
    bins: &[&str],
    use_subcommands: bool,
    cwd: Option<&Path>,
) -> Option<Result<String, String>> {
    let timeout = configured_flow_timeout();
    for &bin in bins {
        let mut cmd = Command::new(bin);
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }
        if use_subcommands && bin == "npx" {
            cmd.arg("tsx").arg(file);
        } else if use_subcommands && bin == "deno" {
            cmd.arg("run").arg(file);
        } else {
            cmd.arg(file);
        }
        if let Ok(out) = run_command_with_limits(&mut cmd, timeout, MAX_FLOW_OUTPUT_BYTES) {
            return Some(format_command_output(&out, file, timeout));
        }
    }
    None
}

fn run_single_file(file: &str, cwd: Option<&Path>) -> Result<String, String> {
    let ext = Path::new(file)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase();

    let attempted = match ext.as_str() {
        "py" => try_run_file_bins(file, &["python3", "python"], false, cwd),
        "js" | "mjs" | "cjs" => try_run_file_bins(file, &["node", "bun", "deno"], false, cwd),
        "ts" | "tsx" | "jsx" => {
            try_run_file_bins(file, &["bun", "npx", "deno", "ts-node"], true, cwd)
        }
        "sh" | "bash" => try_run_file_bins(file, &["bash", "sh"], false, cwd),
        _ => None,
    };

    attempted.unwrap_or_else(|| execute_terminal_command_in(file, cwd))
}

/// Executes any terminal command, or runs attached/shorthand files (`Run <file...>`).
pub fn execute_file_or_command(command: &str, files: &[String]) -> Result<String, String> {
    execute_file_or_command_in(command, files, None)
}

pub(super) fn execute_file_or_command_in(
    command: &str,
    files: &[String],
    cwd: Option<&Path>,
) -> Result<String, String> {
    let trimmed = command.trim();
    let run_rest = trimmed
        .strip_prefix("Run ")
        .or_else(|| trimmed.strip_prefix("run "))
        .map(str::trim);

    // Only treat as file-launcher shorthand when `Run <files>` or bare file paths were entered;
    // any general command mentioning files (e.g. `cat Cargo.toml`, `python3 a.py --flag`) runs via shell.
    let is_file_shorthand = match run_rest {
        Some(rest) => rest.is_empty() || crate::flow_canvas::engine::is_only_files(rest),
        None if trimmed.is_empty() => !files.is_empty(),
        None => crate::flow_canvas::engine::is_only_files(trimmed),
    };

    if !is_file_shorthand {
        return execute_terminal_command_in(trimmed, cwd);
    }

    let mut target_files: Vec<String> = files.to_vec();
    if target_files.is_empty() {
        let source = run_rest.unwrap_or(trimmed);
        target_files = crate::flow_canvas::engine::extract_files_from_text(source);
    }

    if target_files.is_empty() {
        return Ok("Execution completed (no files specified, exit 0)".to_string());
    }

    let mut outputs = Vec::new();
    for file in &target_files {
        let run_result = run_single_file(file, cwd)?;
        outputs.push(format!("▶ [{}]\n{}", file, run_result));
    }

    Ok(outputs.join("\n\n"))
}

/// Determines truthiness of condition outputs.
pub fn evaluate_condition_truthiness(output: &str) -> bool {
    let lower = output.trim().to_lowercase();
    if lower.contains("false")
        || lower.contains("failed")
        || lower.contains("error")
        || lower == "0"
        || lower == "no"
    {
        return false;
    }
    if lower.contains("true")
        || lower.contains("pass")
        || lower.contains("success")
        || lower.contains("yes")
        || lower == "1"
    {
        return true;
    }
    !output.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_times_out_cleanly() {
        let err = execute_terminal_command_with_limits(
            "sleep 10",
            None,
            Duration::from_millis(200),
            1024,
        )
        .unwrap_err();
        assert!(err.contains("timed out"), "Expected timeout error, got: {}", err);
    }

    #[test]
    fn command_output_is_bounded() {
        let out = execute_terminal_command_with_limits(
            "printf '%0.sA' $(seq 1 1024)",
            None,
            Duration::from_secs(5),
            128,
        )
        .unwrap();
        assert!(
            out.contains("[output truncated at 128 bytes]"),
            "Expected truncation notice, got len={}",
            out.len()
        );
    }
}
