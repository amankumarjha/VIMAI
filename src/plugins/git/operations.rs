use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
};

use crate::shared::run_git_porcelain;

pub use super::ai_commit::{
    generate_ai_commit_message, resolve_ai_commit_endpoint, AiCommitEndpoint,
};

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

fn validate_branch_name(cwd: &Path, branch: &str) -> Result<(), String> {
    if branch.is_empty() || branch.trim().is_empty() {
        return Err("Branch name cannot be empty".to_string());
    }
    if branch.starts_with('-') || branch.contains('\0') {
        return Err(format!("Invalid branch name '{}'", branch));
    }
    let out = Command::new("git")
        .args(["check-ref-format", "--branch", branch])
        .current_dir(cwd)
        .output()
        .map_err(|e| format!("Failed to validate branch name '{}': {}", branch, e))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            format!("Invalid branch name '{}'", branch)
        } else {
            err
        })
    }
}

pub fn run_git_checkout(cwd: &Path, branch: &str) -> Result<String, String> {
    validate_branch_name(cwd, branch)?;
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
    validate_branch_name(cwd, new_branch)?;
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
                    validate_branch_name(cwd, &current_branch)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn validate_branch_name_rejects_option_injection_and_invalid_refs() {
        let dir = tempdir().unwrap();
        assert!(validate_branch_name(dir.path(), "feature/ui").is_ok());
        assert!(validate_branch_name(dir.path(), "release-1.0").is_ok());
        assert!(validate_branch_name(dir.path(), "").is_err());
        assert!(validate_branch_name(dir.path(), "-b").is_err());
        assert!(validate_branch_name(dir.path(), "--orphan").is_err());
        assert!(validate_branch_name(dir.path(), "a..b").is_err());
        assert!(validate_branch_name(dir.path(), "bad\0name").is_err());
    }
}
