use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::flow_canvas::card::ExecutionKind;
use vimai::flow_canvas::edge::LinkSessionMode;
use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction};
use vimai::flow_canvas::render::render_canvas;

#[test]
fn test_link_always_asks_session_mode_across_single_target_loop_and_wire_drag() {
    use vimai::flow_canvas::card::CardPayloadKind;
    use vimai::flow_canvas::render::render_canvas_with_a11y;

    let mut canvas = AgentFlowCanvas::new_empty();
    let area = Rect::new(0, 0, 140, 42);
    canvas.set_viewport(area.width, area.height);

    // 1. Two cards (only 1 valid target): pressing 'l' or clicking [Link (l)] still asks New vs Continue Session
    let c1 = canvas.add_custom_card_with_details("First", ExecutionKind::Parallel);
    let c2 = canvas.add_custom_card_with_details("Second", ExecutionKind::Parallel);
    canvas.selected_card_id = Some(c1.clone());

    let act = canvas.handle_key(KeyCode::Char('l'), KeyModifiers::empty());
    assert!(canvas.is_selecting_link_session());
    assert!(matches!(act, CanvasAction::StatusMessage(ref m) if m.contains("New Session") && m.contains("Continue Session")));
    assert!(canvas.edges.is_empty());

    // Pressing Esc cancels without creating an edge
    let cancel_act = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_linking());
    assert!(matches!(cancel_act, CanvasAction::StatusMessage(ref m) if m.contains("cancelled")));
    assert!(canvas.edges.is_empty());

    // Clicking [Link (l)] on Card Bar opens session prompt; pressing 'n' + Enter links with New Session
    let link_btn = render_canvas(&canvas, area)
        .iter()
        .enumerate()
        .find_map(|(r, l)| l.to_string().find("[Link (l)]").map(|c| (c as u16 + 2, r as u16)))
        .unwrap();
    canvas.handle_mouse_down(link_btn.0, link_btn.1, area);
    assert!(canvas.is_selecting_link_session());
    assert_eq!(canvas.link_session_index, 0);
    canvas.handle_key(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(canvas.link_session_index, 1);
    canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_linking());
    assert_eq!(canvas.edges.len(), 1);
    assert_eq!(canvas.edges[0].session_mode, LinkSessionMode::New);

    // Render with New Session edge uses dashed horizontal wire '┄', writes "fresh" over arrow, and Card 2 inspector shows New Session
    canvas.selected_card_id = Some(c2.clone());
    let rendered_lines: Vec<String> = render_canvas(&canvas, area)
        .iter()
        .map(|l| l.to_string())
        .collect();
    let rendered = rendered_lines.join("\n");
    assert!(rendered.contains('┄'));
    assert!(rendered.contains("New Session"));
    let arrow_y = canvas.get_card(&c2).unwrap().input_port_pos().1 as usize;
    assert!(rendered_lines[arrow_y - 1].contains("fresh"), "Expected 'fresh' directly above arrow:\n{}", rendered);

    // 2. Inside a Loop with 2 inner cards (1 valid target): pressing 'l' defaults to Continue Session, 'c' + Enter links Continue Session
    let loop_id = canvas.add_loop_card("count=2", CardPayloadKind::Prompt);
    let inner2 = canvas.add_inner_card_to_loop(&loop_id).unwrap();
    let inner1 = canvas.get_card(&loop_id).unwrap().inner_cards[0].id.clone();
    canvas.selected_card_id = Some(inner1.clone());

    canvas.handle_key(KeyCode::Char('l'), KeyModifiers::empty());
    assert!(canvas.is_selecting_link_session());
    // Screen-reader / roles accessibility renders [DIALOG] Link Session cleanly
    let a11y = vimai::config::AccessibilityConfig {
        enabled: true,
        screen_reader_mode: true,
        ..Default::default()
    };
    let a11y_popup = render_canvas_with_a11y(&canvas, area, &a11y)
        .iter()
        .map(|l| l.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(a11y_popup.contains("[DIALOG] Link Session"));

    canvas.handle_key(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(canvas.link_session_index, 1);
    canvas.handle_key(KeyCode::Char('c'), KeyModifiers::empty());
    assert_eq!(canvas.link_session_index, 0);
    canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_linking());
    assert_eq!(canvas.get_card(&loop_id).unwrap().inner_edges.len(), 1);
    assert_eq!(canvas.get_card(&loop_id).unwrap().inner_edges[0].session_mode, LinkSessionMode::Continue);

    let loop_rendered_lines: Vec<String> = render_canvas(&canvas, area)
        .iter()
        .map(|l| l.to_string())
        .collect();
    let inner_arrow_y = canvas.get_card(&inner2).unwrap().input_port_pos().1 as usize;
    assert!(
        loop_rendered_lines[inner_arrow_y - 1].contains("shared"),
        "Expected 'shared' directly above inner Loop arrow:\n{}",
        loop_rendered_lines.join("\n")
    );

    // 3. Mouse wire drag onto a cycle-forming card rejects immediately without opening session prompt
    let c2_out = canvas.get_card(&c2).unwrap().output_port_pos();
    let c1_in = canvas.get_card(&c1).unwrap().input_port_pos();
    canvas.handle_mouse_down(c2_out.0, c2_out.1, area);
    canvas.handle_mouse_drag(c1_in.0, c1_in.1, area);
    let cycle_up = canvas.handle_mouse_up(c1_in.0, c1_in.1, area);
    assert!(!canvas.is_linking());
    assert!(matches!(cycle_up, CanvasAction::StatusMessage(ref m) if m.contains("cycles are not allowed")));

    // 4. Wrap-around multi-tier wire also writes "fresh" / "shared" over the gutter wire
    let mut wrap_canvas = AgentFlowCanvas::new_empty();
    let wrap_area = Rect::new(0, 0, 120, 40);
    wrap_canvas.set_viewport(wrap_area.width, wrap_area.height);
    let w1 = wrap_canvas.add_custom_card_with_details("W1", ExecutionKind::Parallel);
    let w2 = wrap_canvas.add_custom_card_with_details("W2", ExecutionKind::Parallel);
    let w3 = wrap_canvas.add_custom_card_with_details("W3", ExecutionKind::Parallel);
    let w4 = wrap_canvas.add_custom_card_with_details("W4", ExecutionKind::Parallel);
    wrap_canvas.connect_with_session(&w1, &w2, LinkSessionMode::Continue);
    wrap_canvas.connect_with_session(&w2, &w3, LinkSessionMode::Continue);
    wrap_canvas.connect_with_session(&w3, &w4, LinkSessionMode::New);
    let wrap_render = render_canvas(&wrap_canvas, wrap_area)
        .iter()
        .map(|l| l.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(wrap_render.contains("shared"));
    assert!(wrap_render.contains("fresh"));
}
