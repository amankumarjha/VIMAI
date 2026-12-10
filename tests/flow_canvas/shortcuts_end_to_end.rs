use crossterm::event::{KeyCode, KeyModifiers};

use vimai::app::types::PRIMARY_PANE_ID;
use vimai::app::VimaiApp;
use vimai::flow_canvas::edge::LinkSessionMode;

#[test]
fn test_vimai_app_all_flow_shortcuts_end_to_end() {
    use vimai::app::types::SECONDARY_PANE_ID;
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind, CardStatus, ExecutionKind};

    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // 1. Activate AI Coder in sidebar -> opens Custom Flow Canvas with Terminal hidden and no EDITOR tab
    let cmds = app.sidebar_host.activate_view("aicoder");
    for c in cmds {
        app.apply_sidebar_command(c);
    }
    app.focused = "sidebar".to_string();
    assert!(app.is_flow_canvas_active());
    assert!(app.flow_terminal_collapsed);
    assert!(!app.build_tab_bar_line(PRIMARY_PANE_ID, true).to_string().contains("EDITOR"));

    // 2. Sidebar AddFlow shortcuts with Shift modifiers and F2
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().cards.len(), 1);

    app.handle_key_event(KeyCode::Char('f'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().card_kind, CardKind::Loop);

    app.handle_key_event(KeyCode::Char('C'), KeyModifiers::SHIFT);
    assert!(app.active_flow_canvas().selected_card().unwrap().schedule.is_some());

    // Pressing 'n' while on a Loop adds an inner card inside that Loop; 'x' removes it; 'k' toggles back to Task
    let loop_id = app.active_flow_canvas().selected_card_id.clone().unwrap();
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().cards.len(), 1);
    assert_eq!(app.active_flow_canvas().get_card(&loop_id).unwrap().inner_cards.len(), 2);
    app.handle_key_event(KeyCode::Char('x'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().get_card(&loop_id).unwrap().inner_cards.len(), 1);
    app.active_flow_canvas_mut().selected_card_id = Some(loop_id.clone());
    app.handle_key_event(KeyCode::Char('k'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().card_kind, CardKind::Task);

    // F2 in AddFlow sidebar must NOT open file rename popup
    app.handle_key_event(KeyCode::F(2), KeyModifiers::empty());
    assert!(!app.rename_popup.is_visible);
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());

    // Shift+R in AddFlow sidebar enters card rename without opening file rename popup
    app.handle_key_event(KeyCode::Char('R'), KeyModifiers::SHIFT);
    assert!(!app.rename_popup.is_visible);
    assert!(app.active_flow_canvas().is_renaming());
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());

    // Shift+N creates a new flow in sidebar with 3 default tasks, Shift+F switches back to saved flow
    app.handle_key_event(KeyCode::Char('N'), KeyModifiers::SHIFT);
    assert_eq!(app.active_flow_canvas().cards.len(), 3);
    app.handle_key_event(KeyCode::Char('F'), KeyModifiers::SHIFT);
    assert!(!app.active_flow_canvas().cards.is_empty());

    // 3. Focus Flow Canvas via Tab -> tests all Flow Canvas shortcuts through VimaiApp::handle_key_event
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    // Add second card via 'n'
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().cards.len(), 2);

    // Edit selected card via 'e', type file, confirm with Enter
    app.handle_key_event(KeyCode::Char('e'), KeyModifiers::empty());
    assert!(app.active_flow_canvas().is_editing());
    for ch in "script.py".chars() {
        app.handle_key_event(KeyCode::Char(ch), KeyModifiers::empty());
    }
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(!app.active_flow_canvas().is_editing());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().prompt, "Run script.py");
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().payload_kind, CardPayloadKind::Program);

    // Rename selected card via F2 through VimaiApp (must NOT trigger file rename popup)
    app.handle_key_event(KeyCode::F(2), KeyModifiers::empty());
    assert!(!app.rename_popup.is_visible);
    assert!(app.active_flow_canvas().is_renaming());
    while !app.active_flow_canvas().rename_input.is_empty() {
        app.handle_key_event(KeyCode::Backspace, KeyModifiers::empty());
    }
    for ch in "Runner".chars() {
        app.handle_key_event(KeyCode::Char(ch), KeyModifiers::empty());
    }
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(!app.active_flow_canvas().is_renaming());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().title, "Runner");

    // Rename Flow via F3 and Shift+F2
    app.handle_key_event(KeyCode::F(3), KeyModifiers::empty());
    assert!(app.active_flow_canvas().is_renaming_flow());
    while !app.active_flow_canvas().flow_rename_input.is_empty() {
        app.handle_key_event(KeyCode::Backspace, KeyModifiers::empty());
    }
    for ch in "My Flow".chars() {
        app.handle_key_event(KeyCode::Char(ch), KeyModifiers::empty());
    }
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().flow_name, "My Flow");

    app.handle_key_event(KeyCode::F(2), KeyModifiers::SHIFT);
    assert!(app.active_flow_canvas().is_renaming_flow());
    app.handle_key_event(KeyCode::Esc, KeyModifiers::empty());
    assert!(!app.active_flow_canvas().is_renaming_flow());

    // Card kind / payload / cron toggles: k, i, f, t, C
    app.handle_key_event(KeyCode::Char('k'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().card_kind, CardKind::Condition);
    app.handle_key_event(KeyCode::Char('f'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().card_kind, CardKind::Loop);
    app.handle_key_event(KeyCode::Char('i'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().card_kind, CardKind::Condition);
    app.handle_key_event(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().payload_kind, CardPayloadKind::Prompt);
    app.handle_key_event(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().payload_kind, CardPayloadKind::Program);
    app.handle_key_event(KeyCode::Char('C'), KeyModifiers::SHIFT);
    assert!(app.active_flow_canvas().selected_card().unwrap().schedule.is_some());

    // Unlink ('u'), Link ('l'), DAG cycle rejection, Unlink ('u'), Rearrange ('a')
    // Adding Card 2 via 'n' keeps both Card 1 and Card 2 independent (Parallel, 0 edges).
    assert_eq!(app.active_flow_canvas().edges.len(), 0);
    assert_eq!(app.active_flow_canvas().selected_card().unwrap().execution_kind, ExecutionKind::Parallel);

    // Move Left to Card 1 and link ('l') -> asks Continue / New Session (default Continue Session)
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char('l'), KeyModifiers::empty());
    assert!(app.active_flow_canvas().is_selecting_link_session());
    assert_eq!(app.active_flow_canvas().link_session_index, 0);
    assert_eq!(app.active_flow_canvas().edges.len(), 0);
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(!app.active_flow_canvas().is_linking());
    assert_eq!(app.active_flow_canvas().edges.len(), 1);
    assert_eq!(app.active_flow_canvas().edges[0].session_mode, LinkSessionMode::Continue);

    // Move Right to Card 2: pressing 'l' would create a cycle Card 2 -> Card 1 and must be rejected.
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char('l'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().edges.len(), 1);

    // Move Left to Card 1, unlink ('u') -> 0 edges, then relink ('l' -> '2' + Enter for New Session) -> 1 edge, then unlink again
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char('u'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().edges.len(), 0);
    app.handle_key_event(KeyCode::Char('l'), KeyModifiers::empty());
    assert!(app.active_flow_canvas().is_selecting_link_session());
    app.handle_key_event(KeyCode::Char('2'), KeyModifiers::empty());
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().edges.len(), 1);
    assert_eq!(app.active_flow_canvas().edges[0].session_mode, LinkSessionMode::New);
    app.handle_key_event(KeyCode::Char('u'), KeyModifiers::empty());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
    assert_eq!(app.active_flow_canvas().edges.len(), 0);
    app.handle_key_event(KeyCode::Char('a'), KeyModifiers::empty());

    // Zoom (+, -, 0, ], [)
    app.handle_key_event(KeyCode::Char('+'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().zoom_level.percent, 110);
    app.handle_key_event(KeyCode::Char('-'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().zoom_level.percent, 100);
    app.handle_key_event(KeyCode::Char(']'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().zoom_level.percent, 110);
    app.handle_key_event(KeyCode::Char('['), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().zoom_level.percent, 100);
    app.handle_key_event(KeyCode::Char(']'), KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char('0'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().zoom_level.percent, 100);

    // Move card via Arrows / Shift+Arrows and Space grab / Enter drop
    let cur_id = app.active_flow_canvas().selected_card_id.clone().unwrap();
    let x0 = app.active_flow_canvas().get_card(&cur_id).unwrap().x;
    app.handle_key_event(KeyCode::Char(' '), KeyModifiers::empty());
    app.handle_key_event(KeyCode::Right, KeyModifiers::SHIFT);
    assert_eq!(app.active_flow_canvas().get_card(&cur_id).unwrap().x, x0 + 3);
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());

    // Run Card (Enter, not R) and Run Flow (r)
    app.handle_key_event(KeyCode::Char('R'), KeyModifiers::SHIFT);
    assert!(!matches!(app.active_flow_canvas().selected_card().unwrap().status, CardStatus::Running { .. }));
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(matches!(app.active_flow_canvas().selected_card().unwrap().status, CardStatus::Running { .. }));
    app.handle_key_event(KeyCode::Char('r'), KeyModifiers::empty());
    assert!(app.active_flow_canvas().is_running);

    // Delete cards ('x') and Delete empty flow ('D')
    app.handle_key_event(KeyCode::Char('x'), KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char('x'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().cards.len(), 0);
    app.handle_key_event(KeyCode::Char('D'), KeyModifiers::SHIFT);
    assert!(app.status_message.as_deref().unwrap_or_default().contains("deleted"));

    // NewFlow (Shift+N) & SwitchFlow (Shift+F) directly from Flow Canvas
    app.handle_key_event(KeyCode::Char('N'), KeyModifiers::SHIFT);
    assert!(app.is_flow_canvas_active());
    app.handle_key_event(KeyCode::Char('F'), KeyModifiers::SHIFT);
    assert!(app.is_flow_canvas_active());

    // Global Alt+z shows/hides terminal in flow mode & Tab into Terminal pane works when shown
    assert!(app.flow_terminal_collapsed);
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(!app.flow_terminal_collapsed);
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(app.flow_terminal_collapsed);
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert!(!app.flow_terminal_collapsed);

    app.active_flow_canvas_mut().cards.clear();
    app.active_flow_canvas_mut().selected_card_id = None;
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert_eq!(app.focused, SECONDARY_PANE_ID.to_string());

    // Alt+z on visible Terminal pane maximizes/restores it
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert_eq!(app.maximized_pane, Some(SECONDARY_PANE_ID));
    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT);
    assert_eq!(app.maximized_pane, None);
}
