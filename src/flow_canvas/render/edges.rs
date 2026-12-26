use std::collections::HashSet;

use ratatui::style::{Color, Modifier, Style};

use crate::ui::GridCell;

use super::super::card::{ExecutionKind, FlowCard};
use super::super::edge::{FlowEdge, LinkSessionMode};
use super::{ascii_edge_char, CanvasRenderTheme, RenderViewport};

#[allow(clippy::too_many_arguments)]
pub(super) fn render_edge_wire(
    edge: &FlowEdge,
    nodes: &[FlowCard],
    anim_tick: usize,
    grid: &mut [Vec<GridCell>],
    vp: RenderViewport,
    theme: CanvasRenderTheme,
    is_code_graph: bool,
    selected_id: Option<&str>,
) {
    let Some(from_card) = nodes.iter().find(|c| c.id == edge.from_id) else {
        return;
    };
    let Some(to_card) = nodes.iter().find(|c| c.id == edge.to_id) else {
        return;
    };
    let (x1, y1) = from_card.output_port_pos();
    let (x2, y2) = to_card.input_port_pos();
    let path = FlowEdge::compute_wire_path(x1, y1, x2, y2);
    let is_out = selected_id == Some(edge.from_id.as_str());
    let is_in = selected_id == Some(edge.to_id.as_str());

    let wire_color = if is_code_graph && !theme.hc {
        if is_out {
            Color::Rgb(102, 217, 239)
        } else if is_in {
            Color::Rgb(80, 210, 145)
        } else {
            Color::Rgb(46, 56, 76)
        }
    } else if edge.active {
        Color::Yellow
    } else if edge.session_mode == LinkSessionMode::New {
        if theme.hc { Color::LightMagenta } else { Color::Magenta }
    } else if edge.kind == ExecutionKind::Parallel {
        if theme.hc { Color::LightCyan } else { Color::Cyan }
    } else if theme.hc {
        Color::White
    } else {
        Color::DarkGray
    };
    let mut wire_style = Style::default().fg(wire_color);
    if is_code_graph && (is_out || is_in) {
        wire_style = wire_style.add_modifier(Modifier::BOLD);
    }

    for (px, py, ch) in &path {
        let draw_ch = if theme.sr {
            ascii_edge_char(*ch)
        } else if !is_code_graph && edge.session_mode == LinkSessionMode::New && *ch == '─' {
            '┄'
        } else {
            *ch
        };
        vp.plot(grid, *px as i32, *py as i32, draw_ch, wire_style);
    }

    if edge.active && !path.is_empty() && !theme.rm {
        let pulse_idx = anim_tick % path.len();
        let (pulse_x, pulse_y, _) = path[pulse_idx];
        vp.plot(
            grid,
            pulse_x as i32,
            pulse_y as i32,
            '●',
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        );
    }
}

fn rect_overlaps_any_card(nodes: &[FlowCard], x: i32, y: i32, w: i32) -> bool {
    nodes.iter().any(|c| {
        let (cx, cy, cw, ch) = (c.x as i32, c.y as i32, c.width as i32, c.height as i32);
        y >= cy && y < cy + ch && x + w > cx && x < cx + cw
    })
}

fn span_overlaps_occupied(occupied: &HashSet<(i32, i32)>, x: i32, y: i32, w: i32) -> bool {
    ((x - 1)..=(x + w)).any(|px| occupied.contains(&(px, y)))
}

fn edge_label_position(
    x1: u16,
    y1: u16,
    x2: u16,
    y2: u16,
    label_w: i32,
    nodes: &[FlowCard],
    occupied: &HashSet<(i32, i32)>,
) -> Option<(i32, i32)> {
    if x2 >= x1 + 2 {
        let label_y = y2 as i32 - 1;
        if label_y < 0 {
            return None;
        }
        let gap_start = x1 as i32 + 1;
        let gap_w = x2 as i32 - gap_start;
        let centered_x = gap_start + (gap_w - label_w) / 2;
        if gap_w >= label_w
            && !rect_overlaps_any_card(nodes, centered_x, label_y, label_w)
            && !span_overlaps_occupied(occupied, centered_x, label_y, label_w)
        {
            return Some((centered_x, label_y));
        }
        if y1 != y2 {
            let left_of_target = x2 as i32 - label_w;
            if left_of_target >= 1
                && !rect_overlaps_any_card(nodes, left_of_target, label_y, label_w)
                && !span_overlaps_occupied(occupied, left_of_target, label_y, label_w)
            {
                return Some((left_of_target, label_y));
            }
        }
        return None;
    }

    let x_in = x2.saturating_sub(2).max(1) as i32;
    let x_out = (x1 + 2).max(x_in as u16 + 2) as i32;
    let seg_y = if y2 >= y1 + 4 {
        ((y1 + y2) / 2).clamp(y1 + 2, y2.saturating_sub(2)) as i32
    } else if y1 >= y2 + 4 {
        ((y1 + y2) / 2).clamp(y2 + 2, y1.saturating_sub(2)) as i32
    } else {
        y1.max(y2) as i32 + 3
    };
    let label_y = seg_y - 1;
    let start_x = (x_in + 1 + x_out) / 2 - label_w / 2;
    if label_y >= 0
        && start_x >= 0
        && !rect_overlaps_any_card(nodes, start_x, label_y, label_w)
        && !span_overlaps_occupied(occupied, start_x, label_y, label_w)
    {
        Some((start_x, label_y))
    } else {
        None
    }
}

pub(super) fn render_edge_label(
    edge: &FlowEdge,
    nodes: &[FlowCard],
    grid: &mut [Vec<GridCell>],
    vp: RenderViewport,
    theme: CanvasRenderTheme,
    occupied: &mut HashSet<(i32, i32)>,
) {
    let Some(from_card) = nodes.iter().find(|c| c.id == edge.from_id) else {
        return;
    };
    let Some(to_card) = nodes.iter().find(|c| c.id == edge.to_id) else {
        return;
    };
    let (x1, y1) = from_card.output_port_pos();
    let (x2, y2) = to_card.input_port_pos();
    let label = edge.session_mode.wire_label();
    let label_w = label.len() as i32;
    let Some((lx, ly)) = edge_label_position(x1, y1, x2, y2, label_w, nodes, occupied) else {
        return;
    };
    for px in lx..(lx + label_w) {
        occupied.insert((px, ly));
    }
    let color = if edge.active {
        Color::Yellow
    } else if edge.session_mode == LinkSessionMode::New {
        if theme.hc { Color::LightMagenta } else { Color::Magenta }
    } else if theme.hc {
        Color::LightCyan
    } else {
        Color::Cyan
    };
    let style = Style::default().fg(color).add_modifier(Modifier::BOLD);
    vp.stamp(grid, lx, ly, label, style, lx + label_w);
}
