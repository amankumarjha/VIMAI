use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::app::types::PRIMARY_PANE_ID;
use vimai::app::VimaiApp;
use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction};
use vimai::flow_canvas::render::render_canvas;

#[test]
fn test_flow_mode_hides_terminal_by_default_and_alt_z_shows_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // Default: Flow canvas inactive, terminal not collapsed
    assert!(!app.is_flow_canvas_active());
    assert!(!app.flow_terminal_collapsed);

    let render_screen = |app: &mut VimaiApp| -> String {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 40)).unwrap();
        terminal.draw(|f| app.render(f)).unwrap();
        let buf = terminal.backend().buffer();
        let mut rendered = String::new();
        for y in 0..40 {
            for x in 0..140 {
                rendered.push_str(buf[(x, y)].symbol());
            }
            rendered.push('\n');
        }
        rendered
    };

    // Open Flow Canvas -> terminal is hidden by default
    app.open_flow_canvas();
    assert!(app.is_flow_canvas_active());
    assert!(app.flow_terminal_collapsed);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    let rendered_hidden = render_screen(&mut app);
    assert!(rendered_hidden.contains("Flow Bar:"), "Expected Flow Canvas rendered");
    assert!(!rendered_hidden.contains("TERMINAL"), "Expected Terminal hidden in flow mode");
    assert!(!rendered_hidden.contains("EDITOR"), "Editor must not be shown in flow mode");

    // Pressing Alt+z shows the terminal again
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(!app.flow_terminal_collapsed);
    assert_eq!(app.maximized_pane, None);

    let rendered_shown = render_screen(&mut app);
    assert!(rendered_shown.contains("Flow Bar:"), "Expected Flow Canvas rendered in top pane");
    assert!(rendered_shown.contains("TERMINAL"), "Expected Terminal pane shown after Alt+z");
    assert!(!rendered_shown.contains("EDITOR"), "Editor must not be shown in flow mode");

    // Calling open_custom_flow_canvas while already in flow mode preserves user's Alt+z toggle
    app.open_custom_flow_canvas();
    assert!(app.is_flow_canvas_active());
    assert!(!app.flow_terminal_collapsed);

    // Pressing Alt+z again hides the terminal again
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(app.flow_terminal_collapsed);

    let rendered_rehidden = render_screen(&mut app);
    assert!(rendered_rehidden.contains("Flow Bar:"));
    assert!(!rendered_rehidden.contains("TERMINAL"));

    // Closing flow mode and re-entering hides terminal by default again
    app.close_flow_canvas();
    assert!(!app.is_flow_canvas_active());
    assert!(!app.flow_terminal_collapsed);
    app.open_custom_flow_canvas();
    assert!(app.is_flow_canvas_active());
    assert!(app.flow_terminal_collapsed);
}

#[test]
fn test_flow_canvas_condition_and_loop_cards_creation_and_toggles() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind};

    let mut canvas = AgentFlowCanvas::new_empty();

    // 1. Add Condition card with Program payload
    let cond_id = canvas.add_condition_card("x > 10", CardPayloadKind::Program);
    let cond_card = canvas.get_card(&cond_id).unwrap();
    assert_eq!(cond_card.card_kind, CardKind::Condition);
    assert_eq!(cond_card.payload_kind, CardPayloadKind::Program);
    assert_eq!(cond_card.card_kind.badge(), "[IF]");
    assert!(cond_card.is_condition());
    assert!(!cond_card.is_loop());
    assert!(!cond_card.is_task());

    // 2. Add Loop card with Prompt payload
    let loop_id = canvas.add_loop_card("Iterate 3 times", CardPayloadKind::Prompt);
    let loop_card = canvas.get_card(&loop_id).unwrap();
    assert_eq!(loop_card.card_kind, CardKind::Loop);
    assert_eq!(loop_card.payload_kind, CardPayloadKind::Prompt);
    assert_eq!(loop_card.card_kind.badge(), "[LOOP]");
    assert!(loop_card.is_loop());
    assert!(!loop_card.is_condition());

    // 3. Test toggle_selected_card_kind (cycles Task -> Condition -> Loop -> Task)
    let task_id = canvas.add_custom_card();
    assert_eq!(canvas.get_card(&task_id).unwrap().card_kind, CardKind::Task);

    // Toggle Task -> Condition
    let k1 = canvas.toggle_selected_card_kind();
    assert_eq!(k1, Some(CardKind::Condition));
    assert_eq!(canvas.get_card(&task_id).unwrap().card_kind, CardKind::Condition);

    // Toggle Condition -> Loop
    let k2 = canvas.toggle_selected_card_kind();
    assert_eq!(k2, Some(CardKind::Loop));
    assert_eq!(canvas.get_card(&task_id).unwrap().card_kind, CardKind::Loop);

    // Toggle Loop -> Task
    let k3 = canvas.toggle_selected_card_kind();
    assert_eq!(k3, Some(CardKind::Task));
    assert_eq!(canvas.get_card(&task_id).unwrap().card_kind, CardKind::Task);

    // 4. Test hotkeys 'k', 'l', 'o'
    // 'k' toggles kind
    let act_k = canvas.handle_key(KeyCode::Char('k'), KeyModifiers::empty());
    assert!(matches!(act_k, CanvasAction::StatusMessage(msg) if msg.contains("[IF]")));

    // 'f' sets to Loop
    let act_l = canvas.handle_key(KeyCode::Char('f'), KeyModifiers::empty());
    assert!(matches!(act_l, CanvasAction::StatusMessage(msg) if msg.contains("[LOOP]")));

    // 'i' sets to If
    let act_i = canvas.handle_key(KeyCode::Char('i'), KeyModifiers::empty());
    assert!(matches!(act_i, CanvasAction::StatusMessage(msg) if msg.contains("[IF]")));
}

