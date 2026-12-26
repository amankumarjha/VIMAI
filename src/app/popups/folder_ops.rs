use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

use super::super::types::VimaiApp;
use super::suggestions::normalize_lexical_path;

pub(super) fn folder_display_name(folder: &Path) -> String {
    folder
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| folder.to_string_lossy().to_string())
}

impl VimaiApp {
    pub(super) fn is_workspace_root(&self, path: &Path) -> bool {
        let norm = normalize_lexical_path(path);
        let canon = fs::canonicalize(&norm).ok();
        self.workspace_roots.iter().any(|r| {
            if r == &norm || r == path {
                return true;
            }
            // Compare canonical paths so symlinks (e.g. /home vs /var/home) match.
            if let (Some(c1), Ok(c2)) = (&canon, fs::canonicalize(r)) {
                return c1 == &c2;
            }
            false
        })
    }

    pub fn add_folders_to_workspace(&mut self, folders: &[PathBuf]) {
        if folders.len() == 1 {
            self.add_folder_to_workspace(&folders[0]);
            return;
        }
        let mut added_names = Vec::new();
        let mut skipped = 0usize;
        for folder in folders {
            let resolved = if folder.is_absolute() {
                normalize_lexical_path(folder)
            } else {
                normalize_lexical_path(&self.cwd.join(folder))
            };
            if resolved.is_dir() && !self.is_workspace_root(&resolved) {
                added_names.push(folder_display_name(&resolved));
                self.workspace_roots.push(resolved);
            } else {
                skipped += 1;
            }
        }
        if added_names.is_empty() {
            if skipped > 0 {
                self.activate_sidebar_view("explorer");
                let msg = "Selected folders are already in workspace or invalid".to_string();
                self.status_message = Some(msg.clone());
                self.announce_polite(&msg);
            }
            return;
        }
        self.sidebar_host.notify_roots_changed(&self.workspace_roots);
        self.persist_workspace_roots();
        self.activate_sidebar_view("explorer");
        let msg = if added_names.len() == 1 {
            format!("Added '{}' to workspace", added_names[0])
        } else {
            format!("Added {} folders to workspace", added_names.len())
        };
        self.status_message = Some(msg.clone());
        self.announce_polite(&msg);
    }

    pub fn add_folder_to_workspace(&mut self, folder: &Path) {
        let resolved = if folder.is_absolute() {
            normalize_lexical_path(folder)
        } else {
            normalize_lexical_path(&self.cwd.join(folder))
        };

        if !resolved.exists() {
            let msg = format!("Folder does not exist: {}", resolved.display());
            self.status_message = Some(msg.clone());
            self.announce_error(&msg);
            return;
        }
        if !resolved.is_dir() {
            let msg = format!("Cannot add '{}': not a directory", resolved.display());
            self.status_message = Some(msg.clone());
            self.announce_error(&msg);
            return;
        }

        let display_name = folder_display_name(&resolved);
        if self.is_workspace_root(&resolved) {
            self.activate_sidebar_view("explorer");
            let msg = format!("'{}' is already in workspace", display_name);
            self.status_message = Some(msg.clone());
            self.announce_polite(&msg);
            return;
        }

        self.workspace_roots.push(resolved);
        self.sidebar_host.notify_roots_changed(&self.workspace_roots);
        self.persist_workspace_roots();
        self.activate_sidebar_view("explorer");
        let msg = format!("Added '{}' to workspace", display_name);
        self.status_message = Some(msg.clone());
        self.announce_polite(&msg);
    }

    pub fn open_folder_in_new_window(&mut self, folder: &Path) {
        let current_exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("vimai"));
        let folder_path = if folder.exists() {
            folder.to_path_buf()
        } else {
            let _ = fs::create_dir_all(folder);
            folder.to_path_buf()
        };

        let display_name = folder_display_name(&folder_path);

        let is_vimai_bin = current_exe
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s == "vimai")
            .unwrap_or(false);

        if !is_vimai_bin || cfg!(test) {
            self.status_message = Some(format!("Opened '{}' in new window", display_name));
            return;
        }

        let bin = current_exe.to_str().unwrap_or("vimai");
        let terms: [(&str, Vec<&str>); 8] = [
            ("x-terminal-emulator", vec!["-e", bin]),
            ("gnome-terminal", vec!["--", bin]),
            ("ptyxis", vec!["--", bin]),
            ("alacritty", vec!["-e", bin]),
            ("kitty", vec![bin]),
            ("konsole", vec!["-e", bin]),
            ("wezterm", vec!["start", "--", bin]),
            ("xterm", vec!["-e", bin]),
        ];

        let spawned = terms.iter().any(|(term, args)| {
            Command::new(term)
                .args(args)
                .current_dir(&folder_path)
                .spawn()
                .is_ok()
        });

        if !spawned {
            let _ = Command::new(&current_exe)
                .current_dir(&folder_path)
                .spawn();
        }

        self.status_message = Some(format!("Opened '{}' in new window", display_name));
    }
}
