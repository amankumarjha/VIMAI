use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::Sender;
use std::thread;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookOutcome {
    pub event: String,
    pub ran_count: usize,
    pub flowgraph_updated: bool,
    pub errors: Vec<String>,
}

/// Runs configured `post_prompt` hooks synchronously.
/// `"builtin:flowgraph"` invokes the built-in generator; any other entry executes via `sh -c`
/// with `VIMAI_HOOK_EVENT`, `VIMAI_WORKSPACE`, and `VIMAI_PROMPT` env vars.
pub fn run_post_prompt_hooks_sync(
    cwd: &Path,
    commands: &[String],
    prompt_label: &str,
) -> HookOutcome {
    let mut ran_count = 0usize;
    let mut flowgraph_updated = false;
    let mut errors = Vec::new();

    for raw in commands {
        let cmd_str = raw.trim();
        if cmd_str.is_empty() {
            continue;
        }
        ran_count += 1;
        if cmd_str == "builtin:flowgraph" {
            match crate::flowgraph::generate_flow_graph(cwd) {
                Ok(_) => flowgraph_updated = true,
                Err(err) => errors.push(err),
            }
            continue;
        }
        let status = Command::new("sh")
            .arg("-c")
            .arg(cmd_str)
            .current_dir(cwd)
            .env("VIMAI_HOOK_EVENT", "post_prompt")
            .env("VIMAI_WORKSPACE", cwd)
            .env("VIMAI_PROMPT", prompt_label)
            .output();
        match status {
            Ok(out) if out.status.success() => {}
            Ok(out) => {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                errors.push(if err.is_empty() {
                    format!("hook '{}' exited {:?}", cmd_str, out.status.code())
                } else {
                    format!("hook '{}': {}", cmd_str, err)
                });
            }
            Err(err) => errors.push(format!("hook '{}': {}", cmd_str, err)),
        }
    }

    HookOutcome {
        event: "post_prompt".to_string(),
        ran_count,
        flowgraph_updated,
        errors,
    }
}

/// Runs `post_prompt` hooks on a background thread and sends the summary to `tx`.
pub fn spawn_post_prompt_hooks(
    cwd: PathBuf,
    commands: Vec<String>,
    prompt_label: String,
    tx: Sender<HookOutcome>,
) {
    if commands.iter().all(|c| c.trim().is_empty()) {
        return;
    }
    thread::spawn(move || {
        let outcome = run_post_prompt_hooks_sync(&cwd, &commands, &prompt_label);
        let _ = tx.send(outcome);
    });
}
