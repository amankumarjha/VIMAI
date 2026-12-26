use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::ui::{
    icons::{
        GLYPH_BULLET_ACTIVE, GLYPH_BULLET_INACTIVE, GLYPH_CHEVRON_CLOSED, GLYPH_CHEVRON_OPEN,
        ICON_AICODER, MARKER_SELECTED, MARKER_UNSELECTED,
    },
    UiTheme,
};

use super::{wrap_text_line, AiCoderPlugin, AiCoderSection};

pub(super) fn nav_row_styles(theme: &UiTheme, is_active: bool, is_cursor: bool) -> (Style, Style) {
    let base = if is_active {
        Style::default()
            .fg(theme.fg_focus)
            .add_modifier(Modifier::BOLD)
    } else if is_cursor {
        Style::default()
            .fg(theme.fg_accent)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
    };
    let text_base = if is_active || is_cursor {
        base
    } else {
        Style::default().fg(theme.fg_primary)
    };
    (
        theme.apply_row_bg(base, is_cursor),
        theme.apply_row_bg(text_base, is_cursor),
    )
}

impl AiCoderPlugin {
    pub(super) fn push_styled_header_and_nav(
        &self,
        lines: &mut Vec<Line<'static>>,
        theme: &UiTheme,
        sep_line: &Line<'static>,
        max_w: usize,
    ) {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{} AI Coder ", ICON_AICODER),
                Style::default()
                    .fg(theme.fg_accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("({})", self.client.model),
                Style::default().fg(theme.fg_muted),
            ),
        ]));
        for s_line in wrap_text_line(&format!("Status: {}", self.status), max_w) {
            lines.push(Line::from(Span::styled(
                s_line,
                Style::default().fg(theme.fg_success),
            )));
        }
        lines.push(sep_line.clone());

        let flow_arrow = if self.custom_flow_workflow.is_expanded {
            format!("{} ", GLYPH_CHEVRON_OPEN)
        } else {
            format!("{} ", GLYPH_CHEVRON_CLOSED)
        };
        let is_flow_active = self.active_section == AiCoderSection::AddFlow;
        let is_flow_cursor = self.selected == 0;
        let (flow_marker_style, flow_text_style) =
            nav_row_styles(theme, is_flow_active, is_flow_cursor);
        let flow_active_marker = if is_flow_active { "*" } else { "" };
        lines.push(Line::from(vec![
            Span::styled(
                if is_flow_cursor { MARKER_SELECTED } else { MARKER_UNSELECTED },
                flow_marker_style,
            ),
            Span::styled(
                format!("{}[1] Flow{}", flow_arrow, flow_active_marker),
                flow_text_style,
            ),
        ]));

        if self.custom_flow_workflow.is_expanded && !self.custom_flow_workflow.saved_flows.is_empty()
        {
            let is_nf = self.selected == 1;
            let nf_marker_style = theme.apply_row_bg(
                if is_nf {
                    Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                },
                is_nf,
            );
            let nf_text_style = theme.apply_row_bg(
                if is_nf {
                    Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme.fg_accent)
                },
                is_nf,
            );
            lines.push(Line::from(vec![
                Span::styled(if is_nf { MARKER_SELECTED } else { MARKER_UNSELECTED }, nf_marker_style),
                Span::styled("  [+ Flow]", nf_text_style),
            ]));

            for (f_idx, flow) in self.custom_flow_workflow.saved_flows.iter().enumerate() {
                let is_cursor = self.selected == 2 + f_idx;
                let marker = if is_cursor { MARKER_SELECTED } else { MARKER_UNSELECTED };
                let marker_style = theme.apply_row_bg(
                    if is_cursor {
                        Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)
                    } else {
                        Style::default()
                    },
                    is_cursor,
                );
                let is_cur = self.custom_flow_workflow.current_flow_filename.as_deref()
                    == Some(&flow.filename);
                let (bullet, bullet_color, title_color) = if is_cur {
                    (GLYPH_BULLET_ACTIVE, theme.fg_focus, theme.fg_primary)
                } else {
                    (GLYPH_BULLET_INACTIVE, theme.fg_muted, theme.fg_muted)
                };
                let short_name = flow.filename.strip_suffix(".json").unwrap_or(&flow.filename);
                let count_tag = format!(" ({})", flow.card_count);
                let active_dot = if is_cur { " •" } else { "" };
                let avail = max_w.saturating_sub(6 + count_tag.len() + active_dot.len()).max(8);
                let display_name = if short_name.chars().count() > avail {
                    let keep = avail - 1;
                    let skip = short_name.chars().count() - keep;
                    format!("…{}", short_name.chars().skip(skip).collect::<String>())
                } else {
                    short_name.to_string()
                };

                if self.is_renaming_flow
                    && self.flow_rename_target.as_deref() == Some(&flow.filename)
                {
                    lines.push(Line::from(vec![
                        Span::styled(marker, marker_style),
                        Span::raw("  "),
                        Span::styled(
                            "Rename: ",
                            Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(
                            format!("[{}_]", self.flow_rename_input),
                            Style::default().fg(theme.fg_success).add_modifier(Modifier::BOLD),
                        ),
                    ]));
                } else {
                    let mut spans = vec![
                        Span::styled(marker, marker_style),
                        Span::styled("  ", theme.apply_row_bg(Style::default(), is_cursor)),
                        Span::styled(
                            bullet,
                            theme.apply_row_bg(
                                Style::default().fg(bullet_color).add_modifier(Modifier::BOLD),
                                is_cursor,
                            ),
                        ),
                        Span::styled(" ", theme.apply_row_bg(Style::default(), is_cursor)),
                        Span::styled(
                            display_name,
                            theme.apply_row_bg(
                                Style::default()
                                    .fg(if is_cursor { theme.fg_focus } else { title_color })
                                    .add_modifier(if is_cur || is_cursor {
                                        Modifier::BOLD
                                    } else {
                                        Modifier::empty()
                                    }),
                                is_cursor,
                            ),
                        ),
                        Span::styled(
                            count_tag,
                            theme.apply_row_bg(Style::default().fg(theme.fg_muted), is_cursor),
                        ),
                    ];
                    if is_cur {
                        spans.push(Span::styled(
                            active_dot,
                            theme.apply_row_bg(
                                Style::default()
                                    .fg(theme.fg_success)
                                    .add_modifier(Modifier::BOLD),
                                is_cursor,
                            ),
                        ));
                    }
                    lines.push(Line::from(spans));
                }
            }
        } else if self.is_renaming_flow {
            lines.push(Line::from(vec![
                Span::raw("    "),
                Span::styled(
                    "Rename Flow: ",
                    Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("[{}_]", self.flow_rename_input),
                    Style::default().fg(theme.fg_success).add_modifier(Modifier::BOLD),
                ),
            ]));
        }

        let other_sections = [
            (AiCoderSection::Summarize, "[2] Summarize"),
            (AiCoderSection::Explain, "[3] Explain"),
            (AiCoderSection::UnitTests, "[4] Add Missing Unit Tests"),
            (AiCoderSection::Ask, "[5] Ask"),
        ];
        for (section, label) in other_sections {
            let item_idx = self.index_for_section(section);
            let is_cursor = self.selected == item_idx;
            let is_active = self.active_section == section;
            let (m_style, t_style) = nav_row_styles(theme, is_active, is_cursor);
            let active_marker = if is_active { "*" } else { "" };
            lines.push(Line::from(vec![
                Span::styled(if is_cursor { MARKER_SELECTED } else { MARKER_UNSELECTED }, m_style),
                Span::styled(format!("{}{}", label, active_marker), t_style),
            ]));
        }
    }
}
