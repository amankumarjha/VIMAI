pub mod input;
pub mod operations;
pub mod render;

use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::shared::{filter_case_insensitive_contains, sync_mtime};
use crate::ui::icons::ICON_GIT;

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

    pub fn stage_all(&mut self) {
        let repo = self.active_repo().to_path_buf();
        run_git_stage_all(&repo);
        self.refresh();
    }

    pub fn unstage_all(&mut self) {
        let repo = self.active_repo().to_path_buf();
        run_git_unstage_all(&repo);
        self.refresh();
    }

    pub fn commit(&mut self) {
        if !self.commit_message.is_empty() {
            let repo = self.active_repo().to_path_buf();
            run_git_commit(&repo, &self.commit_message);
            self.commit_message.clear();
            self.commit_mode = false;
            self.refresh();
        }
    }

    pub fn commit_action(&mut self) -> Vec<SidebarCommand> {
        let msg = self.commit_message.trim().to_string();
        if msg.is_empty() {
            return vec![SidebarCommand::SetStatus(
                "Commit message cannot be empty".to_string(),
            )];
        }
        let repo = self.active_repo().to_path_buf();
        let res = run_git_commit_with_result(&repo, &msg);
        self.commit_mode = false;
        if res.is_ok() {
            self.commit_message.clear();
        }
        self.refresh();
        match res {
            Ok(summary) => vec![SidebarCommand::SetStatus(summary)],
            Err(err) => vec![SidebarCommand::SetStatus(format!("Commit failed: {}", err))],
        }
    }

    pub fn start_or_run_commit(&mut self, config: &Config) -> Vec<SidebarCommand> {
        self.checkout_existing_mode = false;
        self.checkout_new_mode = false;
        let repo = self.active_repo().to_path_buf();
        let endpoint = resolve_ai_commit_endpoint(config, &self.cwd, &repo);
        let staged_diff = query_staged_diff(&repo);
        if staged_diff.is_empty() {
            self.commit_mode = true;
            if endpoint.is_some() && repo.join(".git").exists() {
                return vec![SidebarCommand::SetStatus(
                    "No staged changes — stage files for AI commit or enter message".to_string(),
                )];
            }
            return Vec::new();
        }

        let Some(endpoint) = endpoint else {
            self.commit_mode = true;
            return Vec::new();
        };

        if self.async_io {
            if let Some(ref job) = self.in_flight_job {
                return vec![SidebarCommand::SetStatus(format!(
                    "Git operation already running ({})...",
                    job
                ))];
            }
            let tx = self.job_tx.clone();
            let repo_bg = repo.clone();
            self.in_flight_job = Some("AI commit".to_string());
            std::thread::spawn(move || {
                let outcome = match generate_ai_commit_message(&endpoint, &staged_diff) {
                    Ok(generated) => {
                        let res = run_git_commit_with_result(&repo_bg, &generated);
                        GitJobOutcome::AiCommitFinished {
                            repo: repo_bg,
                            result: res,
                            generated_message: Some(generated),
                            ai_unavailable_error: None,
                        }
                    }
                    Err(ai_err) => GitJobOutcome::AiCommitFinished {
                        repo: repo_bg,
                        result: Err(ai_err.clone()),
                        generated_message: None,
                        ai_unavailable_error: Some(ai_err),
                    },
                };
                let _ = tx.send(outcome);
            });
            return vec![SidebarCommand::SetStatus(
                "Generating AI commit message...".to_string(),
            )];
        }

        match generate_ai_commit_message(&endpoint, &staged_diff) {
            Ok(generated) => {
                let res = run_git_commit_with_result(&repo, &generated);
                self.refresh();
                match res {
                    Ok(summary) => {
                        self.commit_mode = false;
                        self.commit_message.clear();
                        vec![SidebarCommand::SetStatus(format!("AI committed: {}", summary))]
                    }
                    Err(err) => {
                        self.commit_message = generated;
                        self.commit_mode = true;
                        vec![SidebarCommand::SetStatus(format!("Commit failed: {}", err))]
                    }
                }
            }
            Err(ai_err) => {
                self.commit_mode = true;
                vec![SidebarCommand::SetStatus(format!(
                    "AI unavailable ({}) — enter commit message",
                    ai_err
                ))]
            }
        }
    }

    pub fn start_checkout_existing(&mut self) {
        self.commit_mode = false;
        self.checkout_new_mode = false;
        self.checkout_existing_mode = true;
        self.checkout_existing_input.clear();
        let repo = self.active_repo().to_path_buf();
        self.existing_branches = query_branches(&repo);
        self.selected_branch_idx = self
            .existing_branches
            .iter()
            .position(|b| b == &self.current_branch)
            .unwrap_or(0);
    }

    pub fn start_checkout_new(&mut self) {
        self.commit_mode = false;
        self.checkout_existing_mode = false;
        self.checkout_new_mode = true;
        self.new_branch_input.clear();
    }

    pub fn checkout_branch(&mut self, branch: &str) -> Result<String, String> {
        let repo = self.active_repo().to_path_buf();
        let res = run_git_checkout(&repo, branch);
        self.refresh();
        res
    }

    pub fn checkout_new_branch(&mut self, new_branch: &str) -> Result<String, String> {
        let repo = self.active_repo().to_path_buf();
        let res = run_git_checkout_new_branch(&repo, new_branch);
        self.refresh();
        res
    }

    pub fn push(&mut self) -> Result<String, String> {
        let repo = self.active_repo().to_path_buf();
        run_git_push(&repo)
    }

    pub fn push_action(&mut self) -> Vec<SidebarCommand> {
        self.commit_mode = false;
        self.checkout_existing_mode = false;
        self.checkout_new_mode = false;
        if self.async_io {
            if let Some(ref job) = self.in_flight_job {
                return vec![SidebarCommand::SetStatus(format!(
                    "Git operation already running ({})...",
                    job
                ))];
            }
            let repo = self.active_repo().to_path_buf();
            let tx = self.job_tx.clone();
            self.in_flight_job = Some("push".to_string());
            std::thread::spawn(move || {
                let res = run_git_push(&repo);
                let _ = tx.send(GitJobOutcome::PushFinished(res));
            });
            return vec![SidebarCommand::SetStatus("Pushing to remote...".to_string())];
        }
        let res = self.push();
        self.refresh();
        match res {
            Ok(msg) => vec![SidebarCommand::SetStatus(msg)],
            Err(err) => vec![SidebarCommand::SetStatus(format!("Push failed: {}", err))],
        }
    }

    pub fn filtered_existing_branches(&self) -> Vec<String> {
        filter_case_insensitive_contains(&self.existing_branches, &self.checkout_existing_input)
    }
}