#[test]
fn test_flow_canvas_payload_toggle_for_condition_and_loop() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind};

    let mut canvas = AgentFlowCanvas::new_empty();

    // 1. Condition card: payload toggles between Prompt and Program!
    let cond_id = canvas.add_condition_card("data != None", CardPayloadKind::Prompt);
    canvas.selected_card_id = Some(cond_id.clone());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Prompt);

    // Press 't' toggles Prompt -> Program
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Program);

    // Press 't' toggles Program -> Prompt
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Prompt);

    // 2. Loop card: payload toggles between Prompt and Program!
    let loop_id = canvas.add_loop_card("for x in 1 2; do echo $x; done", CardPayloadKind::Program);
    canvas.selected_card_id = Some(loop_id.clone());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Program);

    // Press 't' toggles Program -> Prompt
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Prompt);

    // Press 't' toggles Prompt -> Program
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Program);

    // 3. Task card: payload toggles between Prompt and Program
    let task_id = canvas.add_custom_card_with_kind("echo hello", CardKind::Task, CardPayloadKind::Prompt);
    canvas.selected_card_id = Some(task_id);
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Prompt);
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Program);
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, CardPayloadKind::Prompt);
}

#[test]
fn test_flow_canvas_render_shows_condition_and_loop_badges() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let mut canvas = AgentFlowCanvas::new_empty();
    canvas.add_condition_card("test -f Cargo.toml", CardPayloadKind::Program);
    canvas.add_loop_card("Iterate test suite", CardPayloadKind::Prompt);

    let area = Rect::new(0, 0, 140, 35);
    let lines = render_canvas(&canvas, area);
    let full_text: String = lines.iter().map(|l| l.to_string()).collect();

    assert!(full_text.contains("If 1"));
    assert!(full_text.contains("Loop 2"));
    assert!(full_text.contains("[IF]"));
    assert!(full_text.contains("[LOOP]"));
    assert!(full_text.contains("[PROG]"));
    assert!(!full_text.contains("[PROMPT]"));
}

#[test]
fn test_task_omitted_and_if_loop_rendered_beside_node_number() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind};

    let mut canvas = AgentFlowCanvas::new_empty();
    let id1 = canvas.add_custom_card_with_kind("Step 1", CardKind::Task, CardPayloadKind::Prompt);
    let id2 = canvas.add_custom_card_with_kind("Check", CardKind::Task, CardPayloadKind::Prompt);
    let id3 = canvas.add_custom_card_with_kind("Repeat", CardKind::Task, CardPayloadKind::Prompt);

    canvas.get_card_mut(&id1).unwrap().title = "Node 1".to_string();
    canvas.get_card_mut(&id1).unwrap().subtitle = "[TASK]".to_string(); // simulate legacy JSON subtitle
    canvas.get_card_mut(&id2).unwrap().title = "Node 2".to_string();
    canvas.get_card_mut(&id2).unwrap().set_card_kind(CardKind::Condition);
    canvas.get_card_mut(&id3).unwrap().title = "Node 3".to_string();
    canvas.get_card_mut(&id3).unwrap().set_card_kind(CardKind::Loop);
    canvas.rearrange_cards();

    let area = Rect::new(0, 0, 140, 35);
    let lines = render_canvas(&canvas, area);
    let full_text: String = lines.iter().map(|l| l.to_string()).collect();

    // Task is default so neither [TASK] nor Task appears anywhere
    assert!(!full_text.contains("[TASK]"));
    assert!(!full_text.contains("Task"));

    // [IF] and [LOOP] are rendered on Row 0 directly beside the node number/title
    let c2_y = canvas.get_card(&id2).unwrap().y as usize;
    let c3_y = canvas.get_card(&id3).unwrap().y as usize;
    assert!(lines[c2_y].to_string().contains("Node 2 [IF]"));
    assert!(lines[c3_y].to_string().contains("Node 3 [LOOP]"));

    // Row 1 does not repeat [IF], [LOOP], or [TASK]
    assert!(!lines[c2_y + 1].to_string().contains("[IF]"));
    assert!(!lines[c3_y + 1].to_string().contains("[LOOP]"));
    assert!(!lines[canvas.get_card(&id1).unwrap().y as usize + 1].to_string().contains("[TASK]"));
}
