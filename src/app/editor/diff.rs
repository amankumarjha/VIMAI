use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::swap_file::process_swap_files;

use super::super::types::{VimaiApp, PRIMARY_PANE_ID};

#[cfg(unix)]
fn current_euid() -> u32 {
    unsafe { libc::geteuid() }
}

/// Returns the per-user, per-PID private directory for git HEAD diff snapshots.
pub fn diff_temp_dir() -> PathBuf {
    #[cfg(unix)]
    let name = format!("vimai_diff_u{}_p{}", current_euid(), std::process::id());
    #[cfg(not(unix))]
    let name = format!("vimai_diff_p{}", std::process::id());
    std::env::temp_dir().join(name)
}

fn ensure_private_diff_dir(dir: &Path) -> Option<()> {
    match fs::symlink_metadata(dir) {
        Ok(meta) => {
            if !meta.file_type().is_dir() || meta.file_type().is_symlink() {
                return None;
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::{MetadataExt, PermissionsExt};
                if meta.uid() != current_euid() {
                    return None;
                }
                if meta.permissions().mode() & 0o077 != 0 {
                    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).ok()?;
                }
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            builder.create(dir).ok()?;
        }
        Err(_) => return None,
    }
    Some(())
}

fn write_private_diff_file(temp_filename: &str, bytes: &[u8]) -> Option<PathBuf> {
    if temp_filename.is_empty()
        || temp_filename.contains(['/', '\\', '\0'])
        || temp_filename == "."
        || temp_filename == ".."
    {
        return None;
    }
    let temp_dir = diff_temp_dir();
    ensure_private_diff_dir(&temp_dir)?;
    let temp_path = temp_dir.join(temp_filename);

    let mut opts = fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let mut file = opts.open(&temp_path).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let meta = file.metadata().ok()?;
        if !meta.is_file() || meta.uid() != current_euid() {
            return None;
        }
    }
    file.write_all(bytes).ok()?;
    Some(temp_path)
}

impl VimaiApp {
    /// Checks if a file exists in git HEAD and has modifications compared to HEAD.
    pub fn is_file_changed(&self, path: &Path) -> bool {
        let rel_path = path.strip_prefix(&self.cwd).unwrap_or(path);
        let rel_str = rel_path.to_string_lossy();
        if rel_str.is_empty() {
            return false;
        }

        let in_head = Command::new("git")
            .args(["cat-file", "-e", &format!("HEAD:{}", rel_str)])
            .current_dir(&self.cwd)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);

        if !in_head {
            return false;
        }

