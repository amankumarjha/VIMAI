use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use super::flow::{
    ProcessIsland, animation_tick, flowing_progress_bar, styled_flowing_dotted_connector,
};
use super::markdown::format_markdown_styled;
use super::AddFeatureWorkflow;
use crate::plugins::aicoder::wrap_text_line;

pub fn render_styled_lines(
    wf: &AddFeatureWorkflow,
    max_w: usize,
    input: &str,
    is_editing: bool,
    target_name: Option<&str>,
    cursor: usize,
) -> Vec<Line<'static>> {
    let sep = "─".repeat(max_w.clamp(10, 50));
    let muted = Color::Rgb(148, 160, 180);
    let border_fg = Color::Rgb(92, 106, 132);
    let mut lines = Vec::new();
    let tick = animation_tick();

    lines.push(Line::from(vec![
        Span::styled(
            "Add Feature",
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ),
    ]));

    if let Some(name) = target_name {
        lines.push(Line::from(vec![
            Span::styled("Target: ", Style::default().fg(muted)),
            Span::styled(name.to_string(), Style::default().fg(Color::Green)),
        ]));
    }

    // Modern View switcher
    let (f_active, t_active) = match wf.view_mode {
        super::AddFeatureViewMode::Flow => (true, false),
        super::AddFeatureViewMode::Transcript => (false, true),
    };
    lines.push(Line::from(vec![
        Span::styled("View: ", Style::default().fg(muted)),
        Span::styled(
            if f_active { "Flow* " } else { "Flow " },
            if f_active {
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray)
            },
        ),
        Span::styled("| ", Style::default().fg(border_fg)),
        Span::styled(
            if t_active { "Chat*" } else { "Chat" },
            if t_active {
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray)
            },
        ),
        Span::styled("  [Canvas in Editor: Live]", Style::default().fg(Color::Green)),
    ]));

    // Modern Stage tabs (no symbols, no cheat sheets)
    let tab_labels = [
        (1, "1. Code"),
        (2, "2. Standards"),
        (3, "3. Tests"),
    ];
    if max_w >= 42 {
        let mut tab_spans = vec![Span::styled("Stages: ", Style::default().fg(muted))];
        for (idx, label) in tab_labels {
            let is_active = wf.active_tab == idx;
            let style = if is_active {
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray)
            };
            let suffix = if is_active { "*  " } else { "  " };
            tab_spans.push(Span::styled(format!("{}{}", label, suffix), style));
        }
        lines.push(Line::from(tab_spans));
    } else {
        let mut tab_spans = vec![Span::styled("Stages: ", Style::default().fg(muted))];
        for (idx, label) in tab_labels {
            let is_active = wf.active_tab == idx;
            let style = if is_active {
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray)
            };
            let short_label = match idx {
                1 => "1.Code",
                2 => "2.Std",
                3 => "3.Tests",
                _ => label,
            };
            let suffix = if is_active { "* " } else { " " };
            tab_spans.push(Span::styled(format!("{}{}", short_label, suffix), style));
        }
        lines.push(Line::from(tab_spans));
    }

    let percent = if wf.is_completed {
        100
    } else if let Some(stg) = wf.current_stage {
        (stg * 25) + 12
    } else {
        0
    };
    let (pbar, pstatus) = flowing_progress_bar(max_w, percent, tick);

    // ── Optional DAG Flow Canvas (when view_mode is Flow) ─────────────────────
    if wf.view_mode == super::AddFeatureViewMode::Flow {
        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(border_fg))));
        lines.push(Line::from(vec![
            Span::styled(
                "PIPELINE FLOW CANVAS",
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ),
        ]));
        lines.push(Line::from(vec![
            Span::styled("Progress: [", Style::default().fg(muted)),
            Span::styled(pbar, Style::default().fg(Color::Green)),
            Span::styled(format!("] {}", pstatus), Style::default().fg(Color::LightCyan)),
        ]));
        lines.push(Line::from(vec![
            Span::styled(
                "DAG Flow: [1: Impl] ──► [2: Tests] ══► [3: Verify] ══► [4: Mock Audit]",
                Style::default().fg(Color::Cyan),
            ),
        ]));

        let islands = ProcessIsland::all();
        for (i, island) in islands.iter().enumerate() {
            let is_selected = wf.selected_island == i;
            let is_done = wf.is_completed || wf.current_stage.is_some_and(|s| s > i);
            let is_active = wf.current_stage == Some(i);

            let (badge_text, badge_color) = if is_done {
                ("[✓ COMPLETE]", Color::Green)
            } else if is_active {
                ("[◉ RUNNING]", Color::Yellow)
            } else {
                ("[◷ PENDING]", muted)
            };

            let sel_color = if is_selected { Color::Cyan } else { Color::White };
            let sel_marker = if is_selected { "> " } else { "  " };

            lines.push(Line::from(vec![
                Span::styled(sel_marker, Style::default().fg(Color::Cyan)),
                Span::styled(format!("Stage [{}]: ", island.id_tag), Style::default().fg(muted)),
                Span::styled(island.title, Style::default().fg(sel_color).add_modifier(Modifier::BOLD)),
                Span::raw(" "),
                Span::styled(badge_text, Style::default().fg(badge_color)),
            ]));
            lines.push(Line::from(vec![
                Span::raw("    "),
                Span::styled(island.policy, Style::default().fg(Color::LightCyan)),
            ]));
            lines.push(Line::from(vec![
                Span::raw("    "),
                Span::styled(
                    format!("{} ──► {}", island.in_queue, island.out_queue),
                    Style::default().fg(Color::Yellow),
                ),
            ]));
            lines.push(Line::from(vec![
                Span::raw("    "),
                Span::styled(island.output_summary, Style::default().fg(muted)),
            ]));

            if i < 3 {
                let is_cross = i == 1 || i == 2;
                let styled_connector = styled_flowing_dotted_connector(max_w, tick + i, is_cross);
                for c_line in styled_connector {
                    lines.push(c_line);
                }
            }
        }

        // Inspector
        if let Some(selected) = islands.get(wf.selected_island) {
            lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(border_fg))));
            lines.push(Line::from(vec![
                Span::styled("Inspector: ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::styled(selected.id_tag, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            ]));
            lines.push(Line::from(vec![
                Span::styled("  Stage: ", Style::default().fg(muted)),
                Span::styled(selected.title, Style::default().fg(Color::White)),
            ]));
            lines.push(Line::from(vec![
                Span::raw("  "),
                Span::styled(selected.policy, Style::default().fg(Color::LightCyan)),
            ]));
        }
    }

    // ── Modern Chat Stream (ChatGPT / Gemini / OpenWebUI style) ──────────────
    let active_session = wf.sessions.iter().find(|s| s.session_number == wf.active_tab);

    if let Some(session) = active_session {
        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(border_fg))));
        let sess_header = format!("SESSION {} - {}", session.session_number, session.title);
        lines.push(Line::from(Span::styled(
            sess_header,
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )));

        for turn in &session.turns {
            // User query - modern prompt marker, no boxes, no "User:" or "You:"
            lines.push(Line::from(Span::raw("")));
            let user_text = if !turn.user_display_text.is_empty() {
                &turn.user_display_text
            } else {
                &turn.prompt
            };
            for p_line in wrap_text_line(user_text, max_w.saturating_sub(2)) {
                lines.push(Line::from(vec![
                    Span::styled("> ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                    Span::styled(p_line, Style::default().fg(Color::White)),
                ]));
            }

            // AI Response - clean markdown stream (no "Assistant:" or "Copilot:")
            lines.push(Line::from(Span::raw("")));
            for r_line in turn.response.lines() {
                let (formatted_text, style) = format_markdown_styled(r_line);
                for wrapped in wrap_text_line(&formatted_text, max_w) {
                    lines.push(Line::from(Span::styled(wrapped, style)));
                }
            }
        }
    } else if wf.sessions.is_empty() {
        lines.push(Line::from(Span::styled(sep.clone(), Style::default().fg(border_fg))));
        lines.push(Line::from(Span::styled(
            "Describe a feature below to run autonomous implementation, testing, and audits.",
            Style::default().fg(muted),
        )));
    }

    // ── Modern Input Field (at bottom, ChatGPT style) ─────────────────────────
    lines.push(Line::from(Span::styled(sep, Style::default().fg(border_fg))));
    crate::ui::push_wrapped_prompt_input_lines(
        &mut lines,
        input,
        is_editing,
        cursor,
        max_w,
        "Describe a feature to build...",
        muted,
    );

    lines
}
