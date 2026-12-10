use crossterm::event::{KeyCode, KeyModifiers};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::ui::{navigate_list_index, ListNavMode};

use super::{SearchPlugin, SearchRowAction};

impl SearchPlugin {
    pub(super) fn handle_search_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        if modifiers.contains(KeyModifiers::ALT) {
            match code {
                KeyCode::Char('c') | KeyCode::Char('i') => {
                    self.case_insensitive = !self.case_insensitive;
                    self.execute_search();
                    return Vec::new();
                }
                KeyCode::Char('w') => {
                    self.whole_word = !self.whole_word;
                    self.execute_search();
                    return Vec::new();
                }
                _ => {}
            }
        }

        if modifiers.contains(KeyModifiers::CONTROL) && code == KeyCode::Char('u') {
            if self.selected == 0 {
                self.query.clear();
                self.execute_search();
            } else if self.selected == 1 {
                self.replacement.clear();
            }
            return Vec::new();
        }

        if modifiers.is_empty() {
            let total = 2 + self.results.len();
            if code == KeyCode::Home {
                self.selected = if self.results.is_empty() { 0 } else { 2 };
                return Vec::new();
            }
            if let Some(next) = navigate_list_index(self.selected, total, code, 8, ListNavMode::Clamp)
            {
                self.selected = next;
                return Vec::new();
            }

            match code {
                KeyCode::Enter => {
                    if self.selected == 0 {
                        self.execute_search();
                        if !self.results.is_empty() {
                            self.selected = 2;
                        }
                    } else if self.selected == 1 {
                        if self.query.is_empty() {
                            return vec![SidebarCommand::SetStatus(
                                "Enter a search query before replacing".to_string(),
                            )];
                        }
                        let (count, files) = self.execute_replace();
                        let msg = if count == 0 {
                            "No matches found to replace".to_string()
                        } else {
                            format!("Replaced {} occurrence(s) in {} file(s)", count, files)
                        };
                        return vec![SidebarCommand::SetStatus(msg)];
                    } else if self.selected >= 2 {
                        return self.execute_by_index(self.selected, config);
                    }
                    return Vec::new();
                }
                KeyCode::Backspace => {
                    if self.selected == 0 {
                        self.query.pop();
                        self.execute_search();
                    } else if self.selected == 1 {
                        self.replacement.pop();
                    }
                    return Vec::new();
                }
                KeyCode::Char(c) => {
                    if self.selected == 0 {
                        self.query.push(c);
                        self.execute_search();
                    } else if self.selected == 1 {
                        self.replacement.push(c);
                    }
                    return Vec::new();
                }
                _ => {}
            }
        }
        Vec::new()
    }

    pub(super) fn handle_search_click_at(
        &mut self,
        row: usize,
        col: usize,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        let action = self
            .row_actions
            .lock()
            .ok()
            .and_then(|a| a.get(row).copied());

        match action {
            Some(SearchRowAction::SelectSearchInput) => {
                self.selected = 0;
                Vec::new()
            }
            Some(SearchRowAction::SelectReplaceInput) => {
                self.selected = 1;
                Vec::new()
            }
            Some(SearchRowAction::ToggleCaseInsensitive) => {
                self.case_insensitive = !self.case_insensitive;
                self.execute_search();
                Vec::new()
            }
            Some(SearchRowAction::ToggleWholeWord) => {
                self.whole_word = !self.whole_word;
                self.execute_search();
                Vec::new()
            }
            Some(SearchRowAction::ToggleCaseOrWord) => {
                if col > 26 {
                    self.whole_word = !self.whole_word;
                } else {
                    self.case_insensitive = !self.case_insensitive;
                }
                self.execute_search();
                Vec::new()
            }
            Some(SearchRowAction::OpenResult(res_idx)) => {
                self.selected = 2 + res_idx;
                self.execute_by_index(self.selected, config)
            }
            Some(SearchRowAction::Separator) | Some(SearchRowAction::Message) => Vec::new(),
            None => {
                if row == 2 {
                    if col > 26 {
                        self.whole_word = !self.whole_word;
                    } else {
                        self.case_insensitive = !self.case_insensitive;
                    }
                    self.execute_search();
                    return Vec::new();
                }
                if row >= 4 {
                    let res_idx = row - 4;
                    if let Some(res) = self.results.get(res_idx) {
                        return vec![SidebarCommand::OpenFile {
                            path: res.file.clone(),
                            line: Some(res.line_number),
                            focus: true,
                            add_to_open_editors: true,
                        }];
                    }
                }
                self.execute_by_index(row, config)
            }
        }
    }
}
