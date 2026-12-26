use std::path::Path;

use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

use crate::ui::{
    icons::{
        DEFAULT_SEPARATOR, GLYPH_BULLET_ACTIVE, GLYPH_BULLET_INACTIVE, MARKER_SELECTED,
        MARKER_UNSELECTED,
    },
    UiTheme,
};

use super::{repo_display_name, GitPlugin, RepoSummary};

pub(super) fn format_repo_summary_tag(summary: &RepoSummary) -> String {
    if !summary.is_git {
        return "(no git)".to_string();
    }
    let total = summary.staged_count + summary.unstaged_count;
    if total == 0 {
        format!("[{}] (clean)", summary.branch)
    } else {
        format!("[{}] ({} chg)", summary.branch, total)
    }
}

pub(super) fn active_branch_display(plugin: &GitPlugin) -> String {
    if !plugin.has_multiple_repos() {
        return plugin.current_branch.clone();
    }
    match plugin.repo_summaries.get(plugin.active_repo_idx) {
        Some(summary) if !summary.is_git => format!("none ({}, no git)", summary.name),
        Some(summary) => format!("{} ({})", plugin.current_branch, summary.name),
        None => plugin.current_branch.clone(),
    }
}

pub(super) fn entry_display_path(repo: &Path, path: &Path, max_chars: usize) -> String {
    let rel = path
        .strip_prefix(repo)
        .ok()
        .and_then(|p| {
            let s = p.to_string_lossy();
            (!s.is_empty()).then(|| s.into_owned())
        })
        .unwrap_or_else(|| {
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
    let char_count = rel.chars().count();
    if max_chars >= 6 && char_count > max_chars {
        let keep = max_chars - 1;
        let skip = char_count - keep;
        let tail: String = rel.chars().skip(skip).collect();
        format!("…{}", tail)
    } else {
        rel
    }
}

fn styled_prompt_line(label: &str, value: &str, hint: &str, theme: &UiTheme) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            label.to_string(),
            Style::default()
                .fg(theme.fg_accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{}_", value),
            Style::default()
                .fg(theme.fg_focus)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(hint.to_string(), Style::default().fg(theme.fg_muted)),
    ])
}

impl GitPlugin {
    pub(super) fn render_styled(&self, width: u16) -> Vec<Line<'static>> {
        let theme = UiTheme::standard();
        let push_fg = Color::Rgb(199, 146, 234);
        let sep_line = Line::from(Span::styled(
            DEFAULT_SEPARATOR.to_string(),
            Style::default().fg(theme.fg_border),
        ));
        let action_offset = self.action_offset();
        let mut lines = self.render_styled_header(&theme, &sep_line);
        lines.push(sep_line.clone());

        let actions = [
            ("[Stage All]", theme.fg_success),
            ("[Unstage All]", theme.fg_warning),
            ("[Commit Changes]", theme.fg_accent),
            ("[Checkout Existing Branch]", theme.fg_info),
            ("[Checkout New Branch]", theme.fg_info),
            ("[Git Push]", push_fg),
        ];
        for (i, (action, action_color)) in actions.iter().enumerate() {
            let is_sel = self.selected == action_offset + i;
            lines.push(Line::from(vec![
                Span::styled(
                    if is_sel { MARKER_SELECTED } else { MARKER_UNSELECTED },
                    theme.apply_row_bg(
                        Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                        is_sel,
                    ),
                ),
                Span::styled(
                    (*action).to_string(),
                    theme.apply_row_bg(
                        Style::default()
                            .fg(if is_sel { theme.fg_focus } else { *action_color })
                            .add_modifier(Modifier::BOLD),
                        is_sel,
                    ),
                ),
            ]));
        }

