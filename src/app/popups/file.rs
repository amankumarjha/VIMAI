use std::{fs, path::PathBuf};

use crate::shared::walk_workspace_files;

use super::super::types::{OpenFilePopup, VimaiApp};
use super::suggestions::{
    browse_path_suggestions, clamp_selection_index, filter_path_suggestions, is_path_query,
    resolve_user_path,
};

impl VimaiApp {
    pub fn show_open_file_popup(&mut self) {
        let suggestions = self.scan_file_suggestions();
        let count = suggestions.len();
        self.open_file_popup = OpenFilePopup {
            is_visible: true,
            input: String::new(),
            selected_index: 0,
            suggestions,
        };
        self.announce_polite(&format!(
            "Opened Open File dialog with {} suggestions. Type to filter, Up/Down to choose, Enter to open, Esc to cancel.",
            count
        ));
    }

    pub fn close_open_file_popup(&mut self) {
        self.open_file_popup.is_visible = false;
        self.open_file_popup.input.clear();
        self.announce_polite("Closed Open File dialog.");
    }

    pub fn filtered_file_suggestions(&self) -> Vec<PathBuf> {
        let trimmed = self.open_file_popup.input.trim();
        if trimmed.is_empty() {
            return self.open_file_popup.suggestions.clone();
        }
        if is_path_query(trimmed) {
            browse_path_suggestions(&self.cwd, trimmed, false, |_| false)
        } else {
            filter_path_suggestions(&self.open_file_popup.suggestions, trimmed)
        }
    }

    pub fn clamp_open_file_selection(&mut self) {
        let count = self.filtered_file_suggestions().len();
        clamp_selection_index(&mut self.open_file_popup.selected_index, count);
    }

    pub fn scan_file_suggestions(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();

        if let Ok(entries) = fs::read_dir(&self.cwd) {
            for entry in entries.flatten() {
                if let Ok(ft) = entry.file_type() {
                    if ft.is_file() {
                        let path = entry.path();
                        let name = entry.file_name().to_string_lossy().to_string();
                        if !name.starts_with('.') && !files.contains(&path) {
                            files.push(path);
                        }
                    }
                }
            }
        }

        for root in &self.workspace_roots {
            for path in walk_workspace_files(root, 5, true) {
                if !files.contains(&path) {
                    files.push(path);
                    if files.len() >= 60 {
                        return files;
                    }
                }
            }
        }

        files
    }

    pub fn confirm_open_file_popup(&mut self) {
        let filtered = self.filtered_file_suggestions();

        let target = if !self.open_file_popup.input.trim().is_empty() {
            let candidate = resolve_user_path(&self.cwd, &self.open_file_popup.input);
            if self.open_file_popup.selected_index > 0 {
                filtered
                    .get(self.open_file_popup.selected_index)
                    .cloned()
                    .unwrap_or(candidate)
            } else if candidate.is_file() {
                candidate
            } else if let Some(suggested) = filtered.get(self.open_file_popup.selected_index) {
                suggested.clone()
            } else {
                candidate
            }
        } else if let Some(suggested) = filtered.get(self.open_file_popup.selected_index) {
            suggested.clone()
        } else {
            let msg = "Open File failed: enter a file path or choose a suggestion.".to_string();
            self.status_message = Some(msg.clone());
            self.announce_error(&msg);
            self.close_open_file_popup();
            return;
        };

        if target.is_dir() {
            let msg = format!(
                "Cannot open '{}': is a directory (press Tab to browse inside)",
                target.display()
            );
            self.status_message = Some(msg.clone());
            self.announce_error(&msg);
            self.close_open_file_popup();
            return;
        }

        self.close_open_file_popup();
        self.open_file_in_editor_with_focus(&target, None, true);
    }
}
