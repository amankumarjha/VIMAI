use crossterm::event::{KeyCode, KeyModifiers};

use crate::shared::{handle_simple_text_input_key, TextInputAction};
use crate::ui::{navigate_list_index, ListNavMode};

use super::super::types::{OpenFolderPopupMode, VimaiApp};

#[derive(Clone, Copy)]
enum SuggestionKind {
    Folder,
    File,
}

impl VimaiApp {
    /// Handles active modal overlays; returns `true` when a modal consumed the key event.
    pub(crate) fn handle_modal_key_event(&mut self, code: KeyCode, modifiers: KeyModifiers) -> bool {
        if self.trust_popup.is_visible {
            match code {
                KeyCode::Up => {
                    self.trust_popup.selected = self.trust_popup.selected.saturating_sub(1);
                }
                KeyCode::Down => {
                    self.trust_popup.selected = (self.trust_popup.selected + 1).min(2);
                }
                KeyCode::Char('1') | KeyCode::Char('t') | KeyCode::Char('T')
                    if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT =>
                {
                    self.accept_workspace_trust();
                }
                KeyCode::Char('2') | KeyCode::Char('s') | KeyCode::Char('S')
                    if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT =>
                {
                    self.enable_workspace_sandbox_mode();
                }
                KeyCode::Char('3') | KeyCode::Char('d') | KeyCode::Char('D')
                    if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT =>
                {
                    self.enter_workspace_restricted_mode();
                }
                KeyCode::Enter => match self.trust_popup.selected {
                    0 => self.accept_workspace_trust(),
                    1 => self.enable_workspace_sandbox_mode(),
                    _ => self.enter_workspace_restricted_mode(),
                },
                KeyCode::Esc => self.enter_workspace_restricted_mode(),
                _ => {}
            }
            return true;
        }
        if self.accessibility_help_popup.is_visible {
            self.handle_scrollable_help_key(code, modifiers, true);
            return true;
        }
        if self.open_folder_popup.is_visible {
            self.handle_suggestion_popup_key(SuggestionKind::Folder, code, modifiers);
            return true;
        }
        if self.open_file_popup.is_visible {
            self.handle_suggestion_popup_key(SuggestionKind::File, code, modifiers);
            return true;
        }
        if self.rename_popup.is_visible {
            match handle_simple_text_input_key(&mut self.rename_popup.input, code, modifiers, true) {
                TextInputAction::Cancel => self.close_rename_popup(),
                TextInputAction::Submit => self.confirm_rename_popup(),
                TextInputAction::Changed | TextInputAction::None => {}
            }
            return true;
        }
        if self.help_visible {
            self.handle_scrollable_help_key(code, modifiers, false);
            return true;
        }
        false
    }

