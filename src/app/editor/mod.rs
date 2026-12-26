pub mod diff;
pub mod open;
pub mod probe;
pub mod state;

use std::path::{Path, PathBuf};

use crate::layout::collect_leaf_ids;
use crate::session::{DEFAULT_COLS, DEFAULT_ROWS};

use super::types::VimaiApp;

impl VimaiApp {
    pub fn command_exists(cmd: &str) -> bool {
        if cmd.is_empty() {
            return false;
        }
        if cmd.contains('/') {
            return Path::new(cmd).is_file();
        }
        if let Ok(path_var) = std::env::var("PATH") {
            for dir in path_var.split(':') {
                if Path::new(dir).join(cmd).is_file() {
                    return true;
                }
            }
        }
        false
    }

    pub fn editor_command_name() -> &'static str {
        if Self::command_exists("vim") {
            "vim"
        } else if Self::command_exists("vi") {
            "vi"
        } else if Self::command_exists("nvim") {
            "nvim"
        } else {
            "vi"
        }
    }

    pub fn vimdiff_command_name() -> &'static str {
        if Self::command_exists("vimdiff") {
            "vimdiff"
        } else if Self::command_exists("nvim") {
            "nvim -d"
        } else if Self::command_exists("vim") {
            "vim -d"
        } else {
            "vimdiff"
        }
    }

    pub(crate) fn relative_or_full_path(&self, path: &Path) -> String {
        let rel_path = path.strip_prefix(&self.cwd).unwrap_or(path);
        if rel_path.as_os_str().is_empty() {
            path.to_string_lossy().to_string()
        } else {
            rel_path.to_string_lossy().to_string()
        }
    }

    /// Escapes a filesystem path for Vim/Neovim Ex commands (`:edit!`, `:w`, `:diffsplit`).
    /// Strips control characters (`\0`, `\r`, `\n`) to prevent Ex command injection.
    pub fn escape_vim_fname(raw: &str) -> String {
        let cleaned: String = raw
            .chars()
            .filter(|&c| c != '\0' && c != '\r' && c != '\n')
            .collect();
        let mut out = String::with_capacity(cleaned.len() + 8);
        if cleaned.starts_with('-') || cleaned.starts_with('+') {
            out.push_str("./");
        }
        for ch in cleaned.chars() {
            if matches!(
                ch,
                '\\' | ' '
                    | '\t'
                    | '*'
                    | '?'
                    | '['
                    | ']'
                    | '{'
                    | '}'
                    | '$'
                    | '%'
                    | '#'
                    | '|'
                    | '"'
                    | '\''
                    | '`'
                    | ';'
                    | '!'
                    | '('
                    | ')'
                    | '&'
                    | '<'
                    | '>'
                    | '~'
            ) {
                out.push('\\');
            }
            out.push(ch);
        }
        out
    }

    pub(crate) fn format_vim_path(&self, path: &Path) -> String {
        Self::escape_vim_fname(&self.relative_or_full_path(path))
    }

    pub(crate) fn format_shell_path(&self, path: &Path) -> String {
        shell_words::quote(&self.relative_or_full_path(path)).into_owned()
    }

    pub(crate) fn editor_diff_launch_cmd(&self, shell_path: &str, orig_path: &Path) -> String {
        let orig_quoted = shell_words::quote(&orig_path.to_string_lossy()).into_owned();
        format!(
            "{} -c \"wincmd h | setlocal readonly buftype=nowrite | wincmd l\" {} {}",
            Self::vimdiff_command_name(),
            orig_quoted,
            shell_path
        )
    }

    pub(crate) fn editor_diff_ex_cmd(&self, escaped_path: &str, orig_path: &Path) -> String {
        let orig_escaped = Self::escape_vim_fname(&orig_path.to_string_lossy());
        format!(
            "\x1b:set autoread\r:silent! only\r:diffoff!\r:edit! {}\r:vert diffsplit {}\r:wincmd h\r:setlocal readonly buftype=nowrite\r:wincmd l\r",
            escaped_path, orig_escaped
        )
    }

    pub(crate) fn build_vimdiff_compare_launch_command(&self, paths: &[PathBuf]) -> String {
        let args: Vec<String> = paths.iter().map(|p| self.format_shell_path(p)).collect();
        format!("{} {}", Self::vimdiff_command_name(), args.join(" "))
    }

    pub(crate) fn build_vimdiff_compare_ex_command(&self, paths: &[PathBuf]) -> String {
        let mut cmd = format!(
            "\x1b:set autoread\r:silent! only\r:diffoff!\r:edit! {}\r",
            self.format_vim_path(&paths[0])
        );
        for p in &paths[1..] {
            cmd.push_str(&format!(
                ":rightbelow vert diffsplit {}\r",
                self.format_vim_path(p)
            ));
        }
        cmd.push_str(":wincmd t\r");
        cmd
    }

    pub(crate) fn resolve_editor_target_pane_id(&self) -> u32 {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        Self::resolve_open_target_pane_id(&leaf_ids, self.get_active_pane_id())
    }

    pub(crate) fn current_pane_dims(&self, pane_id: u32) -> (u16, u16) {
        self.panes
            .get(&pane_id)
            .map(|s| (s.current_rows, s.current_cols))
            .unwrap_or((DEFAULT_ROWS, DEFAULT_COLS))
    }

    pub(crate) fn clear_active_file_state(&mut self) {
        self.active_file = None;
        self.comparing_files.clear();
        self.file_watcher.unwatch();
        self.pending_editor_reload = false;
        self.editing_file_override = None;
    }

    pub(crate) fn set_active_file_state(&mut self, path: Option<PathBuf>, watch: bool) {
        self.comparing_files.clear();
        self.active_file = path.clone();
        self.sidebar_host.notify_active_file(self.active_file.as_deref());
        if watch {
            if let Some(ref p) = path {
                self.file_watcher.watch_file(p);
            } else {
                self.file_watcher.unwatch();
            }
        } else {
            self.file_watcher.unwatch();
        }
        self.pending_editor_reload = false;
        self.editing_file_override = Some(true);
    }

    pub fn ensure_editor_running(&mut self) {
        let target_pane = self.resolve_editor_target_pane_id();
        let is_alive = self
            .panes
            .get_mut(&target_pane)
            .map(|s| s.is_alive())
            .unwrap_or(false);

        let orig_diff_file = self
            .active_file
            .as_deref()
            .filter(|p| self.is_file_changed(p))
            .and_then(|p| self.get_original_file_for_diff(p));

        let restart_cmd = if self.comparing_files.len() >= 2 {
            self.build_vimdiff_compare_launch_command(&self.comparing_files)
        } else if let Some(ref path) = self.active_file {
            let shell_path = self.format_shell_path(path);
            if let Some(ref orig_path) = orig_diff_file {
                self.editor_diff_launch_cmd(&shell_path, orig_path)
            } else {
                format!("{} {}", Self::editor_command_name(), shell_path)
            }
        } else {
            Self::editor_command_name().to_string()
        };

        if !is_alive {
            let dims = self.current_pane_dims(target_pane);
            self.spawn_pane_session(target_pane, &restart_cmd, Some(dims));
            self.editing_file_override = Some(true);
            return;
        }

        let write_err = if let Some(session) = self.panes.get_mut(&target_pane) {
            if !Self::is_session_editor(session) {
                let cmd = format!("\x03\x15{}\r", restart_cmd);
                let res = session.write_bytes(cmd.as_bytes()).err().map(|e| e.to_string());
                self.editing_file_override = Some(true);
                res
            } else {
                None
            }
        } else {
            None
        };
        if let Some(err) = write_err {
            self.status_message = Some(format!("Failed to launch editor: {}", err));
        }
    }

    pub fn new_file_in_editor(&mut self) {
        let target_pane = self.resolve_editor_target_pane_id();
        let write_err = self
            .panes
            .get_mut(&target_pane)
            .and_then(|s| s.write_bytes(b"\x1b:tabnew\r").err())
            .map(|e| e.to_string());
        if let Some(err) = write_err {
            self.status_message = Some(format!("Failed to open new tab in editor: {}", err));
        }
        self.set_active_file_state(Some(PathBuf::from("Untitled")), false);
        self.focused = target_pane.to_string();
    }

    pub fn save_file_in_editor(&mut self) {
        let target_pane = self.resolve_editor_target_pane_id();
        let has_named_file = self
            .active_file
            .as_deref()
            .is_some_and(|p| p != Path::new("Untitled"));
        let cmd: &[u8] = if has_named_file { b"\x1b:w\r" } else { b"\x1b:w " };
        let write_err = self
            .panes
            .get_mut(&target_pane)
            .and_then(|s| s.write_bytes(cmd).err())
            .map(|e| e.to_string());
        if let Some(err) = write_err {
            self.status_message = Some(format!("Failed to save file in editor: {}", err));
        }
        self.focused = target_pane.to_string();
    }

    pub fn save_file_as_in_editor(&mut self, path: &Path) {
        let target_pane = self.resolve_editor_target_pane_id();
        let escaped = Self::escape_vim_fname(&path.to_string_lossy());
        let cmd = format!("\x1b:w {}\r", escaped);
        let write_err = self
            .panes
            .get_mut(&target_pane)
            .and_then(|s| s.write_bytes(cmd.as_bytes()).err())
            .map(|e| e.to_string());
        if let Some(err) = write_err {
            self.status_message = Some(format!("Failed to save file as: {}", err));
        }
        self.set_active_file_state(Some(path.to_path_buf()), true);
        self.focused = target_pane.to_string();
    }
}
