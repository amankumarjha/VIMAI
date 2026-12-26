use super::flow::{ProcessIsland, animation_tick, flowing_dotted_connector, flowing_progress_bar};
use super::markdown::format_markdown_plain;
use super::AddFeatureWorkflow;
use crate::plugins::aicoder::wrap_text_line;

pub fn render_lines(
    wf: &AddFeatureWorkflow,
    max_w: usize,
    input: &str,
    is_editing: bool,
    target_name: Option<&str>,
    cursor: usize,
) -> Vec<String> {
    let sep = "─".repeat(max_w.clamp(10, 50));
    let mut lines = Vec::new();
    let tick = animation_tick();

    lines.push("Add Feature".to_string());
    if let Some(name) = target_name {
        lines.push(format!("Target: {}", name));
    }

    // Modern clean view & stage switcher (no symbols/cheat sheets)
    let view_str = match wf.view_mode {
        super::AddFeatureViewMode::Flow => "View: Flow* | Chat  [Canvas in Editor: Live]",
        super::AddFeatureViewMode::Transcript => "View: Flow | Chat*  [Canvas in Editor: Live]",
    };
    lines.push(view_str.to_string());

    let tab_labels = [
        (1, "1. Code"),
        (2, "2. Standards"),
        (3, "3. Tests"),
    ];
    let mut tab_str = "Stages: ".to_string();
    if max_w >= 42 {
        for (idx, label) in tab_labels {
            let marker = if wf.active_tab == idx { "*" } else { "" };
            tab_str.push_str(&format!("{}{}{}  ", label, marker, ""));
        }
    } else {
        for (idx, label) in tab_labels {
            let short_label = match idx {
                1 => "1.Code",
                2 => "2.Std",
                3 => "3.Tests",
                _ => label,
            };
            let marker = if wf.active_tab == idx { "*" } else { "" };
            tab_str.push_str(&format!("{}{}{} ", short_label, marker, ""));
        }
    }
    lines.push(tab_str.trim_end().to_string());

    let percent = if wf.is_completed {
        100
    } else if let Some(stg) = wf.current_stage {
        (stg * 25) + 12
    } else {
        0
    };
    let (pbar, pstatus) = flowing_progress_bar(max_w, percent, tick);

    // ── Optional DAG Flow Canvas (only when view_mode is Flow) ────────────────
    if wf.view_mode == super::AddFeatureViewMode::Flow {
        lines.push(sep.clone());
        lines.push("PIPELINE FLOW CANVAS".to_string());
        lines.push(format!("Progress: [{}] {}", pbar, pstatus));
        lines.push("DAG Flow: [1: Impl] ──► [2: Tests] ══► [3: Verify] ══► [4: Mock Audit]".to_string());

        let islands = ProcessIsland::all();
        for (i, island) in islands.iter().enumerate() {
            let is_selected = wf.selected_island == i;
            let is_done = wf.is_completed || wf.current_stage.is_some_and(|s| s > i);
            let is_active = wf.current_stage == Some(i);

            let status_badge = if is_done {
                "[✓ COMPLETE]"
            } else if is_active {
                "[◉ RUNNING]"
            } else {
                "[◷ PENDING]"
            };

            let sel_marker = if is_selected { "> " } else { "  " };
            lines.push(format!(
                "{}Stage: [{}] {} {}",
                sel_marker, island.id_tag, island.title, status_badge
            ));
            lines.push(format!("    {}", island.policy));
            lines.push(format!("    {} ──► {}", island.in_queue, island.out_queue));
            lines.push(format!("    {}", island.output_summary));

            if i < 3 {
                let is_cross = i == 1 || i == 2;
                let connector_lines = flowing_dotted_connector(max_w, tick + i, is_cross);
                for c in connector_lines {
                    lines.push(c);
                }
            }
        }

        if let Some(selected) = islands.get(wf.selected_island) {
            lines.push(sep.clone());
            lines.push(format!("INSPECTOR: {}", selected.id_tag));
            lines.push(format!("  Stage: {}", selected.title));
            lines.push(format!("  {}", selected.policy));
        }
    }

    // ── Modern Chat Stream (ChatGPT / Gemini / OpenWebUI style) ──────────────
    let active_session = wf.sessions.iter().find(|s| s.session_number == wf.active_tab);

    if let Some(session) = active_session {
        lines.push(sep.clone());
        lines.push(format!("SESSION {} - {}", session.session_number, session.title));

        for turn in &session.turns {
            // User query - clean, no boxes, no "User:" or "You:"
            lines.push(String::new());
            let user_text = if !turn.user_display_text.is_empty() {
                &turn.user_display_text
            } else {
                &turn.prompt
            };
            for p_line in wrap_text_line(user_text, max_w.saturating_sub(2)) {
                lines.push(format!("> {}", p_line));
            }

            // AI Response - clean markdown stream directly underneath (no "Assistant:" or "Copilot:")
            lines.push(String::new());
            for r_line in turn.response.lines() {
                let formatted_line = format_markdown_plain(r_line);
                for wrapped in wrap_text_line(&formatted_line, max_w) {
                    lines.push(wrapped);
                }
            }
        }
    } else if wf.sessions.is_empty() {
        lines.push(sep.clone());
        lines.push("Describe a feature below to run autonomous implementation, testing, and audits.".to_string());
    }

    // ── Modern Input Field (at bottom, ChatGPT style) ─────────────────────────
    lines.push(sep);
    if input.is_empty() && !is_editing {
        lines.push("Describe a feature to build...".to_string());
    } else {
        let prompt_width = max_w.saturating_sub(2).max(10);
        let visual_lines = crate::plugins::aicoder::compute_prompt_visual_lines(input, prompt_width);
        let (cursor_line, cursor_col) = crate::plugins::aicoder::find_cursor_visual_pos(&visual_lines, cursor);
        for (idx, v_line) in visual_lines.iter().enumerate() {
            let prefix = if idx == 0 { "> " } else { "  " };
            if is_editing && idx == cursor_line {
                let chars: Vec<char> = v_line.text.chars().collect();
                let before: String = chars.iter().take(cursor_col).collect();
                let after: String = chars.iter().skip(cursor_col).collect();
                lines.push(format!("{}{}_{}", prefix, before, after));
            } else {
                lines.push(format!("{}{}", prefix, v_line.text));
            }
        }
    }

    lines
}
