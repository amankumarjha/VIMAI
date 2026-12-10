use crossterm::event::{KeyCode, KeyModifiers};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::shared::{handle_simple_text_input_key, TextInputAction};
use crate::ui::{navigate_list_index, ListNavMode};

use super::GitPlugin;

fn git_result_status(res: Result<String, String>) -> Vec<SidebarCommand> {
    match res {
        Ok(msg) => vec![SidebarCommand::SetStatus(msg)],
        Err(err) => vec![SidebarCommand::SetStatus(format!("Error: {}", err))],
    }
}

impl GitPlugin {
    pub(super) fn handle_git_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        if self.commit_mode {
            match handle_simple_text_input_key(&mut self.commit_message, code, modifiers, false) {
                TextInputAction::Cancel => {
                    self.commit_mode = false;
                    self.commit_message.clear();
                }
                TextInputAction::Submit => return self.commit_action(),
                TextInputAction::Changed | TextInputAction::None => {}
            }
            return Vec::new();
        }

        if self.checkout_new_mode {
            match handle_simple_text_input_key(&mut self.new_branch_input, code, modifiers, false) {
                TextInputAction::Cancel => {
                    self.checkout_new_mode = false;
                    self.new_branch_input.clear();
                }
                TextInputAction::Submit => {
                    let branch = self.new_branch_input.trim().to_string();
                    if branch.is_empty() {
                        return vec![SidebarCommand::SetStatus(
                            "Branch name cannot be empty".to_string(),
                        )];
                    }
                    let res = self.checkout_new_branch(&branch);
                    self.checkout_new_mode = false;
                    self.new_branch_input.clear();
                    self.refresh();
                    return git_result_status(res);
                }
                TextInputAction::Changed | TextInputAction::None => {}
            }
            return Vec::new();
        }

        if self.checkout_existing_mode {
            let count = self.filtered_existing_branches().len();
            match code {
                KeyCode::Up | KeyCode::BackTab => {
                    self.selected_branch_idx = self.selected_branch_idx.saturating_sub(1);
                    return Vec::new();
                }
                KeyCode::Down | KeyCode::Tab => {
                    if count > 0 && self.selected_branch_idx + 1 < count {
                        self.selected_branch_idx += 1;
                    }
                    return Vec::new();
                }
                KeyCode::Home | KeyCode::End => {
                    if let Some(next) = navigate_list_index(
                        self.selected_branch_idx,
                        count,
                        code,
                        8,
                        ListNavMode::Clamp,
                    ) {
                        self.selected_branch_idx = next;
                    }
                    return Vec::new();
                }
                _ => {}
            }

            return match handle_simple_text_input_key(
                &mut self.checkout_existing_input,
                code,
                modifiers,
                false,
            ) {
                TextInputAction::Cancel => {
                    self.checkout_existing_mode = false;
                    self.checkout_existing_input.clear();
                    Vec::new()
                }
                TextInputAction::Submit => {
                    let filtered = self.filtered_existing_branches();
                    let target = if let Some(b) = filtered.get(self.selected_branch_idx) {
                        b.clone()
                    } else if !self.checkout_existing_input.trim().is_empty() {
                        self.checkout_existing_input.trim().to_string()
                    } else {
                        return Vec::new();
                    };
                    self.checkout_existing_mode = false;
                    self.checkout_existing_input.clear();
                    let res = self.checkout_branch(&target);
                    self.refresh();
                    git_result_status(res)
                }
                TextInputAction::Changed => {
                    self.selected_branch_idx = 0;
                    Vec::new()
                }
                TextInputAction::None => Vec::new(),
            };
        }

        if modifiers.is_empty() {
            if code == KeyCode::Enter || (code == KeyCode::Char(' ') && self.selected < self.action_offset()) {
                return self.execute_by_index(self.selected, config);
            }
            if let Some(next) = navigate_list_index(
                self.selected,
                self.selectable_count(),
                code,
                8,
                ListNavMode::Clamp,
            ) {
                self.selected = next;
            }
        }
        Vec::new()
    }

    pub(super) fn handle_git_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        let action_offset = self.action_offset();
        let row_offset = self.repo_row_offset();

        if self.has_multiple_repos() && (1..=self.repo_roots.len()).contains(&row) {
            return self.execute_by_index(row - 1, config);
        }

        if self.checkout_existing_mode {
            let filtered = self.filtered_existing_branches();
            let branch_start = 9 + row_offset;
            if row >= branch_start && row < branch_start + filtered.len() {
                let target = filtered[row - branch_start].clone();
                self.checkout_existing_mode = false;
                self.checkout_existing_input.clear();
                let res = self.checkout_branch(&target);
                self.refresh();
                return git_result_status(res);
            }
        }

        let actions_start = 2 + row_offset;
        let actions_end = 7 + row_offset;
        let entries_start = 10 + row_offset;

        if (actions_start..=actions_end).contains(&row) {
            self.execute_by_index(action_offset + (row - actions_start), config)
        } else if row >= entries_start
            && !self.commit_mode
            && !self.checkout_new_mode
            && !self.checkout_existing_mode
        {
            self.execute_by_index(action_offset + 6 + (row - entries_start), config)
        } else if !self.has_multiple_repos() && row < 6 {
            self.execute_by_index(row, config)
        } else {
            Vec::new()
        }
    }
}
