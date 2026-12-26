use std::{
    fs,
    path::PathBuf,
};

use crate::plugins::SidebarCommand;

use super::snapshot::{
    owner_root_for, push_deleted_history, snapshot_dir_entries, write_private_preview_file,
    MAX_SNAPSHOT_FILE_BYTES,
};
use super::tree::WORKSPACE_HEADER_PATH;
use super::types::{DeletedItem, ExplorerPlugin, TreeItem};

impl ExplorerPlugin {
    pub fn execute_file_action(&mut self, action_id: &str) -> Vec<SidebarCommand> {
        match action_id {
            "create-file" => {
                self.create_mode = Some("file".to_string());
                self.create_name.clear();
                Vec::new()
            }
            "create-dir" => {
                self.create_mode = Some("dir".to_string());
                self.create_name.clear();
                Vec::new()
            }
            "create-auto-file" => self
                .create_auto_file()
                .map(|path| {
                    vec![SidebarCommand::OpenFile {
                        path,
                        line: None,
                        focus: false,
                        add_to_open_editors: false,
                    }]
                })
                .unwrap_or_default(),
            "create-auto-dir" => {
                self.create_auto_dir();
                Vec::new()
            }
            "open-workspace" => vec![SidebarCommand::OpenWorkspacePicker],
            "add-external-folder" => vec![SidebarCommand::OpenExternalFolderPicker],
            "remove-folder-from-workspace" | "remove-external-folder" => {
                let target_root = if self.roots.len() <= 1 {
                    None
                } else {
                    self.get_selected_root()
                };
                vec![SidebarCommand::RemoveFolderFromWorkspace(target_root)]
            }
            "delete" => {
                self.delete_selected();
                self.last_error
                    .take()
                    .map(|err| vec![SidebarCommand::SetStatus(err)])
                    .unwrap_or_default()
            }
            "restore" => {
                self.restore_last_deleted();
                self.last_error
                    .take()
                    .map(|err| vec![SidebarCommand::SetStatus(err)])
                    .unwrap_or_default()
            }
            "toggle-select" => self.toggle_select_file_at(self.selected),
            "clear-selection" => {
                self.clear_selected_files();
                vec![SidebarCommand::SetStatus("Cleared selected files".to_string())]
            }
            "compare-selected" => self.compare_selected_files(),
            _ => Vec::new(),
        }
    }

    pub fn delete_selected(&mut self) {
        self.last_error = None;
        let ws_header = PathBuf::from(WORKSPACE_HEADER_PATH);
        let Some(item) = self.items.get(self.selected).cloned() else {
            return;
        };
        if item.path == ws_header || item.path == self.cwd || self.roots.contains(&item.path) {
            return;
        }
        if item.is_deleted {
            self.deleted_history.retain(|d| d.original_path != item.path);
            self.selected_files.retain(|p| p != &item.path);
            self.rebuild_tree();
            return;
        }
        if item.is_dir {
            let mut entries = Vec::new();
            let mut total_bytes = 0u64;
            if let Err(err) = snapshot_dir_entries(&item.path, &item.path, &mut total_bytes, &mut entries) {
                self.last_error = Some(err);
                return;
            }
            if let Err(err) = fs::remove_dir_all(&item.path) {
                self.last_error = Some(format!(
                    "Failed to delete folder '{}': {}",
                    item.path.display(),
                    err
                ));
                return;
            }
            self.selected_files
                .retain(|p| p != &item.path && !p.starts_with(&item.path));
            push_deleted_history(
                &mut self.deleted_history,
                DeletedItem {
                    original_path: item.path,
                    is_dir: true,
                    content: None,
                    entries,
                },
            );
        } else {
            let meta_len = fs::metadata(&item.path).map(|m| m.len()).unwrap_or(0);
            if meta_len > MAX_SNAPSHOT_FILE_BYTES {
                self.last_error = Some(format!(
                    "Refusing to delete '{}': exceeds 16 MB undo snapshot limit",
                    item.path.display()
                ));
                return;
            }
            let content = match fs::read(&item.path) {
                Ok(bytes) => Some(bytes),
                Err(err) => {
                    self.last_error = Some(format!(
                        "Failed to read '{}' before delete: {}",
                        item.path.display(),
                        err
                    ));
                    return;
                }
            };
            if let Err(err) = fs::remove_file(&item.path) {
                self.last_error = Some(format!(
                    "Failed to delete file '{}': {}",
                    item.path.display(),
                    err
                ));
                return;
            }
            self.selected_files.retain(|p| p != &item.path);
            push_deleted_history(
                &mut self.deleted_history,
                DeletedItem {
                    original_path: item.path,
                    is_dir: false,
                    content,
                    entries: Vec::new(),
                },
            );
        }
        self.rebuild_tree();
    }

