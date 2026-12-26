use ratatui::{
    style::{Modifier, Style},
    text::Line,
};

use crate::ui::{grid_to_lines, layout_toolbar_buttons, stamp_grid, GridCell, UiTheme};

use super::super::types::VimaiApp;

impl VimaiApp {
    pub fn is_explorer_toolbar_visible(&self) -> bool {
        !self.flow_canvas_active
            && self.sidebar_host.get_active_view_id() == "explorer"
            && (self.focused == "sidebar" || self.focused == "1")
    }

    pub fn explorer_selected_files_count(&self) -> usize {
        self.sidebar_host
            .get_plugin("explorer")
            .map(|p| p.selected_files().len())
            .unwrap_or(0)
    }

    /// Computes word-wrapped Explorer Bar items `(x, y, label, item_idx)` and separator row.
    pub fn explorer_toolbar_button_layout(
        &self,
        max_w: u16,
        max_h: u16,
    ) -> (Vec<(u16, u16, String, usize)>, u16) {
        let max_toolbar_rows = (max_h as usize).saturating_sub(2).max(1);
        let selected_count = self.explorer_selected_files_count();
        let items = [
            "[Select (Space)]".to_string(),
            "[Compare Diff (c)]".to_string(),
            "[Clear (Esc)]".to_string(),
            format!("({} selected)", selected_count),
        ];
        layout_toolbar_buttons("Explorer Bar: ", items, max_w, max_toolbar_rows)
    }

    /// Renders the top Explorer shortcut bar above the editor pane (matching Flow Bar style).
    pub fn build_explorer_toolbar_lines(
        &self,
        width: u16,
        height: u16,
    ) -> (Vec<Line<'static>>, u16) {
        let (buttons, sep_y) = self.explorer_toolbar_button_layout(width, height);
        let bar_height = (sep_y + 1).min(height.saturating_sub(1)).max(1);
        let w = width as usize;
        let h = bar_height as usize;

        let theme = UiTheme::from_config(&self.config.accessibility);
        let selected_count = self.explorer_selected_files_count();
        let mut grid = vec![vec![GridCell::default(); w]; h];

        stamp_grid(
            &mut grid,
            2,
            0,
            "Explorer Bar: ",
            Style::default()
                .fg(if theme.high_contrast { theme.fg_focus } else { theme.fg_accent })
                .add_modifier(Modifier::BOLD),
            w,
        );

        for (bx, by, text, idx) in buttons {
            let fg = match idx {
                0 => if theme.high_contrast { theme.fg_primary } else { theme.fg_accent },
                1 => {
                    if selected_count >= 2 {
                        if theme.high_contrast { theme.fg_focus } else { theme.fg_success }
                    } else {
                        theme.fg_muted
                    }
                }
                2 => if selected_count > 0 { theme.fg_danger } else { theme.fg_muted },
                _ => {
                    if selected_count >= 2 {
                        if theme.high_contrast { theme.fg_focus } else { theme.fg_success }
                    } else if selected_count == 1 {
                        theme.fg_warning
                    } else {
                        theme.fg_muted
                    }
                }
            };
            let style = Style::default().fg(fg).add_modifier(Modifier::BOLD);
            stamp_grid(&mut grid, bx as usize, by as usize, &text, style, w);
        }

        if (sep_y as usize) < h {
            let sep_style = Style::default().fg(theme.fg_border);
            let sep_ch = theme.separator_char();
            grid[sep_y as usize].fill(GridCell { ch: sep_ch, style: sep_style });
        }

        (grid_to_lines(grid), bar_height)
    }
}
