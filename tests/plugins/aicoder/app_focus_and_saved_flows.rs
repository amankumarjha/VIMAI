use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::aicoder::AiCoderPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn test_aicoder_focus_stays_in_nav_bar_until_enter_pressed_on_add_flow() {
    let dir = tempdir().unwrap();
    let mut app = vimai::app::VimaiApp::new(dir.path()).unwrap();

    // 1. Focus is in sidebarNav
    app.focused = "sidebarNav".to_string();

    // Activate aicoder view
    let cmds = app.sidebar_host.activate_view("aicoder");
    for c in cmds {
        app.apply_sidebar_command(c);
    }

    // Canvas is active, but cursor MUST stay in nav bar (sidebarNav)!
    assert!(app.is_flow_canvas_active());
    assert_eq!(app.focused, "sidebarNav", "Cursor must stay in sidebarNav by default");

    // 2. Press Down arrow from sidebarNav into sidebar menu
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar", "Down arrow moves cursor into sidebar menu, not canvas");

    // 3. Arrow Down/Up inside sidebar keeps focus in sidebar
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar", "Moving down in sidebar keeps focus in sidebar");

    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar", "Moving up to Add Flow keeps focus in sidebar");

    // 4. Press Enter on Add Flow -> sends cursor to Canvas (PRIMARY_PANE_ID)!
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert_eq!(app.focused, vimai::app::PRIMARY_PANE_ID.to_string(), "Pressing Enter on Add Flow must send cursor to Canvas");
}

#[test]
fn test_arrow_keys_only_navigation_across_ui_and_aicoder() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let mut app = vimai::app::VimaiApp::new(dir.path()).unwrap();

    // 1. Start in sidebarNav
    app.focused = "sidebarNav".to_string();

    // Activate aicoder view
    let cmds = app.sidebar_host.activate_view("aicoder");
    for c in cmds {
        app.apply_sidebar_command(c);
    }
    assert_eq!(app.focused, "sidebarNav");

    // 2. Press Down arrow from sidebarNav to enter sidebar menu
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // 3. Press Up arrow when on Add Flow -> returns to sidebarNav!
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");

    // 4. Press Down arrow again to enter sidebar
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // 5. Press Enter on Add Flow -> moves focus to Flow Canvas
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert_eq!(app.focused, vimai::app::PRIMARY_PANE_ID.to_string());
    assert!(app.is_flow_canvas_active());

    // Setup cards in canvas
    let canvas = app.active_flow_canvas_mut();
    canvas.cards.clear();
    canvas.edges.clear();
    let c1 = canvas.add_custom_card_with_kind("Card 1", vimai::flow_canvas::card::CardKind::Task, CardPayloadKind::Prompt);
    let c2 = canvas.add_custom_card_with_kind("Card 2", vimai::flow_canvas::card::CardKind::Task, CardPayloadKind::Prompt);
    canvas.selected_card_id = Some(c1.clone());

    // 6. Press Right arrow in Canvas -> navigates to c2 without moving c1
    let init_x = app.active_flow_canvas_mut().get_card(&c1).unwrap().x;
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, vimai::app::PRIMARY_PANE_ID.to_string());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some(c2.as_str()));
    assert_eq!(app.active_flow_canvas().get_card(&c1).unwrap().x, init_x);

    // 7. Press Left arrow in Canvas -> navigates back to c1 without leaving pane
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, vimai::app::PRIMARY_PANE_ID.to_string());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some(c1.as_str()));
    assert_eq!(app.active_flow_canvas().get_card(&c1).unwrap().x, init_x);

    // 8. In Canvas, Left arrow wraps across cards without jumping to sidebar
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, vimai::app::PRIMARY_PANE_ID.to_string());
    assert_eq!(app.active_flow_canvas().selected_card_id.as_deref(), Some(c2.as_str()));

    // 8b. When terminal is hidden in flow mode, Tab skips it; Alt+z shows terminal and Tab visits it:
    assert!(app.flow_terminal_collapsed);
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty()); // skips hidden terminal -> sidebarNav
    assert_eq!(app.focused, "sidebarNav");
    app.handle_key_event(KeyCode::BackTab, KeyModifiers::SHIFT); // back to Flow Canvas
    assert_eq!(app.focused, vimai::app::PRIMARY_PANE_ID.to_string());

    app.handle_key_event(KeyCode::Char('z'), KeyModifiers::ALT); // Alt+z shows terminal
    assert!(!app.flow_terminal_collapsed);
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty()); // to terminal
    assert_eq!(app.focused, vimai::app::SECONDARY_PANE_ID.to_string());
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty()); // to sidebarNav
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty()); // to sidebar
    assert_eq!(app.focused, "sidebar");

    // 9. Press Down arrow in sidebar -> moves to Summarize
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // 10. Press Up arrow in sidebar -> moves back to Add Flow
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebar");

    // 11. Press Up arrow again from Add Flow -> returns to sidebarNav!
    app.handle_key_event(KeyCode::Up, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");

    // 12. In sidebarNav, Left/Right arrow navigates toolbar icons without changing focus
    let cur_plugin = app.sidebar_host.get_active_view_id().to_string();
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    assert_ne!(app.sidebar_host.get_active_view_id(), cur_plugin);

    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.focused, "sidebarNav");
    assert_eq!(app.sidebar_host.get_active_view_id(), cur_plugin);
}

