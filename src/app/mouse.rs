use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use crate::flow_canvas::CanvasAction;
use crate::ui::{contains_point, scroll_from_track_pos, UiTheme};

use super::types::{VimaiApp, PRIMARY_PANE_ID};

impl VimaiApp {
    /// Processes terminal mouse clicks, drags, releases, and scroll wheel events.
    pub fn handle_mouse_event(&mut self, mouse: MouseEvent, terminal_size: Rect) {
        let modal_open = self.help_visible
            || self.open_folder_popup.is_visible
            || self.open_file_popup.is_visible
            || self.rename_popup.is_visible
            || self.accessibility_help_popup.is_visible;

        if modal_open {
            match mouse.kind {
                MouseEventKind::ScrollDown => {
                    if self.accessibility_help_popup.is_visible {
                        self.scroll_accessibility_help(2);
                    } else if self.help_visible {
                        self.scroll_shortcut_help(2);
                    }
                }
                MouseEventKind::ScrollUp => {
                    if self.accessibility_help_popup.is_visible {
                        self.scroll_accessibility_help(-2);
                    } else if self.help_visible {
                        self.scroll_shortcut_help(-2);
                    }
                }
                _ => {}
            }
            return;
        }

        let body_height = self.effective_body_height(terminal_size.height);
        let body_area = Rect::new(0, 0, terminal_size.width, body_height);
        let (icons_area, nav_area, panes_area) = self.compute_current_body_layout(body_area);

        let content_width = nav_area.width.saturating_sub(2);
        let inner_height = nav_area.height.saturating_sub(2) as usize;
        let max_scroll = self.get_sidebar_max_scroll(content_width, inner_height);
        let theme = UiTheme::from_config(&self.config.accessibility);

        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if contains_point(icons_area, mouse.column, mouse.row) {
                    self.handle_icons_bar_click(icons_area, mouse.column);
                } else if contains_point(nav_area, mouse.column, mouse.row) {
                    self.handle_sidebar_click(nav_area, mouse, max_scroll);
                } else if contains_point(panes_area, mouse.column, mouse.row) {
                    self.handle_panes_mouse_down(panes_area, mouse, &theme);
                }
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if self.flow_canvas_active {
                    let rects = self.compute_visible_pane_rects(panes_area, false);
                    if let Some((_, p1_rect)) = rects.iter().find(|(id, _)| *id == PRIMARY_PANE_ID)
                    {
                        let inner = theme.inner_rect(*p1_rect);
                        self.active_flow_canvas_mut()
                            .handle_mouse_drag(mouse.column, mouse.row, inner);
                    }
                }
                if max_scroll > 0 {
                    let is_scrollbar_col = mouse.column >= nav_area.right().saturating_sub(1);
                    if self.sidebar_scrollbar_dragging
                        || (contains_point(nav_area, mouse.column, mouse.row) && is_scrollbar_col)
                    {
                        self.sidebar_scrollbar_dragging = true;
                        let track_top = nav_area.y + 1;
                        let track_bot = nav_area.bottom().saturating_sub(2);
                        if mouse.row <= track_top {
                            self.set_sidebar_scroll(0, max_scroll);
                        } else if mouse.row >= track_bot {
                            self.set_sidebar_scroll(max_scroll, max_scroll);
                        } else {
                            let track_len = track_bot.saturating_sub(track_top).max(1);
                            let target = scroll_from_track_pos(
                                mouse.row,
                                track_top,
                                track_len + 1,
                                max_scroll as u16,
                            ) as usize;
                            self.set_sidebar_scroll(target, max_scroll);
                        }
                    }
                }
            }
            MouseEventKind::Up(MouseButton::Left) => {
                self.sidebar_scrollbar_dragging = false;
                if self.flow_canvas_active {
                    let rects = self.compute_visible_pane_rects(panes_area, false);
                    if let Some((_, p1_rect)) = rects.iter().find(|(id, _)| *id == PRIMARY_PANE_ID)
                    {
                        let inner = theme.inner_rect(*p1_rect);
                        let action = self
                            .active_flow_canvas_mut()
                            .handle_mouse_up(mouse.column, mouse.row, inner);
                        if let CanvasAction::StatusMessage(msg) = action {
                            self.autosave_flow_if_linked(&msg);
                            self.status_message = Some(msg);
                        }
                    }
                }
            }
            MouseEventKind::ScrollDown | MouseEventKind::ScrollUp => {
                let is_down = matches!(mouse.kind, MouseEventKind::ScrollDown);
                if self.flow_canvas_active {
                    let rects = self.compute_visible_pane_rects(panes_area, false);
                    if let Some((_, p1_rect)) = rects.iter().find(|(id, _)| *id == PRIMARY_PANE_ID)
                    {
                        if contains_point(*p1_rect, mouse.column, mouse.row) {
                            let action = if is_down {
                                self.active_flow_canvas_mut().zoom_out()
                            } else {
                                self.active_flow_canvas_mut().zoom_in()
                            };
                            if let CanvasAction::StatusMessage(msg) = action {
                                self.status_message = Some(msg);
                            }
                            return;
                        }
                    }
                }
                if contains_point(nav_area, mouse.column, mouse.row)
                    || (self.focused == "sidebar"
                        && !contains_point(panes_area, mouse.column, mouse.row))
                {
                    self.focused = "sidebar".to_string();
                    self.scroll_sidebar(if is_down { 3 } else { -3 }, max_scroll);
                }
            }
            _ => {}
        }
    }

    fn handle_icons_bar_click(&mut self, icons_area: Rect, column: u16) {
        let was_icons_focused = self.focused == "sidebarNav" || self.focused == "0";
        self.focused = "sidebarNav".to_string();
        let ids = self.sidebar_host.get_all_plugin_ids();
        let active_id = self.sidebar_host.get_active_view_id().to_string();
        let col_offset = column.saturating_sub(icons_area.x + 1) as usize;
        if let Some(plugin_idx) = Self::sidebar_nav_hit_index(
            &ids,
            &active_id,
            icons_area.width,
            was_icons_focused,
            &self.config.accessibility,
            col_offset,
        ) {
            if let Some(id) = ids.get(plugin_idx) {
                let cmds = self.sidebar_host.activate_view(id);
                for c in cmds {
                    self.apply_sidebar_command(c);
                }
                if self.config.accessibility.screen_reader_mode || self.config.accessibility.enabled
                {
                    self.announce_polite(&format!(
                        "View {} of {}: {}",
                        plugin_idx + 1,
                        ids.len(),
                        id
                    ));
                }
            }
        }
    }

    fn handle_sidebar_click(&mut self, nav_area: Rect, mouse: MouseEvent, max_scroll: usize) {
        self.focused = "sidebar".to_string();
        let is_scrollbar_col = mouse.column >= nav_area.right().saturating_sub(1);
        let is_top_badge =
            mouse.row == nav_area.y && mouse.column >= nav_area.right().saturating_sub(10);

        if max_scroll > 0 && (is_scrollbar_col || is_top_badge) {
            self.sidebar_scrollbar_dragging = true;
            if mouse.row <= nav_area.y {
                if is_top_badge && !is_scrollbar_col {
                    self.set_sidebar_scroll(0, max_scroll);
                } else {
                    self.scroll_sidebar(-3, max_scroll);
                }
            } else if mouse.row >= nav_area.bottom().saturating_sub(1) {
                self.scroll_sidebar(3, max_scroll);
            } else {
                let track_top = nav_area.y + 1;
                let track_bot = nav_area.bottom().saturating_sub(2);
                if track_bot >= track_top {
                    let track_len = track_bot.saturating_sub(track_top).max(1);
                    let target =
                        scroll_from_track_pos(mouse.row, track_top, track_len + 1, max_scroll as u16)
                            as usize;
                    self.set_sidebar_scroll(target, max_scroll);
                }
            }
            return;
        }

        let row_idx = (mouse.row.saturating_sub(nav_area.y + 1) as usize) + self.sidebar_scroll_offset;
        let col_idx = mouse.column.saturating_sub(nav_area.x) as usize;
        if let Some(plugin) = self.sidebar_host.get_active_view_mut() {
            let cmds = if plugin.id() == "explorer"
                && mouse
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::SHIFT)
            {
                plugin.toggle_selection_at(row_idx)
            } else {
                plugin.handle_click_at(row_idx, col_idx, &self.config)
            };
            for cmd in cmds {
                self.apply_sidebar_command(cmd);
            }
        }
    }

    fn handle_panes_mouse_down(&mut self, panes_area: Rect, mouse: MouseEvent, theme: &UiTheme) {
        if !self.flow_canvas_active {
            self.handle_panes_click(panes_area, mouse.column, mouse.row);
            return;
        }
        let rects = self.compute_visible_pane_rects(panes_area, false);
        if let Some((_, p1_rect)) = rects.iter().find(|(id, _)| *id == PRIMARY_PANE_ID) {
            if mouse.row != p1_rect.y && contains_point(*p1_rect, mouse.column, mouse.row) {
                self.focused = PRIMARY_PANE_ID.to_string();
                let inner = theme.inner_rect(*p1_rect);
                let prev_selected = self.active_flow_canvas().selected_card_id.clone();
                let action = self
                    .active_flow_canvas_mut()
                    .handle_mouse_down(mouse.column, mouse.row, inner);
                self.apply_flow_canvas_action(action, prev_selected, true);
                return;
            }
        }
        self.handle_panes_click(panes_area, mouse.column, mouse.row);
    }
}