        self.push_styled_mode_lines(&mut lines, &theme);
        lines.push(sep_line);
        self.push_styled_entries(&mut lines, &theme, action_offset, width);
        lines
    }

    fn render_styled_header(&self, theme: &UiTheme, sep_line: &Line<'static>) -> Vec<Line<'static>> {
        let mut lines = Vec::new();
        if self.has_multiple_repos() {
            lines.push(Line::from(Span::styled(
                format!("Workspace Folders ({}):", self.repo_roots.len()),
                Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD),
            )));
            for (i, summary) in self.repo_summaries.iter().enumerate() {
                let is_sel = self.selected == i;
                let is_active = self.active_repo_idx == i;
                let bullet = if is_active { GLYPH_BULLET_ACTIVE } else { GLYPH_BULLET_INACTIVE };
                let tag_color = if is_sel {
                    theme.fg_focus
                } else if !summary.is_git {
                    theme.fg_muted
                } else if summary.staged_count + summary.unstaged_count > 0 {
                    theme.fg_warning
                } else {
                    theme.fg_success
                };
                lines.push(Line::from(vec![
                    Span::styled(
                        if is_sel { MARKER_SELECTED } else { MARKER_UNSELECTED },
                        theme.apply_row_bg(Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD), is_sel),
                    ),
                    Span::styled(
                        format!("{} ", bullet),
                        theme.apply_row_bg(Style::default().fg(if is_active { theme.fg_success } else { theme.fg_muted }).add_modifier(Modifier::BOLD), is_sel),
                    ),
                    Span::styled(
                        format!("{} ", summary.name),
                        theme.apply_row_bg(Style::default().fg(if is_sel { theme.fg_focus } else { theme.fg_primary }).add_modifier(if is_sel || is_active { Modifier::BOLD } else { Modifier::empty() }), is_sel),
                    ),
                    Span::styled(format_repo_summary_tag(summary), theme.apply_row_bg(Style::default().fg(tag_color), is_sel)),
                ]));
            }
            lines.push(sep_line.clone());
            lines.push(Line::from(vec![
                Span::styled("Branch: ", Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD)),
                Span::styled(active_branch_display(self), Style::default().fg(theme.fg_success).add_modifier(Modifier::BOLD)),
            ]));
        } else {
            let root_name = repo_display_name(self.active_repo());
            lines.push(Line::from(vec![
                Span::styled(format!("{} ", GLYPH_BULLET_ACTIVE), Style::default().fg(theme.fg_success).add_modifier(Modifier::BOLD)),
                Span::styled(format!("{} ", root_name), Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD)),
                Span::styled("| Branch: ", Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD)),
                Span::styled(active_branch_display(self), Style::default().fg(theme.fg_success).add_modifier(Modifier::BOLD)),
            ]));
        }
        lines
    }

    fn push_styled_mode_lines(&self, lines: &mut Vec<Line<'static>>, theme: &UiTheme) {
        if self.commit_mode {
            lines.push(styled_prompt_line("Commit Msg: ", &self.commit_message, " (Enter commit, Esc cancel)", theme));
        }
        if self.checkout_new_mode {
            lines.push(styled_prompt_line("New Branch: ", &self.new_branch_input, " (Enter create, Esc cancel)", theme));
        }
        if self.checkout_existing_mode {
            let filtered = self.filtered_existing_branches();
            lines.push(styled_prompt_line("Checkout Branch: ", &self.checkout_existing_input, " (Arrows select, Enter checkout, Esc cancel)", theme));
            if filtered.is_empty() {
                lines.push(Line::from(Span::styled("  (no matching branches)".to_string(), Style::default().fg(theme.fg_muted))));
            } else {
                for (i, branch) in filtered.iter().enumerate() {
                    let is_sel = self.selected_branch_idx == i;
                    let is_cur = branch == &self.current_branch;
                    let mut spans = vec![
                        Span::styled(if is_sel { MARKER_SELECTED } else { MARKER_UNSELECTED }, theme.apply_row_bg(Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD), is_sel)),
                        Span::styled(branch.clone(), theme.apply_row_bg(Style::default().fg(if is_sel { theme.fg_focus } else { theme.fg_primary }).add_modifier(if is_sel || is_cur { Modifier::BOLD } else { Modifier::empty() }), is_sel)),
                    ];
                    if is_cur {
                        spans.push(Span::styled(" (current)", theme.apply_row_bg(Style::default().fg(theme.fg_success).add_modifier(Modifier::BOLD), is_sel)));
                    }
                    lines.push(Line::from(spans));
                }
            }
        }
    }

    fn push_styled_entries(&self, lines: &mut Vec<Line<'static>>, theme: &UiTheme, action_offset: usize, width: u16) {
        let staged_count = self.entries.iter().filter(|e| e.staged).count();
        let unstaged_count = self.entries.len() - staged_count;
        lines.push(Line::from(vec![
            Span::styled("Changes (", Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{} staged", staged_count), Style::default().fg(theme.fg_success).add_modifier(Modifier::BOLD)),
            Span::styled(", ", Style::default().fg(theme.fg_muted)),
            Span::styled(format!("{} unstaged", unstaged_count), Style::default().fg(theme.fg_warning).add_modifier(Modifier::BOLD)),
            Span::styled("):", Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD)),
        ]));
        let active_repo = self.active_repo();
        for (i, entry) in self.entries.iter().enumerate() {
            let is_sel = self.selected == action_offset + 6 + i;
            let prefix_len = 2 + if entry.staged { 9 } else { 0 } + entry.status.chars().count() + 2;
            let rel_path = entry_display_path(active_repo, &entry.path, (width as usize).saturating_sub(prefix_len));
            let status_color = match entry.status.as_str() {
                "D" => theme.fg_danger,
                "A" | "??" => theme.fg_success,
                _ => theme.fg_warning,
            };
            let mut spans = vec![Span::styled(if is_sel { MARKER_SELECTED } else { MARKER_UNSELECTED }, theme.apply_row_bg(Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD), is_sel))];
            if entry.staged {
                spans.push(Span::styled("[STAGED] ", theme.apply_row_bg(Style::default().fg(theme.fg_success).add_modifier(Modifier::BOLD), is_sel)));
            }
            spans.push(Span::styled(format!("{}: ", entry.status), theme.apply_row_bg(Style::default().fg(status_color).add_modifier(Modifier::BOLD), is_sel)));
            let mut name_style = Style::default().fg(if is_sel { theme.fg_focus } else { theme.fg_primary });
            if entry.status == "D" { name_style = name_style.add_modifier(Modifier::CROSSED_OUT); }
            if is_sel { name_style = name_style.add_modifier(Modifier::BOLD); }
            spans.push(Span::styled(rel_path, theme.apply_row_bg(name_style, is_sel)));
            lines.push(Line::from(spans));
        }
    }
}
