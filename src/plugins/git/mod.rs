mod actions;
pub mod ai_commit;
pub mod input;
pub mod operations;
mod plugin;
pub mod render;
mod render_plain;

use std::path::{Path, PathBuf};

use crate::plugins::SidebarCommand;

pub use operations::{
    generate_ai_commit_message, is_git_repo, query_branches, query_current_branch,
    query_git_status, query_staged_diff, resolve_ai_commit_endpoint, run_git_checkout,
    run_git_checkout_new_branch, run_git_commit, run_git_commit_with_result, run_git_push,
    run_git_stage_all, run_git_stage_all_checked, run_git_unstage_all, run_git_unstage_all_checked,
    AiCommitEndpoint, GitFileEntry,
};

enum GitJobOutcome {
    PushFinished(Result<String, String>),
    AiCommitFinished {
        repo: PathBuf,
        result: Result<String, String>,
        generated_message: Option<String>,
        ai_unavailable_error: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoSummary {
    pub root: PathBuf,
    pub name: String,
    pub is_git: bool,
    pub branch: String,
    pub staged_count: usize,
    pub unstaged_count: usize,
}

pub(crate) fn repo_display_name(root: &Path) -> String {
    root.file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| root.display().to_string())
}

pub struct GitPlugin {
    pub cwd: PathBuf,
    pub repo_roots: Vec<PathBuf>,
    pub active_repo_idx: usize,
    pub repo_summaries: Vec<RepoSummary>,
    pub current_branch: String,
    pub entries: Vec<GitFileEntry>,
    pub selected: usize,
    pub commit_message: String,
    pub commit_mode: bool,
    pub checkout_existing_mode: bool,
    pub existing_branches: Vec<String>,
    pub selected_branch_idx: usize,
    pub checkout_existing_input: String,
    pub checkout_new_mode: bool,
    pub new_branch_input: String,
    pub last_known_index_mtime: Option<std::time::SystemTime>,
    pub last_known_head_mtime: Option<std::time::SystemTime>,
    pub last_known_head_content: Option<String>,
    async_io: bool,
    in_flight_job: Option<String>,
    job_tx: std::sync::mpsc::Sender<GitJobOutcome>,
    job_rx: std::sync::mpsc::Receiver<GitJobOutcome>,
    pending_commands: Vec<SidebarCommand>,
}

impl GitPlugin {
    pub fn new(cwd: &Path) -> Self {
        let (job_tx, job_rx) = std::sync::mpsc::channel();
        let mut plugin = Self {
            cwd: cwd.to_path_buf(),
            repo_roots: vec![cwd.to_path_buf()],
            active_repo_idx: 0,
            repo_summaries: Vec::new(),
            current_branch: "master".to_string(),
            entries: Vec::new(),
            selected: 0,
            commit_message: String::new(),
            commit_mode: false,
            checkout_existing_mode: false,
            existing_branches: Vec::new(),
            selected_branch_idx: 0,
            checkout_existing_input: String::new(),
            checkout_new_mode: false,
            new_branch_input: String::new(),
            last_known_index_mtime: None,
            last_known_head_mtime: None,
            last_known_head_content: None,
            async_io: false,
            in_flight_job: None,
            job_tx,
            job_rx,
            pending_commands: Vec::new(),
        };
        plugin.refresh();
        plugin
    }

    pub(crate) fn has_multiple_repos(&self) -> bool {
        self.repo_roots.len() > 1
    }

    pub(crate) fn action_offset(&self) -> usize {
        if self.has_multiple_repos() {
            self.repo_roots.len()
        } else {
            0
        }
    }

    pub(crate) fn repo_row_offset(&self) -> usize {
        if self.has_multiple_repos() {
            self.repo_roots.len() + 2
        } else {
            0
        }
    }

    pub fn active_repo(&self) -> &Path {
        if let Some(root) = self.repo_roots.get(self.active_repo_idx) {
            return root;
        }
        if self.cwd.join(".git").exists() {
            return &self.cwd;
        }
        if let Some(root) = self.repo_roots.iter().find(|r| r.join(".git").exists()) {
            return root;
        }
        &self.cwd
    }

    pub fn select_repo(&mut self, idx: usize) -> Vec<SidebarCommand> {
        if idx >= self.repo_roots.len() {
            return Vec::new();
        }
        self.active_repo_idx = idx;
        self.commit_mode = false;
        self.commit_message.clear();
        self.checkout_existing_mode = false;
        self.checkout_existing_input.clear();
        self.checkout_new_mode = false;
        self.new_branch_input.clear();
        self.last_known_index_mtime = None;
        self.last_known_head_mtime = None;
        self.last_known_head_content = None;
        self.refresh();
        let name = repo_display_name(&self.repo_roots[idx]);
        vec![SidebarCommand::SetStatus(format!(
            "Switched Git folder to '{}'",
            name
        ))]
    }

    pub fn refresh(&mut self) {
        if self.repo_roots.is_empty() {
            self.repo_roots.push(self.cwd.clone());
        }
        if self.active_repo_idx >= self.repo_roots.len() {
            self.active_repo_idx = 0;
        }
        let repo = self.active_repo().to_path_buf();
        let active_is_git = is_git_repo(&repo);
        self.current_branch = if active_is_git {
            query_current_branch(&repo)
        } else {
            "master".to_string()
        };
        self.entries = if active_is_git {
            let mut entries = query_git_status(&repo);
            entries.sort_by_key(|e| !e.staged);
            entries
        } else {
            Vec::new()
        };
        let head_path = repo.join(".git").join("HEAD");
        self.last_known_head_content = std::fs::read_to_string(&head_path).ok();

        if self.has_multiple_repos() {
            let active_staged = self.entries.iter().filter(|e| e.staged).count();
            let active_unstaged = self.entries.len() - active_staged;
            self.repo_summaries = self
                .repo_roots
                .iter()
                .enumerate()
                .map(|(idx, root)| {
                    if idx == self.active_repo_idx {
                        RepoSummary {
                            root: root.clone(),
                            name: repo_display_name(root),
                            is_git: active_is_git,
                            branch: if active_is_git {
                                self.current_branch.clone()
                            } else {
                                "no git".to_string()
                            },
                            staged_count: active_staged,
                            unstaged_count: active_unstaged,
                        }
                    } else {
                        let root_is_git = is_git_repo(root);
                        let (branch, staged_count, unstaged_count) = if root_is_git {
                            let b = query_current_branch(root);
                            let e = query_git_status(root);
                            let s = e.iter().filter(|entry| entry.staged).count();
                            (b, s, e.len() - s)
                        } else {
                            ("no git".to_string(), 0, 0)
                        };
                        RepoSummary {
                            root: root.clone(),
                            name: repo_display_name(root),
                            is_git: root_is_git,
                            branch,
                            staged_count,
                            unstaged_count,
                        }
                    }
                })
                .collect();
        } else {
            self.repo_summaries.clear();
        }

        if self.selected >= self.selectable_count() && self.selectable_count() > 0 {
            self.selected = self.selectable_count() - 1;
        }
    }

    pub fn selectable_count(&self) -> usize {
        self.action_offset() + 6 + self.entries.len()
    }
}
