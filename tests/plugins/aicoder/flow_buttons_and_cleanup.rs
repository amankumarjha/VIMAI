use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::aicoder::openai::AiCoderSection;
use vimai::plugins::aicoder::AiCoderPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn aicoder_add_flow_button_creates_multiple_flows_on_multiple_clicks() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Initial click on [1] Add Flow switches to Add Flow
    // Start from Ask section to test switching into Add Flow
    plugin.active_section = AiCoderSection::Ask;
    plugin.selected = 4;

    let rendered1 = plugin.render_lines(40);
    let row1 = rendered1.iter().position(|l| l.contains("[1] Flow") || l.contains("[1] Add Flow")).unwrap();
    let cmds1 = plugin.handle_click_at(row1, 0, &cfg);
    assert!(cmds1.iter().any(|c| matches!(c, SidebarCommand::OpenCustomFlowCanvas)));
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    // Flow 1: Add a card
    plugin.custom_flow_workflow.add_condition_card("flow 1 condition", CardPayloadKind::Prompt);
    let flow1_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Second click on [1] Flow button MUST create a second flow!
    let rendered2 = plugin.render_lines(40);
    let row1_second = rendered2.iter().position(|l| l.contains("[1] Flow") || l.contains("[1] Add Flow")).unwrap();
    let cmds2 = plugin.handle_click_at(row1_second, 0, &cfg);
    assert!(cmds2.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Created new flow"),
        _ => false,
    }));
    let flow2_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    assert_ne!(flow1_name, flow2_name, "Second click should produce a distinct second flow filename");
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 0, "Second flow starts empty with 0 cards");

    // Flow 2: Add two cards
    plugin.custom_flow_workflow.add_loop_card("flow 2 loop", CardPayloadKind::Program);
    plugin.custom_flow_workflow.add_condition_card("flow 2 cond", CardPayloadKind::Program);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 2);

    // Third click on [1] Flow button MUST create a third flow!
    let rendered3 = plugin.render_lines(40);
    let row1_third = rendered3.iter().position(|l| l.contains("[1] Flow") || l.contains("[1] Add Flow")).unwrap();
    let cmds3 = plugin.handle_click_at(row1_third, 0, &cfg);
    assert!(cmds3.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Created new flow"),
        _ => false,
    }));
    let flow3_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    assert_ne!(flow2_name, flow3_name);
    assert_ne!(flow1_name, flow3_name);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 0);

    // Verify flow 1 and flow 2 exist, while empty flow 3 is not saved until a card is added
    let flows_dir = dir.path().join("flows");
    assert!(flows_dir.join(&flow1_name).exists(), "Flow 1 file exists");
    assert!(flows_dir.join(&flow2_name).exists(), "Flow 2 file exists");
    assert!(!flows_dir.join(&flow3_name).exists(), "Empty Flow 3 file must not be saved");
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 2);

    // Adding a card to Flow 3 saves it on disk
    plugin.custom_flow_workflow.add_condition_card("flow 3 cond", CardPayloadKind::Prompt);
    assert!(flows_dir.join(&flow3_name).exists(), "Flow 3 file exists after adding card");
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 3);
}

#[test]
fn aicoder_add_flow_explicit_option_buttons_create_and_switch_flows() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);

    // Add card to first flow
    plugin.custom_flow_workflow.add_condition_card("cond a", CardPayloadKind::Prompt);
    let flow1_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Click on explicit option "[+ Flow]" in the sidebar
    let rendered = plugin.render_lines(40);
    let add_flow_btn_row = rendered.iter().position(|l| l.contains("[+ Flow]") || l.contains("[+ Add Flow]")).expect("Should find [+ Flow] option button");
    let flow1_row = rendered.iter().position(|l| l.contains(&flow1_name)).expect("Should find flow 1 in sidebar");
    assert_eq!(add_flow_btn_row + 1, flow1_row, "[+ Flow] should be just above flow list");
    let click_cmds = plugin.handle_click_at(add_flow_btn_row, 0, &cfg);
    assert!(click_cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Created new flow"),
        _ => false,
    }));
    let flow2_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    assert_ne!(flow1_name, flow2_name);

    // Add card to flow 2
    plugin.custom_flow_workflow.add_loop_card("loop b", CardPayloadKind::Program);

    // Reset to [1] Flow to test navigation down from top
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0);

    // Down arrow once selects [+ Flow] (index 1)
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);

    // Down arrow again selects first flow (flow 2, index 2)
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow2_name.as_str()));

    // Down arrow again reaches older flow 1
    let switch_cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert!(switch_cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("flow"),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow1_name.as_str()));

    // Switch back up to flow 2 using Up arrow key
    let switch_cmds2 = plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert!(switch_cmds2.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("flow"),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow2_name.as_str()));

    // Click on flow 1 in the rendered list on the left side to switch directly
    let rendered2 = plugin.render_lines(40);
    let flow1_row = rendered2.iter().position(|l| l.contains(&flow1_name)).expect("Should find flow1 in rendered list");
    let click_flow1 = plugin.handle_click_at(flow1_row, 0, &cfg);
    assert!(click_flow1.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Loaded flow") && msg.contains(&flow1_name),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow1_name.as_str()));
}

