use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction};
use vimai::flow_canvas::render::render_canvas;

use vimai::flow_canvas::card::ExecutionKind;
#[test]
fn test_flow_canvas_automatic_execution_kind_deduction() {
    
    let mut canvas = AgentFlowCanvas::new_empty();

    // 1. A new card without parents is Parallel ("If not parent then it is parallel")
    let root = canvas.add_custom_card_with_details("Root Task", ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&root).unwrap().execution_kind, ExecutionKind::Parallel);

    // 2. Add second card (also initially no parents -> Parallel)
    let child1 = canvas.add_custom_card_with_details("Worker 1", ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child1).unwrap().execution_kind, ExecutionKind::Parallel);

    // Connect root ──► child1: child1 now has 1 parent (root), and no other card shares root
    // Therefore child1 is Sequential after root
    canvas.connect(&root, &child1);
    assert_eq!(canvas.get_card(&root).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child1).unwrap().execution_kind, ExecutionKind::Sequential);

    // 3. Add third card (child2) and connect root ──► child2
    // Now both child1 and child2 share the SAME parent (root)!
    // "If for two or more cards parents are same then both cards are parallel after parent is executed"
    let child2 = canvas.add_custom_card_with_details("Worker 2", ExecutionKind::Parallel);
    canvas.connect(&root, &child2);

    assert_eq!(canvas.get_card(&root).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child1).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child2).unwrap().execution_kind, ExecutionKind::Parallel);

    // 4. Add fourth card (child3) and connect root ──► child3
    // All three share the same parent -> all three are Parallel
    let child3 = canvas.add_custom_card_with_details("Worker 3", ExecutionKind::Parallel);
    canvas.connect(&root, &child3);

    assert_eq!(canvas.get_card(&child1).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child2).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child3).unwrap().execution_kind, ExecutionKind::Parallel);

    // 5. Add a join/barrier gate that waits for all 3 parallel workers
    let gate = canvas.add_custom_card_with_details("Join Gate", ExecutionKind::Parallel);
    canvas.connect(&child1, &gate);
    canvas.connect(&child2, &gate);
    canvas.connect(&child3, &gate);

    // Gate is the only card with parents {child1, child2, child3} -> Sequential
    assert_eq!(canvas.get_card(&gate).unwrap().execution_kind, ExecutionKind::Sequential);

    // 6. Disconnect root outgoing edges
    canvas.disconnect_outgoing(&root);

    // child1, child2, child3 have no parents anymore -> all revert to Parallel
    assert_eq!(canvas.get_card(&child1).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child2).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(canvas.get_card(&child3).unwrap().execution_kind, ExecutionKind::Parallel);
}

#[test]
fn test_render_cards_do_not_contain_sequential_or_parallel_labels() {
    let canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 140, 40);
    let lines = render_canvas(&canvas, area);
    let full_text: String = lines.iter().map(|l| l.to_string()).collect();

    // Verify neither lowercase nor uppercase sequential/parallel appear inside rendered card boxes
    assert!(!full_text.contains("Sequential"));
    assert!(!full_text.contains("Parallel"));
    assert!(!full_text.contains("SEQUENTIAL"));
    assert!(!full_text.contains("PARALLEL"));

    // Verify card titles are still properly rendered
    assert!(full_text.contains("Feature Specification"));
    assert!(full_text.contains("Code Implementation"));
    assert!(full_text.contains("Unit Test Generator"));
    assert!(full_text.contains("Security Audit"));
}

#[test]
fn test_toolbar_word_wrapping_in_narrow_viewport() {
    let mut canvas = AgentFlowCanvas::new_default_dag();

    // In a narrow viewport of width 60, toolbar buttons cannot fit on a single line
    let area = Rect::new(0, 0, 60, 40);
    let lines = render_canvas(&canvas, area);

    // Verify Flow Bar: prefix and buttons are distributed across multiple rows
    let line0 = lines[0].to_string();
    assert!(line0.contains("Flow Bar:"));
    assert!(line0.contains("Run Flow (r)"));
    assert!(line0.contains("New Card"));

    let combined_top = lines.iter().take(6).map(|l| l.to_string()).collect::<Vec<_>>().join("\n");
    assert!(combined_top.contains("Rearrange"));
    assert!(!combined_top.contains("Rename Flow"));
    assert!(!combined_top.contains("Del (x)"));
    assert!(!combined_top.contains("New Flow"));
    assert!(!combined_top.contains("Esc"));

    // Also verify mouse click hit testing matches wrapped layout
    // Click on Rearrange button which wrapped
    let found_rearrange = (0..5).find_map(|row| {
        let text = lines[row].to_string();
        text.find("Rearrange").map(|col| (col as u16, row as u16))
    });
    assert!(found_rearrange.is_some(), "Rearrange button must be visible in wrapped toolbar");
    let (rearrange_x, rearrange_y) = found_rearrange.unwrap();

    let action = canvas.handle_mouse_down(rearrange_x, rearrange_y, area);
    assert!(matches!(action, CanvasAction::StatusMessage(msg) if msg.contains("Rearranged")));

    // Esc key when idle does not close flow canvas
    let esc_action = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert_eq!(esc_action, CanvasAction::None);
}

