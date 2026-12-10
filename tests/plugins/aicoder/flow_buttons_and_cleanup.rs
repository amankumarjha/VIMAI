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
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 3, "Second flow starts with 3 default tasks");

    // Flow 2: Add two cards
    plugin.custom_flow_workflow.add_loop_card("flow 2 loop", CardPayloadKind::Program);
    plugin.custom_flow_workflow.add_condition_card("flow 2 cond", CardPayloadKind::Program);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 5);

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
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 3);

    // Verify flow 1, flow 2, and flow 3 files exist in flows/ directory (3 default tasks autosaved)
    let flows_dir = dir.path().join("flows");
    assert!(flows_dir.join(&flow1_name).exists(), "Flow 1 file exists");
    assert!(flows_dir.join(&flow2_name).exists(), "Flow 2 file exists");
    assert!(flows_dir.join(&flow3_name).exists(), "Flow 3 file exists with 3 default tasks");
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 3);

    // Adding a card to Flow 3 keeps it saved on disk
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
                .filter(|e| e.path().extension().map_or(false, |ext| ext == "json"))
                .count()
        }
    };

    // No files should be saved for 0 cards
    assert_eq!(count_json(), 0);
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 0);

    // Creating a new flow populates 3 default tasks and autosaves it
    plugin.custom_flow_workflow.new_flow();
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 3);
    assert_eq!(count_json(), 1);
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 1);

    // Add another card -> still saved as 1 file with 4 cards
    plugin.custom_flow_workflow.add_condition_card("cond a", CardPayloadKind::Prompt);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 4);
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
