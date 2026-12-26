use std::{
    collections::HashMap,
    env,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

use crate::config::{Config, ConfigManager};
use crate::shared::run_git_porcelain;

#[derive(Debug, Clone)]
pub struct GitFileEntry {
    pub path: PathBuf,
    pub status: String,
    pub staged: bool,
}

pub fn is_git_repo(cwd: &Path) -> bool {
    if cwd.join(".git").exists() {
        return true;
    }
    Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(cwd)
        .output()
        .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "true")
        .unwrap_or(false)
}

pub fn query_current_branch(cwd: &Path) -> String {
    let branch_out = Command::new("git")
        .args(["branch", "--show-current"])
        .current_dir(cwd)
        .output();
    if let Ok(out) = branch_out {
        let b = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !b.is_empty() {
            return b;
        }
    }
    "master".to_string()
}

pub fn query_branches(cwd: &Path) -> Vec<String> {
    let mut branches = Vec::new();
    let out = Command::new("git")
        .args(["branch", "--format=%(refname:short)"])
        .current_dir(cwd)
        .output();
    if let Ok(o) = out {
        let stdout = String::from_utf8_lossy(&o.stdout);
        for line in stdout.lines() {
            let b = line.trim();
            if !b.is_empty() && !branches.contains(&b.to_string()) {
                branches.push(b.to_string());
            }
        }
    }
    branches
}

pub fn query_git_status(cwd: &Path) -> Vec<GitFileEntry> {
    let mut entries = Vec::new();
    let Some(parsed) = run_git_porcelain(cwd) else {
        return entries;
    };
    for item in parsed {
        let path = cwd.join(&item.rel_path);
        if item.index_status != ' ' && item.index_status != '?' {
            entries.push(GitFileEntry {
                path: path.clone(),
                status: item.index_status.to_string(),
                staged: true,
            });
        }
        if item.worktree_status != ' ' && item.worktree_status != '?' {
            entries.push(GitFileEntry {
                path: path.clone(),
                status: item.worktree_status.to_string(),
                staged: false,
            });
        } else if item.index_status == '?' {
            entries.push(GitFileEntry {
                path,
                status: "?".to_string(),
                staged: false,
            });
        }
    }
    entries
}

pub fn run_git_stage_all_checked(cwd: &Path) -> Result<(), String> {
    let out = Command::new("git")
        .args(["add", "-A"])
        .current_dir(cwd)
        .output()
        .map_err(|e| format!("Failed to run git add: {}", e))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            "git add -A failed".to_string()
        } else {
            err
        })
    }
}

pub fn run_git_stage_all(cwd: &Path) {
    let _ = run_git_stage_all_checked(cwd);
}

pub fn run_git_unstage_all_checked(cwd: &Path) -> Result<(), String> {
    let out = Command::new("git")
        .args(["reset"])
        .current_dir(cwd)
        .output()
        .map_err(|e| format!("Failed to run git reset: {}", e))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            "git reset failed".to_string()
        } else {
            err
        })
    }
}

pub fn run_git_unstage_all(cwd: &Path) {
    let _ = run_git_unstage_all_checked(cwd);
}

