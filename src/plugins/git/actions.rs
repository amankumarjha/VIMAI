use crate::config::Config;
use crate::plugins::SidebarCommand;
use crate::shared::filter_case_insensitive_contains;

use super::operations::{
    generate_ai_commit_message, query_branches, query_staged_diff, resolve_ai_commit_endpoint,
    run_git_checkout, run_git_checkout_new_branch, run_git_commit, run_git_commit_with_result,
    run_git_push, run_git_stage_all, run_git_unstage_all,
};
use super::{GitJobOutcome, GitPlugin};

impl GitPlugin {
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
                        vec![SidebarCommand::SetStatus(format!(
                            "AI committed: {}",
                            summary
                        ))]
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