#[test]
fn test_flow_canvas_user_customizations_suite() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 140, 40);
    let lines = render_canvas(&canvas, area);
    let full_text: String = lines.iter().map(|l| l.to_string()).collect();

    // 1. Bottom bar where Flow Pipeline was written is now renamed to Card Bar:
    let info_line = lines[area.height as usize - 2].to_string();
    assert!(info_line.contains("Card Bar:"));
    assert!(!info_line.contains("Flow Pipeline:"));
    assert!(info_line.contains("[Edit (e)]"));
    assert!(info_line.contains("[Rename Card (F2)]"));
    assert!(info_line.contains("[Delete Card (x)]"));
    assert!(info_line.contains("[Kind (k)]"));
    assert!(info_line.contains("[Link (l)]"));
    assert!(info_line.contains("[Unlink (u)]"));
    assert!(info_line.contains("[Run Card (Enter)]"));

    // Removed if, add, loop, session from card bar
    assert!(!info_line.contains("[If (i)]"));
    assert!(!info_line.contains("[Add (n)]"));
    assert!(!info_line.contains("[Loop (f)]"));
    assert!(!info_line.contains("[Session (s)]"));

    // 2. Top bar is prefixed as Flow Bar: and has no icons
    let top_lines = lines.iter().take(4).map(|l| l.to_string()).collect::<Vec<_>>().join(" ");
    assert!(top_lines.contains("Flow Bar:"));
    assert!(top_lines.contains("[Run Flow (r)]"));
    assert!(top_lines.contains("[New Card (n)]"));
    assert!(top_lines.contains("[If (i)]"));
    assert!(top_lines.contains("[Loop (f)]"));
    assert!(!top_lines.contains("[Rename Flow (F3)]"));
    assert!(top_lines.contains("[Delete Flow (disabled)]"));

    // Removed edit, session, link, unlink, Del, New Flow, and Esc from flow bar
    assert!(!top_lines.contains("[Edit (e)]"));
    assert!(!top_lines.contains("[Session (s)]"));
    assert!(!top_lines.contains("[Link (l)]"));
    assert!(!top_lines.contains("[Unlink (u)]"));
    assert!(!top_lines.contains("[Del (x)]"));
    assert!(!top_lines.contains("[New Flow (N)]"));
    assert!(!top_lines.contains("[Esc]"));
    assert!(!top_lines.contains("▶"));
    assert!(!top_lines.contains("⊕"));
    assert!(!top_lines.contains("✂"));
    assert!(!top_lines.contains("🗑"));
    assert!(!top_lines.contains("⌕"));
    assert!(!top_lines.contains("⇄"));
    assert!(!top_lines.contains("↻"));
    assert!(!top_lines.contains("✏"));
    assert!(!top_lines.contains("✕"));

    // 3. Icon left of name (say Card 1 / Specification) is removed
    assert!(!full_text.contains("◎ Feature Specification"));
    assert!(!full_text.contains("▣ Code Implementation"));
    assert!(full_text.contains("Feature Specification"));
    assert!(full_text.contains("Code Implementation"));

    // 4. Card does NOT have phrase "In Queue"
    assert!(!full_text.contains("IN QUEUE"));
    assert!(!full_text.contains("In Queue"));

    // 5. Selected card is highlighted with bold box border glyphs
    let spec_y = canvas.get_card("spec").unwrap().y as usize;
    let spec_top = lines[spec_y].to_string();
    assert!(spec_top.contains("┏━"), "Selected card must use bold corner ┏━");
    assert!(spec_top.contains("━┓"), "Selected card must use bold corner ━┓");

    // 6. Arrow keys navigate between cards without moving their positions
    let initial_x = canvas.get_card("spec").unwrap().x;
    let initial_y = canvas.get_card("spec").unwrap().y;
    canvas.handle_key(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("unit_tests"));
    assert_eq!(canvas.get_card("spec").unwrap().x, initial_x);
    assert_eq!(canvas.get_card("spec").unwrap().y, initial_y);
    canvas.handle_key(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("sec_audit"));
    canvas.handle_key(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("unit_tests"));
    canvas.handle_key(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(canvas.selected_card_id.as_deref(), Some("spec"));

    // 7. Double click on card triggers inline prompt/python file edit
    let card_x = initial_x + 2;
    let card_y = initial_y + 2;
    canvas.handle_mouse_down(card_x, card_y, area);
    // Click again immediately -> double click!
    let edit_action = canvas.handle_mouse_down(card_x, card_y, area);
    assert!(canvas.is_editing());
    assert!(matches!(edit_action, CanvasAction::StatusMessage(msg) if msg.contains("Editing card")));

    // When editing, typing updates edit_input and rendered card displays > [input_]
    canvas.edit_input.clear();
    canvas.handle_key(KeyCode::Char('m'), KeyModifiers::empty());
    canvas.handle_key(KeyCode::Char('y'), KeyModifiers::empty());
    canvas.handle_key(KeyCode::Char('.'), KeyModifiers::empty());
    canvas.handle_key(KeyCode::Char('p'), KeyModifiers::empty());
    canvas.handle_key(KeyCode::Char('y'), KeyModifiers::empty());

    let edit_lines = render_canvas(&canvas, area);
    let edit_text: String = edit_lines.iter().map(|l| l.to_string()).collect();
    assert!(edit_text.contains("> ["));
    assert!(edit_text.contains("my.py_]"));

    // Enter confirms edit and automatically sets prompt to "Run my.py" by default with file attached
    canvas.handle_key(KeyCode::Enter, KeyModifiers::empty());
    assert!(!canvas.is_editing());
    let updated_spec = canvas.get_card("spec").unwrap();
    assert_eq!(updated_spec.payload_kind, vimai::flow_canvas::card::CardPayloadKind::Program);
    assert_eq!(updated_spec.prompt, "Run my.py");
    assert_eq!(updated_spec.files, vec!["my.py"]);

    // 8. Edit shortcut 'e' triggers inline edit as well
    canvas.handle_key(KeyCode::Char('e'), KeyModifiers::empty());
    assert!(canvas.is_editing());
    canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert!(!canvas.is_editing());

    // 9. Esc key does not close flow canvas
    let esc_action = canvas.handle_key(KeyCode::Esc, KeyModifiers::empty());
    assert_eq!(esc_action, CanvasAction::None);
}
