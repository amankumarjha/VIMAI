use ratatui::{
    layout::{Alignment, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, Paragraph, Wrap},
    Frame,
};

use crate::ui::{centered_rect, UiTheme};

use super::super::types::VimaiApp;

impl VimaiApp {
    pub(super) fn render_shortcut_help_modal(&mut self, f: &mut Frame, size: Rect, theme: &UiTheme) {
        let modal_info_fg = if theme.high_contrast { theme.fg_focus } else { theme.fg_accent };
        let target_w = if size.width >= 220 { 88 } else { 68 };
        let target_h = if size.height >= 40 { 32 } else { 26 };
        let help_rect = centered_rect(target_w, target_h, size);
        let raw_lines = Self::build_shortcut_help_lines(&self.config);
        let visible_height = help_rect.height.saturating_sub(2) as usize;
        self.help_visible_height.set(visible_height.max(1));
        let offset = self
            .help_scroll_offset
            .min(raw_lines.len().saturating_sub(visible_height));

        let display_lines: Vec<Line> = raw_lines
            .iter()
            .skip(offset)
            .take(visible_height)
            .map(|l| {
                if l.starts_with("Shortcuts Reference")
                    || l.starts_with("Explorer only:")
                    || l.starts_with("Accessibility")
                {
                    Line::from(Span::styled(
                        l.clone(),
                        Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                    ))
                } else if l.chars().all(|c| c == '─' || c == '-') && !l.is_empty() {
                    Line::from(Span::styled(
                        theme.separator_line(l.chars().count()),
                        Style::default().fg(theme.fg_border),
                    ))
                } else if let Some((key_part, desc_part)) = l.split_once(':') {
                    Line::from(vec![
                        Span::styled(
                            key_part.to_string(),
                            Style::default().fg(modal_info_fg).add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(":", Style::default().fg(theme.fg_muted)),
                        Span::styled(desc_part.to_string(), Style::default().fg(theme.fg_primary)),
                    ])
                } else {
                    Line::from(Span::styled(l.clone(), Style::default().fg(theme.fg_muted)))
                }
            })
            .collect();

        let title = self.with_a11y_role("DIALOG", "Shortcuts Help (↑/↓ Scroll, Esc / Alt+m Close)");
        self.render_scrollable_help_box(
            f,
            help_rect,
            title,
            display_lines,
            offset,
            raw_lines.len(),
            visible_height,
            modal_info_fg,
            theme,
        );
    }

    pub(super) fn render_accessibility_help_modal(
        &mut self,
        f: &mut Frame,
        size: Rect,
        theme: &UiTheme,
    ) {
        let modal_info_fg = if theme.high_contrast { theme.fg_focus } else { theme.fg_accent };
        let modal_sel_fg = if theme.high_contrast { theme.fg_focus } else { theme.fg_success };
        let target_w = if size.width >= 220 { 96 } else { 76 };
        let target_h = if size.height >= 40 { 28 } else { 22 };
        let help_rect = centered_rect(target_w, target_h, size);
        let lines = self.build_accessibility_help_lines();
        let visible_height = help_rect.height.saturating_sub(2) as usize;
        self.accessibility_help_visible_height.set(visible_height.max(1));
        let offset = self
            .accessibility_help_popup
            .scroll_offset
            .min(lines.len().saturating_sub(visible_height));

        let display_lines: Vec<Line> = lines
            .iter()
            .skip(offset)
            .take(visible_height)
            .map(|l| {
                let style = if l.starts_with("===") || l.starts_with("KEYBOARD") {
                    Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)
                } else if l.starts_with("1. ")
                    || l.starts_with("2. ")
                    || l.starts_with("3. ")
                    || l.starts_with("4. ")
                {
                    Style::default().fg(modal_info_fg).add_modifier(Modifier::BOLD)
                } else if l.starts_with("Status:") {
                    Style::default().fg(modal_sel_fg).add_modifier(Modifier::BOLD)
                } else if l.starts_with("Press Esc") {
                    Style::default().fg(theme.fg_focus)
                } else if l.chars().all(|c| c == '─' || c == '-') && !l.is_empty() {
                    Style::default().fg(theme.fg_border)
                } else {
                    Style::default().fg(theme.fg_primary)
                };
                Line::from(Span::styled(l.clone(), style))
            })
            .collect();

        let title = self.with_a11y_role("DIALOG", "Accessibility & WCAG Help (F1 / Esc)");
        self.render_scrollable_help_box(
            f,
            help_rect,
            title,
            display_lines,
            offset,
            lines.len(),
            visible_height,
            modal_info_fg,
            theme,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn render_scrollable_help_box(
        &self,
        f: &mut Frame,
        rect: Rect,
        title: String,
        display_lines: Vec<Line>,
        offset: usize,
        total_lines: usize,
        visible_height: usize,
        border_fg: Color,
        theme: &UiTheme,
    ) {
        let mut block = self.build_modal_block(title, border_fg, theme);
        if total_lines > visible_height {
            let scroll_info = format!(
                " [{}-{}/{}] ",
                offset + 1,
                (offset + visible_height).min(total_lines),
                total_lines
            );
            block = block.title_top(
                Line::from(Span::styled(
                    scroll_info,
                    Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                ))
                .alignment(Alignment::Right),
            );
        }
        f.render_widget(Clear, rect);
        f.render_widget(
            Paragraph::new(display_lines)
                .block(block)
                .wrap(Wrap { trim: false }),
            rect,
        );
    }
}
