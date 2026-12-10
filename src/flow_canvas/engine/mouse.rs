use ratatui::layout::Rect;

use super::super::loop_container::{clamp_inner_card_to_loop, translate_card_recursive};
use super::hit_test::{
    find_clicked_card, find_clicked_loop_toggle, find_clicked_output_port, find_drop_target_card,
};
use super::types::{link_popup_geometry, link_popup_scroll_offset, CanvasAction, DragState};
use super::viewport::scroll_from_track_pos;
use super::AgentFlowCanvas;

impl AgentFlowCanvas {
    pub fn handle_mouse_down(&mut self, col: u16, row: u16, area: Rect) -> CanvasAction {
        self.viewport_width.set(area.width);
        self.viewport_height.set(area.height);

        let rel_x = col.saturating_sub(area.x);
        let rel_y = row.saturating_sub(area.y);
        let max_w = area.width as usize;
        let max_h = area.height as usize;

        if self.is_linking() {
            let item_count = if self.is_selecting_link_session() {
                2
            } else {
                self.link_candidates.len()
            };
            let (px, py, pw, ph, list_start_y) = link_popup_geometry(max_w, max_h, item_count);
            let ux = rel_x as usize;
            let uy = rel_y as usize;
            if ux >= px && ux < px + pw && uy >= py && uy < py + ph {
                if self.is_selecting_link_session() {
                    if uy >= list_start_y && uy < py + ph - 2 {
                        let clicked_idx = uy - list_start_y;
                        if clicked_idx < 2 {
                            self.link_session_index = clicked_idx;
                            return self.confirm_link_session();
                        }
                    }
                    return CanvasAction::None;
                }
                let max_visible = ph.saturating_sub(6);
                let scroll = link_popup_scroll_offset(self.link_selected_index, max_visible);
                if uy >= list_start_y && uy < py + ph - 2 {
                    let clicked_idx = scroll + (uy - list_start_y);
                    if clicked_idx < self.link_candidates.len() {
                        self.link_selected_index = clicked_idx;
                        self.link_input.clear();
                        return self.confirm_link_selection();
                    }
                }
                return CanvasAction::None;
            }
            self.cancel_linking();
        }

        // Card bar actions click hit-testing
        if max_h >= 4 && (rel_y as usize) == max_h.saturating_sub(2) {
            if let Some(action) = self.handle_card_bar_click(rel_x) {
                return action;
            }
        }

        // Toolbar click hit-testing (Word-Wrapped Flow Bar)
        let (toolbar_action, sep_y) = self.handle_toolbar_click(rel_x, rel_y, area);
        if let Some(action) = toolbar_action {
            return action;
        }

        // Scrollbar click hit-testing
        let m = self.scroll_metrics_for(area.width, area.height);
        if area.width >= 12 && area.height >= 7 {
            if rel_x == m.vbar_x && rel_y >= m.content_top && rel_y < m.hbar_y {
                if rel_y == m.content_top {
                    self.scroll_y = self.scroll_y.saturating_sub(4);
                } else if rel_y + 1 == m.hbar_y {
                    self.scroll_y = (self.scroll_y + 4).min(m.max_scroll_y);
                } else {
                    self.scroll_y = scroll_from_track_pos(
                        rel_y,
                        m.content_top + 1,
                        m.hbar_y.saturating_sub(2),
                        m.max_scroll_y,
                    );
                    self.drag_state = DragState::VScrollbar;
                }
                return CanvasAction::None;
            }
            if rel_y == m.hbar_y && rel_x < m.vbar_x {
                if rel_x == 0 {
                    self.scroll_x = self.scroll_x.saturating_sub(8);
                } else if rel_x + 1 == m.vbar_x {
                    self.scroll_x = (self.scroll_x + 8).min(m.max_scroll_x);
                } else {
                    self.scroll_x = scroll_from_track_pos(
                        rel_x,
                        1,
                        m.vbar_x.saturating_sub(2),
                        m.max_scroll_x,
                    );
                    self.drag_state = DragState::HScrollbar;
                }
                return CanvasAction::None;
            }
            if rel_x == m.vbar_x && rel_y == m.hbar_y {
                return CanvasAction::None;
            }
        }

        if rel_y < m.content_top || (sep_y < m.content_top && rel_y <= sep_y) {
            return CanvasAction::None;
        }
        if rel_y >= m.hbar_y || rel_x >= m.vbar_x {
            return CanvasAction::None;
        }

        let eff_sx = self.scroll_x.min(m.max_scroll_x);
        let eff_sy = self.scroll_y.min(m.max_scroll_y);
        let wx = rel_x + eff_sx;
        let wy = rel_y + eff_sy;

        if let Some(loop_id) = find_clicked_loop_toggle(&self.cards, wx, wy) {
            self.cancel_rename();
            self.cancel_rename_flow();
            self.cancel_edit();
            if let Some(collapsed) = self.toggle_loop_collapse(&loop_id) {
                let title = self
                    .get_card(&loop_id)
                    .map(|c| c.title.as_str())
                    .unwrap_or("Loop");
                let msg = if collapsed {
                    format!("Collapsed Loop [{}]", title)
                } else {
                    format!("Expanded Loop [{}]", title)
                };
                return CanvasAction::StatusMessage(msg);
            }
        }

        if let Some((from_id, from_title, start)) = find_clicked_output_port(&self.cards, wx, wy) {
            self.drag_state = DragState::Connecting {
                from_id: from_id.clone(),
                start,
                current: (wx, wy),
            };
            self.selected_card_id = Some(from_id);
            return CanvasAction::StatusMessage(format!(
                "Linking wire from [{}] (drag to input port)",
                from_title
            ));
        }

        if let Some((id, clicked_header, grab_offset)) = find_clicked_card(&self.cards, wx, wy) {
            let was_already_selected = self.selected_card_id.as_deref() == Some(&id);
            self.selected_card_id = Some(id.clone());

            let now = std::time::Instant::now();
            let is_double_click = if let (Some(ref last_id), Some(last_time)) =
                (&self.last_clicked_card_id, self.last_click_time)
            {
                last_id == &id && now.duration_since(last_time).as_millis() < 500
            } else {
                false
            };
            self.last_clicked_card_id = Some(id.clone());
            self.last_click_time = Some(now);

            if is_double_click {
                self.start_editing_selected();
                return CanvasAction::StatusMessage(super::editing::EDIT_CARD_STATUS.to_string());
            }

            if was_already_selected && clicked_header {
                self.start_renaming_selected();
                return CanvasAction::StatusMessage(
                    "Type new card name, press <Enter> to save, <Esc> to cancel".to_string(),
                );
            }
            self.drag_state = DragState::Card {
                card_id: id,
                offset_x: grab_offset.0,
                offset_y: grab_offset.1,
            };
            return CanvasAction::None;
        }

        // Click on blank canvas deselects card and cancels rename & edit
        self.cancel_rename();
        self.cancel_rename_flow();
        self.cancel_edit();
        self.selected_card_id = None;
        CanvasAction::None
    }

