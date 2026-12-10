use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::app::types::PRIMARY_PANE_ID;
use vimai::app::VimaiApp;
use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction};
use vimai::flow_canvas::render::render_canvas;

#[test]
fn test_flow_canvas_separate_rename_card_and_flow() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 160, 40);

    // Initial default flow name
    assert_eq!(canvas.flow_name, "Agent Workflow");

    // 1. Flow Bar does NOT contain Rename Flow
    let lines = render_canvas(&canvas, area);
    let top_bar = lines.iter().take(5).map(|l| l.to_string()).collect::<Vec<_>>().join(" ");
    assert!(!top_bar.contains("Rename Flow"), "Flow Bar must not contain Rename Flow");

    let flow_act = canvas.handle_key(KeyCode::F(3), KeyModifiers::empty());
    assert!(canvas.is_renaming_flow());
    assert!(matches!(flow_act, CanvasAction::StatusMessage(msg) if msg.contains("Renaming flow")));

    // Type new flow name "My New Pipeline"
    while !canvas.flow_rename_input.is_empty() {
        canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    }
    for ch in "My New Pipeline".chars() {
        canvas.handle_key(KeyCode::Char(ch), KeyModifiers::empty());
    }
    let confirm_flow = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_renaming_flow());
    assert_eq!(canvas.flow_name, "My New Pipeline");
    assert!(matches!(confirm_flow, CanvasAction::StatusMessage(msg) if msg.contains("My New Pipeline")));

    // 2. Rename card via bottom bar click
    let bottom_row = area.height - 2;
    let b_text = lines[bottom_row as usize].to_string();
    let card_rx = b_text.find("Rename Card").expect("Rename Card button in bottom bar") as u16;

    let card_act = canvas.handle_mouse_down(card_rx, bottom_row, area);
    assert!(canvas.is_renaming());
    assert!(matches!(card_act, CanvasAction::StatusMessage(msg) if msg.contains("card name")));

    // Type new card title "Architecture Spec"
    while !canvas.rename_input.is_empty() {
        canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    }
    for ch in "Architecture Spec".chars() {
        canvas.handle_key(KeyCode::Char(ch), KeyModifiers::empty());
    }
    let confirm_card = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_renaming());
    assert_eq!(canvas.selected_card().unwrap().title, "Architecture Spec");
    assert!(matches!(confirm_card, CanvasAction::StatusMessage(msg) if msg.contains("Architecture Spec")));

    // 3. F3 triggers Flow rename
    let f3_flow_act = canvas.handle_key(KeyCode::F(3), KeyModifiers::empty());
    assert!(canvas.is_renaming_flow());
    assert!(matches!(f3_flow_act, CanvasAction::StatusMessage(msg) if msg.contains("Renaming flow")));
    let esc_flow = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_renaming_flow());
    assert!(matches!(esc_flow, CanvasAction::StatusMessage(msg) if msg.contains("Flow rename cancelled")));

    // Shift+F2 also triggers Flow rename as alias
    let shift_f2_act = canvas.handle_key(KeyCode::F(2), KeyModifiers::SHIFT);
    assert!(canvas.is_renaming_flow());
    assert!(matches!(shift_f2_act, CanvasAction::StatusMessage(msg) if msg.contains("Renaming flow")));
    let _ = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());

    // 4. F2 with card selected triggers Card rename
    let f2_card_act = canvas.handle_key(KeyCode::F(2), KeyModifiers::empty());
    assert!(canvas.is_renaming());
    assert!(matches!(f2_card_act, CanvasAction::StatusMessage(msg) if msg.contains("card name")));
    let esc_card = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_renaming());
    assert!(matches!(esc_card, CanvasAction::StatusMessage(msg) if msg.contains("Card rename cancelled")));
}

