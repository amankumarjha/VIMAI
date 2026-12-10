use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::flow_canvas::card::CardPayloadKind;
use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction, DragState};
use vimai::flow_canvas::render::render_canvas;

fn render_to_strings(canvas: &AgentFlowCanvas, area: Rect) -> Vec<String> {
    render_canvas(canvas, area)
        .into_iter()
        .map(|line| line.to_string())
        .collect()
}

#[test]
fn test_ui_enter_key_inline_prompt_and_file_editing() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 180, 45);

    canvas.selected_card_id = Some("spec".to_string());

    let edit_act = canvas.handle_key(KeyCode::Char('e'), KeyModifiers::empty());
    assert!(canvas.is_editing());
    assert!(matches!(edit_act, CanvasAction::StatusMessage(msg) if msg.contains("Editing card")));

    let edit_lines = render_to_strings(&canvas, area);
    let edit_text = edit_lines.join("\n");
    assert!(edit_text.contains("Editing Card Prompt & Files:"));

    while !canvas.edit_input.is_empty() {
        canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    }

    for ch in "workflow_task.py".chars() {
        canvas.handle_key(KeyCode::Char(ch), KeyModifiers::empty());
    }

    let typing_lines = render_to_strings(&canvas, area);
    let typing_text = typing_lines.join("\n");
    assert!(typing_text.contains("workflow_task.py"));

    let confirm_act = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_editing(), "Edit mode must close on <Enter>");
    assert!(matches!(confirm_act, CanvasAction::StatusMessage(msg) if msg.contains("workflow_task.py")));

    let updated_spec = canvas.get_card("spec").unwrap();
    assert_eq!(updated_spec.prompt, "Run workflow_task.py");
    assert_eq!(updated_spec.files, vec!["workflow_task.py"]);
    assert_eq!(updated_spec.payload_kind, CardPayloadKind::Program);

    canvas.handle_key(KeyCode::Char('e'), KeyModifiers::empty());
    assert!(canvas.is_editing());
    while !canvas.edit_input.is_empty() {
        canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    }
    let custom_input = "Verify performance server.js benchmark.sh config.json";
    for ch in custom_input.chars() {
        canvas.handle_key(KeyCode::Char(ch), KeyModifiers::empty());
    }
    let save_custom = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_editing());
    assert!(matches!(save_custom, CanvasAction::StatusMessage(msg) if msg.contains("server.js")));

    let updated_custom = canvas.get_card("spec").unwrap();
    assert_eq!(updated_custom.prompt, custom_input);
    assert_eq!(updated_custom.files, vec!["server.js", "benchmark.sh", "config.json"]);

    canvas.handle_key(KeyCode::Char('e'), KeyModifiers::empty());
    while !canvas.edit_input.is_empty() {
        canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    }
    let only_files = "main.py test.js script.sh";
    for ch in only_files.chars() {
        canvas.handle_key(KeyCode::Char(ch), KeyModifiers::empty());
    }
    canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_editing());

    let updated_files = canvas.get_card("spec").unwrap();
    assert_eq!(updated_files.prompt, "Run main.py test.js script.sh");
    assert_eq!(updated_files.files, vec!["main.py", "test.js", "script.sh"]);
}

#[test]
fn test_ui_enter_key_rename_card_and_flow() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 180, 45);

    canvas.selected_card_id = Some("spec".to_string());
    let rename_act = canvas.handle_key(KeyCode::F(2), KeyModifiers::empty());
    assert!(canvas.is_renaming());
    assert!(matches!(rename_act, CanvasAction::StatusMessage(msg) if msg.contains("card name")));

    let rename_lines = render_to_strings(&canvas, area);
    let bottom_text = &rename_lines[area.height.saturating_sub(2) as usize];
    assert!(bottom_text.contains("Renaming Card:"));

    while !canvas.rename_input.is_empty() {
        canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    }
    for ch in "Neural Inference Engine".chars() {
        canvas.handle_key(KeyCode::Char(ch), KeyModifiers::empty());
    }

    let confirm_card = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_renaming());
    assert!(matches!(confirm_card, CanvasAction::StatusMessage(msg) if msg.contains("Neural Inference Engine")));
    assert_eq!(canvas.get_card("spec").unwrap().title, "Neural Inference Engine");

    let updated_lines = render_to_strings(&canvas, area);
    let rendered_text = updated_lines.join("\n");
    assert!(rendered_text.contains("Neural Inference Engine"), "Renamed card title must appear in rendered output");

    let flow_rename_act = canvas.handle_key(KeyCode::F(3), KeyModifiers::empty());
    assert!(canvas.is_renaming_flow());
    assert!(matches!(flow_rename_act, CanvasAction::StatusMessage(msg) if msg.contains("Renaming flow")));

    let flow_lines = render_to_strings(&canvas, area);
    let full_flow_text = flow_lines.join("\n");
    assert!(full_flow_text.contains("Renaming Flow:"), "Status bar must show 'Renaming Flow:'");
    assert!(!full_flow_text.contains("[Flow:"), "Flow Bar must not show '[Flow: ..._]' button");

    while !canvas.flow_rename_input.is_empty() {
        canvas.handle_key(KeyCode::Backspace, KeyModifiers::empty());
    }
    for ch in "Multi-Agent Codeflow".chars() {
        canvas.handle_key(KeyCode::Char(ch), KeyModifiers::empty());
    }

    let confirm_flow = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_renaming_flow());
    assert!(matches!(confirm_flow, CanvasAction::StatusMessage(msg) if msg.contains("Multi-Agent Codeflow")));
    assert_eq!(canvas.flow_name, "Multi-Agent Codeflow");
}

#[test]
fn test_ui_enter_key_grab_drop_and_idle_safety() {
    let mut canvas = AgentFlowCanvas::new_default_dag();

    canvas.selected_card_id = Some("spec".to_string());

    let grab_act = canvas.handle_key(KeyCode::Char(' '), KeyModifiers::empty());
    assert!(matches!(canvas.drag_state, DragState::Card { .. }));
    assert!(matches!(grab_act, CanvasAction::StatusMessage(msg) if msg.contains("grabbed")));

    canvas.handle_key(KeyCode::Right, KeyModifiers::empty());
    canvas.handle_key(KeyCode::Down, KeyModifiers::empty());

    let drop_act = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert_eq!(canvas.drag_state, DragState::None);
    assert!(matches!(drop_act, CanvasAction::StatusMessage(msg) if msg.contains("dropped")));

    let idle_act = canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(matches!(idle_act, CanvasAction::StatusMessage(msg) if msg.contains("run started")));
    assert!(matches!(canvas.selected_card().unwrap().status, vimai::flow_canvas::card::CardStatus::Running { .. }));
    assert!(!canvas.is_editing());
    assert!(!canvas.is_renaming());
    assert!(!canvas.is_renaming_flow());
}