#[test]
fn test_reaching_older_saved_flows_and_editing_in_canvas() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Create flow 1 with card
    plugin.custom_flow_workflow.add_condition_card("task 1", CardPayloadKind::Prompt);
    let flow1_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Create flow 2 with card
    plugin.custom_flow_workflow.new_flow();
    plugin.custom_flow_workflow.add_condition_card("cond 2", CardPayloadKind::Prompt);
    let flow2_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Create flow 3 with card
    plugin.custom_flow_workflow.new_flow();
    plugin.custom_flow_workflow.add_loop_card("loop 3", CardPayloadKind::Program);
    let flow3_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Verify 3 flows are saved and sorted newest to oldest: [flow3, flow2, flow1]
    plugin.custom_flow_workflow.refresh_saved_flows();
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 3);
    assert_eq!(plugin.custom_flow_workflow.saved_flows[0].filename, flow3_name);
    assert_eq!(plugin.custom_flow_workflow.saved_flows[1].filename, flow2_name);
    assert_eq!(plugin.custom_flow_workflow.saved_flows[2].filename, flow1_name);

    // Initial active flow is flow 3 (newest)
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow3_name.as_str()));

    // Verify Saved Flows list is rendered right below [1] Flow
    let rendered = plugin.render_lines(40);
    assert!(rendered.iter().take(20).any(|l| l.contains("[1] Flow")), "Flow section should be visible near the top");
    assert!(rendered.iter().take(20).any(|l| l.contains(&flow1_name)), "Older flow 1 must be visible in top lines of sidebar");
    assert!(rendered.iter().take(20).any(|l| l.contains(&flow2_name)), "Older flow 2 must be visible in top lines of sidebar");
    assert!(rendered.iter().take(20).any(|l| l.contains(&flow3_name)), "Flow 3 must be visible in top lines of sidebar");

    // 1. Press Down arrow once: reaches [+ Flow]!
    let _down_add = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);

    // 2. Press Down arrow again: reaches first flow (flow 3)!
    let cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow3_name.as_str()));
    assert!(cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("flow") || msg.contains("Loaded flow") || msg.contains("Switched to flow"),
        _ => false,
    }));

    // 3. Press Down arrow again: reaches older flow 2!
    let cmds2 = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow2_name.as_str()));
    assert!(cmds2.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("flow") || msg.contains("Loaded flow") || msg.contains("Switched to flow"),
        _ => false,
    }));

    // 4. Press Down arrow again: reaches oldest flow 1!
    let cmds3 = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 4);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow1_name.as_str()));
    assert!(cmds3.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("flow") || msg.contains("Loaded flow") || msg.contains("Switched to flow"),
        _ => false,
    }));

    // 4. Press Enter on flow 1: moves to Canvas to edit it!
    let enter_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(enter_cmds.contains(&SidebarCommand::FocusEditor), "Enter on flow must move to Canvas (FocusEditor) to edit");
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 1);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards[0].prompt, "task 1");

    // 5. Press Up arrow: moves back up to flow 2!
    let _up_cmds = plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow2_name.as_str()));

    // 6. Press Up arrow again: moves back up to flow 3!
    let _up_cmds2 = plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow3_name.as_str()));

    // 7. Press Enter on flow 3: moves to Canvas to edit it!
    let enter_cmds3 = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(enter_cmds3.contains(&SidebarCommand::FocusEditor));
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 4);
    assert!(
        plugin
            .custom_flow_workflow
            .canvas
            .cards
            .iter()
            .any(|c| c.prompt == "loop 3"),
        "Expected flow 3 to contain card 'loop 3'"
    );
}
