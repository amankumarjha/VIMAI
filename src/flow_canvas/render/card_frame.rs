use ratatui::style::{Color, Modifier, Style};
use unicode_width::UnicodeWidthStr;

use crate::ui::GridCell;

use super::super::card::{CardKind, CardStatus, FlowCard};
use super::super::engine::{AgentFlowCanvas, DragState};
use super::card_body::render_standard_card_body;
use super::loop_overlay::render_loop_container_body;
use super::{CanvasRenderTheme, RenderViewport};

fn code_graph_role_color(subtitle: &str) -> Color {
    match subtitle {
        "ENTRY" => Color::Rgb(80, 210, 145),
        "EXIT" => Color::Rgb(235, 110, 130),
        "ENTRY/EXIT" => Color::Rgb(245, 200, 95),
        _ => Color::Rgb(88, 108, 142),
    }
}

pub(super) fn render_material_card(
    card: &FlowCard,
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    vp: RenderViewport,
    theme: CanvasRenderTheme,
) {
    let is_selected = canvas.selected_card_id.as_deref() == Some(&card.id);
    let is_dragging =
        matches!(canvas.drag_state, DragState::Card { ref card_id, .. } if card_id == &card.id);

    let is_shared = canvas.is_card_shared_session(&card.id);
    let status_color = if canvas.is_code_graph && !theme.hc {
        if is_selected {
            Color::Rgb(102, 217, 239)
        } else {
            code_graph_role_color(&card.subtitle)
        }
    } else {
        resolve_card_status_color(card, is_selected, is_shared, theme)
    };
    let border_style = if is_dragging {
        Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)
    } else if is_selected {
        Style::default()
            .fg(if theme.hc { Color::Yellow } else { status_color })
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(status_color)
    };

    let (cx, cy, cw, ch) = (card.x as i32, card.y as i32, card.width as i32, card.height as i32);
    if cw < 6 || ch < 3 {
        return;
    }

    let bg_style = if theme.hc {
        Style::default().bg(Color::Black).fg(Color::White)
    } else if theme.sr {
        Style::default().bg(Color::Reset)
    } else if is_selected {
        Style::default().bg(Color::Rgb(30, 42, 64))
    } else {
        Style::default().bg(Color::Rgb(21, 26, 38))
    };
    for row in 0..ch {
        for col in 0..cw {
            vp.plot(grid, cx + col, cy + row, ' ', bg_style);
        }
    }

    render_card_header(card, canvas, grid, cx, cy, cw, is_selected, border_style, bg_style, vp, theme);

    let vert_char = if theme.sr {
        if is_selected { '#' } else { '|' }
    } else if is_selected {
        '┃'
    } else {
        '│'
    };
    let frame_style = border_style.bg(bg_style.bg.unwrap_or(Color::Reset));
    for row in 1..(ch - 1) {
        let wy = cy + row;
        vp.plot(grid, cx, wy, vert_char, frame_style);
        vp.plot(grid, cx + cw - 1, wy, vert_char, frame_style);
    }

    if card.is_expanded_loop() && ch >= 5 {
        render_loop_container_body(card, canvas, grid, cx, cy, cw, ch, vp, theme);
    } else {
        render_standard_card_body(card, canvas, grid, cx, cy, cw, ch, vp, theme);
    }

    let gy_bottom = cy + ch - 1;
    let (bot_l, bot_r, bot_dash) = if theme.sr {
        if is_selected { ('[', ']', '=') } else { ('+', '+', '-') }
    } else if is_selected {
        ('┗', '┛', '━')
    } else {
        ('╰', '╯', '─')
    };
    vp.plot(grid, cx, gy_bottom, bot_l, frame_style);
    for col in 1..(cw - 1) {
        vp.plot(grid, cx + col, gy_bottom, bot_dash, frame_style);
    }
    vp.plot(grid, cx + cw - 1, gy_bottom, bot_r, frame_style);
}

fn resolve_card_status_color(
    card: &FlowCard,
    is_selected: bool,
    is_shared: bool,
    theme: CanvasRenderTheme,
) -> Color {
    if theme.hc {
        if card.is_disabled || matches!(card.status, CardStatus::Disabled) {
            return Color::LightGreen;
        }
        return match card.status {
            CardStatus::Running { .. } => Color::Yellow,
            CardStatus::Complete | CardStatus::Disabled => Color::LightGreen,
            CardStatus::Failed => Color::LightRed,
            CardStatus::Pending | CardStatus::Queued => {
                if is_selected {
                    Color::Yellow
                } else if is_shared {
                    Color::LightCyan
                } else {
                    Color::White
                }
            }
        };
    }
    if !card.is_disabled && matches!(card.status, CardStatus::Pending | CardStatus::Queued) && is_shared {
        Color::Cyan
    } else {
        card.border_color()
    }
}

