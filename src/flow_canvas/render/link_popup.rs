use ratatui::style::{Color, Modifier, Style};

use crate::ui::{stamp_grid, GridCell};

use super::super::engine::{link_popup_geometry, link_popup_scroll_offset, AgentFlowCanvas};
use super::CanvasRenderTheme;

fn popup_row_style(is_sel: bool, theme: CanvasRenderTheme, bg: Style) -> Style {
    if !is_sel {
        bg
    } else {
        theme.ui.selected_list_row_style()
    }
}

pub(super) fn render_link_popup(
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    max_w: usize,
    max_h: usize,
    theme: CanvasRenderTheme,
) {
    let Some(ref from_id) = canvas.linking_from_card_id else {
        return;
    };
    let selecting_session = canvas.is_selecting_link_session();
    let item_count = if selecting_session {
        2
    } else {
        canvas.link_candidates.len()
    };
    let (px, py, pw, ph, list_start_y) = link_popup_geometry(max_w, max_h, item_count);
    if pw < 10 || ph < 7 || py + ph > max_h || px + pw > max_w {
        return;
    }

    let popup_bg = theme.ui.bg_elevated;
    let popup_fg = theme.ui.fg_primary;
    let hint_fg = theme.ui.fg_muted;
    let bg = theme.ui.modal_surface_style();
    let border_style = Style::default()
        .bg(popup_bg)
        .fg(if theme.hc { Color::Yellow } else { Color::Cyan })
        .add_modifier(Modifier::BOLD);

    for row in grid.iter_mut().skip(py).take(ph) {
        for cell in row.iter_mut().skip(px).take(pw) {
            *cell = GridCell { ch: ' ', style: bg };
        }
    }

    let (tl, tr, bl, br, hch, vch) = if theme.sr {
        ('+', '+', '+', '+', '-', '|')
    } else {
        ('╭', '╮', '╰', '╯', '─', '│')
    };
    grid[py][px] = GridCell { ch: tl, style: border_style };
    grid[py][px + pw - 1] = GridCell { ch: tr, style: border_style };
    grid[py + ph - 1][px] = GridCell { ch: bl, style: border_style };
    grid[py + ph - 1][px + pw - 1] = GridCell { ch: br, style: border_style };
    for gx in (px + 1)..(px + pw - 1) {
        grid[py][gx] = GridCell { ch: hch, style: border_style };
        grid[py + ph - 1][gx] = GridCell { ch: hch, style: border_style };
    }
    for row in grid.iter_mut().skip(py + 1).take(ph.saturating_sub(2)) {
        row[px] = GridCell { ch: vch, style: border_style };
        row[px + pw - 1] = GridCell { ch: vch, style: border_style };
    }

    let link_title = match (selecting_session, theme.roles) {
        (true, true) => " [DIALOG] Link Session ",
        (true, false) => " Link Session ",
        (false, true) => " [DIALOG] Link Card Target ",
        (false, false) => " Link Card Target ",
    };
    stamp_grid(grid, px + 2, py, link_title, border_style, px + pw - 2);

    let from_title = canvas
        .get_card(from_id)
        .map(|c| c.title.as_str())
        .unwrap_or(from_id.as_str());

    if selecting_session {
        let to_id = canvas.linking_target_card_id.as_deref().unwrap_or("");
        let to_title = canvas
            .get_card(to_id)
            .map(|c| c.title.as_str())
            .unwrap_or(to_id);
        let hdr = format!("From [{}] ──► [{}]", from_title, to_title);
        stamp_grid(
            grid,
            px + 2,
            py + 1,
            &hdr,
            Style::default().bg(popup_bg).fg(popup_fg).add_modifier(Modifier::BOLD),
            px + pw - 1,
        );

        let selected_label = if canvas.link_session_index == 0 {
            "Continue Session"
        } else {
            "New Session"
        };
        stamp_grid(
            grid,
            px + 2,
            py + 2,
            &format!("> [{}]", selected_label),
            Style::default().bg(popup_bg).fg(Color::Yellow).add_modifier(Modifier::BOLD),
            px + pw - 1,
        );

        stamp_grid(
            grid,
            px + 2,
            py + 3,
            "Continue Session or New Session? (1/c or 2/n):",
            Style::default().bg(popup_bg).fg(if theme.hc { Color::Yellow } else { Color::Cyan }),
            px + pw - 1,
        );

        let session_options = [
            "[1] Continue Session (share context)",
            "[2] New Session (fresh context)",
        ];
        for (idx, opt_label) in session_options.iter().enumerate() {
            let gy = list_start_y + idx;
            if gy >= py + ph - 2 {
                break;
            }
            let is_sel = idx == canvas.link_session_index;
            let row_style = popup_row_style(is_sel, theme, bg);
            for cell in grid[gy].iter_mut().skip(px + 1).take(pw.saturating_sub(2)) {
                *cell = GridCell { ch: ' ', style: row_style };
            }
            let marker = if is_sel { "▶ " } else { "  " };
            stamp_grid(grid, px + 2, gy, &format!("{}{}", marker, opt_label), row_style, px + pw - 1);
        }

        stamp_grid(
            grid,
            px + 2,
            py + ph - 2,
            "[Enter: Link | ↑/↓/1/2: Select | Esc: Cancel]",
            Style::default().bg(popup_bg).fg(hint_fg),
            px + pw - 1,
        );
        return;
    }

    let prompt_hdr = format!("From [{}] • Enter card #:", from_title);
    stamp_grid(
        grid,
        px + 2,
        py + 1,
        &prompt_hdr,
        Style::default().bg(popup_bg).fg(popup_fg).add_modifier(Modifier::BOLD),
        px + pw - 1,
    );
    stamp_grid(
        grid,
        px + 2,
        py + 2,
        &format!("> [{}_]", canvas.link_input),
        Style::default().bg(popup_bg).fg(Color::Yellow).add_modifier(Modifier::BOLD),
        px + pw - 1,
    );
    stamp_grid(
        grid,
        px + 2,
        py + 3,
        "Valid target cards (won't form a cycle):",
        Style::default().bg(popup_bg).fg(if theme.hc { Color::Yellow } else { Color::Cyan }),
        px + pw - 1,
    );

    let max_visible = ph.saturating_sub(6);
    let scroll = link_popup_scroll_offset(canvas.link_selected_index, max_visible);
    for row_offset in 0..max_visible {
        let idx = scroll + row_offset;
        if let Some(cand) = canvas.link_candidates.get(idx) {
            let gy = list_start_y + row_offset;
            let is_sel = idx == canvas.link_selected_index;
            let row_style = popup_row_style(is_sel, theme, bg);
            for cell in grid[gy].iter_mut().skip(px + 1).take(pw.saturating_sub(2)) {
                *cell = GridCell { ch: ' ', style: row_style };
            }
            let marker = if is_sel { "▶ " } else { "  " };
            let kind_badge = canvas
                .get_card(&cand.card_id)
                .map(|c| c.card_kind.badge())
                .unwrap_or("");
            let line = if kind_badge.is_empty() {
                format!("{}[{}] {}", marker, cand.number, cand.title)
            } else {
                format!("{}[{}] {} {}", marker, cand.number, cand.title, kind_badge)
            };
            stamp_grid(grid, px + 2, gy, &line, row_style, px + pw - 1);
        }
    }

    stamp_grid(
        grid,
        px + 2,
        py + ph - 2,
        "[Enter: Link | ↑/↓: Select | Esc: Cancel]",
        Style::default().bg(popup_bg).fg(hint_fg),
        px + pw - 1,
    );
}
