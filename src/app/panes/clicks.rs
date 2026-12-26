use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;
use unicode_width::UnicodeWidthStr;

use crate::ui::{apply_scroll_delta, contains_point, UiTheme};

use super::super::types::{VimaiApp, PRIMARY_PANE_ID};
use super::TabClickAction;

impl VimaiApp {
    pub fn find_tab_click_action(
        &self,
        active_pane_id: u32,
        rect: Rect,
        col: u16,
    ) -> Option<TabClickAction> {
        let (_active_idx, panes) =
            crate::layout::find_tab_group(&self.layout, active_pane_id).unwrap_or((0, vec![active_pane_id]));

        if col <= rect.x {
            return None;
        }

        let mut current_offset = rect.x + 1;
        if self.config.accessibility.uses_roles() {
            let role_tag = if active_pane_id == PRIMARY_PANE_ID {
                " [LANDMARK: Main]"
            } else {
                " [LANDMARK: Terminal]"
            };
            current_offset += role_tag.width() as u16;
        }
        current_offset += 1;

        let is_focused = self.focused == active_pane_id.to_string();
        let expanded_suffix = if self.maximized_pane == Some(active_pane_id) {
            " [EXPANDED]"
        } else {
            ""
        };
        let focused_suffix = if is_focused && self.config.accessibility.screen_reader_mode {
            " [FOCUSED]"
        } else {
            ""
        };

        if active_pane_id == PRIMARY_PANE_ID {
            let prefix = if is_focused { "* " } else { "" };
            if self.flow_canvas_active {
                let tab1_text = format!("[{}1: FLOW{}{}]", prefix, expanded_suffix, focused_suffix);
                let tab1_len = tab1_text.width() as u16;
                if col >= current_offset && col < current_offset + tab1_len {
                    return Some(TabClickAction::SelectFlowCanvas);
                }
                current_offset += tab1_len + 1;
            } else {
                let name1 = self.pane_tab_name(PRIMARY_PANE_ID);
                let tab1_text = format!("[{}1: {}{}{}]", prefix, name1, expanded_suffix, focused_suffix);
                let tab1_len = tab1_text.width() as u16;
                if col >= current_offset && col < current_offset + tab1_len {
                    return Some(TabClickAction::SelectTab(PRIMARY_PANE_ID));
                }
                current_offset += tab1_len + 1;

                let tab2_len = "[2: FLOW]".chars().count() as u16;
                if col >= current_offset && col < current_offset + tab2_len {
                    return Some(TabClickAction::SelectFlowCanvas);
                }
                current_offset += tab2_len + 1;
            }

            if col >= current_offset && col < current_offset + 3 {
                return Some(TabClickAction::NewTab(active_pane_id));
            }
            return None;
        }

        for (i, &p_id) in panes.iter().enumerate() {
            let name = self.pane_tab_name(p_id);
            let is_active_tab = p_id == active_pane_id;
            let prefix = if is_active_tab && is_focused { "* " } else { "" };
            let exp = if is_active_tab { expanded_suffix } else { "" };
            let foc = if is_active_tab { focused_suffix } else { "" };
            let tab_text = format!("[{}{}: {}{}{}]", prefix, i + 1, name, exp, foc);
            let tab_len = tab_text.width() as u16;

            if col >= current_offset && col < current_offset + tab_len {
                return Some(TabClickAction::SelectTab(p_id));
            }
            current_offset += tab_len + 1;
        }

        if col >= current_offset && col < current_offset + 3 {
            return Some(TabClickAction::NewTab(active_pane_id));
        }

        None
    }

    pub fn handle_panes_click(&mut self, panes_area: Rect, col: u16, row: u16) {
        let pane_rects = self.compute_visible_pane_rects(panes_area, false);
        for (id, rect) in pane_rects {
            if !contains_point(rect, col, row) {
                continue;
            }
            if row == rect.y {
                if let Some(action) = self.find_tab_click_action(id, rect, col) {
                    match action {
                        TabClickAction::SelectFlowCanvas => self.open_flow_graph_canvas(),
                        TabClickAction::SelectTab(target_id) => {
                            if target_id == PRIMARY_PANE_ID {
                                self.close_flow_canvas();
                            }
                            crate::layout::activate_tab(&mut self.layout, target_id);
                            let was_focused = self.focused == target_id.to_string();
                            self.focused = target_id.to_string();
                            if !was_focused && target_id == PRIMARY_PANE_ID {
                                self.on_focus_editor();
                            }
                        }
                        TabClickAction::NewTab(target_id) => {
                            if self.flow_canvas_active {
                                if let Some(plugin) = self.sidebar_host.get_plugin_mut("aicoder") {
                                    let cmds = plugin.handle_key(
                                        KeyCode::Char('N'),
                                        KeyModifiers::empty(),
                                        &self.config,
                                    );
                                    for cmd in cmds {
                                        self.apply_sidebar_command(cmd);
                                    }
                                    return;
                                }
                            }
                            self.add_new_tab_to_group(target_id);
                        }
                    }
                    return;
                }
            }

            if id == PRIMARY_PANE_ID && self.is_explorer_toolbar_visible() {
                let theme = UiTheme::from_config(&self.config.accessibility);
                let inner = theme.inner_rect(rect);
                if inner.height >= 4 && inner.width >= 10 && contains_point(inner, col, row) {
                    let rel_x = col - inner.x;
                    let rel_y = row - inner.y;
                    let (buttons, sep_y) = self.explorer_toolbar_button_layout(inner.width, inner.height);
                    if rel_y <= sep_y {
                        for (bx, by, text, idx) in buttons {
                            if idx > 2 {
                                continue;
                            }
                            let btn_w = text.as_str().width() as u16;
                            if rel_y == by && rel_x >= bx && rel_x < bx + btn_w {
                                let action_id = match idx {
                                    0 => "toggle-select",
                                    1 => "compare-selected",
                                    2 => "clear-selection",
                                    _ => "",
                                };
                                if !action_id.is_empty() {
                                    let cmds = if let Some(plugin) =
                                        self.sidebar_host.get_plugin_mut("explorer")
                                    {
                                        plugin.execute_file_action(action_id)
                                    } else {
                                        Vec::new()
                                    };
                                    for cmd in cmds {
                                        self.apply_sidebar_command(cmd);
                                    }
                                }
                                return;
                            }
                        }
                        return;
                    }
                }
            }

            let was_already_focused = self.focused == id.to_string();
            crate::layout::activate_tab(&mut self.layout, id);
            self.focused = id.to_string();
            if !was_already_focused && id == PRIMARY_PANE_ID {
                self.on_focus_editor();
            }
            return;
        }
    }

    pub fn get_sidebar_total_lines(&self, width: u16) -> usize {
        self.sidebar_host.render_active_styled_lines(width).len()
    }

    pub fn get_sidebar_max_scroll(&self, width: u16, inner_height: usize) -> usize {
        self.get_sidebar_total_lines(width).saturating_sub(inner_height)
    }

    pub fn scroll_sidebar(&mut self, delta: i32, max_scroll: usize) {
        if max_scroll == 0 {
            self.sidebar_scroll_offset = 0;
            return;
        }
        self.sidebar_scroll_offset =
            apply_scroll_delta(self.sidebar_scroll_offset, delta, max_scroll);
    }

    pub fn set_sidebar_scroll(&mut self, target_offset: usize, max_scroll: usize) {
        self.sidebar_scroll_offset = target_offset.min(max_scroll);
    }
}
