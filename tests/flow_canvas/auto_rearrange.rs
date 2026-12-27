use crossterm::event::{KeyCode, KeyModifiers};

use vimai::app::VimaiApp;
use vimai::flow_canvas::engine::AgentFlowCanvas;

#[test]
fn test_auto_rearrange_on_add_link_unlink_and_delete() {
    use vimai::flow_canvas::card::{CardPayloadKind, ExecutionKind};

    let mut canvas = AgentFlowCanvas::new_empty();
    canvas.set_viewport(120, 40);

    // 1. Adding cards automatically arranges them in grid coordinates (x = 4, 42, 80 at y = 4)
    let id1 = canvas.add_custom_card_with_details("A", ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&id1).unwrap().x, 4);
    assert_eq!(canvas.get_card(&id1).unwrap().y, 4);

    // Manually displace id1; adding another card auto-rearranges cleanly
    canvas.get_card_mut(&id1).unwrap().x = 55;
    canvas.get_card_mut(&id1).unwrap().y = 19;
    let id2 = canvas.add_if_card("B", CardPayloadKind::Prompt);
    assert_eq!(canvas.get_card(&id1).unwrap().x, 4);
    assert_eq!(canvas.get_card(&id1).unwrap().y, 4);
    assert_eq!(canvas.get_card(&id2).unwrap().x, 42);
    assert_eq!(canvas.get_card(&id2).unwrap().y, 4);

    let id3 = canvas.add_loop_card("C", CardPayloadKind::Prompt);
    assert_eq!(canvas.get_card(&id3).unwrap().x, 80);
    assert_eq!(canvas.get_card(&id3).unwrap().y, 4);

    // 2. Linking rearranges in topological layers (id1 -> id3, id3 -> id2)
    // Put id3 downstream of id1, then id2 downstream of id3:
    canvas.connect(&id1, &id3);
    canvas.connect(&id3, &id2);
    assert_eq!(canvas.get_card(&id1).unwrap().x, 4);
    assert_eq!(canvas.get_card(&id3).unwrap().x, 42);
    assert_eq!(canvas.get_card(&id2).unwrap().x, 80);

    // Cyclic link (id2 -> id1) is rejected to keep graph a DAG
    assert_eq!(canvas.connect(&id2, &id1), None);
    assert_eq!(canvas.edges.len(), 2);

    // 3. Unlinking via 'u' / disconnect_outgoing auto-rearranges remaining graph cleanly
    canvas.selected_card_id = Some(id3.clone());
    canvas.handle_key(KeyCode::Char('u'), KeyModifiers::empty());
    assert_eq!(canvas.edges.len(), 1);
    assert_eq!(canvas.get_card(&id1).unwrap().x, 4);
    assert_eq!(canvas.get_card(&id3).unwrap().x, 42);
    assert_eq!(canvas.get_card(&id2).unwrap().x, 4);

    // Unlink everything back to a disconnected grid
    canvas.disconnect_all();
    assert_eq!(canvas.edges.len(), 0);
    assert_eq!(canvas.get_card(&id2).unwrap().x, 42);
    assert_eq!(canvas.get_card(&id3).unwrap().x, 80);

    // 4. Deleting a card via 'x' auto-rearranges remaining cards into leading slots
    canvas.selected_card_id = Some(id1.clone());
    canvas.handle_key(KeyCode::Char('x'), KeyModifiers::empty());
    assert_eq!(canvas.cards.len(), 2);
    assert_eq!(canvas.get_card(&id2).unwrap().x, 4);
    assert_eq!(canvas.get_card(&id2).unwrap().y, 4);
    assert_eq!(canvas.get_card(&id3).unwrap().x, 42);
    assert_eq!(canvas.get_card(&id3).unwrap().y, 4);

    // Deleting remaining cards until empty succeeds safely
    canvas.handle_key(KeyCode::Char('x'), KeyModifiers::empty());
    canvas.handle_key(KeyCode::Char('x'), KeyModifiers::empty());
    assert!(canvas.cards.is_empty());
}

#[test]
fn test_auto_rearrange_when_navigating_to_flow() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // Activate AI Coder sidebar and create two saved flows
    let cmds = app.sidebar_host.activate_view("aicoder");
    for c in cmds {
        app.apply_sidebar_command(c);
    }
    app.focused = "sidebar".to_string();

    // Flow A with 2 connected cards
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().cards.len(), 2);

    // Manually displace cards on Flow A before saving and switching away
    {
        let canvas = app.active_flow_canvas_mut();
        canvas.cards[0].x = 77;
        canvas.cards[0].y = 22;
        canvas.cards[1].x = 99;
        canvas.cards[1].y = 28;
    }

    // Create Flow B (triggers autosave of Flow A with the displaced positions)
    app.handle_key_event(KeyCode::Char('N'), KeyModifiers::SHIFT);
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().cards.len(), 1);

    // Navigate down in sidebar to reach Flow A (saved flow item)
    // Index 0 = [1] Flow, 1 = [+ Flow], 2.. = saved flows sorted newest-first
    let mut reached_flow_a = false;
    for _ in 0..5 {
        app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
        if app.active_flow_canvas().cards.len() == 2 {
            reached_flow_a = true;
            break;
        }
    }
    assert!(reached_flow_a, "Should navigate to 2-card Flow A in sidebar");

    // Navigating to Flow A automatically rearranged it into clean topological layers
    {
        let canvas = app.active_flow_canvas();
        assert_eq!(canvas.cards[0].x, 4);
        assert_eq!(canvas.cards[0].y, 4);
        assert_eq!(canvas.cards[1].x, 42);
        assert_eq!(canvas.cards[1].y, 4);
    }

    // Navigate away to Summarize (closes Flow Canvas), displace card, then navigate back Up
    while app.is_flow_canvas_active() {
        app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    }
    {
        let plugin = app.sidebar_host.get_plugin_mut("aicoder").unwrap();
        let canvas = plugin.custom_flow_canvas_mut().unwrap();
        canvas.cards[0].x = 61;
        canvas.cards[0].y = 19;
    }
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert!(app.is_flow_canvas_active());
    assert_eq!(app.active_flow_canvas().cards[0].x, 4);
    assert_eq!(app.active_flow_canvas().cards[0].y, 4);

    // Navigating directly via open_flow_canvas() also rearranges displaced cards
    app.close_flow_canvas();
    app.active_flow_canvas_mut().cards[0].x = 55;
    app.open_flow_canvas();
    assert_eq!(app.active_flow_canvas().cards[0].x, 4);
}
