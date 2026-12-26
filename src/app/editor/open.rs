use std::path::Path;

use crate::swap_file::{clean_blank_swap_files, process_swap_files};

use super::super::types::VimaiApp;

impl VimaiApp {
    pub fn open_file_in_editor(&mut self, path: &Path, line: Option<usize>) {
        self.open_file_in_editor_with_focus(path, line, true);
    }

    pub fn open_file_in_editor_with_focus(
        &mut self,
        path: &Path,
        line: Option<usize>,
        focus: bool,
    ) {
        process_swap_files(path, &self.config.explorer.swap_file_action, &self.cwd);
        let target_pane = self.resolve_editor_target_pane_id();
        let escaped_path = self.format_vim_path(path);
        let shell_path = self.format_shell_path(path);
        let line_flag = line.filter(|&l| l > 0).map(|l| format!("+{} ", l)).unwrap_or_default();
        let line_ex = line.filter(|&l| l > 0).map(|l| format!(":{}\r", l)).unwrap_or_default();

        let already_active = self.active_file.as_deref() == Some(path);
        let prev_file_modified = self.is_active_file_modified();
        let prev_file = self.active_file.clone();

        let is_alive = self
            .panes
            .get_mut(&target_pane)
            .map(|s| s.is_alive())
            .unwrap_or(false);

        let orig_diff_file = if self.is_file_changed(path) {
            self.get_original_file_for_diff(path)
        } else {
            None
        };

        if !is_alive {
            let editor_cmd = Self::editor_command_name();
            let cmd = if let Some(ref orig_path) = orig_diff_file {
                self.editor_diff_launch_cmd(&shell_path, orig_path)
            } else if focus {
                format!("{} {}{}", editor_cmd, line_flag, shell_path)
            } else {
                format!("{} -n {}{}", editor_cmd, line_flag, shell_path)
            };
            let dims = self.current_pane_dims(target_pane);
            self.spawn_pane_session(target_pane, &cmd, Some(dims));
        } else {
            let diff_ex = orig_diff_file
                .as_deref()
                .map(|orig| format!("{}{}", self.editor_diff_ex_cmd(&escaped_path, orig), line_ex));
            let diff_launch = orig_diff_file
                .as_deref()
                .map(|orig| self.editor_diff_launch_cmd(&shell_path, orig));

            let write_err = if let Some(session) = self.panes.get_mut(&target_pane) {
                if Self::is_session_editor(session) {
                    if !already_active || focus {
                        let cmd = if let Some(ex) = diff_ex {
                            ex
                        } else if focus {
                            format!(
                                "\x1b:set autoread\r:silent! only\r:diffoff!\r:edit! {}\r{}",
                                escaped_path, line_ex
                            )
                        } else {
                            format!(
                                "\x1b:set autoread\r:silent! only\r:diffoff!\r:noswapfile edit! {}\r{}",
                                escaped_path, line_ex
                            )
                        };
                        session.write_bytes(cmd.as_bytes()).err().map(|e| e.to_string())
                    } else {
                        None
                    }
                } else {
                    let editor_cmd = diff_launch.unwrap_or_else(|| {
                        format!("{} {}{}", Self::editor_command_name(), line_flag, shell_path)
                    });
                    let cmd = format!("\x03\x15{}\r", editor_cmd);
                    session.write_bytes(cmd.as_bytes()).err().map(|e| e.to_string())
                }
            } else {
                None
            };
            if let Some(err) = write_err {
                self.status_message = Some(format!("Failed to open file in editor: {}", err));
            }
        }

        if let Some(ref prev) = prev_file {
            if prev != path && !prev_file_modified {
                process_swap_files(prev, &self.config.explorer.swap_file_action, &self.cwd);
            }
        }

        if let Some(parent) = path.parent() {
            clean_blank_swap_files(
                parent,
                self.active_file.as_deref(),
                self.is_active_file_modified(),
            );
        }
        clean_blank_swap_files(
            &self.cwd,
            self.active_file.as_deref(),
            self.is_active_file_modified(),
        );

        self.set_active_file_state(Some(path.to_path_buf()), true);
        if focus {
            self.focused = target_pane.to_string();
        }
    }
}
