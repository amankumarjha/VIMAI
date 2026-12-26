use std::{fs, path::PathBuf};

use super::tree::WORKSPACE_HEADER_PATH;
use super::types::ExplorerPlugin;

fn is_auto_test_name(name: &str) -> bool {
    if let Some(rest) = name.strip_prefix("test-") {
        let num_part = rest.strip_suffix(".txt").unwrap_or(rest);
        !num_part.is_empty() && num_part.chars().all(|c| c.is_ascii_digit())
    } else {
        false
    }
}

impl ExplorerPlugin {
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
            let name = if is_dir { format!("test-{}", i) } else { format!("test-{}.txt", i) };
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
