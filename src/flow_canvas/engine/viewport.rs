use crate::ui::layout_toolbar_buttons;

use super::super::loop_container::{layout_graph_with_fit, scale_cards_in};
use super::types::{CanvasAction, CanvasScrollMetrics, ZoomLevel};
use super::AgentFlowCanvas;

impl AgentFlowCanvas {
    pub fn set_viewport(&self, width: u16, height: u16) {
        self.viewport_width.set(width);
        self.viewport_height.set(height);
    }

    pub fn set_zoom(&mut self, level: ZoomLevel) {
        self.zoom_level = level;
        let vp_w = self.viewport_width.get().max(60);
        let (sx, _) = level.scale();
        let avail_w = ((vp_w as f32 / sx).round() as u16).max(60).saturating_sub(6);
        scale_cards_in(&mut self.cards, level, avail_w);
        self.ensure_selected_visible();
    }

    pub fn zoom_in(&mut self) -> CanvasAction {
        let prev = self.zoom_level;
        let next = prev.zoom_in();
        if next != prev {
            self.set_zoom(next);
            CanvasAction::StatusMessage(format!("Canvas Zoomed In: {}", next.label()))
        } else {
            CanvasAction::StatusMessage(format!(
                "Canvas at maximum zoom ({}%)",
                ZoomLevel::MAX_PERCENT
            ))
        }
    }

    pub fn zoom_out(&mut self) -> CanvasAction {
        let prev = self.zoom_level;
        let next = prev.zoom_out();
        if next != prev {
            self.set_zoom(next);
            CanvasAction::StatusMessage(format!("Canvas Zoomed Out: {}", next.label()))
        } else {
            CanvasAction::StatusMessage(format!(
                "Canvas at minimum zoom ({}%)",
                ZoomLevel::MIN_PERCENT
            ))
        }
    }

    pub fn reset_zoom(&mut self) -> CanvasAction {
        self.set_zoom(ZoomLevel::Normal);
        CanvasAction::StatusMessage("Canvas Zoom Reset to 100%".to_string())
    }

    pub fn rearrange_cards(&mut self) -> CanvasAction {
        if self.cards.is_empty() {
            return CanvasAction::StatusMessage("Canvas is blank. No cards to rearrange.".to_string());
        }

        let (sx, sy) = self.zoom_level.scale();
        let vp_w = self.viewport_width.get().max(60);
        let base_vp_w = ((vp_w as f32 / sx).round() as u16).max(60);
        let effective_width = base_vp_w.saturating_sub(6);
        let start_x = ((4.0 * sx).round() as u16).max(1);
        let start_y = ((4.0 * sy).round() as u16).max(2);
        let vp_h = self.viewport_height.get();
        let available_height = (vp_h > 0).then(|| vp_h.saturating_sub(start_y + 3).max(6));

        layout_graph_with_fit(
            &mut self.cards,
            &self.edges,
            start_x,
            start_y,
            effective_width,
            available_height,
            self.zoom_level,
            false,
        );
        self.ensure_selected_visible();

        if self.edges.is_empty() {
            CanvasAction::StatusMessage("Rearranged cards cleanly in grid".to_string())
        } else {
            CanvasAction::StatusMessage("Rearranged cards cleanly in topological order".to_string())
        }
    }

    /// Computes word-wrapped toolbar button coordinates `(x, y, label, action_idx)` and separator row.
    pub fn toolbar_button_layout(
        &self,
        max_w: u16,
        max_h: u16,
    ) -> (Vec<(u16, u16, String, usize)>, u16) {
        let max_toolbar_rows = (max_h as usize).saturating_sub(4).max(1);
        let zoom_btn = format!("[{} (0)]", self.zoom_level.label());
        if self.is_code_graph {
            let actions = [
                "[Open File (Enter)]".to_string(),
                "[Zoom- (-)]".to_string(),
                zoom_btn,
                "[Zoom+ (+)]".to_string(),
                "[Layout (a)]".to_string(),
            ];
            return layout_toolbar_buttons("Graph  ", actions, max_w, max_toolbar_rows);
        }
        let run_btn = if self.is_running {
            "[Running Flow...]"
        } else {
            "[Run Flow (r)]"
        };
        let delete_flow_btn = if self.cards.is_empty() {
            "[Delete Flow]".to_string()
        } else {
            "[Delete Flow (disabled)]".to_string()
        };
        let actions = [
            run_btn.to_string(),
            "[New Card (n)]".to_string(),
            "[If (i)]".to_string(),
            "[Loop (f)]".to_string(),
            "[Zoom+ (+)]".to_string(),
            "[Zoom- (-)]".to_string(),
            zoom_btn,
            "[Rearrange (a)]".to_string(),
            delete_flow_btn,
        ];
        layout_toolbar_buttons("Flow Bar: ", actions, max_w, max_toolbar_rows)
    }

