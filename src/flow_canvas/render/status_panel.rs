use ratatui::style::{Color, Modifier, Style};

use crate::ui::{
    icons::{GLYPH_FOLDER, GLYPH_LINKED, GLYPH_LOOP, GLYPH_TIMER},
    stamp_grid, GridCell,
};

use super::super::card::CardStatus;
use super::super::engine::AgentFlowCanvas;
use super::CanvasRenderTheme;

pub(super) fn render_bottom_panel(
    canvas: &AgentFlowCanvas,
    grid: &mut [Vec<GridCell>],
    max_w: usize,
    max_h: usize,
    theme: CanvasRenderTheme,
) {
    if max_h < 4 {
        return;
    }
    let (sep_y, info_y, hint_y) = (max_h - 3, max_h - 2, max_h - 1);

    let sep = theme.ui.separator_line(max_w);
    let sep_fg = if theme.hc { Color::White } else { Color::Rgb(48, 56, 74) };
    stamp_grid(grid, 0, sep_y, &sep, Style::default().fg(sep_fg), max_w);

    if canvas.is_code_graph {
        if let Some(card) = canvas.selected_card() {
            let role = if card.subtitle.is_empty() { "MODULE" } else { &card.subtitle };
            let summary_line = format!("{}  ·  {}  ·  {}", card.prompt, role, card.policy);
            stamp_grid(
                grid,
                2,
                info_y,
                &summary_line,
                Style::default()
                    .fg(if theme.hc { Color::Yellow } else { Color::Rgb(186, 214, 247) })
                    .add_modifier(Modifier::BOLD),
                max_w - 2,
            );
            let fn_line = format!(
                "{}   |   Enter: Open File · Arrows: Navigate · a: Layout · +/-: Zoom",
                card.summary
            );
            stamp_grid(
                grid,
                2,
                hint_y,
                &fn_line,
                Style::default().fg(if theme.hc { Color::White } else { Color::Rgb(126, 140, 168) }),
                max_w - 2,
            );
        } else {
            let hints = "Enter: Open File · Arrows: Navigate · a: Layout · +/-: Zoom";
            stamp_grid(
                grid,
                2,
                info_y,
                hints,
                Style::default().fg(if theme.hc { Color::White } else { Color::Rgb(126, 140, 168) }),
                max_w - 2,
            );
        }
        return;
    }

    if canvas.is_renaming() {
        let msg = format!(
            "Renaming Card: [{}_] • Press <Enter> to save, <Esc> to cancel",
            canvas.rename_input
        );
        stamp_grid(grid, 2, info_y, &msg, Style::default().fg(Color::Green).add_modifier(Modifier::BOLD), max_w - 2);
    } else if canvas.is_renaming_flow() {
        let msg = format!(
            "Renaming Flow: [{}_] • Press <Enter> to save, <Esc> to cancel",
            canvas.flow_rename_input
        );
        stamp_grid(grid, 2, info_y, &msg, Style::default().fg(Color::Green).add_modifier(Modifier::BOLD), max_w - 2);
    } else if canvas.is_editing() {
        let msg = format!(
            "Editing Card Prompt & Files: [{}_] • <Enter>: Save • <Tab>: Choose / Add File • <Esc>: Cancel",
            canvas.edit_input
        );
        stamp_grid(grid, 2, info_y, &msg, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD), max_w - 2);
    } else if canvas.is_linking() {
        let link_msg = if canvas.is_selecting_link_session() {
            "Linking Session: [1/c] Continue Session • [2/n] New Session • <Enter>: Link • <↑/↓>: Select • <Esc>: Cancel".to_string()
        } else {
            let valid_nums: Vec<String> = canvas
                .link_candidates
                .iter()
                .map(|c| c.number.to_string())
                .collect();
            format!(
                "Linking Card: enter # [{}] (valid: {}) • <Enter>: Link • <↑/↓>: Select • <Esc>: Cancel",
                canvas.link_input,
                valid_nums.join(", "),
            )
        };
        stamp_grid(grid, 2, info_y, &link_msg, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD), max_w - 2);
    } else {
        let bottom_prefix = "Card Bar: ";
        stamp_grid(
            grid,
            2,
            info_y,
            bottom_prefix,
            Style::default()
                .fg(if theme.hc { Color::Yellow } else { Color::Rgb(102, 217, 239) })
                .add_modifier(Modifier::BOLD),
            max_w,
        );

        let is_card_running = canvas
            .selected_card()
            .is_some_and(|c| matches!(c.status, CardStatus::Running { .. }));
        let run_card_label = if is_card_running { "Running Card..." } else { "Run Card (Enter)" };
        let run_card_color = if is_card_running { Color::Yellow } else { Color::Green };

        let mut bottom_actions = vec![
            ("Edit (e)", Color::LightYellow),
            ("Rename Card (F2)", Color::Green),
            ("Delete Card (x)", Color::Red),
            ("Kind (k)", Color::Yellow),
            ("Link (l)", Color::Yellow),
            ("Unlink (u)", Color::LightRed),
            (run_card_label, run_card_color),
        ];
        if canvas.selected_loop_target_id().is_some() {
            bottom_actions.push(("+ Inner (m)", Color::Cyan));
        }

        let mut bx = 2 + bottom_prefix.len();
        for (label, color) in &bottom_actions {
            let btn = format!("[{}] ", label);
            if bx + btn.len() < max_w {
                stamp_grid(
                    grid,
                    bx,
                    info_y,
                    &btn,
                    Style::default().fg(*color).add_modifier(Modifier::BOLD),
                    max_w,
                );
                bx += btn.len();
            }
        }
    }

    if let Some(card) = canvas.selected_card() {
        let (badge, _color) = card.badge();
        let status_text = if badge.is_empty() && (theme.sr || theme.roles) {
            "[PENDING]"
        } else {
            badge
        };
        let prompt_desc = if !card.prompt.is_empty() {
            &card.prompt
        } else {
            &card.policy
        };
        let files_info = if !card.files.is_empty() {
            format!(" • {} Files: [{}]", GLYPH_FOLDER, card.files.join(", "))
        } else {
            String::new()
        };
        let cron_info = if let Some(ref sched) = card.schedule {
            format!(" • {} Cron: [{}]", GLYPH_TIMER, sched)
        } else {
            String::new()
        };
        let container_info = if card.is_loop_container() {
            let state = if card.is_collapsed { "collapsed" } else { "expanded" };
            format!(" • {} {} inner ({})", GLYPH_LOOP, card.inner_cards.len(), state)
        } else if let Some(parent_id) = canvas.parent_loop_id_of(&card.id) {
            let parent_title = canvas
                .get_card(&parent_id)
                .map(|c| c.title.as_str())
                .unwrap_or(parent_id.as_str());
            format!(" • Inside: [{}]", parent_title)
        } else {
            String::new()
        };
        let kind_suffix = if card.card_kind.badge().is_empty() {
            String::new()
        } else {
            format!(" {}", card.card_kind.badge())
        };
        let role_prefix = if theme.roles {
            let visible = canvas.visible_cards_flat();
            let pos = visible.iter().position(|c| c.id == card.id).unwrap_or(0);
            format!("[CARD {}/{} SELECTED] ", pos + 1, visible.len().max(1))
        } else {
            String::new()
        };
        let session_info = if let Some(session_label) = canvas.incoming_link_session_summary(&card.id) {
            format!(" • {} {}", GLYPH_LINKED, session_label)
        } else {
            String::new()
        };
        let payload_part = if card.payload_kind.badge().is_empty() {
            String::new()
        } else {
            format!(" • {}", card.payload_kind.badge())
        };
        let status_part = if status_text.is_empty() {
            String::new()
        } else {
            format!(" • {}", status_text)
        };
        let card_info = format!(
            "{}[{}] {}{}{}{}: {}{}{}{}{}",
            role_prefix,
            card.id,
            card.title,
            kind_suffix,
            payload_part,
            status_part,
            prompt_desc,
            files_info,
            cron_info,
            container_info,
            session_info,
        );
        stamp_grid(
            grid,
            2,
            hint_y,
            &card_info,
            Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            max_w - 2,
        );
    } else {
        let sched_info = if let Some(ref s) = canvas.pipeline_schedule {
            format!(" • {} Scheduled: {}", GLYPH_TIMER, s)
        } else {
            String::new()
        };
        let default_hints = format!(
            "Shortcuts: Arrow Keys: Select Card | Double-Click / <e>: Edit | Zoom: {} (0) | Cards: {} | Wires: {}{}",
            canvas.zoom_level.label(),
            canvas.cards.len(),
            canvas.edges.len(),
            sched_info,
        );
        stamp_grid(
            grid,
            2,
            hint_y,
            &default_hints,
            Style::default().fg(if theme.hc || theme.sr { Color::White } else { theme.ui.fg_muted }),
            max_w - 2,
        );
    }
}