    pub fn get_preview_path_for_item(&self, item: &TreeItem) -> PathBuf {
        if !item.is_deleted && item.path.exists() {
            return item.path.clone();
        }

        let content_opt = self.deleted_history.iter().rev().find_map(|d| {
            (d.original_path == item.path)
                .then(|| d.content.clone())
                .flatten()
        });

        let content = if let Some(bytes) = content_opt {
            Some(bytes)
        } else {
            let repo_root = owner_root_for(&item.path, &self.roots, &self.cwd);
            let rel_path = item.path.strip_prefix(repo_root).unwrap_or(&item.path);
            let rel_str = rel_path.to_string_lossy().to_string();
            std::process::Command::new("git")
                .args(["show", &format!("HEAD:{}", rel_str)])
                .current_dir(repo_root)
                .output()
                .ok()
                .filter(|out| out.status.success())
                .map(|out| out.stdout)
        };

        if let Some(bytes) = content {
            if let Some(preview_file) = write_private_preview_file(&item.path, &bytes) {
                return preview_file;
            }
        }
        item.path.clone()
    }

    pub fn restore_last_deleted(&mut self) {
        self.last_error = None;
        let Some(item) = self.deleted_history.pop() else {
            return;
        };
        let mut errors = Vec::new();
        if item.is_dir {
            if let Err(err) = fs::create_dir_all(&item.original_path) {
                self.last_error = Some(format!(
                    "Failed to restore folder '{}': {}",
                    item.original_path.display(),
                    err
                ));
                self.deleted_history.push(item);
                return;
            }
            for entry in &item.entries {
                let target = item.original_path.join(&entry.rel_path);
                if entry.is_dir {
                    if let Err(err) = fs::create_dir_all(&target) {
                        errors.push(format!("{}: {}", target.display(), err));
                    }
                } else if let Some(ref link_target) = entry.symlink_target {
                    if let Some(parent) = target.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    #[cfg(unix)]
                    if let Err(err) = std::os::unix::fs::symlink(link_target, &target) {
                        errors.push(format!("{}: {}", target.display(), err));
                    }
                    #[cfg(not(unix))]
                    let _ = link_target;
                } else if let Some(ref content) = entry.content {
                    if let Some(parent) = target.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    if let Err(err) = fs::write(&target, content) {
                        errors.push(format!("{}: {}", target.display(), err));
                    }
                }
            }
        } else if let Some(ref content) = item.content {
            if let Some(parent) = item.original_path.parent() {
                if let Err(err) = fs::create_dir_all(parent) {
                    self.last_error = Some(format!(
                        "Failed to create parent for '{}': {}",
                        item.original_path.display(),
                        err
                    ));
                    self.deleted_history.push(item);
                    return;
                }
            }
            if let Err(err) = fs::write(&item.original_path, content) {
                self.last_error = Some(format!(
                    "Failed to restore file '{}': {}",
                    item.original_path.display(),
                    err
                ));
                self.deleted_history.push(item);
                return;
            }
        }
        if !errors.is_empty() {
            self.last_error = Some(format!("Partial restore errors: {}", errors.join("; ")));
        }
        self.rebuild_tree();
    }
}
