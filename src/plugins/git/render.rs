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

fn format_repo_summary_tag(summary: &RepoSummary) -> String {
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

fn active_branch_display(plugin: &GitPlugin) -> String {
    if !plugin.has_multiple_repos() {
        return plugin.current_branch.clone();
    }
    match plugin.repo_summaries.get(plugin.active_repo_idx) {
        Some(summary) if !summary.is_git => format!("none ({}, no git)", summary.name),
        Some(summary) => format!("{} ({})", plugin.current_branch, summary.name),
        None => plugin.current_branch.clone(),
    }
}

fn entry_display_path(repo: &Path, path: &Path, max_chars: usize) -> String {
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
    pub(super) fn render_plain_lines(&self, width: u16) -> Vec<String> {
        let mut lines = Vec::new();
        let action_offset = self.action_offset();
        if self.has_multiple_repos() {
            lines.push(format!("Workspace Folders ({}):", self.repo_roots.len()));
            for (i, summary) in self.repo_summaries.iter().enumerate() {
                let marker = if self.selected == i {
                    MARKER_SELECTED
                } else {
                    MARKER_UNSELECTED
                };
                let bullet = if self.active_repo_idx == i {
                    GLYPH_BULLET_ACTIVE
                } else {
                    GLYPH_BULLET_INACTIVE
                };
                lines.push(format!(
                    "{}{} {} {}",
                    marker,
                    bullet,
                    summary.name,
                    format_repo_summary_tag(summary)
                ));
            }
            lines.push(DEFAULT_SEPARATOR.to_string());
            lines.push(format!("Branch: {}", active_branch_display(self)));
        } else {
            let root_name = repo_display_name(self.active_repo());
            lines.push(format!(
                "{} {} | Branch: {}",
                GLYPH_BULLET_ACTIVE,
                root_name,
                active_branch_display(self)
            ));
        }
        lines.push(DEFAULT_SEPARATOR.to_string());

        let actions = [
            "[Stage All]",
            "[Unstage All]",
            "[Commit Changes]",
            "[Checkout Existing Branch]",
            "[Checkout New Branch]",
            "[Git Push]",
        ];
        for (i, action) in actions.iter().enumerate() {
            let marker = if self.selected == action_offset + i {
                MARKER_SELECTED
            } else {
                MARKER_UNSELECTED
            };
            lines.push(format!("{}{}", marker, action));
        }

        if self.commit_mode {
            lines.push(format!("Commit Msg: {}_ (Enter commit, Esc cancel)", self.commit_message));
        }
        if self.checkout_new_mode {
            lines.push(format!("New Branch: {}_ (Enter create, Esc cancel)", self.new_branch_input));
        }
        if self.checkout_existing_mode {
            let filtered = self.filtered_existing_branches();
            lines.push(format!(
                "Checkout Branch: {}_ (Arrows select, Enter checkout, Esc cancel)",
                self.checkout_existing_input
            ));
            if filtered.is_empty() {
                lines.push("  (no matching branches)".to_string());
            } else {
                for (i, branch) in filtered.iter().enumerate() {
                    let marker = if self.selected_branch_idx == i {
                        MARKER_SELECTED
                    } else {
                        MARKER_UNSELECTED
                    };
                    let cur = if branch == &self.current_branch { " (current)" } else { "" };
                    lines.push(format!("{}{}{}", marker, branch, cur));
                }
            }
        }

        lines.push(DEFAULT_SEPARATOR.to_string());

        let staged_count = self.entries.iter().filter(|e| e.staged).count();
        let unstaged_count = self.entries.len() - staged_count;
        lines.push(format!("Changes ({} staged, {} unstaged):", staged_count, unstaged_count));

        let active_repo = self.active_repo();
        for (i, entry) in self.entries.iter().enumerate() {
            let marker = if self.selected == action_offset + 6 + i {
                MARKER_SELECTED
            } else {
                MARKER_UNSELECTED
            };
            let prefix = if entry.staged { "[STAGED] " } else { "" };
            let prefix_len = marker.chars().count()
                + prefix.chars().count()
                + entry.status.chars().count()
                + 2;
            let max_chars = (width as usize).saturating_sub(prefix_len);
            let rel_path = entry_display_path(active_repo, &entry.path, max_chars);
            lines.push(format!("{}{}{}: {}", marker, prefix, entry.status, rel_path));
        }

        lines
    }

    pub(super) fn render_styled(&self, width: u16) -> Vec<Line<'static>> {
        let theme = UiTheme::standard();
        let push_fg = Color::Rgb(199, 146, 234);
        let sep_line = Line::from(Span::styled(
            DEFAULT_SEPARATOR.to_string(),
            Style::default().fg(theme.fg_border),
        ));

        let action_offset = self.action_offset();
        let mut lines = Vec::new();
        if self.has_multiple_repos() {
            lines.push(Line::from(Span::styled(
                format!("Workspace Folders ({}):", self.repo_roots.len()),
                Style::default()
                    .fg(theme.fg_accent)
                    .add_modifier(Modifier::BOLD),
            )));
            for (i, summary) in self.repo_summaries.iter().enumerate() {
                let is_sel = self.selected == i;
                let is_active = self.active_repo_idx == i;
                let bullet = if is_active {
                    GLYPH_BULLET_ACTIVE
                } else {
                    GLYPH_BULLET_INACTIVE
                };
                let status_tag = format_repo_summary_tag(summary);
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
                        theme.apply_row_bg(
                            Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                            is_sel,
                        ),
                    ),
                    Span::styled(
                        format!("{} ", bullet),
                        theme.apply_row_bg(
                            Style::default()
                                .fg(if is_active { theme.fg_success } else { theme.fg_muted })
                                .add_modifier(Modifier::BOLD),
                            is_sel,
                        ),
                    ),
                    Span::styled(
                        format!("{} ", summary.name),
                        theme.apply_row_bg(
                            Style::default()
                                .fg(if is_sel { theme.fg_focus } else { theme.fg_primary })
                                .add_modifier(if is_sel || is_active {
                                    Modifier::BOLD
                                } else {
                                    Modifier::empty()
                                }),
                            is_sel,
                        ),
                    ),
                    Span::styled(
                        status_tag,
                        theme.apply_row_bg(Style::default().fg(tag_color), is_sel),
                    ),
                ]));
            }
            lines.push(sep_line.clone());
            lines.push(Line::from(vec![
                Span::styled(
                    "Branch: ",
                    Style::default()
                        .fg(theme.fg_accent)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    active_branch_display(self),
                    Style::default()
                        .fg(theme.fg_success)
                        .add_modifier(Modifier::BOLD),
                ),
            ]));
        } else {
            let root_name = repo_display_name(self.active_repo());
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{} ", GLYPH_BULLET_ACTIVE),
                    Style::default()
                        .fg(theme.fg_success)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{} ", root_name),
                    Style::default()
                        .fg(theme.fg_primary)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    "| Branch: ",
                    Style::default()
                        .fg(theme.fg_accent)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    active_branch_display(self),
                    Style::default()
                        .fg(theme.fg_success)
                        .add_modifier(Modifier::BOLD),
                ),
            ]));
        }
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
                        Style::default()
                            .fg(theme.fg_focus)
                            .add_modifier(Modifier::BOLD),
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

        if self.commit_mode {
            lines.push(styled_prompt_line(
                "Commit Msg: ",
                &self.commit_message,
                " (Enter commit, Esc cancel)",
                &theme,
            ));
        }
        if self.checkout_new_mode {
            lines.push(styled_prompt_line(
                "New Branch: ",
                &self.new_branch_input,
                " (Enter create, Esc cancel)",
                &theme,
            ));
        }
        if self.checkout_existing_mode {
            let filtered = self.filtered_existing_branches();
            lines.push(styled_prompt_line(
                "Checkout Branch: ",
                &self.checkout_existing_input,
                " (Arrows select, Enter checkout, Esc cancel)",
                &theme,
            ));
            if filtered.is_empty() {
                lines.push(Line::from(Span::styled(
                    "  (no matching branches)".to_string(),
                    Style::default().fg(theme.fg_muted),
                )));
            } else {
                for (i, branch) in filtered.iter().enumerate() {
                    let is_sel = self.selected_branch_idx == i;
                    let is_cur = branch == &self.current_branch;
                    let mut spans = vec![
                        Span::styled(
                            if is_sel { MARKER_SELECTED } else { MARKER_UNSELECTED },
                            theme.apply_row_bg(
                                Style::default()
                                    .fg(theme.fg_focus)
                                    .add_modifier(Modifier::BOLD),
                                is_sel,
                            ),
                        ),
                        Span::styled(
                            branch.clone(),
                            theme.apply_row_bg(
                                Style::default()
                                    .fg(if is_sel { theme.fg_focus } else { theme.fg_primary })
                                    .add_modifier(if is_sel || is_cur {
                                        Modifier::BOLD
                                    } else {
                                        Modifier::empty()
                                    }),
                                is_sel,
                            ),
                        ),
                    ];
                    if is_cur {
                        spans.push(Span::styled(
                            " (current)",
                            theme.apply_row_bg(
                                Style::default()
                                    .fg(theme.fg_success)
                                    .add_modifier(Modifier::BOLD),
                                is_sel,
                            ),
                        ));
                    }
                    lines.push(Line::from(spans));
                }
            }
        }

        lines.push(sep_line);

        let staged_count = self.entries.iter().filter(|e| e.staged).count();
        let unstaged_count = self.entries.len() - staged_count;
        lines.push(Line::from(vec![
            Span::styled(
                "Changes (",
                Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{} staged", staged_count),
                Style::default().fg(theme.fg_success).add_modifier(Modifier::BOLD),
            ),
            Span::styled(", ", Style::default().fg(theme.fg_muted)),
            Span::styled(
                format!("{} unstaged", unstaged_count),
                Style::default().fg(theme.fg_warning).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "):",
                Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD),
            ),
        ]));

        let active_repo = self.active_repo();
        for (i, entry) in self.entries.iter().enumerate() {
            let is_sel = self.selected == action_offset + 6 + i;
            let prefix_len = 2
                + if entry.staged { 9 } else { 0 }
                + entry.status.chars().count()
                + 2;
            let max_chars = (width as usize).saturating_sub(prefix_len);
            let rel_path = entry_display_path(active_repo, &entry.path, max_chars);
            let status_color = match entry.status.as_str() {
                "D" => theme.fg_danger,
                "A" | "??" => theme.fg_success,
                _ => theme.fg_warning,
            };
            let mut spans = vec![Span::styled(
                if is_sel { MARKER_SELECTED } else { MARKER_UNSELECTED },
                theme.apply_row_bg(
                    Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                    is_sel,
                ),
            )];
            if entry.staged {
                spans.push(Span::styled(
                    "[STAGED] ",
                    theme.apply_row_bg(
                        Style::default().fg(theme.fg_success).add_modifier(Modifier::BOLD),
                        is_sel,
                    ),
                ));
            }
            spans.push(Span::styled(
                format!("{}: ", entry.status),
                theme.apply_row_bg(
                    Style::default().fg(status_color).add_modifier(Modifier::BOLD),
                    is_sel,
                ),
            ));
            let mut name_style =
                Style::default().fg(if is_sel { theme.fg_focus } else { theme.fg_primary });
            if entry.status == "D" {
                name_style = name_style.add_modifier(Modifier::CROSSED_OUT);
            }
            if is_sel {
                name_style = name_style.add_modifier(Modifier::BOLD);
            }
            spans.push(Span::styled(rel_path, theme.apply_row_bg(name_style, is_sel)));
            lines.push(Line::from(spans));
        }

        lines
    }
}