#[allow(clippy::too_many_arguments)]
fn render_card_header(
    card: &FlowCard,
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    cx: i32,
    cy: i32,
    cw: i32,
    is_selected: bool,
    border_style: Style,
    bg_style: Style,
    vp: RenderViewport,
    theme: CanvasRenderTheme,
) {
    let surface_bg = bg_style.bg.unwrap_or(Color::Reset);
    let border_style = border_style.bg(surface_bg);
    let (raw_badge_text, raw_badge_color) = if canvas.is_code_graph {
        if !card.subtitle.is_empty() {
            (card.subtitle.as_str(), code_graph_role_color(&card.subtitle))
        } else {
            ("", Color::Reset)
        }
    } else {
        card.badge()
    };
    let badge_text = if raw_badge_text.is_empty() && (theme.sr || theme.roles) && cw >= 24 && !canvas.is_code_graph {
        "[PENDING]"
    } else {
        raw_badge_text
    };
    let badge_style = Style::default()
        .bg(surface_bg)
        .fg(if theme.hc && raw_badge_color == Color::Blue { Color::White } else { raw_badge_color })
        .add_modifier(Modifier::BOLD);

    let (top_left, top_right) = if theme.sr {
        if is_selected {
            if cw >= 14 { ("[* ", " *]") } else { ("[*" , "*]") }
        } else if cw >= 14 {
            ("+- ", " -+")
        } else {
            ("+-", "-+")
        }
    } else if is_selected {
        if cw >= 14 { ("┏━ ", " ━┓") } else { ("┏━", "━┓") }
    } else if cw >= 14 {
        ("╭─ ", " ─╮")
    } else {
        ("╭─", "─╮")
    };

    let is_renaming = canvas.renaming_card_id.as_deref() == Some(&card.id);
    let kind_badge = if is_renaming || cw < 14 { "" } else { card.card_kind.badge() };
    let sel_prefix = if is_selected && !is_renaming && (theme.a11y.is_active() || theme.sr || theme.hc) {
        "* "
    } else {
        ""
    };
    let base_title = if is_renaming {
        format!("[{}_]", canvas.rename_input)
    } else if cw < 14 {
        format!("{}{}", sel_prefix, card.title)
            .chars()
            .take((cw - 4) as usize)
            .collect::<String>()
    } else {
        format!("{}{}", sel_prefix, card.title)
    };
    let suffix_text = if kind_badge.is_empty() {
        String::new()
    } else {
        format!(" {}", kind_badge)
    };
    let total_title_w = (base_title.width() + suffix_text.width()) as i32;

    vp.stamp(grid, cx, cy, top_left, border_style, cx + cw);
    let title_x = cx + top_left.width() as i32;
    let title_style = Style::default()
        .bg(surface_bg)
        .fg(if is_selected { Color::Yellow } else { Color::White })
        .add_modifier(Modifier::BOLD);
    if cw > 6 {
        vp.stamp(grid, title_x, cy, &base_title, title_style, cx + cw - 1);
        if !suffix_text.is_empty() {
            let suffix_style = match card.card_kind {
                CardKind::Condition => Style::default().bg(surface_bg).fg(Color::LightYellow).add_modifier(Modifier::BOLD),
                CardKind::Loop => Style::default().bg(surface_bg).fg(Color::LightGreen).add_modifier(Modifier::BOLD),
                CardKind::Task => title_style,
            };
            vp.stamp(grid, title_x + base_title.width() as i32, cy, &suffix_text, suffix_style, cx + cw - 1);
        }
    }

    let badge_x = (cx + cw) - (badge_text.width() + top_right.width()) as i32;
    let title_end_x = title_x + total_title_w;
    let hdr_dash = if theme.sr {
        if is_selected { "=" } else { "-" }
    } else if is_selected {
        "━"
    } else {
        "─"
    };
    let hdr_end = if theme.sr {
        if is_selected { "]" } else { "+" }
    } else if is_selected {
        "┓"
    } else {
        "╮"
    };
    if !badge_text.is_empty() && cw >= 22 && badge_x > title_end_x + 1 {
        let dash_start = title_end_x + 1;
        let dashes = hdr_dash.repeat((badge_x - dash_start).max(0) as usize);
        vp.stamp(grid, dash_start, cy, &dashes, border_style, cx + cw);
        vp.stamp(grid, badge_x, cy, badge_text, badge_style, cx + cw);
        vp.stamp(grid, cx + cw - top_right.width() as i32, cy, top_right, border_style, cx + cw);
    } else {
        let dash_start = title_end_x + 1;
        if (cx + cw) > dash_start + 1 {
            let dashes = hdr_dash.repeat(((cx + cw - 1) - dash_start).max(0) as usize);
            vp.stamp(grid, dash_start, cy, &dashes, border_style, cx + cw);
        }
        vp.stamp(grid, cx + cw - 1, cy, hdr_end, border_style, cx + cw);
    }
}
