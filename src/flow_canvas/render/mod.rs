pub mod card_body;
pub mod card_frame;
pub mod chrome;
pub mod edges;
pub mod link_popup;
pub mod loop_overlay;
pub mod status_panel;

use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use unicode_width::UnicodeWidthChar;

use crate::config::AccessibilityConfig;
use crate::ui::{grid_to_lines, stamp_grid, GridCell, UiTheme};

use super::edge::FlowEdge;
use super::engine::{AgentFlowCanvas, DragState};
use card_frame::render_material_card;
use chrome::{render_scrollbars, render_toolbar};
use edges::{render_edge_label, render_edge_wire};
use link_popup::render_link_popup;
use loop_overlay::render_in_box_flow_balls;
use status_panel::render_bottom_panel;

#[derive(Clone, Copy)]
pub(super) struct CanvasRenderTheme<'a> {
    pub(super) a11y: &'a AccessibilityConfig,
    pub(super) ui: UiTheme,
    pub(super) hc: bool,
    pub(super) sr: bool,
    pub(super) rm: bool,
    pub(super) roles: bool,
}

impl<'a> CanvasRenderTheme<'a> {
    fn from_config(a11y: &'a AccessibilityConfig) -> Self {
        Self {
            a11y,
            ui: UiTheme::from_config(a11y),
            hc: a11y.high_contrast,
            sr: a11y.screen_reader_mode,
            rm: a11y.reduces_motion() || a11y.screen_reader_mode,
            roles: a11y.uses_roles(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct RenderViewport {
    scroll_x: i32,
    scroll_y: i32,
    clip_min_x: i32,
    clip_min_y: i32,
    clip_max_x: i32,
    clip_max_y: i32,
}

impl RenderViewport {
    pub(super) fn plot(&self, grid: &mut [Vec<GridCell>], wx: i32, wy: i32, ch: char, style: Style) {
        let sx = wx - self.scroll_x;
        let sy = wy - self.scroll_y;
        if sx >= self.clip_min_x
            && sx < self.clip_max_x
            && sy >= self.clip_min_y
            && sy < self.clip_max_y
        {
            grid[sy as usize][sx as usize] = GridCell { ch, style };
        }
    }

    pub(super) fn plot_flow_ball(&self, grid: &mut [Vec<GridCell>], wx: i32, wy: i32, style: Style) {
        let sx = wx - self.scroll_x;
        let sy = wy - self.scroll_y;
        if sx >= self.clip_min_x
            && sx < self.clip_max_x
            && sy >= self.clip_min_y
            && sy < self.clip_max_y
        {
            let ux = sx as usize;
            let uy = sy as usize;
            if ux > 0 && grid[uy][ux - 1].ch.width().unwrap_or(1) > 1 {
                grid[uy][ux - 1] = GridCell { ch: ' ', style };
            }
            grid[uy][ux] = GridCell { ch: '●', style };
        }
    }

    pub(super) fn stamp(
        &self,
        grid: &mut [Vec<GridCell>],
        wx: i32,
        wy: i32,
        text: &str,
        style: Style,
        world_max_x: i32,
    ) {
        let sy = wy - self.scroll_y;
        if sy < self.clip_min_y || sy >= self.clip_max_y {
            return;
        }
        let mut cur_wx = wx;
        for ch in text.chars() {
            let cw = ch.width().unwrap_or(1) as i32;
            if cur_wx + cw > world_max_x {
                break;
            }
            self.plot(grid, cur_wx, wy, ch, style);
            for offset in 1..cw {
                self.plot(grid, cur_wx + offset, wy, ' ', style);
            }
            cur_wx += cw;
        }
    }

    pub(super) fn intersect_world(
        &self,
        min_wx: i32,
        min_wy: i32,
        max_wx: i32,
        max_wy: i32,
    ) -> Self {
        Self {
            scroll_x: self.scroll_x,
            scroll_y: self.scroll_y,
            clip_min_x: self.clip_min_x.max(min_wx - self.scroll_x),
            clip_min_y: self.clip_min_y.max(min_wy - self.scroll_y),
            clip_max_x: self.clip_max_x.min(max_wx - self.scroll_x),
            clip_max_y: self.clip_max_y.min(max_wy - self.scroll_y),
        }
    }
}

pub fn render_canvas(canvas: &AgentFlowCanvas, area: Rect) -> Vec<Line<'static>> {
    render_canvas_with_a11y(canvas, area, &AccessibilityConfig::default())
}

pub fn render_canvas_with_a11y(
    canvas: &AgentFlowCanvas,
    area: Rect,
    a11y: &AccessibilityConfig,
) -> Vec<Line<'static>> {
    canvas.viewport_width.set(area.width);
    canvas.viewport_height.set(area.height);

    let width = area.width as usize;
    let height = area.height as usize;
    if width < 10 || height < 6 {
        return vec![Line::from("Canvas area too small")];
    }

    let theme = CanvasRenderTheme::from_config(a11y);
    let mut grid = vec![vec![GridCell::default(); width]; height];
    let m = canvas.scroll_metrics_for(area.width, area.height);
    let eff_sx = canvas.scroll_x.min(m.max_scroll_x) as i32;
    let eff_sy = canvas.scroll_y.min(m.max_scroll_y) as i32;
    let vp = RenderViewport {
        scroll_x: eff_sx,
        scroll_y: eff_sy,
        clip_min_x: 0,
        clip_min_y: m.content_top as i32,
        clip_max_x: m.view_w as i32,
        clip_max_y: m.view_bot as i32,
    };

    if !theme.hc && !theme.sr && !canvas.is_code_graph {
        for (y, row) in grid
            .iter_mut()
            .enumerate()
            .take((m.view_bot as usize).min(height))
            .skip(m.content_top as usize)
        {
            for (x, cell) in row.iter_mut().enumerate().take((m.view_w as usize).min(width)) {
                let wx = x as i32 + eff_sx;
                let wy = y as i32 + eff_sy;
                if wx % 6 == 0 && wy % 3 == 0 {
                    *cell = GridCell {
                        ch: '·',
                        style: Style::default().fg(Color::Rgb(38, 44, 58)),
                    };
                }
            }
        }
    }

    if canvas.cards.is_empty() {
        let msg = if theme.sr {
            "-- Blank Canvas: Press <n> or click [New Card (n)] to create custom cards --"
        } else {
            "── Blank Canvas • Press <n> or click [New Card (n)] to create custom cards ──"
        };
        let cx = (width.saturating_sub(msg.chars().count())) / 2;
        stamp_grid(
            &mut grid,
            cx,
            height / 2,
            msg,
            Style::default()
                .fg(if theme.hc { Color::Yellow } else { Color::Cyan })
                .add_modifier(Modifier::BOLD),
            width,
        );
    }

    let selected_id = canvas.selected_card_id.as_deref();
    // Draw dimmed/non-selected edges first, then selected card's connected edges on top.
    for edge in &canvas.edges {
        let touches_sel = selected_id == Some(edge.from_id.as_str())
            || selected_id == Some(edge.to_id.as_str());
        if !touches_sel {
            render_edge_wire(edge, &canvas.cards, canvas.anim_tick, &mut grid, vp, theme, canvas.is_code_graph, selected_id);
        }
    }
    for edge in &canvas.edges {
        let touches_sel = selected_id == Some(edge.from_id.as_str())
            || selected_id == Some(edge.to_id.as_str());
        if touches_sel {
            render_edge_wire(edge, &canvas.cards, canvas.anim_tick, &mut grid, vp, theme, canvas.is_code_graph, selected_id);
        }
    }
    if !canvas.is_code_graph {
        let mut occupied = std::collections::HashSet::new();
        for edge in &canvas.edges {
            render_edge_label(edge, &canvas.cards, &mut grid, vp, theme, &mut occupied);
        }
    }

    if let DragState::Connecting { from_id: _, start, current } = canvas.drag_state {
        let path = FlowEdge::compute_wire_path(start.0, start.1, current.0, current.1);
        let drag_style = Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD);
        for (px, py, ch) in path {
            let draw_ch = if theme.sr { ascii_edge_char(ch) } else { ch };
            vp.plot(&mut grid, px as i32, py as i32, draw_ch, drag_style);
        }
    }

    for card in &canvas.cards {
        render_material_card(card, canvas, &mut grid, vp, theme);
    }

    if !theme.rm {
        for card in &canvas.cards {
            render_in_box_flow_balls(card, &canvas.edges, canvas, &mut grid, vp);
        }
    }

    render_toolbar(canvas, &mut grid, width, theme);
    render_scrollbars(canvas, &mut grid, &m, width, height, theme);
    render_bottom_panel(canvas, &mut grid, width, height, theme);
    if canvas.is_linking() {
        render_link_popup(canvas, &mut grid, width, height, theme);
    }

    grid_to_lines(grid)
}

pub(super) fn ascii_edge_char(ch: char) -> char {
    match ch {
        '│' => '|',
        '─' => '-',
        '╭' | '╮' | '╰' | '╯' => '+',
        '►' => '>',
        other => other,
    }
}
