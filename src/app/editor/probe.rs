use crate::session::PaneSession;

use super::super::types::{VimaiApp, PRIMARY_PANE_ID};

fn screen_row_text(screen: &vt100::Screen, row: u16, cols: usize) -> String {
    let mut line = String::new();
    for c in 0..cols {
        if let Some(cell) = screen.cell(row, c as u16) {
            line.push_str(&cell.contents());
        }
    }
    line
}

fn is_statusline_separator(ch: char) -> bool {
    matches!(ch, '│' | '|' | '┃' | '' | '' | '' | '' | '' | '')
}

fn looks_like_statusline(line: &str) -> bool {
    line.chars().any(is_statusline_separator)
        || line.contains('%')
        || line
            .split(|c: char| c.is_whitespace() || is_statusline_separator(c))
            .any(|tok| matches!(tok, "Top" | "Bot" | "All"))
}

fn row_has_mode_indicator(line: &str, banner_prefixes: &[&str], statusline_tokens: &[&str]) -> bool {
    let upper = line.trim_start().to_uppercase();
    if banner_prefixes.iter().any(|p| upper.starts_with(p)) {
        return true;
    }
    if !looks_like_statusline(line) {
        return false;
    }
    // Check leading segment of a statusline (e.g. lualine/airline `INSERT │ ...`).
    let first_seg = upper
        .split(is_statusline_separator)
        .next()
        .unwrap_or("")
        .trim();
    statusline_tokens.iter().any(|tok| first_seg == *tok)
}

fn row_has_end_ruler(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return false;
    }
    trimmed
        .split(|c: char| c.is_whitespace() || is_statusline_separator(c))
        .rev()
        .filter(|tok| !tok.is_empty())
        .take(3)
        .any(|tok| matches!(tok, "Bot" | "All" | "100%"))
}

impl VimaiApp {
    pub fn is_session_editor(session: &PaneSession) -> bool {
        if !session.is_alive_ref() {
            return false;
        }

        #[cfg(target_os = "linux")]
        if let Some(pid) = session.child.process_id() {
            if Self::has_child_editor_process(pid) {
                return true;
            }
        }

        let cmd = session.launch_command.to_lowercase();
        if cmd.starts_with("vim") || cmd.starts_with("vi") || cmd.starts_with("nvim") {
            return true;
        }

        let contents = session.terminal.screen().contents();
        contents.contains("VIM - Vi IMproved")
            || contents.contains("NVIM v")
            || contents.contains("Nvim is open source")
    }

    pub fn is_editor_insert_mode(session: &PaneSession) -> bool {
        let (rows_u16, cols_u16) = session.terminal.screen().size();
        let rows = rows_u16 as usize;
        let cols = cols_u16 as usize;
        if rows == 0 || cols == 0 {
            return false;
        }

        let screen = session.terminal.screen();
        let check_start = rows.saturating_sub(2);
        (check_start..rows).any(|r| {
            let line = screen_row_text(screen, r as u16, cols);
            row_has_mode_indicator(
                &line,
                &["-- INSERT", "-- (INSERT)"],
                &["INSERT", "INSERT PASTE"],
            )
        })
    }

    pub fn desired_cursor_style(&self) -> Option<crossterm::cursor::SetCursorStyle> {
        if self.focused == PRIMARY_PANE_ID.to_string() {
            if let Some(session) = self.panes.get(&PRIMARY_PANE_ID) {
                return Some(if Self::is_editor_insert_mode(session) {
                    crossterm::cursor::SetCursorStyle::BlinkingBar
                } else {
                    crossterm::cursor::SetCursorStyle::SteadyBlock
                });
            }
        }
        if self.focused.parse::<u32>().is_ok() {
            return Some(crossterm::cursor::SetCursorStyle::SteadyBlock);
        }
        None
    }

    pub fn is_editor_normal_mode(session: &PaneSession) -> bool {
        let (rows_u16, cols_u16) = session.terminal.screen().size();
        let rows = rows_u16 as usize;
        let cols = cols_u16 as usize;
        if rows == 0 || cols == 0 || session.cursor_y >= rows.saturating_sub(1) {
            return false;
        }

        let screen = session.terminal.screen();
        let check_start = rows.saturating_sub(2);
        for r in check_start..rows {
            let line = screen_row_text(screen, r as u16, cols);
            if row_has_mode_indicator(
                &line,
                &[
                    "-- INSERT",
                    "-- (INSERT)",
                    "-- VISUAL",
                    "-- REPLACE",
                    "-- SELECT",
                    "-- TERMINAL",
                    "RECORDING @",
                    "PRESS ENTER",
                    "PRESS ANY KEY",
                ],
                &[
                    "INSERT",
                    "INSERT PASTE",
                    "VISUAL",
                    "V-LINE",
                    "V-BLOCK",
                    "REPLACE",
                    "SELECT",
                    "S-LINE",
                    "S-BLOCK",
                    "TERMINAL",
                ],
            ) {
                return false;
            }
        }
        true
    }

    pub fn is_editor_on_last_line(session: &PaneSession) -> bool {
        let (rows_u16, cols_u16) = session.terminal.screen().size();
        let rows = rows_u16 as usize;
        let cols = cols_u16 as usize;
        if rows < 2 || cols == 0 {
            return false;
        }

        let cursor_y = session.cursor_y;
        let screen = session.terminal.screen();

        if cursor_y + 1 < rows
            && screen_row_text(screen, (cursor_y + 1) as u16, cols)
                .trim_start()
                .starts_with('~')
        {
            return true;
        }

        let last_row = screen_row_text(screen, (rows - 1) as u16, cols);
        let second_last_row = screen_row_text(screen, (rows - 2) as u16, cols);
        if cursor_y >= rows.saturating_sub(3)
            && (row_has_end_ruler(&last_row) || row_has_end_ruler(&second_last_row))
        {
            return true;
        }

        cursor_y + 1 < rows && row_has_end_ruler(&screen_row_text(screen, (cursor_y + 1) as u16, cols))
    }

    pub fn is_editor_at_line_start(session: &PaneSession) -> bool {
        if session.cursor_x == 0 {
            return true;
        }
        let (rows_u16, cols_u16) = session.terminal.screen().size();
        let rows = rows_u16 as usize;
        let cols = cols_u16 as usize;
        let cy = session.cursor_y;
        if cy >= rows || cols == 0 {
            return false;
        }

        let screen = session.terminal.screen();
        for c in 0..session.cursor_x {
            if let Some(cell) = screen.cell(cy as u16, c as u16) {
                for ch in cell.contents().chars() {
                    if !ch.is_whitespace() && !ch.is_ascii_digit() {
                        return false;
                    }
                }
            }
        }
        true
    }
}