#[test]
fn test_double_click_card_add_prompt_and_multiple_files_across_languages() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 160, 40);

    // 1. Double click to edit card
    let spec_card = canvas.get_card("spec").unwrap();
    let cx = spec_card.x + 2;
    let cy = spec_card.y + 2;
    canvas.handle_mouse_down(cx, cy, area);
    canvas.handle_mouse_down(cx, cy, area);
    assert!(canvas.is_editing());

    // 2. Add multiple files without prompt: e.g. "server.js client.ts"
    canvas.edit_input = "server.js client.ts".to_string();
    canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_editing());

    let updated = canvas.get_card("spec").unwrap();
    // Default prompt is "Run <filename...>"
    assert_eq!(updated.prompt, "Run server.js client.ts");
    assert_eq!(updated.files, vec!["server.js", "client.ts"]);
    assert_eq!(updated.payload_kind, vimai::flow_canvas::card::CardPayloadKind::Program);

    // 3. Edit with custom prompt and multiple files
    canvas.start_editing_selected();
    canvas.edit_input = "Refactor database queries in db.py and routes.js".to_string();
    canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_editing());

    let updated2 = canvas.get_card("spec").unwrap();
    assert_eq!(updated2.prompt, "Refactor database queries in db.py and routes.js");
    assert_eq!(updated2.files, vec!["db.py", "routes.js"]);
    assert_eq!(updated2.payload_kind, vimai::flow_canvas::card::CardPayloadKind::Prompt);

    // 4. Tab cycling is not restricted to Python; it cycles available workspace files
    canvas.start_editing_selected();
    canvas.edit_input.clear();
    canvas.handle_key(KeyCode::Tab, KeyModifiers::empty());
    assert!(canvas.edit_input.starts_with("Run "));
    let first_tab = canvas.edit_input.clone();
    canvas.handle_key(KeyCode::Tab, KeyModifiers::empty());
    let second_tab = canvas.edit_input.clone();
    // Cycling changes the file
    assert_ne!(first_tab, second_tab);
    assert!(second_tab.starts_with("Run "));
    canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_editing());

    // 5. Toggling a card to Program and editing with any terminal command preserves Program
    canvas.handle_key(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(canvas.selected_card().unwrap().payload_kind, vimai::flow_canvas::card::CardPayloadKind::Program);
    canvas.start_editing_selected();
    canvas.edit_input = "echo hello | tr a-z A-Z".to_string();
    canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    let updated3 = canvas.get_card("spec").unwrap();
    assert_eq!(updated3.prompt, "echo hello | tr a-z A-Z");
    assert_eq!(updated3.payload_kind, vimai::flow_canvas::card::CardPayloadKind::Program);
}

#[test]
fn test_vimai_app_tab_navigates_panes_and_arrows_navigate_cards() {
    use vimai::app::types::SECONDARY_PANE_ID;

    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    app.open_flow_canvas();
    assert!(app.is_flow_canvas_active());

    // Enter Flow Canvas forward from sidebar via Tab -> goes straight to pane 1
    app.focused = "sidebar".to_string();
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("spec"));

    // Terminal is hidden by default in flow mode, so Tab skips hidden terminal -> sidebarNav
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    app.handle_key_event(KeyCode::BackTab, KeyModifiers::SHIFT);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // Pressing Alt+z shows the terminal, after which Tab moves directly into terminal
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(!app.flow_terminal_collapsed);
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());

    // Shift+Tab (BackTab and Tab+SHIFT) moves back directly between panes
    app.handle_key_event(KeyCode::BackTab, KeyModifiers::SHIFT);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::Tab, KeyModifiers::SHIFT);
    assert_eq!(app.focused, "sidebar");

    // Re-enter Flow Canvas with Tab and navigate across cards using arrow keys
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    let spec_pos = (
        app.active_flow_canvas().get_card("spec").unwrap().x,
        app.active_flow_canvas().get_card("spec").unwrap().y,
    );
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("unit_tests"));
    assert_eq!(
        (
            app.active_flow_canvas().get_card("spec").unwrap().x,
            app.active_flow_canvas().get_card("spec").unwrap().y,
        ),
        spec_pos
    );

    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("code_impl"));
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("unit_tests"));
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("sec_audit"));
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("completeness"));
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("mock_audit"));
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("spec"));
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("mock_audit"));
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some("spec"));

    // While editing a card in Flow Canvas, Tab cycles files instead of leaving pane
    app.handle_key_event(KeyCode::Char('e'), KeyModifiers::empty());
    assert!(app.active_flow_canvas().is_editing());
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());

    // After leaving edit mode, Tab moves directly from Flow Canvas to terminal even with cards present
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::BackTab, KeyModifiers::SHIFT);
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::BackTab, KeyModifiers::SHIFT);
    assert_eq!(app.focused, "sidebar");

    // Alt+n / Alt+b are no longer bound to focus_next / focus_previous
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::ALT);
    assert_eq!(app.focused, "sidebar");
    app.handle_key_event(KeyCode::Char('b'), KeyModifiers::ALT);
    assert_eq!(app.focused, "sidebar");
}