pub fn run_git_commit_with_result(cwd: &Path, message: &str) -> Result<String, String> {
    let msg = message.trim();
    if msg.is_empty() {
        return Err("Commit message cannot be empty".to_string());
    }
    let out = Command::new("git")
        .args(["commit", "-m", msg])
        .current_dir(cwd)
        .output();
    match out {
        Ok(o) => {
            let stderr = String::from_utf8_lossy(&o.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if o.status.success() {
                let summary = stdout.lines().next().unwrap_or("").trim().to_string();
                Ok(if summary.is_empty() {
                    "Committed changes".to_string()
                } else {
                    summary
                })
            } else {
                let err = if !stderr.is_empty() { stderr } else { stdout };
                Err(if err.is_empty() {
                    "Git commit failed".to_string()
                } else {
                    err
                })
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

pub fn run_git_commit(cwd: &Path, message: &str) {
    let _ = run_git_commit_with_result(cwd, message);
}

#[derive(Debug, Clone)]
pub struct AiCommitEndpoint {
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: String,
    pub timeout_secs: u64,
    pub use_thinking_model: bool,
}

fn lookup_binding_or_env(bindings: &HashMap<String, String>, key: &str) -> Option<String> {
    if let Some(v) = bindings.get(key) {
        let trimmed = v.trim();
        return (!trimmed.is_empty()).then(|| trimmed.to_string());
    }
    env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn resolve_ai_commit_endpoint(
    config: &Config,
    cwd: &Path,
    repo: &Path,
) -> Option<AiCommitEndpoint> {
    let ai_cfg = config.explorer.ai_commit.as_ref()?;
    let mut bindings = ConfigManager::load_env_bindings(cwd);
    if repo != cwd {
        bindings.extend(ConfigManager::load_env_bindings(repo));
    }

    let base_url = lookup_binding_or_env(&bindings, "OPENAI_BASE_URL")
        .unwrap_or_else(|| "https://api.openai.com/v1".to_string());
    let api_key = lookup_binding_or_env(&bindings, "OPENAI_API_KEY");
    if base_url.contains("api.openai.com") && api_key.is_none() {
        return None;
    }

    let model = if !ai_cfg.model.trim().is_empty() && !ai_cfg.model.starts_with("${env:") {
        ai_cfg.model.clone()
    } else {
        lookup_binding_or_env(&bindings, "OPENAI_MODEL").unwrap_or_else(|| "gpt-4o".to_string())
    };

    Some(AiCommitEndpoint {
        base_url,
        api_key,
        model,
        timeout_secs: ai_cfg.timeout_secs.clamp(2, 600),
        use_thinking_model: ai_cfg.use_thinking_model,
    })
}

pub fn query_staged_diff(cwd: &Path) -> String {
    let stat = Command::new("git")
        .args(["diff", "--cached", "--stat"])
        .current_dir(cwd)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let patch = Command::new("git")
        .args(["diff", "--cached"])
        .current_dir(cwd)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    if stat.is_empty() && patch.is_empty() {
        return String::new();
    }
    let combined = if patch.is_empty() {
        stat
    } else if stat.is_empty() {
        patch
    } else {
        format!("{}\n\n{}", stat, patch)
    };
    crate::shared::truncate_utf8(&combined, 6000).to_string()
}

fn clean_ai_commit_message(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if s.starts_with("<think>") {
        if let Some(end) = s.find("</think>") {
            s = s[end + "</think>".len()..].trim();
        }
    }
    if s.starts_with("```") {
        let mut lines: Vec<&str> = s.lines().collect();
        if lines.first().is_some_and(|l| l.trim_start().starts_with("```")) {
            lines.remove(0);
        }
        if lines.last().is_some_and(|l| l.trim() == "```") {
            lines.pop();
        }
        let joined = lines.join("\n");
        let cleaned = joined
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .trim()
            .to_string();
        return (!cleaned.is_empty()).then_some(cleaned);
    }
    let cleaned = s
        .trim_matches('"')
        .trim_matches('\'')
        .trim()
        .to_string();
    (!cleaned.is_empty()).then_some(cleaned)
}

pub fn generate_ai_commit_message(
    endpoint: &AiCommitEndpoint,
    staged_diff: &str,
) -> Result<String, String> {
    let url = format!(
        "{}/chat/completions",
        endpoint.base_url.trim_end_matches('/')
    );
    let system_prompt = if endpoint.use_thinking_model {
        "You write concise git commit messages. You may reason briefly inside <think>...</think>, then return only the commit message with a clear 1-line subject (<= 72 chars), conventional commits style when appropriate, no markdown fences, and no surrounding quotes."
    } else {
        "You write concise git commit messages. Return only the commit message with a clear 1-line subject (<= 72 chars), conventional commits style when appropriate, no markdown fences, and no surrounding quotes."
    };
    let mut payload = serde_json::json!({
        "model": endpoint.model,
        "messages": [
            {
                "role": "system",
                "content": system_prompt
            },
            {
                "role": "user",
                "content": format!("Generate a git commit message for these staged changes:\n\n{}", staged_diff)
            }
        ]
    });
    if !endpoint.use_thinking_model {
        payload["temperature"] = serde_json::json!(0.2);
    }
    let body_bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;

    let mut cmd = Command::new("curl");
    cmd.args([
        "-sS",
        "-w",
        "\n%{http_code}",
        "--connect-timeout",
        "2",
        "--max-time",
        &endpoint.timeout_secs.to_string(),
        "-X",
        "POST",
        "-H",
        "Content-Type: application/json",
    ]);
    if let Some(ref key) = endpoint.api_key {
        cmd.arg("-H").arg(format!("Authorization: Bearer {}", key));
    }
    cmd.args(["--data-binary", "@-", &url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| format!("curl unavailable: {}", e))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&body_bytes);
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("AI request failed: {}", e))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "AI endpoint unreachable".to_string()
        } else {
            err
        });
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    let (resp_body, code_str) = stdout
        .trim_end()
        .rsplit_once('\n')
        .ok_or_else(|| "Invalid AI HTTP response".to_string())?;
    let status_code: u16 = code_str
        .trim()
        .parse()
        .map_err(|_| "Invalid HTTP status from AI endpoint".to_string())?;
    if !(200..300).contains(&status_code) {
        return Err(format!("AI endpoint returned HTTP {}", status_code));
    }

    let parsed: serde_json::Value =
        serde_json::from_str(resp_body).map_err(|e| format!("Invalid AI JSON: {}", e))?;
    let raw_content = parsed["choices"][0]["message"]["content"]
        .as_str()
        .or_else(|| parsed["choices"][0]["text"].as_str())
        .ok_or_else(|| "AI response missing message content".to_string())?;

    clean_ai_commit_message(raw_content)
        .ok_or_else(|| "AI returned empty commit message".to_string())
}

fn format_git_stderr_result(
    out: std::io::Result<Output>,
    ok_fallback: String,
    err_fallback: String,
) -> Result<String, String> {
    match out {
        Ok(o) => {
            let msg = String::from_utf8_lossy(&o.stderr).trim().to_string();
            if o.status.success() {
                Ok(if msg.is_empty() { ok_fallback } else { msg })
            } else {
                Err(if msg.is_empty() { err_fallback } else { msg })
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

pub fn run_git_checkout(cwd: &Path, branch: &str) -> Result<String, String> {
    let out = Command::new("git")
        .args(["checkout", branch])
        .current_dir(cwd)
        .output();
    format_git_stderr_result(
        out,
        format!("Switched to branch '{}'", branch),
        format!("Failed to checkout branch '{}'", branch),
    )
}

pub fn run_git_checkout_new_branch(cwd: &Path, new_branch: &str) -> Result<String, String> {
    let out = Command::new("git")
        .args(["checkout", "-b", new_branch])
        .current_dir(cwd)
        .output();
    format_git_stderr_result(
        out,
        format!("Switched to a new branch '{}'", new_branch),
        format!("Failed to create branch '{}'", new_branch),
    )
}

pub fn run_git_push(cwd: &Path) -> Result<String, String> {
    let out = Command::new("git").args(["push"]).current_dir(cwd).output();
    match out {
        Ok(o) => {
            if o.status.success() {
                let msg = String::from_utf8_lossy(&o.stderr).trim().to_string();
                Ok(if msg.is_empty() {
                    "Push successful".to_string()
                } else {
                    msg
                })
            } else {
                let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                if err.contains("has no upstream branch") || err.contains("--set-upstream") {
                    let current_branch = query_current_branch(cwd);
                    let out2 = Command::new("git")
                        .args(["push", "--set-upstream", "origin", &current_branch])
                        .current_dir(cwd)
                        .output();
                    match out2 {
                        Ok(o2) if o2.status.success() => Ok(format!(
                            "Push successful (set upstream to origin/{})",
                            current_branch
                        )),
                        Ok(o2) => Err(String::from_utf8_lossy(&o2.stderr).trim().to_string()),
                        Err(e2) => Err(e2.to_string()),
                    }
                } else if err.is_empty() {
                    Err("Push failed".to_string())
                } else {
                    Err(err)
                }
            }
        }
        Err(e) => Err(e.to_string()),
    }
}
