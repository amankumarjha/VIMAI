use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use crate::shared::{is_ignored_dir_name, run_git_porcelain};

use super::types::{ExplorerPlugin, TreeItem};

pub const WORKSPACE_HEADER_PATH: &str = "__WORKSPACE_HEADER__";

pub fn resolve_root_folder_name(root: &Path) -> String {
    let default_name = root.file_name().unwrap_or_default().to_string_lossy().to_string();
    if default_name.is_empty() || default_name == "workspace" {
        for var in ["VIMAI_WORKSPACE_NAME", "WORKSPACE_NAME"] {
            if let Ok(name) = std::env::var(var) {
                let trimmed = name.trim();
                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }
            }
        }

        if let Ok(git_cfg) = fs::read_to_string(root.join(".git").join("config")) {
            for line in git_cfg.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("url") {
                    if let Some((_, url)) = trimmed.split_once('=') {
                        let url_trim = url.trim().trim_end_matches(".git");
                        if let Some((_, repo_name)) = url_trim.rsplit_once('/') {
                            if !repo_name.is_empty() {
                                return repo_name.to_string();
                            }
                        }
                    }
                }
            }
        }

        if let Ok(cargo_str) = fs::read_to_string(root.join("Cargo.toml")) {
            for line in cargo_str.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("name") {
                    if let Some((_, val)) = trimmed.split_once('=') {
                        let pkg = val.trim().trim_matches('"').trim_matches('\'').trim();
                        if !pkg.is_empty() {
                            return pkg.to_string();
                        }
                    }
                }
            }
        }
    }

    if default_name.is_empty() {
        "workspace".to_string()
    } else {
        default_name
    }
}

impl ExplorerPlugin {
    pub fn set_external_picker_mode(&mut self, mode: Option<String>) {
        self.external_picker_mode = mode;
        self.rebuild_tree();
    }

    pub fn exit_external_picker_mode(&mut self) {
        self.external_picker_mode = None;
        self.rebuild_tree();
    }

    pub fn refresh_git_status(&mut self) {
        self.git_status_cache.clear();
        let roots_to_check = if self.roots.is_empty() {
            vec![self.cwd.clone()]
        } else {
            self.roots.clone()
        };

        for root in roots_to_check {
            let Some(entries) = run_git_porcelain(&root) else {
                continue;
            };
            for item in entries {
                let full_path = root.join(&item.rel_path);
                let marker = if item.raw_code.contains('D') {
                    "D"
                } else if item.raw_code.contains('A') {
                    "A"
                } else if item.raw_code.contains('?') {
                    "U"
                } else if item.raw_code.contains('M') {
                    "M"
                } else {
                    "*"
                };
                self.git_status_cache.insert(full_path, marker.to_string());
            }
        }
    }

    /// Aggregates git status for folders based on descendant files and deleted history.
    /// Modified/deleted files give folder status "M", untracked/added give "U" or "A".
    pub fn build_folder_git_status_map(&self) -> HashMap<PathBuf, String> {
        let mut map: HashMap<PathBuf, String> = HashMap::new();

        for (path, status) in &self.git_status_cache {
            let is_modified = matches!(status.as_str(), "*" | "M" | "D");

            if path.is_dir() {
                if is_modified {
                    map.insert(path.clone(), "M".to_string());
                } else {
                    map.entry(path.clone()).or_insert_with(|| status.clone());
                }
            }

            let mut current = path.parent();
            while let Some(dir) = current {
                if is_modified {
                    map.insert(dir.to_path_buf(), "M".to_string());
                } else if !map.get(dir).map(|s| s == "M" || s == "*").unwrap_or(false) {
                    map.insert(dir.to_path_buf(), status.clone());
                }
                current = dir.parent();
            }
        }

        for item in &self.deleted_history {
            if !item.original_path.exists() {
                let mut current = item.original_path.parent();
                while let Some(dir) = current {
                    map.insert(dir.to_path_buf(), "M".to_string());
                    current = dir.parent();
                }
            }
        }

        map
    }

