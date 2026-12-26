use crossterm::event::{KeyCode, KeyModifiers};
use std::path::PathBuf;

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::shared::sync_mtime;
use crate::ui::icons::ICON_GIT;

use super::operations::{
    is_git_repo, run_git_stage_all_checked, run_git_unstage_all_checked,
};
use super::{GitJobOutcome, GitPlugin};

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
            self.handle_job_outcome(outcome);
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

impl GitPlugin {
    fn handle_job_outcome(&mut self, outcome: GitJobOutcome) {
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
                    return;
                }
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
                        self.pending_commands
                            .push(SidebarCommand::SetStatus(format!("Commit failed: {}", err)));
                    }
                }
            }
        }
    }
}
