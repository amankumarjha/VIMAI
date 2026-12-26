use ratatui::style::{Color, Modifier, Style};

use crate::ui::{stamp_grid, GridCell};

use super::super::engine::{scrollbar_thumb, AgentFlowCanvas, CanvasScrollMetrics};
use super::CanvasRenderTheme;

pub(super) fn render_toolbar(
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    max_w: usize,
    theme: CanvasRenderTheme,
) {
    if grid.is_empty() {
        return;
    }

    let delete_flow_color = if canvas.cards.is_empty() {
        theme.ui.fg_danger
    } else {
        theme.ui.fg_muted
    };
    let palette = if canvas.is_code_graph {
        vec![
            Color::Rgb(80, 210, 145),
            Color::Rgb(160, 174, 198),
            Color::White,
            Color::Rgb(160, 174, 198),
            Color::Rgb(102, 217, 239),
        ]
    } else {
        vec![
            Color::Green,
            Color::Cyan,
            Color::LightYellow,
            Color::LightGreen,
            Color::LightMagenta,
            Color::LightMagenta,
            Color::White,
            Color::Cyan,
            delete_flow_color,
        ]
    };

    let (buttons, sep_row) = canvas.toolbar_button_layout(max_w as u16, grid.len() as u16);
    let sep_y = sep_row as usize;
    let prefix = if canvas.is_code_graph {
        "Graph  "
    } else {
        "Flow Bar: "
    };

    stamp_grid(
        grid,
        2,
        0,
        prefix,
        Style::default()
            .fg(if theme.hc {
                Color::Yellow
            } else {
                Color::Rgb(102, 217, 239)
            })
            .add_modifier(Modifier::BOLD),
        max_w,
    );

    for (bx, by, text, idx) in buttons {
        let color = palette.get(idx).copied().unwrap_or(Color::White);
        stamp_grid(
            grid,
            bx as usize,
            by as usize,
            &text,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
            max_w,
        );
    }

    if canvas.is_code_graph && max_w >= 48 {
        let stats = format!(" {} ", canvas.flow_name);
        let stats_w = stats.chars().count();
        let sx = max_w.saturating_sub(stats_w + 1);
        if sx > 60 {
            stamp_grid(
                grid,
                sx,
                0,
                &stats,
                Style::default().fg(if theme.hc {
                    Color::White
                } else {
                    Color::Rgb(138, 152, 178)
                }),
                max_w,
            );
        }
    }

    if sep_y < grid.len() {
        let m = canvas.scroll_metrics_for(max_w as u16, grid.len() as u16);
        let eff_sx = canvas.scroll_x.min(m.max_scroll_x) as usize;
        let eff_sy = canvas.scroll_y.min(m.max_scroll_y) as usize;
        let sep_style = Style::default().fg(if theme.hc {
            Color::White
        } else {
            Color::Rgb(48, 56, 74)
        });
        let sep_ch = theme.ui.separator_char();
        for x in 0..max_w.min(grid[sep_y].len()) {
            let wx = (x + eff_sx) as u16;
            let wy = (sep_y + eff_sy) as u16;
            let in_card = canvas
                .cards
                .iter()
                .any(|c| wx >= c.x && wx < c.x + c.width && wy >= c.y && wy < c.y + c.height);
            if !in_card && (grid[sep_y][x].ch == ' ' || grid[sep_y][x].ch == '·') {
                grid[sep_y][x] = GridCell {
                    ch: sep_ch,
                    style: sep_style,
                };
            }
        }
    }
}

pub(super) fn render_scrollbars(
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    m: &CanvasScrollMetrics,
    max_w: usize,
    max_h: usize,
    theme: CanvasRenderTheme,
) {
    if max_w < 12 || max_h < 7 {
        return;
    }

    let vx = m.vbar_x as usize;
    let hy = m.hbar_y as usize;
    let top = m.content_top as usize;

    let dim_style = Style::default().fg(if theme.hc {
        Color::White
    } else {
        Color::Rgb(54, 64, 84)
    });
    let active_color = if theme.hc {
        Color::Yellow
    } else {
        Color::Rgb(102, 217, 239)
    };
    let active_style = Style::default().fg(active_color).add_modifier(Modifier::BOLD);
    let (up_ch, dn_ch, lf_ch, rt_ch, thumb_ch, track_ch, corner_ch) = if theme.sr {
        ('^', 'v', '<', '>', '#', '.', '+')
    } else {
        ('▲', '▼', '◄', '►', '█', '░', '┘')
    };

    if vx < max_w && hy > top + 1 && hy < max_h {
        let has_vscroll = m.max_scroll_y > 0;
        let arrow_style = if has_vscroll { active_style } else { dim_style };
        let thumb_style = if has_vscroll { active_style } else { dim_style };
        grid[top][vx] = GridCell { ch: up_ch, style: arrow_style };
        grid[hy - 1][vx] = GridCell { ch: dn_ch, style: arrow_style };

        let track_top = top + 1;
        let track_len = (hy - 1).saturating_sub(track_top);
        let (t_start, t_len) = scrollbar_thumb(
            track_len as u16,
            m.view_bot,
            m.content_max_y,
            canvas.scroll_y,
            m.max_scroll_y,
        );
        for row_off in 0..track_len {
            let in_thumb = row_off >= t_start as usize && row_off < (t_start + t_len) as usize;
            let (ch, style) = if in_thumb {
                (thumb_ch, thumb_style)
            } else {
                (track_ch, dim_style)
            };
            grid[track_top + row_off][vx] = GridCell { ch, style };
        }
    }

    if hy < max_h && vx >= 2 {
        let has_hscroll = m.max_scroll_x > 0;
        let arrow_style = if has_hscroll { active_style } else { dim_style };
        let thumb_style = if has_hscroll { active_style } else { dim_style };
        grid[hy][0] = GridCell { ch: lf_ch, style: arrow_style };
        grid[hy][vx - 1] = GridCell { ch: rt_ch, style: arrow_style };

        let track_left = 1usize;
        let track_len = (vx - 1).saturating_sub(track_left);
        let (t_start, t_len) = scrollbar_thumb(
            track_len as u16,
            m.view_w,
            m.content_max_x,
            canvas.scroll_x,
            m.max_scroll_x,
        );
        for col_off in 0..track_len {
            let in_thumb = col_off >= t_start as usize && col_off < (t_start + t_len) as usize;
            let (ch, style) = if in_thumb {
                (thumb_ch, thumb_style)
            } else {
                (track_ch, dim_style)
            };
            grid[hy][track_left + col_off] = GridCell { ch, style };
        }
    }

    if vx < max_w && hy < max_h {
        grid[hy][vx] = GridCell { ch: corner_ch, style: dim_style };
    }
}
