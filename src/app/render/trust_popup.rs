use ratatui::{
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, Paragraph, Wrap},
    Frame,
};

use crate::ui::{centered_rect, UiTheme};

use super::super::types::VimaiApp;

impl VimaiApp {
    pub(super) fn render_trust_popup(&self, f: &mut Frame, size: Rect, theme: &UiTheme) {
        let target_w = if size.width >= 220 { 88 } else { 72 };
        let extra_rows = self.trust_popup.reasons.len().min(6) as u16;
        let target_h = (13 + extra_rows).min(size.height.saturating_sub(2)).max(11);
        let popup_rect = centered_rect(target_w, target_h, size);

        let title = self.with_a11y_role("DIALOG", "Workspace Trust Required");
        let border_fg = if theme.high_contrast {
            theme.fg_focus
        } else {
            theme.fg_warning
        };

        let mut lines = vec![
            Line::from(Span::styled(
                format!(" Folder: {}", self.cwd.display()),
                Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                " Executable repo-local configs detected:",
                Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD),
            )),
        ];
        if self.trust_popup.reasons.is_empty() {
            lines.push(Line::from(Span::styled(
                "   • (none currently on disk)",
                Style::default().fg(theme.fg_muted),
            )));
        } else {
            for reason in self.trust_popup.reasons.iter().take(6) {
                lines.push(Line::from(Span::styled(
                    format!("   • {}", reason),
                    Style::default().fg(theme.fg_warning),
                )));
            }
        }
        lines.push(Line::from(""));

        let choices = [
            "[1 / t] Trust workspace (persist in user config; run natively)",
            "[2 / s] Sandbox commands (podman/docker --network=none, workspace only)",
            "[3 / d] Restricted mode (block shell hooks, MCP & Program cards)",
        ];
        for (idx, label) in choices.iter().enumerate() {
            let is_sel = self.trust_popup.selected == idx;
            let style = if is_sel {
                theme.selected_list_row_style()
            } else {
                Style::default().fg(theme.fg_primary)
            };
            lines.push(Line::from(Span::styled(
                format!(" {}{}", if is_sel { "> " } else { "  " }, label),
                style,
            )));
        }

        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            " [Enter: Confirm | ↑/↓: Select | 1/2/3 or t/s/d | Esc: Restricted]",
            Style::default().fg(theme.fg_muted),
        )));

        let block = self.build_modal_block(title, border_fg, theme);
        f.render_widget(Clear, popup_rect);
        f.render_widget(
            Paragraph::new(lines).block(block).wrap(Wrap { trim: false }),
            popup_rect,
        );
    }
}
