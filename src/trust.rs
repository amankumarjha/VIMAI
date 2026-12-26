//! Per-user workspace trust tracking stored outside repositories (`$XDG_CONFIG_HOME/vimai/`).

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustMode {
    /// Explicitly trusted workspace (or running inside the isolated container sandbox).
    Trusted,
    /// Native editor on host; repo-local hooks and Flow Canvas Program cards run in a container sandbox.
    Sandbox,
    /// Untrusted workspace; repo-local shell hooks, MCP tools, and Program cards are blocked.
    Restricted,
}

impl TrustMode {
    pub fn label(self) -> &'static str {
        match self {
            TrustMode::Trusted => "Trusted",
            TrustMode::Sandbox => "Sandboxed",
            TrustMode::Restricted => "Restricted",
        }
    }
}

/// Returns `true` when running inside the disposable VIMAI sandbox container (`VIMAI_SANDBOX=1`).
pub fn is_in_sandbox() -> bool {
    env::var("VIMAI_SANDBOX")
        .is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
}

/// Path to the per-user trust store outside any repository tree.
pub fn trust_store_path() -> Option<PathBuf> {
    if let Ok(override_path) = env::var("VIMAI_TRUST_STORE") {
        let trimmed = override_path.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    dirs::config_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".config")))
        .map(|base| base.join("vimai").join("trusted_workspaces.json"))
}

fn canonical_key(cwd: &Path) -> String {
    fs::canonicalize(cwd)
        .unwrap_or_else(|_| cwd.to_path_buf())
        .to_string_lossy()
        .to_string()
}

pub fn load_trusted_workspaces() -> BTreeSet<String> {
    let Some(path) = trust_store_path() else {
        return BTreeSet::new();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return BTreeSet::new();
    };
    serde_json::from_str::<Vec<String>>(&raw)
        .map(|list| list.into_iter().collect())
        .unwrap_or_default()
}

fn save_trusted_workspaces(set: &BTreeSet<String>) -> Result<(), String> {
    let path = trust_store_path().ok_or("Could not resolve config directory for trust store")?;
    let parent = path
        .parent()
        .ok_or("Invalid trust store path")?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("Failed to create trust store dir: {}", e))?;

    let list: Vec<&String> = set.iter().collect();
    let json = serde_json::to_vec_pretty(&list)
        .map_err(|e| format!("Failed to serialize trust store: {}", e))?;
    let tmp_path = parent.join(format!(".trusted_workspaces.{}.tmp", std::process::id()));
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let write_res = opts
        .open(&tmp_path)
        .and_then(|mut f| {
            f.write_all(&json)?;
            f.sync_all()
        });
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to write trust store: {}", e));
    }
    fs::rename(&tmp_path, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("Failed to update trust store: {}", e)
    })
}

pub fn is_workspace_trusted(cwd: &Path) -> bool {
    let key = canonical_key(cwd);
    load_trusted_workspaces().contains(&key)
}

pub fn trust_workspace(cwd: &Path) -> Result<(), String> {
    let mut set = load_trusted_workspaces();
    set.insert(canonical_key(cwd));
    save_trusted_workspaces(&set)
}

pub fn revoke_workspace_trust(cwd: &Path) -> Result<(), String> {
    let mut set = load_trusted_workspaces();
    set.remove(&canonical_key(cwd));
    save_trusted_workspaces(&set)
}

fn card_has_program(val: &serde_json::Value) -> bool {
    if val
        .get("payload_kind")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|k| k == "Program")
    {
        return true;
    }
    val.get("inner_cards")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|items| items.iter().any(card_has_program))
}

/// Scans `cwd` for repo-local executable definitions that require trust before native execution.
pub fn scan_untrusted_exec_sources(cwd: &Path) -> Vec<String> {
    let mut found = Vec::new();

    for rel in [".claude/settings.json", ".claude/settings.local.json"] {
        let path = cwd.join(rel);
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let has_shell_hook = parsed
            .get("hooks")
            .and_then(serde_json::Value::as_object)
            .is_some_and(|events| {
                events.values().any(|groups| {
                    groups.as_array().is_some_and(|arr| {
                        arr.iter().any(|g| {
                            g.get("hooks")
                                .and_then(serde_json::Value::as_array)
                                .is_some_and(|hooks| {
                                    hooks.iter().any(|h| {
                                        h.get("command")
                                            .and_then(serde_json::Value::as_str)
                                            .map(str::trim)
                                            .is_some_and(|c| !c.is_empty() && c != "builtin:flowgraph")
                                    })
                                })
                        })
                    })
                })
            });
        if has_shell_hook {
            found.push(format!("{} (shell hooks)", rel));
        }
    }

    let mcp_path = cwd.join(".mcp.json");
    if let Ok(raw) = fs::read_to_string(&mcp_path) {
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&raw) {
            if parsed
                .get("mcpServers")
                .and_then(serde_json::Value::as_object)
                .is_some_and(|m| !m.is_empty())
            {
                found.push(".mcp.json (external MCP servers)".to_string());
            }
        }
    }

    let flows_dir = cwd.join("flows");
    if let Ok(entries) = fs::read_dir(&flows_dir) {
        let mut program_flows = 0usize;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&path) else {
                continue;
            };
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&raw) {
                if parsed
                    .get("cards")
                    .and_then(serde_json::Value::as_array)
                    .is_some_and(|cards| cards.iter().any(card_has_program))
                {
                    program_flows += 1;
                }
            }
        }
        if program_flows > 0 {
            found.push(format!("flows/*.json ({} flow(s) with Program cards)", program_flows));
        }
    }

    let toml_path = cwd.join("vimai.toml");
    if let Ok(raw) = fs::read_to_string(&toml_path) {
        if let Ok(parsed) = toml::from_str::<toml::Value>(&raw) {
            let has_shell_post = parsed
                .get("hooks")
                .and_then(|h| h.get("post_prompt"))
                .and_then(toml::Value::as_array)
                .is_some_and(|arr| {
                    arr.iter().any(|v| {
                        v.as_str()
                            .map(str::trim)
                            .is_some_and(|c| !c.is_empty() && c != "builtin:flowgraph")
                    })
                });
            if has_shell_post {
                found.push("vimai.toml ([hooks].post_prompt shell commands)".to_string());
            }
        }
    }

    found
}

/// Computes startup `(trust_mode, prompt_reasons, hooks_explicitly_trusted)`.
/// Returns non-empty `prompt_reasons` when the workspace contains untrusted executable config.
pub fn evaluate_startup_trust(cwd: &Path) -> (TrustMode, Vec<String>, bool) {
    if is_in_sandbox() {
        return (TrustMode::Trusted, Vec::new(), true);
    }
    if is_workspace_trusted(cwd) {
        return (TrustMode::Trusted, Vec::new(), true);
    }
    let reasons = scan_untrusted_exec_sources(cwd);
    if reasons.is_empty() {
        // No repo-local executable definitions on disk; keep repo-local hooks gated,
        // while allowing interactive user-created cards in this clean session.
        (TrustMode::Trusted, Vec::new(), false)
    } else {
        (TrustMode::Restricted, reasons, false)
    }
}
