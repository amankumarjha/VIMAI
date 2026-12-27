use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;

use vimai::app::types::PRIMARY_PANE_ID;
use vimai::app::VimaiApp;
use vimai::flow_canvas::engine::{AgentFlowCanvas, CanvasAction, ZoomLevel};
use vimai::flow_canvas::render::render_canvas;

#[test]
fn test_vimai_app_flow_canvas_tab_integration() {
    use vimai::app::TabClickAction;

    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // Initially Flow Canvas is inactive -> shows both EDITOR and FLOW tabs
    assert!(!app.is_flow_canvas_active());
    let inactive_tabs = app.build_tab_bar_line(PRIMARY_PANE_ID, true).to_string();
    assert!(inactive_tabs.contains("1: EDITOR"));
    assert!(inactive_tabs.contains("2: FLOW"));

    // Open Flow Canvas -> hides EDITOR tab, shows only FLOW tab and [+]
    app.open_flow_canvas();
    assert!(app.is_flow_canvas_active());
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    let tabs_line = app.build_tab_bar_line(PRIMARY_PANE_ID, true);
    let text = tabs_line.to_string();
    assert!(!text.contains("EDITOR"), "Editor tab must be hidden in flow mode: {}", text);
    assert!(text.contains("* 1: FLOW"));
    assert!(text.contains("[+]"));

    // Click hit-testing matches [* 1: FLOW] and [+]
    let rect = Rect::new(20, 0, 80, 20);
    assert_eq!(app.find_tab_click_action(PRIMARY_PANE_ID, rect, 24), Some(TabClickAction::SelectFlowCanvas));
    assert_eq!(app.find_tab_click_action(PRIMARY_PANE_ID, rect, 35), Some(TabClickAction::NewTab(PRIMARY_PANE_ID)));

    // Close Flow Canvas -> EDITOR tab returns
    app.close_flow_canvas();
    assert!(!app.is_flow_canvas_active());
    assert!(app.build_tab_bar_line(PRIMARY_PANE_ID, true).to_string().contains("1: EDITOR"));

    // Toggle Flow Canvas
    app.toggle_flow_canvas();
    assert!(app.is_flow_canvas_active());
    assert!(!app.build_tab_bar_line(PRIMARY_PANE_ID, true).to_string().contains("EDITOR"));
}

#[test]
fn test_simultaneous_chat_in_sidebar_and_flow_canvas_in_editor() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    // 1. Activate AiCoder plugin in sidebar
    app.sidebar_host.activate_view("aicoder");

    // 2. Select Add Flow (Item 0)
    let cmds = if let Some(plugin) = app.sidebar_host.get_active_view_mut() {
        plugin.execute_by_index(0, &app.config)
    } else {
        panic!("aicoder view not active");
    };

    // Verify OpenCustomFlowCanvas is commanded so Editor area displays Flow Canvas
    assert!(cmds.contains(&vimai::plugins::SidebarCommand::OpenCustomFlowCanvas));
    for cmd in cmds {
        app.apply_sidebar_command(cmd);
    }

    // Verify Flow Canvas is active in Editor (Pane 1)
    assert!(app.is_flow_canvas_active());

    // 3. Simultaneously verify Sidebar renders the Flow interface (new flow starts blank with 0 cards)
    assert!(app.active_flow_canvas().cards.is_empty());
    let sidebar_lines = app.sidebar_host.render_active_lines(40);
    assert!(sidebar_lines.iter().any(|l| l.contains("Flow")));
    assert!(sidebar_lines
        .iter()
        .any(|l| l.to_lowercase().contains("blank") || l.to_lowercase().contains("0 cards")));

    // 4. Simultaneously verify Editor Area (Pane 1) renders the Flow Canvas toolbar
    let editor_area = Rect::new(0, 0, 120, 35);
    let canvas_lines = render_canvas(app.active_flow_canvas(), editor_area);
    let combined_canvas: String = canvas_lines.iter().map(|l| l.to_string()).collect();
    assert!(combined_canvas.contains("Run Flow (r)"));
    assert!(combined_canvas.contains("New Card"));

    // 5. Add a card and verify RunFlowPipeline triggers execution
    app.active_flow_canvas_mut().add_custom_card_with_details(
        "echo ok",
        vimai::flow_canvas::card::ExecutionKind::Parallel,
    );
    app.apply_sidebar_command(vimai::plugins::SidebarCommand::RunFlowPipeline);
    assert!(app.active_flow_canvas().is_running);
}