#[test]
fn test_custom_flow_does_not_save_zero_card_flows_and_cleans_up_empty_files() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);

    // Initial state: blank canvas with 0 cards
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 0);
    plugin.custom_flow_workflow.autosave();

    let flows_dir = dir.path().join("flows");
    let count_json = || {
        if !flows_dir.exists() {
            0
        } else {
            std::fs::read_dir(&flows_dir)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|ext| ext == "json"))
                .count()
        }
    };

    // No files should be saved for 0 cards
    assert_eq!(count_json(), 0);
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 0);

    // Creating a new flow starts empty (0 cards) and is NOT saved on disk
    plugin.custom_flow_workflow.new_flow();
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 0);
    assert_eq!(count_json(), 0);
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 0);

    // Add a card -> saved as 1 file with 1 card
    plugin.custom_flow_workflow.add_condition_card("cond a", CardPayloadKind::Prompt);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 1);
    assert_eq!(count_json(), 1);
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 1);

    // If user deletes all cards (0 cards left) -> autosave cleans it up
    while !plugin.custom_flow_workflow.canvas.cards.is_empty() {
        plugin.custom_flow_workflow.canvas.delete_selected();
    }
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 0);
    plugin.custom_flow_workflow.autosave();
    assert_eq!(count_json(), 0);
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 0);
}

#[test]
fn moving_away_from_empty_flow_deletes_its_file() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);
    let flows_dir = dir.path().join("flows");

    // 1. Moving away via update_navigation_selection (to Summarize) deletes an empty flow file
    plugin.custom_flow_workflow.add_condition_card("temp a", CardPayloadKind::Prompt);
    let flow_a = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    assert!(flows_dir.join(&flow_a).exists());
    plugin.custom_flow_workflow.canvas.cards.clear();
    plugin.update_navigation_selection(plugin.index_for_section(AiCoderSection::Summarize));
    assert!(!flows_dir.join(&flow_a).exists());
    assert!(plugin.custom_flow_workflow.saved_flows.is_empty());

    // 2. Moving away via on_deactivated deletes an empty flow file
    plugin.custom_flow_workflow.new_flow();
    plugin.custom_flow_workflow.add_condition_card("temp b", CardPayloadKind::Prompt);
    let flow_b = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    assert!(flows_dir.join(&flow_b).exists());
    plugin.custom_flow_workflow.canvas.cards.clear();
    let _ = plugin.on_deactivated();
    assert!(!flows_dir.join(&flow_b).exists());
    assert!(plugin.custom_flow_workflow.saved_flows.is_empty());

    // 3. Moving away via close_flow_canvas in VimaiApp deletes an empty flow file
    let mut app = vimai::app::VimaiApp::new(dir.path()).unwrap();
    for c in app.sidebar_host.activate_view("aicoder") {
        app.apply_sidebar_command(c);
    }
    let flow_c = {
        let aicoder = app.sidebar_host.get_plugin_mut("aicoder").unwrap();
        aicoder
            .custom_flow_canvas_mut()
            .unwrap()
            .add_condition_card("temp c", CardPayloadKind::Prompt);
        aicoder.autosave_custom_flow();
        aicoder.custom_flow_canvas_mut().unwrap().cards.clear();
        std::fs::read_dir(&flows_dir)
            .unwrap()
            .flatten()
            .next()
            .unwrap()
            .path()
    };
    assert!(flow_c.exists());
    app.close_flow_canvas();
    assert!(!flow_c.exists());

    // 4. Attempting to switch_to_flow a stale empty JSON file removes it and returns false
    let stale_empty = flows_dir.join("stale_empty.json");
    std::fs::write(
        &stale_empty,
        r#"{"name":"Empty","created_at_utc":"2026-12-27T00:00:00Z","updated_at_utc":"2026-12-27T00:00:00Z","cards":[],"edges":[]}"#,
    )
    .unwrap();
    assert!(!plugin.custom_flow_workflow.switch_to_flow("stale_empty.json"));
    assert!(!stale_empty.exists());
}
