pub mod help_modals;
pub mod panes;
pub mod popups;
mod suggestion_popup;
mod trust_popup;

use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, Wrap},
    Frame,
};

use crate::ui::{is_alert_message, UiTheme};

use super::types::VimaiApp;

impl VimaiApp {
    pub fn render(&mut self, f: &mut Frame) {
        let size = f.area();
        let a11y_live_visible = self.is_live_region_visible(size.height);
        let body_height = self.effective_body_height(size.height);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints(if a11y_live_visible {
                vec![
                    Constraint::Length(body_height),
                    Constraint::Length(1),
                    Constraint::Length(1),
                ]
            } else {
                vec![Constraint::Length(body_height), Constraint::Length(1)]
            })
            .split(size);

        let body_area = chunks[0];
        let live_area = a11y_live_visible.then(|| chunks[1]);
        let status_area = if a11y_live_visible { chunks[2] } else { chunks[1] };

        let theme = UiTheme::from_config(&self.config.accessibility);
        let (icons_area, nav_area, panes_area) = self.compute_current_body_layout(body_area);

        if !self.sidebar_collapsed && icons_area.width > 0 && nav_area.width > 0 {
            self.render_navigation_sidebar(f, icons_area, nav_area, &theme);
        }

        let focused_cursor = self.render_workspace_panes(f, panes_area, &theme);

        if let (Some(l_area), Some(ref msg)) = (live_area, &self.status_message) {
            let live_line = self.build_live_region_line(msg);
            let live_bg = if is_alert_message(msg) {
                theme.bg_live_alert
            } else {
                theme.bg_live_info
            };
            f.render_widget(
                Paragraph::new(live_line).style(Style::default().bg(live_bg).fg(theme.fg_primary)),
                l_area,
            );
        }

        let status_line = Self::build_status_bar_line_for_width(&self.config, size.width);
        let status_style = Style::default().bg(theme.bg_status_bar).fg(theme.fg_primary);
        f.render_widget(Paragraph::new(status_line).style(status_style), status_area);

        let modal_cursor = self.render_active_modals(f, size, &theme);
        if let Some(pos) = modal_cursor.or(focused_cursor) {
            f.set_cursor_position(pos);
        }
    }

    fn render_navigation_sidebar(
        &mut self,
        f: &mut Frame,
        icons_area: Rect,
        nav_area: Rect,
        theme: &UiTheme,
    ) {
        let icons_focused = self.focused == "sidebarNav" || self.focused == "0";
        let all_plugin_ids = self.sidebar_host.get_all_plugin_ids();
        let active_id = self.sidebar_host.get_active_view_id();
        let active_pos = all_plugin_ids.iter().position(|id| id == active_id).unwrap_or(0);
        let mut icons_label = Self::build_sidebar_panel_label("NAVIGATION", icons_focused);
        if theme.a11y_active || theme.screen_reader {
            icons_label = format!(
                "{} ({} {}/{}) ",
                icons_label.trim_end(),
                active_id,
                active_pos + 1,
                all_plugin_ids.len().max(1)
            );
        }
        if theme.uses_roles {
            icons_label = format!(" [LANDMARK: Navigation]{}", icons_label);
        }
        if theme.screen_reader && icons_focused {
            icons_label = format!("{} [FOCUSED]", icons_label.trim_end());
        }

        let icon_line = Self::build_sidebar_navigation_spans_with_a11y(
            &all_plugin_ids,
            active_id,
            icons_area.width,
            icons_focused,
            &self.config.accessibility,
        );
        let icons_title_style = if icons_focused {
            Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.fg_primary)
        };
        let icon_block = theme.panel_block(
            Line::from(Span::styled(icons_label, icons_title_style)),
            icons_focused,
            theme.fg_focus,
        );
        f.render_widget(Paragraph::new(vec![icon_line]).block(icon_block), icons_area);

        let nav_focused = self.focused == "sidebar" || self.focused == "1";
        let mut nav_label = Self::build_nav_sidebar_label(active_id, nav_focused);
        if theme.uses_roles {
            nav_label = format!(" [LANDMARK: Complementary]{}", nav_label);
        }
        if theme.screen_reader && nav_focused {
            nav_label = format!("{} [FOCUSED]", nav_label.trim_end());
        }
        let content_width = nav_area.width.saturating_sub(2);
        let nav_lines = self
            .sidebar_host
            .render_accessible_styled_lines(content_width, &self.config.accessibility);

        let inner_height = nav_area.height.saturating_sub(2) as usize;
        let selected = self
            .sidebar_host
            .get_active_view()
            .and_then(|p| p.selected_index())
            .unwrap_or(0);

        if inner_height > 0 {
            if !self.sidebar_scrollbar_dragging {
                if active_id == "aicoder" {
                    if selected >= self.sidebar_scroll_offset + inner_height {
                        self.sidebar_scroll_offset = selected + 1 - inner_height;
                    }
                } else if selected < self.sidebar_scroll_offset {
                    self.sidebar_scroll_offset = selected;
                } else if selected >= self.sidebar_scroll_offset + inner_height {
                    self.sidebar_scroll_offset = selected + 1 - inner_height;
                }
            }
        } else {
            self.sidebar_scroll_offset = 0;
        }

        let max_scroll = nav_lines.len().saturating_sub(inner_height);
        self.sidebar_scroll_offset = if max_scroll > 0 {
            self.sidebar_scroll_offset.min(max_scroll)
        } else {
            0
        };
        let scroll_badge = if nav_lines.len() > inner_height && max_scroll > 0 {
            if self.sidebar_scroll_offset == 0 {
                " [Top] ".to_string()
            } else if self.sidebar_scroll_offset >= max_scroll {
                " [Bot] ".to_string()
            } else {
                format!(" [{}%] ", (self.sidebar_scroll_offset * 100) / max_scroll)
            }
        } else {
            String::new()
        };

        let nav_title_style = if nav_focused {
            Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.fg_primary)
        };
        let mut nav_block = theme.panel_block(
            Line::from(Span::styled(nav_label, nav_title_style)),
            nav_focused,
            theme.fg_focus,
        );
        if !scroll_badge.is_empty() {
            nav_block = nav_block.title_top(
                Line::from(Span::styled(
                    scroll_badge,
                    Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD),
                ))
                .alignment(Alignment::Right),
            );
        }

        let mut nav_paragraph = Paragraph::new(nav_lines.clone())
            .block(nav_block)
            .scroll((self.sidebar_scroll_offset as u16, 0));
        if active_id == "command_palette" || active_id == "layout" || active_id == "aicoder" {
            nav_paragraph = nav_paragraph.wrap(Wrap { trim: false });
        }
        f.render_widget(nav_paragraph, nav_area);

        if nav_lines.len() > inner_height && inner_height > 0 {
            let (up_sym, down_sym, track_sym, thumb_sym) = theme.scrollbar_glyphs();
            let mut scrollbar_state =
                ScrollbarState::new(max_scroll).position(self.sidebar_scroll_offset);
            let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(Some(up_sym))
                .end_symbol(Some(down_sym))
                .track_symbol(Some(track_sym))
                .thumb_symbol(thumb_sym)
                .thumb_style(
                    Style::default()
                        .fg(if theme.high_contrast { theme.fg_focus } else { theme.fg_accent })
                        .add_modifier(Modifier::BOLD),
                )
                .track_style(Style::default().fg(theme.fg_border));
            f.render_stateful_widget(scrollbar, nav_area, &mut scrollbar_state);
        }
    }
}
