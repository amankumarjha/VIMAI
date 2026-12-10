use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::ui::{
    highlight_query_spans,
    icons::{MARKER_SELECTED, MARKER_UNSELECTED},
    UiTheme,
};

use super::{SearchPlugin, SearchRowAction};

fn render_input_row(
    label: &str,
    value: &str,
    with_cursor: bool,
    is_sel: bool,
    theme: &UiTheme,
) -> Line<'static> {
    let mut marker_style = Style::default()
        .fg(theme.fg_focus)
        .add_modifier(Modifier::BOLD);
    let mut label_style = Style::default()
        .fg(theme.fg_accent)
        .add_modifier(Modifier::BOLD);
    let mut val_style = Style::default().fg(if is_sel {
        theme.fg_focus
    } else {
        theme.fg_primary
    });
    if is_sel {
        marker_style = marker_style.bg(theme.bg_selection);
        label_style = label_style.bg(theme.bg_selection);
        val_style = val_style.bg(theme.bg_selection).add_modifier(Modifier::BOLD);
    }

    let mut spans = vec![
        Span::styled(
            if is_sel { MARKER_SELECTED } else { MARKER_UNSELECTED },
            marker_style,
        ),
        Span::styled(label.to_string(), label_style),
        Span::styled(value.to_string(), val_style),
    ];
    if with_cursor {
        spans.push(Span::styled(
            "_",
            Style::default()
                .fg(theme.fg_accent)
                .add_modifier(Modifier::BOLD),
        ));
    }
    Line::from(spans)
}

fn push_flag_badge(spans: &mut Vec<Span<'static>>, rest: &mut &str, badge: &str, enabled: bool, theme: &UiTheme) {
    if let Some(pos) = rest.find(badge) {
        if pos > 0 {
            spans.push(Span::raw(rest[..pos].to_string()));
        }
        let style = if enabled {
            Style::default()
                .fg(theme.fg_success)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.fg_muted)
        };
        spans.push(Span::styled(badge.to_string(), style));
        *rest = &rest[pos + badge.len()..];
    }
}

impl SearchPlugin {
    pub(super) fn render_plain_lines(&self, width: u16) -> Vec<String> {
        let max_w = if width > 0 { width as usize } else { 40 };
        let mut lines = Vec::new();
        let mut actions = Vec::new();

        let query_marker = if self.selected == 0 { MARKER_SELECTED } else { MARKER_UNSELECTED };
        let replace_marker = if self.selected == 1 { MARKER_SELECTED } else { MARKER_UNSELECTED };

        lines.push(format!("{}Search: {}_", query_marker, self.query));
        actions.push(SearchRowAction::SelectSearchInput);

        let replace_cursor = if self.selected == 1 { "_" } else { "" };
        lines.push(format!(
            "{}Replace: {}{}",
            replace_marker, self.replacement, replace_cursor
        ));
        actions.push(SearchRowAction::SelectReplaceInput);

        let flag_case = format!(
            "[Case-Insensitive: {}]",
            if self.case_insensitive { "ON" } else { "OFF" }
        );
        let flag_word = format!(
            "[Whole Word: {}]",
            if self.whole_word { "ON" } else { "OFF" }
        );
        let single_line = format!("  Flags: {} {}", flag_case, flag_word);

        if single_line.len() <= max_w {
            lines.push(single_line);
            actions.push(SearchRowAction::ToggleCaseOrWord);
        } else if format!("  Flags: {}", flag_case).len() <= max_w {
            lines.push(format!("  Flags: {}", flag_case));
            actions.push(SearchRowAction::ToggleCaseInsensitive);
            lines.push(format!("         {}", flag_word));
            actions.push(SearchRowAction::ToggleWholeWord);
        } else {
            lines.push("  Flags:".to_string());
            actions.push(SearchRowAction::Message);
            lines.push(format!("  {}", flag_case));
            actions.push(SearchRowAction::ToggleCaseInsensitive);
            lines.push(format!("  {}", flag_word));
            actions.push(SearchRowAction::ToggleWholeWord);
        }

        lines.push("─".repeat(max_w.max(10)));
        actions.push(SearchRowAction::Separator);

        if self.results.is_empty() {
            if !self.query.is_empty() {
                lines.push("  No results found.".to_string());
                actions.push(SearchRowAction::Message);
            } else {
                let msg = "  Type query and press Enter to search.";
                if msg.len() > max_w && max_w >= 20 {
                    lines.push("  Type query and press Enter".to_string());
                    actions.push(SearchRowAction::Message);
                    lines.push("  to search.".to_string());
                    actions.push(SearchRowAction::Message);
                } else {
                    lines.push(msg.to_string());
                    actions.push(SearchRowAction::Message);
                }
            }
        } else {
            for (i, res) in self.results.iter().enumerate() {
                let marker = if self.selected == i + 2 {
                    MARKER_SELECTED
                } else {
                    MARKER_UNSELECTED
                };
                let file_name = res.file.file_name().unwrap_or_default().to_string_lossy();
                lines.push(format!(
                    "{}{}:{} - {}",
                    marker, file_name, res.line_number, res.line_text
                ));
                actions.push(SearchRowAction::OpenResult(i));
            }
        }

        if let Ok(mut lock) = self.row_actions.lock() {
            *lock = actions;
        }

        lines
    }

