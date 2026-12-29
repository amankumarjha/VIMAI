use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use super::tree::WORKSPACE_HEADER_PATH;
use super::types::ExplorerPlugin;

fn is_valid_entry_name(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\', '\0']) {
        return false;
    }
    let mut components = Path::new(name).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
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
                if !is_valid_entry_name(&self.create_name) {
                    self.last_error = Some(format!(
                        "Invalid entry name '{}': must be a single path segment without '/', '\\', '..', or NUL",
                        self.create_name
                    ));
                    self.create_name.clear();
                    return;
                }
                let target_dir = self.target_directory_for_creation();
                let target_path = target_dir.join(&self.create_name);
                let res = if mode == "file" {
                    fs::write(&target_path, "")
                } else {
                    fs::create_dir_all(&target_path)
                };
                if let Err(err) = res {
                    self.last_error = Some(format!(
                        "Failed to create '{}': {}",
                        self.create_name, err
                    ));
                } else {
                    self.expanded.insert(target_dir);
                    self.rebuild_tree();
                }
            }
            self.create_name.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_entry_names() {
        assert!(is_valid_entry_name("file.txt"));
        assert!(is_valid_entry_name(".env"));
        assert!(!is_valid_entry_name(""));
        assert!(!is_valid_entry_name("."));
        assert!(!is_valid_entry_name(".."));
        assert!(!is_valid_entry_name("../escape"));
        assert!(!is_valid_entry_name("a/b"));
        assert!(!is_valid_entry_name("a\\b"));
        assert!(!is_valid_entry_name("a\0b"));
    }
}
