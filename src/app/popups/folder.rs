use std::path::{Path, PathBuf};

use super::super::types::{OpenFolderPopup, OpenFolderPopupMode, VimaiApp};
use super::folder_ops::folder_display_name;
use super::suggestions::{
    browse_path_suggestions, clamp_selection_index, filter_path_suggestions, is_path_query,
    read_sorted_dir_entries, resolve_host_home_dir, resolve_user_path,
};

fn resolve_home_browse_dir(cwd: &Path) -> PathBuf {
    resolve_host_home_dir(cwd).unwrap_or_else(|| {
        cwd.parent()
            .filter(|p| p.is_dir())
            .unwrap_or(cwd)
            .to_path_buf()
    })
}

impl VimaiApp {
    pub fn show_open_folder_popup(&mut self) {
        let suggestions = self.scan_folder_suggestions();
        let count = suggestions.len();
        self.open_folder_popup = OpenFolderPopup {
            is_visible: true,
            mode: OpenFolderPopupMode::NewWindow,
            input: String::new(),
            selected_index: 0,
            suggestions,
            selected_paths: Vec::new(),
        };
        self.announce_polite(&format!(
            "Opened Open Folder dialog with {} suggestions. Type path or Up/Down to choose, Enter to open, Esc to cancel.",
            count
        ));
    }

    pub fn show_add_folder_to_workspace_popup(&mut self) {
        let home_dir = resolve_home_browse_dir(&self.cwd);
        let mut initial_input = home_dir.display().to_string();
        if !initial_input.ends_with('/') {
            initial_input.push('/');
        }
        let suggestions = read_sorted_dir_entries(&home_dir, false, true);
        let count = suggestions.len();
        self.open_folder_popup = OpenFolderPopup {
            is_visible: true,
            mode: OpenFolderPopupMode::AddToWorkspace,
            input: initial_input,
            selected_index: 0,
            suggestions,
            selected_paths: Vec::new(),
        };
        self.announce_polite(&format!(
            "Opened Add Folder to Workspace dialog with {} folders. Type path or Up/Down to choose, Space to toggle multi-select, Right/Tab to open folder, Left to go up, Enter to add, Esc to cancel.",
            count
        ));
    }

    pub fn show_remove_folder_from_workspace_popup(&mut self) {
        let suggestions = self.workspace_roots.clone();
        let count = suggestions.len();
        self.open_folder_popup = OpenFolderPopup {
            is_visible: true,
            mode: OpenFolderPopupMode::RemoveFromWorkspace,
            input: String::new(),
            selected_index: 0,
            suggestions,
            selected_paths: Vec::new(),
        };
        self.announce_polite(&format!(
            "Opened Remove Folder from Workspace dialog with {} workspace folders. Type to filter or Up/Down to choose, Space to toggle multi-select, Enter to remove, Esc to cancel.",
            count
        ));
    }

    pub fn close_open_folder_popup(&mut self) {
        let mode = self.open_folder_popup.mode;
        self.open_folder_popup.is_visible = false;
        self.open_folder_popup.input.clear();
        self.open_folder_popup.selected_paths.clear();
        let label = match mode {
            OpenFolderPopupMode::NewWindow => "Closed Open Folder dialog.",
            OpenFolderPopupMode::AddToWorkspace => "Closed Add Folder to Workspace dialog.",
            OpenFolderPopupMode::RemoveFromWorkspace => {
                "Closed Remove Folder from Workspace dialog."
            }
        };
        self.announce_polite(label);
    }

    pub fn filtered_folder_suggestions(&self) -> Vec<PathBuf> {
        let trimmed = self.open_folder_popup.input.trim();
        if trimmed.is_empty() {
            return self.open_folder_popup.suggestions.clone();
        }
        let mode = self.open_folder_popup.mode;
        if mode != OpenFolderPopupMode::RemoveFromWorkspace && is_path_query(trimmed) {
            browse_path_suggestions(&self.cwd, trimmed, true, |_| {
                mode == OpenFolderPopupMode::NewWindow
            })
        } else {
            filter_path_suggestions(&self.open_folder_popup.suggestions, trimmed)
        }
    }