    /// Returns world bounding extent `(max_x, max_y)` including small visual padding around all cards.
    pub fn world_content_bounds(&self) -> (u16, u16) {
        let mut max_x = 0u16;
        let mut max_y = 0u16;
        for card in self.visible_cards_flat() {
            max_x = max_x.max(card.x + card.width + 2);
            max_y = max_y.max(card.y + card.height + 1);
        }
        (max_x, max_y)
    }

    /// Computes viewport drawable bounds, content bounds, and maximum horizontal/vertical scroll offsets.
    pub fn scroll_metrics_for(&self, width: u16, height: u16) -> CanvasScrollMetrics {
        let (_, sep_y) = self.toolbar_button_layout(width, height);
        let content_top = sep_y.max(2);
        let bottom_top = height.saturating_sub(3);
        let hbar_y = bottom_top.saturating_sub(1).max(content_top + 1);
        let vbar_x = width.saturating_sub(1);
        let view_w = vbar_x;
        let view_bot = hbar_y;
        let view_h = view_bot.saturating_sub(content_top).max(1);
        let (content_max_x, content_max_y) = self.world_content_bounds();
        CanvasScrollMetrics {
            content_top,
            hbar_y,
            vbar_x,
            view_w,
            view_bot,
            view_h,
            content_max_x,
            content_max_y,
            max_scroll_x: content_max_x.saturating_sub(view_w),
            max_scroll_y: content_max_y.saturating_sub(view_bot),
        }
    }

    /// Adjusts `scroll_x` / `scroll_y` so the currently selected card is visible inside the viewport.
    pub fn ensure_selected_visible(&mut self) {
        let w = self.viewport_width.get().max(12);
        let h = self.viewport_height.get().max(8);
        let m = self.scroll_metrics_for(w, h);

        let Some(card) = self.selected_card().cloned() else {
            self.scroll_x = self.scroll_x.min(m.max_scroll_x);
            self.scroll_y = self.scroll_y.min(m.max_scroll_y);
            return;
        };

        let left_margin = card.x.saturating_sub(2);
        let right_edge = card.x + card.width + 2;
        if card.width + 4 > m.view_w {
            self.scroll_x = card.x.saturating_sub(1);
        } else if left_margin < self.scroll_x {
            self.scroll_x = if card.x <= 4 { 0 } else { left_margin };
        } else if right_edge > self.scroll_x + m.view_w {
            self.scroll_x = right_edge.saturating_sub(m.view_w);
        }

        let top_need = card.y.saturating_sub(1);
        let bot_edge = card.y + card.height + 1;
        if card.height + 2 > m.view_h {
            self.scroll_y = card.y.saturating_sub(m.content_top);
        } else if card.y < self.scroll_y + m.content_top {
            let target = top_need.saturating_sub(m.content_top);
            self.scroll_y = if card.y <= m.content_top + 2 { 0 } else { target };
        } else if bot_edge > self.scroll_y + m.view_bot {
            self.scroll_y = bot_edge.saturating_sub(m.view_bot);
        }

        self.scroll_x = self.scroll_x.min(m.max_scroll_x);
        self.scroll_y = self.scroll_y.min(m.max_scroll_y);
    }
}

pub(super) fn scroll_from_track_pos(pos: u16, start: u16, end: u16, max_scroll: u16) -> u16 {
    if max_scroll == 0 || end <= start {
        return 0;
    }
    if pos <= start {
        return 0;
    }
    if pos >= end {
        return max_scroll;
    }
    let span = (end - start) as f64;
    let rel = (pos - start) as f64;
    ((rel / span) * max_scroll as f64).round() as u16
}

/// Computes `(thumb_start, thumb_len)` along a scrollbar track of length `track_len`.
pub fn scrollbar_thumb(
    track_len: u16,
    view_size: u16,
    content_size: u16,
    scroll: u16,
    max_scroll: u16,
) -> (u16, u16) {
    if track_len == 0 {
        return (0, 0);
    }
    if max_scroll == 0 || content_size <= view_size {
        return (0, track_len);
    }
    let min_thumb = 2u32.min(track_len as u32);
    let thumb_len = ((track_len as u32 * view_size.max(1) as u32) / content_size.max(1) as u32)
        .clamp(min_thumb, track_len as u32) as u16;
    let usable = track_len.saturating_sub(thumb_len);
    let thumb_start = if scroll >= max_scroll {
        usable
    } else {
        ((scroll as u32 * usable as u32) / max_scroll as u32) as u16
    };
    (thumb_start, thumb_len)
}