        let diff_exit = Command::new("git")
            .args(["diff", "--quiet", "HEAD", "--"])
            .arg(rel_path)
            .current_dir(&self.cwd)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.code())
            .unwrap_or(None);

        diff_exit == Some(1)
    }

    /// Extracts the original unmodified version of the file from git HEAD to a temp path.
    pub fn get_original_file_for_diff(&self, path: &Path) -> Option<PathBuf> {
        let rel_path = path.strip_prefix(&self.cwd).unwrap_or(path);
        let show_spec = format!("HEAD:{}", rel_path.to_string_lossy());

        let output = Command::new("git")
            .args(["show", &show_spec])
            .current_dir(&self.cwd)
            .stderr(Stdio::null())
            .output()
            .ok()?;

        if !output.status.success() {
            return None;
        }

        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
        let file_stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
        let temp_filename = if ext.is_empty() {
            format!("HEAD_{}", file_stem)
        } else {
            format!("HEAD_{}.{}", file_stem, ext)
        };

        write_private_diff_file(&temp_filename, &output.stdout)
    }

    pub fn try_reload_active_file(&mut self) -> bool {
        let Some(active_path) = self.active_file.clone() else {
            self.pending_editor_reload = false;
            return false;
        };

        let orig_diff_file = if self.is_file_changed(&active_path) {
            self.get_original_file_for_diff(&active_path)
        } else {
            None
        };
        let escaped_path = self.format_vim_path(&active_path);
        let diff_ex = orig_diff_file
            .as_deref()
            .map(|orig| self.editor_diff_ex_cmd(&escaped_path, orig));
        let has_comparing = !self.comparing_files.is_empty();

        let outcome = if let Some(session) = self.panes.get_mut(&PRIMARY_PANE_ID) {
            if !session.is_alive() || !Self::is_session_editor(session) {
                None
            } else if Self::is_session_buffer_modified(session) {
                Some((false, false, None))
            } else if !Self::is_editor_normal_mode(session) {
                Some((true, false, None))
            } else if has_comparing {
                let err = session
                    .write_bytes(b"\x1b:silent! checktime\r")
                    .err()
                    .map(|e| e.to_string());
                Some((false, err.is_none(), err))
            } else if let Some(cmd) = diff_ex {
                let err = session
                    .write_bytes(cmd.as_bytes())
                    .err()
                    .map(|e| e.to_string());
                Some((false, err.is_none(), err))
            } else {
                let err = session
                    .write_bytes(b"\x1b:silent! checktime\r")
                    .err()
                    .map(|e| e.to_string());
                Some((false, err.is_none(), err))
            }
        } else {
            None
        };

        if let Some((pending, reloaded, err)) = outcome {
            self.pending_editor_reload = pending;
            if let Some(e) = err {
                self.status_message = Some(format!("Failed to reload active file: {}", e));
            }
            reloaded
        } else {
            false
        }
    }

    pub fn on_focus_editor(&mut self) {
        self.ensure_editor_running();
        let file_changed = self.pending_editor_reload || self.file_watcher.check_and_update();
        let should_reload = if let Some(session) = self.panes.get_mut(&PRIMARY_PANE_ID) {
            if Self::is_session_editor(session) {
                let _ = session.write_bytes(b"\x1b:setlocal swapfile\r");
                file_changed
                    && Self::is_editor_normal_mode(session)
                    && !Self::is_session_buffer_modified(session)
            } else {
                false
            }
        } else {
            false
        };
        if should_reload {
            let _ = self.try_reload_active_file();
        }
        if file_changed {
            self.pending_editor_reload = false;
        }
    }

    /// Opens two or more selected files side-by-side in `vimdiff` in the primary editor pane.
    pub fn compare_files_in_editor(&mut self, paths: &[PathBuf]) {
        if paths.len() < 2 {
            let msg = "Select at least 2 files to compare (Space to select)".to_string();
            self.announce_polite(&msg);
            self.status_message = Some(msg);
            return;
        }

        self.close_flow_canvas();
        for p in paths {
            process_swap_files(p, &self.config.explorer.swap_file_action, &self.cwd);
        }

        let target_pane = self.resolve_editor_target_pane_id();
        let is_alive = self
            .panes
            .get_mut(&target_pane)
            .map(|s| s.is_alive())
            .unwrap_or(false);

        let launch_cmd = self.build_vimdiff_compare_launch_command(paths);
        let ex_cmd = self.build_vimdiff_compare_ex_command(paths);
        if !is_alive {
            let dims = self.current_pane_dims(target_pane);
            self.spawn_pane_session(target_pane, &launch_cmd, Some(dims));
        } else if let Some(session) = self.panes.get_mut(&target_pane) {
            if Self::is_session_editor(session) {
                let _ = session.write_bytes(ex_cmd.as_bytes());
            } else {
                let cmd = format!("\x03\x15{}\r", launch_cmd);
                let _ = session.write_bytes(cmd.as_bytes());
            }
        }

        self.comparing_files = paths.to_vec();
        self.active_file = Some(paths[0].clone());
        self.sidebar_host.notify_active_file(Some(&paths[0]));
        self.file_watcher.watch_file(&paths[0]);
        self.pending_editor_reload = false;
        self.editing_file_override = Some(true);
        self.focused = target_pane.to_string();

        let names: Vec<String> = paths
            .iter()
            .map(|p| p.file_name().unwrap_or_default().to_string_lossy().to_string())
            .collect();
        let msg = format!(
            "Comparing with {}: {}",
            Self::vimdiff_command_name(),
            names.join(" <-> ")
        );
        self.announce_polite(&msg);
        self.status_message = Some(msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_snapshot_uses_private_per_pid_dir_and_mode_600_file() {
        let path = write_private_diff_file("HEAD_priv_check.rs", b"fn orig() {}\n").unwrap();
        let dir = diff_temp_dir();
        assert_eq!(path.parent(), Some(dir.as_path()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir_mode = fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
            let file_mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(dir_mode, 0o700);
            assert_eq!(file_mode, 0o600);
        }
        assert!(write_private_diff_file("../escape.rs", b"nope").is_none());
        let _ = fs::remove_file(&path);
    }
}
