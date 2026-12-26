use ratatui::style::{Color, Modifier, Style};
use unicode_width::UnicodeWidthStr;

use crate::ui::{icons::GLYPH_TIMER, GridCell};

use super::super::card::{CardStatus, FlowCard};
use super::super::engine::AgentFlowCanvas;
use super::{CanvasRenderTheme, RenderViewport};

fn card_bg(canvas: &AgentFlowCanvas, card: &FlowCard, theme: CanvasRenderTheme) -> Color {
    if theme.hc {
        Color::Black
    } else if theme.sr {
        Color::Reset
    } else if canvas.selected_card_id.as_deref() == Some(&card.id) {
        Color::Rgb(30, 42, 64)
    } else {
        Color::Rgb(21, 26, 38)
    }
}

fn tail_truncate(text: &str, max_w: usize) -> String {
    let char_count = text.chars().count();
    if max_w < 4 || char_count <= max_w {
        return text.to_string();
    }
    let keep = max_w - 1;
    let skip = char_count - keep;
    format!("…{}", text.chars().skip(skip).collect::<String>())
}

fn draw_card_ports(
    grid: &mut [Vec<GridCell>],
    vp: RenderViewport,
    cx: i32,
    cw: i32,
    port_y: i32,
    bg: Color,
    show_ports: bool,
) {
    if !show_ports {
        return;
    }
    let in_style = Style::default().bg(bg).fg(Color::Rgb(80, 210, 145)).add_modifier(Modifier::BOLD);
    vp.plot(grid, cx, port_y, '●', in_style);
    let out_style = Style::default().bg(bg).fg(Color::Rgb(102, 217, 239)).add_modifier(Modifier::BOLD);
    vp.plot(grid, cx + cw - 1, port_y, '●', out_style);
}

