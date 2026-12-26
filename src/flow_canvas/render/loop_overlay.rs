use ratatui::style::{Color, Modifier, Style};
use unicode_width::UnicodeWidthStr;

use crate::ui::{icons::GLYPH_TIMER, GridCell};

use super::super::card::{CardStatus, FlowCard};
use super::super::edge::FlowEdge;
use super::super::engine::AgentFlowCanvas;
use super::card_frame::render_material_card;
use super::edges::{render_edge_label, render_edge_wire};
use super::{CanvasRenderTheme, RenderViewport};

#[allow(clippy::too_many_arguments)]
pub(super) fn render_loop_container_body(
    card: &FlowCard,
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    cx: i32,
    cy: i32,
    cw: i32,
    ch: i32,
    vp: RenderViewport,
    theme: CanvasRenderTheme,
) {
    let gy1 = cy + 1;
    let loop_btn = card.loop_toggle_button_rect();
    let row1_limit = loop_btn.map_or(cx + cw - 2, |(bx, _, _, _)| (bx as i32 - 1).max(cx + 2));

    if canvas.editing_card_id.as_deref() == Some(&card.id) {
        let edit_str = format!("> [{}_]", canvas.edit_input);
        vp.stamp(
            grid,
            cx + 2,
            gy1,
            &edit_str,
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            row1_limit,
        );
    } else {
        let cfg_text = if !card.prompt.is_empty() {
            card.prompt.as_str()
        } else {
            card.policy.as_str()
        };
        let mut text_end_x = cx + 2;
        if !cfg_text.is_empty() {
            let row1_text = format!("{} {}", card.payload_kind.badge(), cfg_text);
            text_end_x = cx + 2 + row1_text.width() as i32;
            vp.stamp(
                grid,
                cx + 2,
                gy1,
                &row1_text,
                Style::default().fg(if theme.hc { Color::White } else { Color::LightCyan }),
                row1_limit,
            );
        }
        if let CardStatus::Running { progress } = card.status {
            let p_text = format!("{}%", progress);
            let px = row1_limit - p_text.width() as i32;
            if px > text_end_x.min(row1_limit) {
                vp.stamp(
                    grid,
                    px,
                    gy1,
                    &p_text,
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
                    row1_limit,
                );
            }
        } else if let Some(ref sched) = card.schedule {
            let sched_text = format!("{} [{}]", GLYPH_TIMER, sched);
            let sx = row1_limit - sched_text.width() as i32;
            if sx > text_end_x.min(row1_limit) {
                vp.stamp(
                    grid,
                    sx,
                    gy1,
                    &sched_text,
                    Style::default().fg(Color::LightYellow).add_modifier(Modifier::BOLD),
                    row1_limit,
                );
            }
        }
    }

    if let Some((bx, by, _, btn_label)) = loop_btn {
        vp.stamp(
            grid,
            bx as i32,
            by as i32,
            btn_label,
            Style::default()
                .fg(if theme.hc { Color::Yellow } else { Color::Cyan })
                .add_modifier(Modifier::BOLD),
            cx + cw - 1,
        );
    }

    let inner_vp = vp.intersect_world(cx + 1, cy + 2, cx + cw - 1, cy + ch - 1);
    let selected_id = canvas.selected_card_id.as_deref();
    for edge in &card.inner_edges {
        render_edge_wire(edge, &card.inner_cards, canvas.anim_tick, grid, inner_vp, theme, canvas.is_code_graph, selected_id);
    }
    let mut occupied = std::collections::HashSet::new();
    for edge in &card.inner_edges {
        render_edge_label(edge, &card.inner_cards, grid, inner_vp, theme, &mut occupied);
    }
    for inner in &card.inner_cards {
        render_material_card(inner, canvas, grid, inner_vp, theme);
    }

    let port_y = card.output_port_pos().1 as i32;
    if port_y > cy && port_y < cy + ch - 1 {
        vp.plot(grid, cx, port_y, '●', Style::default().fg(Color::Green).add_modifier(Modifier::BOLD));
        vp.plot(
            grid,
            cx + cw - 1,
            port_y,
            '●',
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        );
    }
}

pub(super) fn render_in_box_flow_balls(
    card: &FlowCard,
    scope_edges: &[FlowEdge],
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    vp: RenderViewport,
) {
    if card.is_expanded_loop() {
        for inner in &card.inner_cards {
            render_in_box_flow_balls(inner, &card.inner_edges, canvas, grid, vp);
        }
    }

    let is_flowing = matches!(card.status, CardStatus::Running { .. })
        || scope_edges.iter().any(|e| e.active && e.to_id == card.id);
    if !is_flowing {
        return;
    }

    let (cx, cy, cw, ch) = (card.x as i32, card.y as i32, card.width as i32, card.height as i32);
    if cw < 6 || ch < 3 {
        return;
    }

    let top_y = cy;
    let bot_y = cy + ch - 1;
    let port_y = card.output_port_pos().1 as i32;
    let span = (cw + 2) as usize;
    let offset = (canvas.anim_tick % span) as i32;
    let ball_style = Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD);

    if offset == 0 {
        vp.plot(grid, cx, port_y, '●', ball_style);
        vp.plot_flow_ball(grid, cx, top_y, ball_style);
        vp.plot(grid, cx, bot_y, '●', ball_style);
    } else if offset < cw - 1 {
        let bx = cx + offset;
        vp.plot_flow_ball(grid, bx, top_y, ball_style);
        vp.plot(grid, bx, bot_y, '●', ball_style);
    } else {
        let ex = cx + cw - 1;
        vp.plot_flow_ball(grid, ex, top_y, ball_style);
        vp.plot(grid, ex, bot_y, '●', ball_style);
        vp.plot(grid, ex, port_y, '●', ball_style);
    }
}