impl SidebarPlugin for GitPlugin {
    fn id(&self) -> &'static str {
        "git"
    }

    fn label(&self) -> &'static str {
        "git"
    }

    fn icon(&self) -> &'static str {
        ICON_GIT
    }

    fn command_label(&self) -> String {
        "Git".to_string()
    }

    fn current_branch(&self) -> Option<String> {
        Some(self.current_branch.clone())
    }

    fn render_lines(&self, width: u16) -> Vec<String> {
        self.render_plain_lines(width)
    }

    fn render_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        self.render_styled(width)
    }

    fn selected_index(&self) -> Option<usize> {
        Some(self.selected)
    }

    fn execute_by_index(&mut self, index: usize, config: &Config) -> Vec<SidebarCommand> {
        self.selected = index;
        let offset = self.action_offset();
        if index < offset {
            return self.select_repo(index);
        }
        let action_idx = index - offset;
        match action_idx {
            0 => {
                let repo = self.active_repo().to_path_buf();
                let res = run_git_stage_all_checked(&repo);
                self.refresh();
                match res {
                    Ok(()) => Vec::new(),
                    Err(err) => vec![SidebarCommand::SetStatus(format!("Stage failed: {}", err))],
                }
            }
            1 => {
                let repo = self.active_repo().to_path_buf();
                let res = run_git_unstage_all_checked(&repo);
                self.refresh();
                match res {
                    Ok(()) => Vec::new(),
                    Err(err) => vec![SidebarCommand::SetStatus(format!("Unstage failed: {}", err))],
                }
            }
            2 => self.start_or_run_commit(config),
            3 => {
                self.start_checkout_existing();
                Vec::new()
            }
            4 => {
                self.start_checkout_new();
                Vec::new()
            }
            5 => self.push_action(),
            _ => {
                let entry_idx = action_idx - 6;
                if let Some(entry) = self.entries.get(entry_idx) {
                    vec![SidebarCommand::OpenFile {
                        path: entry.path.clone(),
                        line: None,
                        focus: true,
                        add_to_open_editors: true,
                    }]
                } else {
                    Vec::new()
                }
            }
        }
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        self.handle_git_key(code, modifiers, config)
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        self.handle_git_click(row, config)
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        self.refresh();
        vec![SidebarCommand::ClearStatus]
    }

    fn on_roots_changed(&mut self, roots: &[PathBuf]) {
        let prev_active = self.repo_roots.get(self.active_repo_idx).cloned();
        self.repo_roots = if roots.is_empty() {
            vec![self.cwd.clone()]
        } else {
            roots.to_vec()
        };
        if !self.repo_roots.contains(&self.cwd) {
            self.cwd = self.repo_roots[0].clone();
        }
        let prev_pos = prev_active
            .as_ref()
            .and_then(|prev| self.repo_roots.iter().position(|r| r == prev));
        self.active_repo_idx = match prev_pos {
            Some(pos) if is_git_repo(&self.repo_roots[pos]) => pos,
            _ => self
                .repo_roots
                .iter()
                .position(|r| is_git_repo(r))
                .or(prev_pos)
                .unwrap_or(0),
        };
        self.last_known_index_mtime = None;
        self.last_known_head_mtime = None;
        self.refresh();
    }

    fn enable_async_io(&mut self) {
        self.async_io = true;
    }

    fn take_pending_commands(&mut self) -> Vec<SidebarCommand> {
        std::mem::take(&mut self.pending_commands)
    }

    fn poll_events(&mut self) -> bool {
        let mut changed = false;
        while let Ok(outcome) = self.job_rx.try_recv() {
            self.in_flight_job = None;
            changed = true;
            match outcome {
                GitJobOutcome::PushFinished(res) => {
                    self.refresh();
                    let msg = match res {
                        Ok(ok_msg) => ok_msg,
                        Err(err) => format!("Push failed: {}", err),
                    };
                    self.pending_commands.push(SidebarCommand::SetStatus(msg));
                }
                GitJobOutcome::AiCommitFinished {
                    repo,
                    result,
                    generated_message,
                    ai_unavailable_error,
                } => {
                    let same_repo = self.active_repo() == repo.as_path();
                    self.refresh();
                    if let Some(ai_err) = ai_unavailable_error {
                        if same_repo {
                            self.commit_mode = true;
                        }
                        self.pending_commands.push(SidebarCommand::SetStatus(format!(
                            "AI unavailable ({}) — enter commit message",
                            ai_err
                        )));
                    } else {
                        match result {
                            Ok(summary) => {
                                if same_repo {
                                    self.commit_mode = false;
                                    self.commit_message.clear();
                                }
                                self.pending_commands.push(SidebarCommand::SetStatus(format!(
                                    "AI committed: {}",
                                    summary
                                )));
                            }
                            Err(err) => {
                                if same_repo {
                                    if let Some(msg) = generated_message {
                                        self.commit_message = msg;
                                    }
                                    self.commit_mode = true;
                                }
                                self.pending_commands.push(SidebarCommand::SetStatus(format!(
                                    "Commit failed: {}",
                                    err
                                )));
                            }
                        }
                    }
                }
            }
        }
        let mut fs_changed = false;
        let repo = self.active_repo().to_path_buf();
        let index_path = repo.join(".git").join("index");
        if sync_mtime(&index_path, &mut self.last_known_index_mtime) {
            fs_changed = true;
        }
        let head_path = repo.join(".git").join("HEAD");
        if sync_mtime(&head_path, &mut self.last_known_head_mtime) {
            fs_changed = true;
        }
        if let Ok(content) = std::fs::read_to_string(&head_path) {
            if Some(&content) != self.last_known_head_content.as_ref() {
                self.last_known_head_content = Some(content);
                fs_changed = true;
            }
        }
        if fs_changed {
            self.refresh();
            changed = true;
        }
        changed
    }
}
