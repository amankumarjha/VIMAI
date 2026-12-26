use std::path::PathBuf;

use ratatui::{
    layout::{Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph, Wrap},
    Frame,
};
use unicode_width::UnicodeWidthStr;

use crate::ui::{
    centered_rect, compute_scroll_window,
    icons::{GLYPH_CHECK, GLYPH_FILE, GLYPH_FOLDER},
    UiTheme,
};

use super::super::types::{OpenFolderPopupMode, VimaiApp};

struct SuggestionPopupSpec<'a> {
    title: String,
    border_fg: Color,
    prompt_line: &'a str,
    count_verb: &'a str,
    empty_hint: &'a str,
    item_glyph: &'a str,
    footer_hint: &'a str,
    multi_select: bool,
    selected_paths: &'a [PathBuf],
}

impl VimaiApp {
    pub(super) fn build_modal_block(
        &self,
        title: String,
        border_fg: Color,
        theme: &UiTheme,
    ) -> Block<'static> {
        Block::default()
            .borders(theme.borders())
            .border_type(theme.modal_border_type())
            .title(Line::from(Span::styled(
                title,
                Style::default().fg(border_fg).add_modifier(Modifier::BOLD),
            )))
            .border_style(Style::default().fg(border_fg).add_modifier(Modifier::BOLD))
            .style(theme.modal_surface_style())
    }

    fn popup_input_cursor_pos(popup_rect: Rect, row_offset: u16, input: &str) -> Option<Position> {
        if popup_rect.width <= 6 || popup_rect.height <= row_offset + 2 {
            return None;
        }
        let input_w = input.width() as u16;
        let max_x = popup_rect.x + popup_rect.width.saturating_sub(2);
        let cx = (popup_rect.x + 4 + input_w).min(max_x);
        let cy = popup_rect.y + 1 + row_offset;
        Some(Position::new(cx, cy))
    }

    pub(super) fn render_active_modals(
        &mut self,
        f: &mut Frame,
        size: Rect,
        theme: &UiTheme,
    ) -> Option<Position> {
        let mut cursor = None;
        let modal_info_fg = if theme.high_contrast { theme.fg_focus } else { theme.fg_accent };
        let modal_sel_fg = if theme.high_contrast { theme.fg_focus } else { theme.fg_success };

        if self.help_visible {
            self.render_shortcut_help_modal(f, size, theme);
        }

        if self.open_folder_popup.is_visible {
            let filtered = self.filtered_folder_suggestions();
            let spec = match self.open_folder_popup.mode {
                OpenFolderPopupMode::NewWindow => SuggestionPopupSpec {
                    title: self.with_a11y_role("DIALOG", "Open Folder (New Window)"),
                    border_fg: modal_info_fg,
                    prompt_line: " Enter folder path to open in a new window: ",
                    count_verb: "available",
                    empty_hint: "   No matching folders — press Enter to create/open typed path",
                    item_glyph: GLYPH_FOLDER,
                    footer_hint: " [Enter: Open in New Window | Esc: Cancel | Tab: Complete | Ctrl+U: Clear]",
                    multi_select: false,
                    selected_paths: &[],
                },
                OpenFolderPopupMode::AddToWorkspace => SuggestionPopupSpec {
                    title: self.with_a11y_role("DIALOG", "Add Folder to Workspace"),
                    border_fg: modal_sel_fg,
                    prompt_line: " Enter folder path to add to workspace: ",
                    count_verb: "available",
                    empty_hint: "   No matching folders — type a valid folder path or Esc to cancel",
                    item_glyph: GLYPH_FOLDER,
                    footer_hint: " [Enter: Add | Space: Select | ←/→/Tab: Browse | Esc: Cancel | Ctrl+U: Clear]",
                    multi_select: true,
                    selected_paths: &self.open_folder_popup.selected_paths,
                },
                OpenFolderPopupMode::RemoveFromWorkspace => SuggestionPopupSpec {
                    title: self.with_a11y_role("DIALOG", "Remove Folder from Workspace"),
                    border_fg: modal_info_fg,
                    prompt_line: " Select workspace folder to remove: ",
                    count_verb: "in workspace",
                    empty_hint: "   No matching workspace folders — press Esc to cancel",
                    item_glyph: GLYPH_FOLDER,
                    footer_hint: " [Enter: Remove | Space: Select | ↑/↓: Move | Esc: Cancel | Ctrl+U: Clear]",
                    multi_select: true,
                    selected_paths: &self.open_folder_popup.selected_paths,
                },
            };
            cursor = self.render_suggestion_popup(
                f,
                size,
                &self.open_folder_popup.input,
                self.open_folder_popup.selected_index,
                &filtered,
                &spec,
                theme,
            );
        }

        if self.open_file_popup.is_visible {
            let filtered = self.filtered_file_suggestions();
            let spec = SuggestionPopupSpec {
                title: self.with_a11y_role("DIALOG", "Open File"),
                border_fg: modal_sel_fg,
                prompt_line: " Enter file path to open in editor: ",
                count_verb: "matched",
                empty_hint: "   No matching files — press Enter to open typed path or Esc to cancel",
                item_glyph: GLYPH_FILE,
                footer_hint: " [Enter: Open in Editor | Esc: Cancel | Tab: Complete | Ctrl+U: Clear]",
                multi_select: false,
                selected_paths: &[],
            };
            cursor = self.render_suggestion_popup(
                f,
                size,
                &self.open_file_popup.input,
                self.open_file_popup.selected_index,
                &filtered,
                &spec,
                theme,
            );
        }

        if self.rename_popup.is_visible {
            cursor = self.render_rename_popup(f, size, modal_info_fg, theme);
        }

        if self.accessibility_help_popup.is_visible {
            self.render_accessibility_help_modal(f, size, theme);
        }

        cursor
    }

    fn render_rename_popup(
        &self,
        f: &mut Frame,
        size: Rect,
        modal_info_fg: Color,
        theme: &UiTheme,
    ) -> Option<Position> {
        let target_w = if size.width >= 220 { 80 } else { 66 };
        let popup_rect = centered_rect(target_w, 10, size);
        let title = if self.rename_popup.is_dir {
            self.with_a11y_role("DIALOG", "Rename Folder [DIR]")
        } else {
            self.with_a11y_role("DIALOG", "Rename File [FILE]")
        };
        let is_empty_input = self.rename_popup.input.trim().is_empty();
        let popup_lines = vec![
            Line::from(vec![Span::styled(
                format!(" Current path: {}", self.rename_popup.target_path.display()),
                Style::default().fg(modal_info_fg),
            )]),
            Line::from(""),
            Line::from(vec![Span::styled(
                " Enter new name: ",
                Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD),
            )]),
            Line::from(vec![
                Span::styled(" > ", Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)),
                Span::styled(
                    &self.rename_popup.input,
                    Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                ),
                Span::styled("_", Style::default().fg(theme.fg_accent)),
            ]),
            Line::from(""),
            Line::from(Span::styled(
                if is_empty_input {
                    " [!] Name cannot be empty • [Esc: Cancel]"
                } else {
                    " [Enter: Rename | Esc: Cancel | Ctrl+U: Clear]"
                },
                if is_empty_input {
                    Style::default().fg(theme.fg_danger).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme.fg_muted)
                },
            )),
        ];

        let popup_block = self.build_modal_block(title, theme.fg_focus, theme);
        f.render_widget(Clear, popup_rect);
        f.render_widget(
            Paragraph::new(popup_lines)
                .block(popup_block)
                .wrap(Wrap { trim: false }),
            popup_rect,
        );
        Self::popup_input_cursor_pos(popup_rect, 3, &self.rename_popup.input)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_suggestion_popup(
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