    pub fn handle_mouse_drag(&mut self, col: u16, row: u16, area: Rect) {
        self.viewport_width.set(area.width);
        self.viewport_height.set(area.height);

        let rel_x = col.saturating_sub(area.x);
        let rel_y = row.saturating_sub(area.y);
        let m = self.scroll_metrics_for(area.width, area.height);
        let eff_sx = self.scroll_x.min(m.max_scroll_x);
        let eff_sy = self.scroll_y.min(m.max_scroll_y);
        let wx = rel_x + eff_sx;
        let wy = rel_y + eff_sy;

        match self.drag_state {
            DragState::VScrollbar => {
                self.scroll_y = scroll_from_track_pos(
                    rel_y,
                    m.content_top + 1,
                    m.hbar_y.saturating_sub(2),
                    m.max_scroll_y,
                );
            }
            DragState::HScrollbar => {
                self.scroll_x =
                    scroll_from_track_pos(rel_x, 1, m.vbar_x.saturating_sub(2), m.max_scroll_x);
            }
            DragState::Card {
                ref card_id,
                offset_x,
                offset_y,
            } => {
                let id = card_id.clone();
                let zoom = self.zoom_level;
                if let Some(card) = self.cards.iter_mut().find(|c| c.id == id) {
                    let new_x = wx.saturating_sub(offset_x).max(1);
                    let new_y = wy.saturating_sub(offset_y).max(2);
                    let max_x = area
                        .width
                        .max(eff_sx + m.view_w)
                        .saturating_sub(card.width)
                        .max(1);
                    let max_y = area
                        .height
                        .max(eff_sy + m.view_bot + 3)
                        .saturating_sub(card.height + 3)
                        .max(2);
                    let clamped_x = new_x.min(max_x);
                    let clamped_y = new_y.min(max_y);
                    let dx = clamped_x as i32 - card.x as i32;
                    let dy = clamped_y as i32 - card.y as i32;
                    translate_card_recursive(card, dx, dy, zoom);
                } else if let Some(parent_id) = self.parent_loop_id_of(&id) {
                    if let Some(parent_loop) = self.get_card_mut(&parent_id) {
                        if let Some(inner) = parent_loop.inner_cards.iter_mut().find(|c| c.id == id)
                        {
                            let new_x = wx.saturating_sub(offset_x).max(1);
                            let new_y = wy.saturating_sub(offset_y).max(2);
                            let dx = new_x as i32 - inner.x as i32;
                            let dy = new_y as i32 - inner.y as i32;
                            translate_card_recursive(inner, dx, dy, zoom);
                        }
                        clamp_inner_card_to_loop(parent_loop, &id, zoom);
                    }
                }
            }
            DragState::Connecting { ref mut current, .. } => {
                *current = (wx, wy);
            }
            DragState::None => {}
        }
    }

    pub fn handle_mouse_up(&mut self, col: u16, row: u16, area: Rect) -> CanvasAction {
        let rel_x = col.saturating_sub(area.x);
        let rel_y = row.saturating_sub(area.y);
        let m = self.scroll_metrics_for(area.width, area.height);
        let wx = rel_x + self.scroll_x.min(m.max_scroll_x);
        let wy = rel_y + self.scroll_y.min(m.max_scroll_y);

        match self.drag_state.clone() {
            DragState::Connecting { from_id, .. } => {
                self.drag_state = DragState::None;
                if let Some((target_id, target_title)) =
                    find_drop_target_card(&self.cards, &from_id, wx, wy)
                {
                    return self.prompt_link_session_or_error(&from_id, &target_id, &target_title);
                }
            }
            DragState::Card { .. } | DragState::VScrollbar | DragState::HScrollbar => {
                self.drag_state = DragState::None;
            }
            DragState::None => {}
        }

        CanvasAction::None
    }
}