    pub(crate) fn folder_popup_parent_dir(&self) -> Option<PathBuf> {
        let trimmed = self.open_folder_popup.input.trim();
        if trimmed.is_empty() {
            return resolve_home_browse_dir(&self.cwd).parent().map(Path::to_path_buf);
        }
        resolve_user_path(&self.cwd, trimmed)
            .parent()
            .map(Path::to_path_buf)
    }

    pub(crate) fn toggle_open_folder_selection(&mut self) {
        if !matches!(
            self.open_folder_popup.mode,
            OpenFolderPopupMode::AddToWorkspace | OpenFolderPopupMode::RemoveFromWorkspace
        ) {
            return;
        }
        let filtered = self.filtered_folder_suggestions();
        let Some(path) = filtered.get(self.open_folder_popup.selected_index).cloned() else {
            return;
        };
        let label = folder_display_name(&path);
        let selected_now = if let Some(pos) = self
            .open_folder_popup
            .selected_paths
            .iter()
            .position(|p| p == &path)
        {
            self.open_folder_popup.selected_paths.remove(pos);
            false
        } else {
            self.open_folder_popup.selected_paths.push(path);
            true
        };
        let count = self.open_folder_popup.selected_paths.len();
        let verb = if selected_now { "Selected" } else { "Unselected" };
        self.announce_polite(&format!("{} '{}' ({} selected)", verb, label, count));
    }

    pub fn clamp_open_folder_selection(&mut self) {
        let count = self.filtered_folder_suggestions().len();
        clamp_selection_index(&mut self.open_folder_popup.selected_index, count);
    }

    pub fn scan_folder_suggestions(&self) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        for root in &self.workspace_roots {
            if !dirs.contains(root) {
                dirs.push(root.clone());
            }
        }
        for sub in read_sorted_dir_entries(&self.cwd, false, true) {
            if !dirs.contains(&sub) {
                dirs.push(sub);
            }
        }
        dirs
    }

    pub fn confirm_open_folder_popup(&mut self) {
        let mode = self.open_folder_popup.mode;
        let filtered = self.filtered_folder_suggestions();
        let trimmed = self.open_folder_popup.input.trim().to_string();
        let checked_paths = std::mem::take(&mut self.open_folder_popup.selected_paths);

        if mode == OpenFolderPopupMode::RemoveFromWorkspace {
            let targets: Vec<PathBuf> = if !checked_paths.is_empty() {
                checked_paths
                    .into_iter()
                    .filter(|candidate| self.workspace_roots.iter().any(|r| r == candidate))
                    .collect()
            } else {
                filtered
                    .get(self.open_folder_popup.selected_index)
                    .cloned()
                    .or_else(|| {
                        (!trimmed.is_empty()).then(|| resolve_user_path(&self.cwd, &trimmed))
                    })
                    .filter(|candidate| self.workspace_roots.iter().any(|r| r == candidate))
                    .into_iter()
                    .collect()
            };

            self.close_open_folder_popup();
            if targets.is_empty() {
                let msg = "No matching workspace folder selected".to_string();
                self.status_message = Some(msg.clone());
                self.announce_error(&msg);
            } else {
                self.remove_folders_from_workspace(&targets);
            }
            return;
        }

        if mode == OpenFolderPopupMode::AddToWorkspace && !checked_paths.is_empty() {
            self.close_open_folder_popup();
            self.add_folders_to_workspace(&checked_paths);
            return;
        }

        let target = if !trimmed.is_empty() {
            let candidate = resolve_user_path(&self.cwd, &trimmed);
            if trimmed.ends_with('/') || self.open_folder_popup.selected_index > 0 {
                filtered
                    .get(self.open_folder_popup.selected_index)
                    .cloned()
                    .unwrap_or(candidate)
            } else if candidate.exists() {
                candidate
            } else if let Some(suggested) = filtered.get(self.open_folder_popup.selected_index) {
                suggested.clone()
            } else {
                candidate
            }
        } else if let Some(suggested) = filtered.get(self.open_folder_popup.selected_index) {
            suggested.clone()
        } else {
            self.cwd.clone()
        };

        self.close_open_folder_popup();
        match mode {
            OpenFolderPopupMode::NewWindow => self.open_folder_in_new_window(&target),
            OpenFolderPopupMode::AddToWorkspace => self.add_folder_to_workspace(&target),
            OpenFolderPopupMode::RemoveFromWorkspace => {}
        }
    }
}