    fn handle_suggestion_popup_key(
        &mut self,
        kind: SuggestionKind,
        code: KeyCode,
        modifiers: KeyModifiers,
    ) {
        let filtered = match kind {
            SuggestionKind::Folder => self.filtered_folder_suggestions(),
            SuggestionKind::File => self.filtered_file_suggestions(),
        };
        let can_browse_dirs = matches!(kind, SuggestionKind::Folder)
            && self.open_folder_popup.mode != OpenFolderPopupMode::RemoveFromWorkspace;
        if code == KeyCode::Left && modifiers.is_empty() && can_browse_dirs {
            if let Some(parent) = self.folder_popup_parent_dir() {
                let mut s = parent.display().to_string();
                if !s.ends_with('/') {
                    s.push('/');
                }
                self.open_folder_popup.input = s;
                self.open_folder_popup.selected_index = 0;
                self.clamp_open_folder_selection();
            }
            return;
        }

        let multi_select = matches!(kind, SuggestionKind::Folder)
            && matches!(
                self.open_folder_popup.mode,
                OpenFolderPopupMode::AddToWorkspace | OpenFolderPopupMode::RemoveFromWorkspace
            );
        if multi_select
            && code == KeyCode::Char(' ')
            && (modifiers.is_empty() || modifiers == KeyModifiers::CONTROL)
            && (!filtered.is_empty() || modifiers == KeyModifiers::CONTROL)
        {
            self.toggle_open_folder_selection();
            return;
        }

        let count = filtered.len();
        let (input, selected) = match kind {
            SuggestionKind::Folder => (
                &mut self.open_folder_popup.input,
                &mut self.open_folder_popup.selected_index,
            ),
            SuggestionKind::File => (
                &mut self.open_file_popup.input,
                &mut self.open_file_popup.selected_index,
            ),
        };

        if let Some(next_idx) = navigate_list_index(*selected, count, code, 5, ListNavMode::Clamp) {
            *selected = next_idx;
            if matches!(code, KeyCode::Up | KeyCode::Down) && count > 0 {
                let label = match kind {
                    SuggestionKind::Folder => "Folder",
                    SuggestionKind::File => "File",
                };
                self.announce_polite(&format!("{} suggestion {} of {}", label, next_idx + 1, count));
            }
            return;
        }

        if code == KeyCode::Tab || (code == KeyCode::Right && modifiers.is_empty() && can_browse_dirs) {
            if let Some(path) = filtered.get(*selected) {
                let mut completed = path.display().to_string();
                let is_dir = can_browse_dirs || (matches!(kind, SuggestionKind::File) && path.is_dir());
                if is_dir && !completed.ends_with('/') {
                    completed.push('/');
                }
                *input = completed;
                *selected = 0;
                match kind {
                    SuggestionKind::Folder => self.clamp_open_folder_selection(),
                    SuggestionKind::File => self.clamp_open_file_selection(),
                }
            }
            return;
        }

        match handle_simple_text_input_key(input, code, modifiers, true) {
            TextInputAction::Cancel => match kind {
                SuggestionKind::Folder => self.close_open_folder_popup(),
                SuggestionKind::File => self.close_open_file_popup(),
            },
            TextInputAction::Submit => match kind {
                SuggestionKind::Folder => self.confirm_open_folder_popup(),
                SuggestionKind::File => self.confirm_open_file_popup(),
            },
            TextInputAction::Changed => match kind {
                SuggestionKind::Folder => self.clamp_open_folder_selection(),
                SuggestionKind::File => self.clamp_open_file_selection(),
            },
            TextInputAction::None => {}
        }
    }

    fn handle_scrollable_help_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        is_accessibility_help: bool,
    ) {
        if !is_accessibility_help
            && (crate::input::matches_any_binding(code, modifiers, &self.config.shortcuts.help)
                || (code == KeyCode::Char('q') && modifiers.is_empty()))
        {
            self.help_visible = false;
            self.help_scroll_offset = 0;
            self.announce_polite("Closed Shortcuts Help.");
            return;
        }

        match code {
            KeyCode::Esc | KeyCode::Enter => {
                if is_accessibility_help {
                    self.close_accessibility_help();
                } else {
                    self.help_visible = false;
                    self.help_scroll_offset = 0;
                    self.announce_polite("Closed Shortcuts Help.");
                }
            }
            KeyCode::Up => {
                if is_accessibility_help {
                    self.scroll_accessibility_help(-1);
                } else {
                    self.scroll_shortcut_help(-1);
                }
            }
            KeyCode::Down => {
                if is_accessibility_help {
                    self.scroll_accessibility_help(1);
                } else {
                    self.scroll_shortcut_help(1);
                }
            }
            KeyCode::PageUp => {
                if is_accessibility_help {
                    self.scroll_accessibility_help(-10);
                } else {
                    self.scroll_shortcut_help(-10);
                }
            }
            KeyCode::PageDown => {
                if is_accessibility_help {
                    self.scroll_accessibility_help(10);
                } else {
                    self.scroll_shortcut_help(10);
                }
            }
            KeyCode::Home => {
                if is_accessibility_help {
                    self.accessibility_help_popup.scroll_offset = 0;
                } else {
                    self.help_scroll_offset = 0;
                }
            }
            KeyCode::End => {
                if is_accessibility_help {
                    self.scroll_accessibility_help(10_000);
                } else {
                    self.scroll_shortcut_help(10_000);
                }
            }
            _ => {}
        }
    }
}