#[test]
fn test_flow_canvas_removes_redundant_words() {
    let canvas = AgentFlowCanvas::new_default_dag();
    let area = Rect::new(0, 0, 140, 40);
    let lines = render_canvas(&canvas, area);
    let combined: String = lines.iter().map(|l| l.to_string()).collect();

    // Verify intuitive words like Policy:, Data:, (In), (Out), Pending execution, Verified & Safe Contract, etc. are NOT rendered
    assert!(!combined.contains("Policy:"), "Expected no redundant 'Policy:' label");
    assert!(!combined.contains("Data:"), "Expected no redundant 'Data:' label");
    assert!(!combined.contains("(In)"), "Expected no redundant '(In)' label");
    assert!(!combined.contains("(Out)"), "Expected no redundant '(Out)' label");
    assert!(!combined.contains("Pending execution"), "Expected no 'Pending execution'");
    assert!(!combined.contains("Verified & Safe Contract"), "Expected no 'Verified & Safe Contract'");
    assert!(!combined.contains("Custom agent sub-routine"), "Expected no 'Custom agent sub-routine'");

    // Essential title and pin glyphs are cleanly rendered
    assert!(combined.contains("Specification"));
    assert!(combined.contains("●")); // Clean pin glyphs
}

#[test]
fn test_flow_canvas_zoom_in_and_out() {
    let mut canvas = AgentFlowCanvas::new_default_dag();
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);
    assert_eq!(canvas.cards[0].width, 30);
    assert_eq!(canvas.cards[0].height, 6);

    // 1. Zoom Out to 90%
    let action_out = canvas.zoom_out();
    assert_eq!(canvas.zoom_level.percent, 90);
    assert!(matches!(action_out, CanvasAction::StatusMessage(msg) if msg.contains("90%")));
    assert_eq!(canvas.cards[0].width, 27);
    assert_eq!(canvas.cards[0].height, 5);

    // 2. Zoom Out all the way to 10% (minimum zoom, 10% step increments)
    for _ in 0..8 {
        canvas.zoom_out();
    }
    assert_eq!(canvas.zoom_level.percent, 10);
    assert_eq!(canvas.cards[0].width, 8);
    assert_eq!(canvas.cards[0].height, 3);
    // At 10% zoom, micro cards still render without disappearing (ch >= 3)
    let area = Rect::new(0, 0, 140, 40);
    let lines = render_canvas(&canvas, area);
    let combined: String = lines.iter().map(|l| l.to_string()).collect();
    assert!(combined.contains("●"));

    // 3. Zoom In back to 100%
    for _ in 0..9 {
        canvas.zoom_in();
    }
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);
    assert_eq!(canvas.cards[0].width, 30);
    assert_eq!(canvas.cards[0].height, 6);

    // 4. Zoom In up to 200% (maximum zoom)
    for _ in 0..10 {
        canvas.zoom_in();
    }
    assert_eq!(canvas.zoom_level.percent, 200);
    assert_eq!(canvas.cards[0].width, 60);
    assert_eq!(canvas.cards[0].height, 12);

    // 5. Keyboard shortcuts: '-' zooms out, '+' zooms in, '0' resets to 100%
    canvas.handle_key(KeyCode::Char('0'), KeyModifiers::empty());
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);
    assert_eq!(canvas.cards[0].width, 30);
    assert_eq!(canvas.cards[0].height, 6);

    canvas.handle_key(KeyCode::Char('-'), KeyModifiers::empty());
    assert_eq!(canvas.zoom_level.percent, 90);

    canvas.handle_key(KeyCode::Char('+'), KeyModifiers::empty());
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);

    // 6. Toolbar hit testing for Zoom buttons
    let lines = render_canvas(&canvas, area);
    let (zin_x, zin_y) = (0..5).find_map(|row| lines[row].to_string().find("Zoom+").map(|c| (c as u16, row as u16))).unwrap();
    let (zout_x, zout_y) = (0..5).find_map(|row| lines[row].to_string().find("Zoom-").map(|c| (c as u16, row as u16))).unwrap();
    let (z100_x, z100_y) = (0..5).find_map(|row| lines[row].to_string().find("100%").map(|c| (c as u16, row as u16))).unwrap();

    let zoom_in_action = canvas.handle_mouse_down(zin_x, zin_y, area);
    assert_eq!(canvas.zoom_level.percent, 110);
    assert!(matches!(zoom_in_action, CanvasAction::StatusMessage(_)));

    let zoom_out_action = canvas.handle_mouse_down(zout_x, zout_y, area);
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);
    assert!(matches!(zoom_out_action, CanvasAction::StatusMessage(_)));

    canvas.handle_mouse_down(zin_x, zin_y, area); // Zoom in first
    let reset_action = canvas.handle_mouse_down(z100_x, z100_y, area);
    assert_eq!(canvas.zoom_level, ZoomLevel::Normal);
    assert!(matches!(reset_action, CanvasAction::StatusMessage(_)));
}