    pub(super) fn render_styled(&self, width: u16) -> Vec<Line<'static>> {
        let theme = UiTheme::standard();
        let plain_lines = self.render_plain_lines(width);
        let actions = self
            .row_actions
            .lock()
            .ok()
            .map(|a| a.clone())
            .unwrap_or_default();

        plain_lines
            .into_iter()
            .enumerate()
            .map(|(row_idx, line)| match actions.get(row_idx).copied() {
                Some(SearchRowAction::SelectSearchInput) => {
                    render_input_row("Search: ", &self.query, true, self.selected == 0, &theme)
                }
                Some(SearchRowAction::SelectReplaceInput) => {
                    render_input_row(
                        "Replace: ",
                        &self.replacement,
                        self.selected == 1,
                        self.selected == 1,
                        &theme,
                    )
                }
                Some(SearchRowAction::ToggleCaseOrWord)
                | Some(SearchRowAction::ToggleCaseInsensitive)
                | Some(SearchRowAction::ToggleWholeWord) => {
                    let mut spans = Vec::new();
                    let mut rest = line.as_str();
                    if let Some(after_prefix) = rest.strip_prefix("  Flags: ") {
                        spans.push(Span::styled("  Flags: ", Style::default().fg(theme.fg_muted)));
                        rest = after_prefix;
                    }
                    let ci_badge = format!(
                        "[Case-Insensitive: {}]",
                        if self.case_insensitive { "ON" } else { "OFF" }
                    );
                    let ww_badge = format!(
                        "[Whole Word: {}]",
                        if self.whole_word { "ON" } else { "OFF" }
                    );
                    push_flag_badge(&mut spans, &mut rest, &ci_badge, self.case_insensitive, &theme);
                    push_flag_badge(&mut spans, &mut rest, &ww_badge, self.whole_word, &theme);
                    if !rest.is_empty() {
                        spans.push(Span::styled(rest.to_string(), Style::default().fg(theme.fg_muted)));
                    }
                    Line::from(spans)
                }
                Some(SearchRowAction::Separator) => {
                    Line::from(Span::styled(line, Style::default().fg(theme.fg_border)))
                }
                Some(SearchRowAction::Message) => {
                    let fg = if line.contains("No results") {
                        theme.fg_warning
                    } else {
                        theme.fg_muted
                    };
                    Line::from(Span::styled(line, Style::default().fg(fg)))
                }
                Some(SearchRowAction::OpenResult(res_idx)) => {
                    let is_sel = self.selected == 2 + res_idx;
                    let Some(res) = self.results.get(res_idx) else {
                        return Line::from(Span::styled(line, Style::default().fg(theme.fg_primary)));
                    };
                    let file_name = res.file.file_name().unwrap_or_default().to_string_lossy().to_string();
                    let mut spans = vec![
                        Span::styled(
                            if is_sel { MARKER_SELECTED } else { MARKER_UNSELECTED },
                            theme.apply_row_bg(
                                Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                                is_sel,
                            ),
                        ),
                        Span::styled(
                            file_name,
                            theme.apply_row_bg(
                                Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD),
                                is_sel,
                            ),
                        ),
                        Span::styled(
                            format!(":{}", res.line_number),
                            theme.apply_row_bg(Style::default().fg(theme.fg_focus), is_sel),
                        ),
                        Span::styled(" - ", theme.apply_row_bg(Style::default().fg(theme.fg_muted), is_sel)),
                    ];
                    spans.extend(highlight_query_spans(
                        &res.line_text,
                        &self.query,
                        self.case_insensitive,
                        false,
                        theme.apply_row_bg(Style::default().fg(theme.fg_primary), is_sel),
                        theme.apply_row_bg(
                            Style::default()
                                .fg(theme.fg_focus)
                                .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
                            is_sel,
                        ),
                    ));
                    Line::from(spans)
                }
                None => Line::from(Span::styled(line, Style::default().fg(theme.fg_primary))),
            })
            .collect()
    }
}
