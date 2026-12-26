use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::plugins::SidebarCommand;

use super::tree::WORKSPACE_HEADER_PATH;
use super::types::{DeletedEntry, DeletedItem, ExplorerPlugin, TreeItem};

fn snapshot_dir_entries(root: &Path, current: &Path, out: &mut Vec<DeletedEntry>) -> Result<(), String> {
    let dir_entries = fs::read_dir(current)
        .map_err(|e| format!("Failed to read '{}': {}", current.display(), e))?;
    for entry_res in dir_entries {
        let entry = entry_res
            .map_err(|e| format!("Failed to inspect '{}': {}", current.display(), e))?;
        let path = entry.path();
        let rel_path = path
            .strip_prefix(root)
            .map_err(|e| format!("Invalid path '{}': {}", path.display(), e))?
            .to_path_buf();
        let file_type = entry
            .file_type()
            .map_err(|e| format!("Failed to stat '{}': {}", path.display(), e))?;
        if file_type.is_symlink() {
            let target = fs::read_link(&path)
                .map_err(|e| format!("Failed to read symlink '{}': {}", path.display(), e))?;
            out.push(DeletedEntry {
                rel_path,
                is_dir: false,
                content: None,
                symlink_target: Some(target),
            });
        } else if file_type.is_dir() {
            out.push(DeletedEntry {
                rel_path,
                is_dir: true,
                content: None,
                symlink_target: None,
            });
            snapshot_dir_entries(root, &path, out)?;
        } else if file_type.is_file() {
            let content = fs::read(&path)
                .map_err(|e| format!("Failed to snapshot '{}': {}", path.display(), e))?;
            out.push(DeletedEntry {
                rel_path,
                is_dir: false,
                content: Some(content),
                symlink_target: None,
            });
        }
    }
    Ok(())
}

fn is_auto_test_name(name: &str) -> bool {
    if let Some(rest) = name.strip_prefix("test-") {
        let num_part = rest.strip_suffix(".txt").unwrap_or(rest);
        !num_part.is_empty() && num_part.chars().all(|c| c.is_ascii_digit())
    } else {
        false
    }
}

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
            if let Err(err) = snapshot_dir_entries(&item.path, &item.path, &mut entries) {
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
            self.deleted_history.push(DeletedItem {
                original_path: item.path,
                is_dir: true,
                content: None,
                entries,
            });
        } else {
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
            self.deleted_history.push(DeletedItem {
                original_path: item.path,
                is_dir: false,
                content,
                entries: Vec::new(),
            });
        }
        self.rebuild_tree();
    }

    pub fn get_preview_path_for_item(&self, item: &TreeItem) -> PathBuf {
        if !item.is_deleted && item.path.exists() {
            return item.path.clone();
        }

        let content_opt = self.deleted_history.iter().rev().find_map(|d| {
            (d.original_path == item.path).then(|| d.content.clone()).flatten()
        });

        let content = if let Some(bytes) = content_opt {
            Some(bytes)
        } else {
            let rel_path = item.path.strip_prefix(&self.cwd).unwrap_or(&item.path);
            let rel_str = rel_path.to_string_lossy().to_string();
            std::process::Command::new("git")
                .args(["show", &format!("HEAD:{}", rel_str)])
                .current_dir(&self.cwd)
                .output()
                .ok()
                .filter(|out| out.status.success())
                .map(|out| out.stdout)
        };

        if let Some(bytes) = content {
            let preview_dir = std::env::temp_dir()
                .join("vimai_preview")
                .join(format!("pid_{}", std::process::id()));
            let _ = fs::create_dir_all(&preview_dir);
            let filename = item.path.file_name().unwrap_or_default();
            let preview_file = preview_dir.join(filename);
            if fs::write(&preview_file, bytes).is_ok() {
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

    pub fn target_directory_for_creation(&self) -> PathBuf {
        let ws_header = PathBuf::from(WORKSPACE_HEADER_PATH);
        if let Some(item) = self.items.get(self.selected) {
            if item.path == ws_header || self.roots.contains(&item.path) || item.path == self.cwd {
                self.get_selected_root().unwrap_or_else(|| self.cwd.clone())
            } else if item.is_dir {
                let name = item.path.file_name().unwrap_or_default().to_string_lossy();
                if is_auto_test_name(&name) {
                    item.path.parent().unwrap_or(&self.cwd).to_path_buf()
                } else {
                    item.path.clone()
                }
            } else {
                item.path.parent().unwrap_or(&self.cwd).to_path_buf()
            }
        } else {
            self.get_selected_root().unwrap_or_else(|| self.cwd.clone())
        }
    }

    fn create_auto_entry(&mut self, is_dir: bool) -> Option<PathBuf> {
        let target_dir = self.target_directory_for_creation();
        let _ = fs::create_dir_all(&target_dir);

        let mut i = 1usize;
        let target_path = loop {
            let name = if is_dir {
                format!("test-{}", i)
            } else {
                format!("test-{}.txt", i)
            };
            let path = target_dir.join(name);
            if !path.exists() {
                break path;
            }
            i += 1;
        };

        let created = if is_dir {
            fs::create_dir_all(&target_path).is_ok()
        } else {
            fs::write(&target_path, "").is_ok()
        };
        if created {
            self.expanded.insert(target_dir);
            self.rebuild_tree();
            if let Some(pos) = self.items.iter().position(|it| it.path == target_path) {
                self.selected = pos;
            }
            Some(target_path)
        } else {
            None
        }
    }

    pub fn create_auto_file(&mut self) -> Option<PathBuf> {
        self.create_auto_entry(false)
    }

    pub fn create_auto_dir(&mut self) -> Option<PathBuf> {
        self.create_auto_entry(true)
    }

    pub fn commit_create(&mut self) {
        if let Some(mode) = self.create_mode.take() {
            if !self.create_name.is_empty() {
                let target_dir = self.target_directory_for_creation();
                let target_path = target_dir.join(&self.create_name);
                if mode == "file" {
                    let _ = fs::write(&target_path, "");
                } else {
                    let _ = fs::create_dir_all(&target_path);
                }
                self.expanded.insert(target_dir);
                self.rebuild_tree();
            }
            self.create_name.clear();
        }
    }
}