#[allow(clippy::too_many_arguments)]
fn stamp_edit_or_prompt(
    card: &FlowCard,
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    vp: RenderViewport,
    cx: i32,
    cw: i32,
    gy: i32,
    bg: Color,
    theme: CanvasRenderTheme,
) {
    if canvas.editing_card_id.as_deref() == Some(&card.id) {
        let edit_str = format!("> [{}_]", canvas.edit_input);
        vp.stamp(
            grid,
            cx + 2,
            gy,
            &edit_str,
            Style::default().bg(bg).fg(Color::Yellow).add_modifier(Modifier::BOLD),
            cx + cw - 2,
        );
    } else {
        let row_text = if !card.prompt.is_empty() {
            &card.prompt
        } else {
            &card.policy
        };
        if !row_text.is_empty() {
            let inner_w = (cw - 4).max(0) as usize;
            let display = if canvas.is_code_graph {
                tail_truncate(row_text, inner_w)
            } else {
                row_text.to_string()
            };
            let fg = if theme.hc {
                Color::White
            } else if canvas.is_code_graph {
                Color::Rgb(186, 214, 247)
            } else {
                Color::LightCyan
            };
            vp.stamp(grid, cx + 2, gy, &display, Style::default().bg(bg).fg(fg), cx + cw - 2);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn stamp_progress_or_summary(
    card: &FlowCard,
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    vp: RenderViewport,
    cx: i32,
    cw: i32,
    gy: i32,
    min_bar_len: i32,
    show_collapsed_loop_hint: bool,
    bg: Color,
    theme: CanvasRenderTheme,
) {
    if let CardStatus::Running { progress } = card.status {
        let p_bar_len = (cw - 12).max(min_bar_len) as usize;
        let filled = (p_bar_len * progress as usize) / 100;
        let bar = format!(
            "[{}{}] {}%",
            "█".repeat(filled),
            "░".repeat(p_bar_len.saturating_sub(filled)),
            progress
        );
        vp.stamp(grid, cx + 2, gy, &bar, Style::default().bg(bg).fg(Color::Green), cx + cw - 2);
    } else if !card.summary.is_empty() {
        let fg = if canvas.is_code_graph && !theme.hc {
            Color::Rgb(138, 152, 178)
        } else {
            Color::Yellow
        };
        vp.stamp(grid, cx + 2, gy, &card.summary, Style::default().bg(bg).fg(fg), cx + cw - 2);
    } else if show_collapsed_loop_hint && card.is_loop_container() && card.is_collapsed {
        let collapsed_hint = format!("▸ {} inner", card.inner_cards.len());
        vp.stamp(
            grid,
            cx + 2,
            gy,
            &collapsed_hint,
            Style::default().bg(bg).fg(if theme.hc { Color::White } else { Color::DarkGray }),
            cx + cw - 2,
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_standard_card_body(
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
    let bg = card_bg(canvas, card, theme);
    let is_selected = canvas.selected_card_id.as_deref() == Some(&card.id);
    let show_ports = !canvas.is_code_graph || is_selected;
    if ch == 3 {
        let gy1 = cy + 1;
        draw_card_ports(grid, vp, cx, cw, gy1, bg, show_ports);
        let mid_text = if cw >= 8 { card.payload_kind.badge() } else { "" };
        if !mid_text.is_empty() {
            vp.stamp(grid, cx + 1, gy1, mid_text, Style::default().bg(bg).fg(Color::LightCyan), cx + cw - 1);
        }
        return;
    }

    let gy1 = cy + 1;
    let sub_style = Style::default().bg(bg).fg(if theme.hc {
        Color::White
    } else {
        Color::Rgb(126, 140, 168)
    });
    let loop_btn = card.loop_toggle_button_rect();
    let row1_limit = loop_btn.map_or(cx + cw - 2, |(bx, _, _, _)| (bx as i32 - 1).max(cx + 2));

    let sub_text = if canvas.is_code_graph {
        card.policy.clone()
    } else {
        let payload_badge = card.payload_kind.badge();
        let extra_sub = if matches!(card.subtitle.as_str(), "" | "[TASK]" | "[IF]" | "[LOOP]") {
            ""
        } else {
            card.subtitle.as_str()
        };
        match (payload_badge.is_empty(), extra_sub.is_empty()) {
            (true, true) => String::new(),
            (false, true) => payload_badge.to_string(),
            (true, false) => extra_sub.to_string(),
            (false, false) => format!("{} {}", payload_badge, extra_sub),
        }
    };
    if !sub_text.is_empty() {
        vp.stamp(grid, cx + 2, gy1, &sub_text, sub_style, row1_limit);
    }

    if let Some(ref sched) = card.schedule {
        let sched_text = format!("{} [{}]", GLYPH_TIMER, sched);
        let sched_style = Style::default().bg(bg).fg(Color::LightYellow).add_modifier(Modifier::BOLD);
        let sx = row1_limit - sched_text.width() as i32;
        if sx > cx + sub_text.width() as i32 + 2 {
            vp.stamp(grid, sx, gy1, &sched_text, sched_style, row1_limit);
        }
    }
    if let Some((bx, by, _, btn_label)) = loop_btn {
        vp.stamp(
            grid,
            bx as i32,
            by as i32,
            btn_label,
            Style::default()
                .bg(bg)
                .fg(if theme.hc { Color::Yellow } else { Color::Cyan })
                .add_modifier(Modifier::BOLD),
            cx + cw - 1,
        );
    }

    if ch == 4 {
        let gy2 = cy + 2;
        draw_card_ports(grid, vp, cx, cw, gy2, bg, show_ports);
        vp.stamp(grid, cx + 2, gy2, &card.summary, Style::default().bg(bg).fg(Color::Yellow), cx + cw - 2);
    } else if ch <= 6 {
        stamp_edit_or_prompt(card, canvas, grid, vp, cx, cw, cy + 2, bg, theme);
        stamp_progress_or_summary(card, canvas, grid, vp, cx, cw, cy + 3, 6, true, bg, theme);
        draw_card_ports(grid, vp, cx, cw, cy + 4, bg, show_ports);
    } else {
        let div = theme.ui.separator_line((cw - 2).max(0) as usize);
        vp.stamp(grid, cx + 1, cy + 2, &div, Style::default().bg(bg).fg(Color::Rgb(46, 56, 76)), cx + cw - 1);
        stamp_edit_or_prompt(card, canvas, grid, vp, cx, cw, cy + 3, bg, theme);
        if !canvas.is_code_graph && !card.prompt.is_empty() && !card.policy.is_empty() && card.policy != card.prompt {
            vp.stamp(
                grid,
                cx + 2,
                cy + 4,
                &card.policy,
                Style::default().bg(bg).fg(if theme.hc { Color::White } else { theme.ui.fg_muted }),
                cx + cw - 2,
            );
        }
        stamp_progress_or_summary(card, canvas, grid, vp, cx, cw, cy + 5, 8, false, bg, theme);
        draw_card_ports(grid, vp, cx, cw, cy + 6, bg, show_ports);
    }
}
