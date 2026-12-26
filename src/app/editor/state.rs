use std::{fs, path::PathBuf};

use crate::session::PaneSession;

use super::super::types::{VimaiApp, PRIMARY_PANE_ID, SECONDARY_PANE_ID};

fn row_has_modified_marker(line: &str) -> bool {
    line.split(|c: char| c.is_whitespace() || matches!(c, '│' | '|' | '┃' | '' | '' | '' | ''))
        .any(|tok| matches!(tok, "[+]" | "[Modified]"))
}

impl VimaiApp {
    pub fn is_session_buffer_modified(session: &PaneSession) -> bool {
        let (rows, cols) = session.terminal.screen().size();
        let screen = session.terminal.screen();
        let check_start = rows.saturating_sub(3);
        for r in check_start..rows {
            let mut line = String::new();
            for c in 0..cols {
                if let Some(cell) = screen.cell(r, c) {
                    line.push_str(&cell.contents());
                }
            }
            if row_has_modified_marker(&line) {
                return true;
            }
        }
        false
    }

    pub fn is_active_file_modified(&self) -> bool {
        self.panes
            .get(&PRIMARY_PANE_ID)
            .is_some_and(Self::is_session_buffer_modified)
    }

    pub fn is_editing_file(&self) -> bool {
        if let Some(session) = self.panes.get(&PRIMARY_PANE_ID) {
            if !session.is_alive_ref() {
                return false;
            }
        }
        if let Some(override_val) = self.editing_file_override {
            return override_val;
        }
        if self.active_file.is_some() {
            return true;
        }
        if let Some(session) = self.panes.get(&PRIMARY_PANE_ID) {
            let contents = session.terminal.screen().contents();
            if contents.trim().is_empty() {
                return false;
            }
            let is_welcome_screen = (contents.contains("VIM - Vi IMproved")
                && contents.contains("Bram Moolenaar"))
                || contents.contains("NVIM v")
                || contents.contains("Nvim is open source")
                || contents.lines().all(|l| {
                    let s = l.trim();
                    s.is_empty() || s == "~"
                });
            if !is_welcome_screen {
                return true;
            }
        }
        false
    }

    pub fn is_pane_editing_file(&self, pane_id: u32) -> bool {
        if let Some(session) = self.panes.get(&pane_id) {
            if !session.is_alive_ref() {
                return false;
            }
        }
        if pane_id == PRIMARY_PANE_ID {
            self.is_editing_file()
        } else if pane_id == SECONDARY_PANE_ID {
            self.is_terminal_editing_file()
        } else if let Some(session) = self.panes.get(&pane_id) {
            session
                .child
                .process_id()
                .is_some_and(Self::has_child_editor_process)
        } else {
            false
        }
    }

    pub fn set_editing_file(&mut self, is_editing: bool) {
        self.editing_file_override = Some(is_editing);
        if is_editing {
            if self.active_file.is_none() {
                self.active_file = Some(PathBuf::from("Untitled"));
                self.file_watcher.unwatch();
                self.pending_editor_reload = false;
            }
        } else {
            self.comparing_files.clear();
            self.active_file = None;
            self.file_watcher.unwatch();
            self.pending_editor_reload = false;
        }
        self.sidebar_host.notify_active_file(self.active_file.as_deref());
    }

    pub fn is_terminal_editing_file(&self) -> bool {
        if let Some(override_val) = self.terminal_editing_override {
            return override_val;
        }
        if self.terminal_editing_file {
            return true;
        }
        if let Some(session) = self.panes.get(&SECONDARY_PANE_ID) {
            if let Some(pid) = session.child.process_id() {
                if Self::has_child_editor_process(pid) {
                    return true;
                }
            }
        }
        false
    }

    pub fn set_terminal_editing_file(&mut self, is_editing: bool) {
        self.terminal_editing_override = Some(is_editing);
        self.terminal_editing_file = is_editing;
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn has_child_editor_process(pid: u32) -> bool {
        let children_path = format!("/proc/{}/task/{}/children", pid, pid);
        let Ok(content) = fs::read_to_string(&children_path) else {
            return false;
        };
        let child_pids: Vec<u32> = content
            .split_whitespace()
            .filter_map(|s| s.parse::<u32>().ok())
            .collect();
        for cpid in child_pids {
            let comm_path = format!("/proc/{}/comm", cpid);
            if let Ok(comm) = fs::read_to_string(&comm_path) {
                if matches!(
                    comm.trim().to_lowercase().as_str(),
                    "vim"
                        | "vimdiff"
                        | "vi"
                        | "nvim"
                        | "nano"
                        | "pico"
                        | "emacs"
                        | "helix"
                        | "hx"
                        | "micro"
                        | "ed"
                        | "less"
                        | "more"
                ) {
                    return true;
                }
            }
            if Self::has_child_editor_process(cpid) {
                return true;
            }
        }
        false
    }

    #[cfg(not(target_os = "linux"))]
    pub(crate) fn has_child_editor_process(_pid: u32) -> bool {
        false
    }
}
