use std::path::Path;
use std::process::{Command, Output};

fn format_command_output(output: &Output, label: &str) -> Result<String, String> {
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let combined = match (stdout.is_empty(), stderr.is_empty()) {
        (false, false) => format!("{}\n{}", stdout, stderr),
        (false, true) => stdout,
        (true, false) => stderr,
        (true, true) => String::new(),
    };

    if output.status.success() {
        Ok(if combined.is_empty() {
            "Execution finished successfully (exit 0)".to_string()
        } else {
            combined
        })
    } else if combined.is_empty() {
        Err(format!("`{}` failed with exit code {:?}", label, output.status.code()))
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
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Ok("Execution completed (empty command, exit 0)".to_string());
    }

    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(trimmed);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("Failed to execute command `{}`: {}", trimmed, e))?;
    format_command_output(&output, trimmed)
}

fn try_run_file_bins(
    file: &str,
    bins: &[&str],
    use_subcommands: bool,
    cwd: Option<&Path>,
) -> Option<Result<String, String>> {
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
        if let Ok(out) = cmd.output() {
            return Some(format_command_output(&out, file));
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

pub(super) fn run_program_command_with_mode(
    prompt: &str,
    files: &[String],
    cwd: Option<&Path>,
    empty_fallback: &str,
    mode: crate::trust::TrustMode,
) -> (String, Result<String, String>) {
    let cmd = if prompt.trim().is_empty() && files.is_empty() {
        empty_fallback
    } else {
        prompt
    };
    let res = match mode {
        crate::trust::TrustMode::Restricted => Err(
            "Blocked: workspace is in Restricted mode (trust workspace or choose Sandbox to run Program cards)".to_string(),
        ),
        crate::trust::TrustMode::Sandbox => {
            let dir = cwd.unwrap_or_else(|| Path::new("."));
            let shell_cmd = if !files.is_empty()
                && (cmd.trim().is_empty()
                    || cmd.trim().eq_ignore_ascii_case("run")
                    || crate::flow_canvas::engine::is_only_files(cmd.trim()))
            {
                format!("sh {}", files.join(" "))
            } else {
                cmd.to_string()
            };
            match crate::sandbox::run_sandboxed_shell(
                dir,
                &shell_cmd,
                &std::collections::HashMap::new(),
                None,
                120,
            ) {
                Ok((0, stdout, stderr)) => {
                    let combined = match (stdout.is_empty(), stderr.is_empty()) {
                        (false, false) => format!("{}\n{}", stdout, stderr),
                        (false, true) => stdout,
                        (true, false) => stderr,
                        (true, true) => "Execution finished successfully (exit 0)".to_string(),
                    };
                    Ok(combined)
                }
                Ok((code, stdout, stderr)) => {
                    let combined = match (stdout.is_empty(), stderr.is_empty()) {
                        (false, false) => format!("{}\n{}", stdout, stderr),
                        (false, true) => stdout,
                        (true, false) => stderr,
                        (true, true) => format!("Sandboxed command exited with code {}", code),
                    };
                    Err(combined)
                }
                Err(err) => Err(err),
            }
        }
        crate::trust::TrustMode::Trusted => execute_file_or_command_in(cmd, files, cwd),
    };
    (cmd.to_string(), res)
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