    pub fn rebuild_tree(&mut self) {
        self.refresh_git_status();
        self.sync_watches();
        self.items.clear();

        if self.external_picker_mode.is_some() {
            let root_to_browse = PathBuf::from("/");
            self.items.push(TreeItem {
                path: root_to_browse.clone(),
                is_dir: true,
                depth: 0,
                name: "/ (root)".to_string(),
                git_status: None,
                is_deleted: false,
            });
            if let Ok(entries) = fs::read_dir(&root_to_browse) {
                let mut list: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
                list.sort();
                for p in list {
                    let is_dir = p.is_dir();
                    let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                    self.items.push(TreeItem {
                        path: p,
                        is_dir,
                        depth: 1,
                        name,
                        git_status: None,
                        is_deleted: false,
                    });
                }
            }
            return;
        }

        let ws_header_path = PathBuf::from(WORKSPACE_HEADER_PATH);
        let header_name = self.workspace_name.clone().unwrap_or_else(|| "WORKSPACE".to_string());
        self.items.push(TreeItem {
            path: ws_header_path.clone(),
            is_dir: true,
            depth: 0,
            name: header_name,
            git_status: None,
            is_deleted: false,
        });

        if self.expanded.contains(&ws_header_path) {
            let folder_status_map = self.build_folder_git_status_map();
            let roots = self.roots.clone();
            for (root_idx, root) in roots.iter().enumerate() {
                let root_folder_name = resolve_root_folder_name(root);
                let display_name = if roots.len() > 1 {
                    format!("[{}] {}", root_idx + 1, root_folder_name)
                } else {
                    root_folder_name
                };

                let git_status = folder_status_map.get(root).cloned();
                self.items.push(TreeItem {
                    path: root.clone(),
                    is_dir: true,
                    depth: 1,
                    name: display_name,
                    git_status,
                    is_deleted: false,
                });

                if self.expanded.contains(root) {
                    self.populate_dir(root, 2, &folder_status_map);
                }
            }
        }

        if self.selected >= self.selectable_count() && self.selectable_count() > 0 {
            self.selected = self.selectable_count() - 1;
        }
    }

    pub(crate) fn populate_dir(
        &mut self,
        dir: &Path,
        depth: usize,
        folder_status_map: &HashMap<PathBuf, String>,
    ) {
        if !self.expanded.contains(dir) {
            return;
        }

        let mut entries = Vec::new();
        if let Ok(read_dir) = fs::read_dir(dir) {
            for entry in read_dir.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if is_ignored_dir_name(&name) {
                    continue;
                }
                if crate::swap_file::is_vim_temporary_file(&name) {
                    let _ = fs::remove_file(&path);
                    continue;
                }
                entries.push((path, entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false), name));
            }
        }

        for item in &self.deleted_history {
            if item.original_path.parent() == Some(dir) && !item.original_path.exists()
                && !entries.iter().any(|(p, _, _)| p == &item.original_path)
            {
                let name = item.original_path.file_name().unwrap_or_default().to_string_lossy().to_string();
                entries.push((item.original_path.clone(), item.is_dir, name));
            }
        }
        for (path, marker) in &self.git_status_cache {
            if marker == "D" && path.parent() == Some(dir) && !path.exists()
                && !entries.iter().any(|(p, _, _)| p == path)
            {
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                entries.push((path.clone(), false, name));
            }
        }

        entries.sort_by(|a, b| match (a.1, b.1) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.2.cmp(&b.2),
        });

        for (path, is_dir, name) in entries {
            let is_in_deleted_history = self.deleted_history.iter().any(|d| d.original_path == path && !path.exists());
            let is_git_deleted = self.git_status_cache.get(&path).is_some_and(|s| s == "D") && !path.exists();
            let is_deleted = is_in_deleted_history || is_git_deleted;

            let git_status = if is_deleted {
                Some("D".to_string())
            } else if is_dir {
                folder_status_map.get(&path).cloned()
            } else {
                self.git_status_cache.get(&path).cloned()
            };

            self.items.push(TreeItem {
                path: path.clone(),
                is_dir,
                depth,
                name,
                git_status,
                is_deleted,
            });

            if is_dir && self.expanded.contains(&path) {
                self.populate_dir(&path, depth + 1, folder_status_map);
            }
        }
    }
}
