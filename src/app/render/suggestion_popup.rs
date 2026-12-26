use std::path::PathBuf;

use ratatui::{
    layout::{Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, Paragraph, Wrap},
    Frame,
};

use crate::ui::{
    centered_rect, compute_scroll_window, icons::GLYPH_CHECK, UiTheme,
};

use super::super::types::VimaiApp;

pub(super) struct SuggestionPopupSpec<'a> {
    pub(super) title: String,
    pub(super) border_fg: Color,
    pub(super) prompt_line: &'a str,
    pub(super) count_verb: &'a str,
    pub(super) empty_hint: &'a str,
    pub(super) item_glyph: &'a str,
    pub(super) footer_hint: &'a str,
    pub(super) multi_select: bool,
    pub(super) selected_paths: &'a [PathBuf],
}

impl VimaiApp {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_suggestion_popup(
        &self,
        f: &mut Frame,
        size: Rect,
        input: &str,
        selected_index: usize,
        filtered: &[PathBuf],
        spec: &SuggestionPopupSpec<'_>,
        theme: &UiTheme,
    ) -> Option<Position> {
        let modal_info_fg = if theme.high_contrast { theme.fg_focus } else { theme.fg_accent };
        let target_w = if size.width >= 220 { 96 } else { 72 };
        let target_h = if size.height >= 40 { 22 } else { 16 };
        let popup_rect = centered_rect(target_w, target_h, size);
        let total_sugg = filtered.len();
        let max_visible = popup_rect.height.saturating_sub(7).max(1) as usize;
        let scroll = compute_scroll_window(selected_index, total_sugg, max_visible);

        let selected_summary = if spec.multi_select && !spec.selected_paths.is_empty() {
            format!(", {} selected", spec.selected_paths.len())
        } else {
            String::new()
        };
        let hint_tail = if spec.multi_select {
            "↑/↓/Home/End, Space select"
        } else {
            "↑/↓/Home/End, Tab complete"
        };
        let mut popup_lines = vec![
            Line::from(vec![Span::styled(
                spec.prompt_line,
                Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD),
            )]),
            Line::from(vec![
                Span::styled(" > ", Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)),
                Span::styled(
                    input,
                    Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                ),
                Span::styled("_", Style::default().fg(theme.fg_accent)),
            ]),
            Line::from(""),
            Line::from(Span::styled(
                if total_sugg > max_visible {
                    format!(
                        " Suggestions ({}-{} of {}{}, ↑/↓/PgUp/PgDn/Home/End, {}):",
                        scroll + 1,
                        (scroll + max_visible).min(total_sugg),
                        total_sugg,
                        selected_summary,
                        if spec.multi_select { "Space select" } else { "Tab complete" }
                    )
                } else {
                    format!(
                        " Suggestions ({} {}{}, {}):",
                        total_sugg, spec.count_verb, selected_summary, hint_tail
                    )
                },
                Style::default().fg(modal_info_fg),
            )),
        ];

        if filtered.is_empty() {
            popup_lines.push(Line::from(Span::styled(
                spec.empty_hint,
                Style::default().fg(theme.fg_muted),
            )));
        } else {
            for (idx, suggestion) in filtered.iter().enumerate().skip(scroll).take(max_visible) {
                let is_selected = idx == selected_index;
                let is_checked = spec.multi_select && spec.selected_paths.contains(suggestion);
                let marker = if is_selected { "> " } else { "  " };
                let checked_tag = if is_checked && theme.uses_roles {
                    " [CHECKED]"
                } else {
                    ""
                };
                let pos_tag = if is_selected && theme.uses_roles {
                    format!(" [OPTION {}/{} SELECTED]", idx + 1, total_sugg)
                } else {
                    String::new()
                };
                let icon = if theme.screen_reader {
                    String::new()
                } else if spec.multi_select {
                    let box_mark = if is_checked { GLYPH_CHECK } else { " " };
                    format!("[{}] {} ", box_mark, spec.item_glyph)
                } else {
                    format!("{} ", spec.item_glyph)
                };
                let style = if is_selected {
                    theme.selected_list_row_style()
                } else if is_checked {
                    Style::default().fg(theme.fg_success)
                } else {
                    Style::default().fg(theme.fg_primary)
                };
                popup_lines.push(Line::from(vec![
                    Span::styled(marker, style),
                    Span::styled(
                        format!("{}{}{}{}", icon, suggestion.display(), checked_tag, pos_tag),
                        style,
                    ),
                ]));
            }
        }

        popup_lines.push(Line::from(""));
        popup_lines.push(Line::from(Span::styled(
            spec.footer_hint,
            Style::default().fg(theme.fg_muted),
        )));

        let popup_block = self.build_modal_block(spec.title.clone(), spec.border_fg, theme);
        f.render_widget(Clear, popup_rect);
        f.render_widget(
            Paragraph::new(popup_lines)
                .block(popup_block)
                .wrap(Wrap { trim: false }),
            popup_rect,
        );
        Self::popup_input_cursor_pos(popup_rect, 1, input)
    }
}
