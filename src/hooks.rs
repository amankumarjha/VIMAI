mod runner;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;

use runner::{apply_hook_json, matcher_matches, run_command_with_mode};
use crate::trust::TrustMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HookEvent {
    UserPromptSubmit,
    PreToolUse,
    PostToolUse,
    Stop,
    SubagentStart,
    SubagentStop,
}

impl HookEvent {
    pub fn as_str(self) -> &'static str {
        match self {
            HookEvent::UserPromptSubmit => "UserPromptSubmit",
            HookEvent::PreToolUse => "PreToolUse",
            HookEvent::PostToolUse => "PostToolUse",
            HookEvent::Stop => "Stop",
            HookEvent::SubagentStart => "SubagentStart",
            HookEvent::SubagentStop => "SubagentStop",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HookCommand {
    #[serde(rename = "type", default = "default_cmd_type")]
    pub hook_type: String,
    pub command: String,
    #[serde(default)]
    pub timeout: Option<u64>,
}

fn default_cmd_type() -> String {
    "command".to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HookMatcherGroup {
    #[serde(default)]
    pub matcher: Option<String>,
    #[serde(default)]
    pub hooks: Vec<HookCommand>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClaudeSettingsFile {
    #[serde(default)]
    pub hooks: std::collections::HashMap<String, Vec<HookMatcherGroup>>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HookContext {
    pub prompt: Option<String>,
    pub tool_name: Option<String>,
    pub tool_input: Option<Value>,
    pub tool_response: Option<Value>,
    pub agent_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HookOutcome {
    pub event: String,
    pub ran_count: usize,
    pub blocked: bool,
    pub reason: Option<String>,
    pub updated_input: Option<Value>,
    pub additional_context: Option<String>,
    pub flowgraph_updated: bool,
    pub errors: Vec<String>,
}

impl HookOutcome {
    fn empty(event: &str) -> Self {
        Self { event: event.to_string(), ran_count: 0, blocked: false, reason: None, updated_input: None, additional_context: None, flowgraph_updated: false, errors: Vec::new() }
    }
}

/// Loads `.claude/settings.json` (and `.claude/settings.local.json` overlay) if present.
pub fn load_claude_hooks(cwd: &Path, event: HookEvent) -> Vec<HookMatcherGroup> {
    let mut groups = Vec::new();
    for rel in [".claude/settings.json", ".claude/settings.local.json"] {
        if let Ok(raw) = fs::read_to_string(cwd.join(rel)) {
            if let Ok(parsed) = serde_json::from_str::<ClaudeSettingsFile>(&raw) {
                if let Some(found) = parsed.hooks.get(event.as_str()) { groups.extend(found.iter().cloned()); }
            }
        }
    }
    groups
}

/// Runs all matching `.claude/settings.json` hooks for `event` synchronously (Trusted mode).
/// Exit code `2` or JSON `deny`/`block` stops execution; `updatedInput` rewrites tool inputs.
pub fn run_hook_event(cwd: &Path, event: HookEvent, ctx: &HookContext) -> HookOutcome {
    run_hook_event_with_mode(cwd, event, ctx, TrustMode::Trusted)
}

/// Runs matching `.claude/settings.json` hooks under the given workspace `TrustMode`.
/// `builtin:flowgraph` is always allowed; shell hooks are blocked in `Restricted` mode and
/// containerized in `Sandbox` mode.
pub fn run_hook_event_with_mode(
    cwd: &Path,
    event: HookEvent,
    ctx: &HookContext,
    mode: TrustMode,
) -> HookOutcome {
    let mut outcome = HookOutcome::empty(event.as_str());
    let groups = load_claude_hooks(cwd, event);
    let subject = ctx.tool_name.as_deref().or(ctx.agent_name.as_deref());
    let mut current_input = ctx.tool_input.clone();

    for group in groups {
        if !matcher_matches(group.matcher.as_deref(), subject) {
            continue;
        }
        for hook in group.hooks {
            if hook.hook_type != "command" && !hook.hook_type.is_empty() {
                continue;
            }
            let cmd_str = hook.command.trim();
            if cmd_str.is_empty() {
                continue;
            }
            outcome.ran_count += 1;
            if cmd_str == "builtin:flowgraph" {
                match crate::flowgraph::generate_flow_graph(cwd) {
                    Ok(_) => outcome.flowgraph_updated = true,
                    Err(err) => outcome.errors.push(err),
                }
                continue;
            }
            if mode == TrustMode::Restricted {
                outcome.blocked = true;
                outcome.reason = Some(format!(
                    "Workspace not trusted (Restricted mode) — skipped hook '{}'",
                    cmd_str
                ));
                return outcome;
            }
            let payload = json!({
                "hook_event_name": event.as_str(),
                "cwd": cwd.to_string_lossy(),
                "prompt": ctx.prompt,
                "tool_name": ctx.tool_name,
                "tool_input": current_input,
                "tool_response": ctx.tool_response,
                "agent_name": ctx.agent_name,
            });
            match run_command_with_mode(
                cwd,
                cmd_str,
                event.as_str(),
                &payload,
                hook.timeout.unwrap_or(30),
                mode,
            ) {
                Ok((code, stdout, stderr)) => {
                    if !stdout.is_empty() {
                        apply_hook_json(&stdout, &mut outcome);
                        if let Some(ref updated) = outcome.updated_input {
                            current_input = Some(updated.clone());
                        }
                    }
                    if code == 2 {
                        outcome.blocked = true;
                        if outcome.reason.is_none() {
                            outcome.reason = (!stderr.is_empty())
                                .then_some(stderr)
                                .or_else(|| (!stdout.is_empty()).then_some(stdout))
                                .or_else(|| Some(format!("blocked by {} hook", event.as_str())));
                        }
                    } else if code != 0 {
                        outcome.errors.push(if stderr.is_empty() {
                            format!("hook '{}' exited {}", cmd_str, code)
                        } else {
                            format!("hook '{}': {}", cmd_str, stderr)
                        });
                    }
                }
                Err(err) => outcome.errors.push(err),
            }
            if outcome.blocked {
                return outcome;
            }
        }
    }
    outcome
}

/// Runs configured `vimai.toml` `post_prompt` hooks plus `.claude/settings.json` `Stop` hooks (Trusted mode).
pub fn run_post_prompt_hooks_sync(
    cwd: &Path,
    commands: &[String],
    prompt_label: &str,
) -> HookOutcome {
    run_post_prompt_hooks_sync_with_mode(cwd, commands, prompt_label, TrustMode::Trusted)
}

/// Runs `post_prompt` + `Stop` hooks under the given workspace `TrustMode`.
pub fn run_post_prompt_hooks_sync_with_mode(
    cwd: &Path,
    commands: &[String],
    prompt_label: &str,
    mode: TrustMode,
) -> HookOutcome {
    let mut outcome = run_hook_event_with_mode(
        cwd,
        HookEvent::Stop,
        &HookContext {
            prompt: Some(prompt_label.to_string()),
            ..Default::default()
        },
        mode,
    );
    outcome.event = "post_prompt".to_string();

    let payload = json!({
        "hook_event_name": "post_prompt",
        "cwd": cwd.to_string_lossy(),
        "prompt": prompt_label,
    });
    for raw in commands {
        let cmd_str = raw.trim();
        if cmd_str.is_empty() {
            continue;
        }
        outcome.ran_count += 1;
        if cmd_str == "builtin:flowgraph" {
            match crate::flowgraph::generate_flow_graph(cwd) {
                Ok(_) => outcome.flowgraph_updated = true,
                Err(err) => outcome.errors.push(err),
            }
            continue;
        }
        if mode == TrustMode::Restricted {
            outcome.errors.push(format!(
                "Workspace not trusted (Restricted mode) — skipped hook '{}'",
                cmd_str
            ));
            continue;
        }
        match run_command_with_mode(cwd, cmd_str, "post_prompt", &payload, 30, mode) {
            Ok((0, _, _)) => {}
            Ok((code, _, stderr)) => outcome.errors.push(if stderr.is_empty() {
                format!("hook '{}' exited {}", cmd_str, code)
            } else {
                format!("hook '{}': {}", cmd_str, stderr)
            }),
            Err(err) => outcome.errors.push(err),
        }
    }
    outcome
}

/// Runs `post_prompt` + `Stop` hooks on a background thread and sends the summary to `tx`.
pub fn spawn_post_prompt_hooks(
    cwd: PathBuf,
    commands: Vec<String>,
    prompt_label: String,
    tx: Sender<HookOutcome>,
) {
    spawn_post_prompt_hooks_with_mode(cwd, commands, prompt_label, TrustMode::Trusted, tx);
}

/// Runs `post_prompt` + `Stop` hooks on a background thread under `mode`.
pub fn spawn_post_prompt_hooks_with_mode(
    cwd: PathBuf,
    commands: Vec<String>,
    prompt_label: String,
    mode: TrustMode,
    tx: Sender<HookOutcome>,
) {
    let has_claude_stop = !load_claude_hooks(&cwd, HookEvent::Stop).is_empty();
    if !has_claude_stop && commands.iter().all(|c| c.trim().is_empty()) {
        return;
    }
    thread::spawn(move || {
        let outcome = run_post_prompt_hooks_sync_with_mode(&cwd, &commands, &prompt_label, mode);
        let _ = tx.send(outcome);
    });
}
