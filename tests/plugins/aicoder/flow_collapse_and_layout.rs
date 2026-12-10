use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::aicoder::openai::AiCoderSection;
use vimai::plugins::aicoder::AiCoderPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn test_flow_rename_and_spacebar_collapsible_like_folder() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Create 2 saved flows
    plugin.custom_flow_workflow.add_condition_card("flow 1 task", CardPayloadKind::Prompt);
    let flow1_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    plugin.custom_flow_workflow.new_flow();
    plugin.custom_flow_workflow.add_loop_card("flow 2 loop", CardPayloadKind::Program);
    let flow2_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    plugin.custom_flow_workflow.refresh_saved_flows();
    assert_eq!(plugin.custom_flow_workflow.saved_flows.len(), 2);

    // 1. By default, Flow is expanded (like an open folder)
    assert!(plugin.custom_flow_workflow.is_expanded);
    let lines_expanded = plugin.render_lines(40);
    assert!(lines_expanded.iter().any(|l| l.contains("▾") && l.contains("[1] Flow")), "Should show expanded arrow ▾ on [1] Flow");
    assert!(lines_expanded.iter().any(|l| l.contains(&flow1_name)), "Existing flow 1 must be listed");
    assert!(lines_expanded.iter().any(|l| l.contains(&flow2_name)), "Existing flow 2 must be listed");

    // Also verify styled lines show ▾ and [1] Flow
    let styled_lines = plugin.render_styled_lines(40);
    let styled_text: String = styled_lines.iter().map(|l| format!("{:?}", l)).collect::<Vec<_>>().join("\n");
    assert!(styled_text.contains("▾"), "Styled lines should contain ▾ indicator");
    assert!(styled_text.contains("[1] Flow"), "Styled lines should show [1] Flow");

    // 2. Press Spacebar on Flow -> collapses it like a folder!
    let collapse_cmds = plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert!(!plugin.custom_flow_workflow.is_expanded, "Flow must be collapsed");
    assert!(collapse_cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Flow collapsed"),
        _ => false,
    }));

    // In collapsed state, arrow changes to ▸ and list of existing flows is hidden
    let lines_collapsed = plugin.render_lines(40);
    assert!(lines_collapsed.iter().any(|l| l.contains("▸") && l.contains("[1] Flow")), "Should show collapsed arrow ▸ on [1] Flow");
    assert!(!lines_collapsed.iter().any(|l| l.contains(&flow1_name)), "Existing flow 1 must be hidden when collapsed");
    assert!(!lines_collapsed.iter().any(|l| l.contains("●") || l.contains("○")), "Flow bullet indicators must be hidden when collapsed");

    // When collapsed, pressing Down arrow moves directly to [2] Summarize
    let _down_collapsed = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1, "Down arrow when collapsed must jump straight to [2] Summarize");
    assert_eq!(plugin.active_section, AiCoderSection::Summarize);

    // Pressing Up arrow moves back up to [1] Flow
    let _up_collapsed = plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0, "Up arrow when collapsed must return directly to [1] Flow");
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    // 3. Press Spacebar again -> expands Flow back!
    let expand_cmds = plugin.handle_key(KeyCode::Char(' '), KeyModifiers::empty(), &cfg);
    assert!(plugin.custom_flow_workflow.is_expanded, "Flow must be expanded again");
    assert!(expand_cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Flow expanded"),
        _ => false,
    }));

    // In expanded state, arrow changes back to ▾ and list of existing flows is visible
    let lines_re_expanded = plugin.render_lines(40);
    assert!(lines_re_expanded.iter().any(|l| l.contains("▾") && l.contains("[1] Flow")), "Should show expanded arrow ▾ on [1] Flow");
    assert!(lines_re_expanded.iter().any(|l| l.contains(&flow1_name)));
    assert!(lines_re_expanded.iter().any(|l| l.contains(&flow2_name)));

    // When expanded, pressing Down arrow once selects [+ Flow]
    let _down_to_add_flow = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1);

    // Pressing Down arrow again switches into first saved flow (flow 2)
    let _down_expanded = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow2_name.as_str()));

    // Pressing Down arrow again switches into older saved flow (flow 1)
    let _down_expanded2 = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 3);
    assert_eq!(plugin.custom_flow_workflow.current_flow_filename.as_deref(), Some(flow1_name.as_str()));

    // Pressing Enter on flow 1 sends to Canvas (FocusEditor) to edit it
    let enter_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(enter_cmds.contains(&SidebarCommand::FocusEditor), "Enter must focus Canvas to edit flow");
}

#[test]
fn test_down_arrow_navigates_to_add_flow_and_no_duplicate_below() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Create a saved flow so that saved_flows is not empty
    plugin.custom_flow_workflow.add_condition_card("card A", CardPayloadKind::Prompt);
    let initial_flow = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Start at [1] Flow (selected = 0)
    plugin.selected = 0;
    plugin.active_section = AiCoderSection::AddFlow;

    let lines0 = plugin.render_lines(40);
    assert!(lines0.iter().any(|l| l.contains("> ▾ [1] Flow") || l.contains("> [1] Flow")));
    assert!(lines0.iter().any(|l| l.contains("  [+ Flow]")));

    // Verify there is only exactly ONE [+ Flow] rendered anywhere in the entire output!
    let count_add_flow = lines0.iter().filter(|l| l.contains("[+ Flow]")).count();
    assert_eq!(count_add_flow, 1, "There must be exactly ONE [+ Flow] in the sidebar, not a second one below");

    // Press Down arrow -> MUST move cursor to [+ Flow] (selected = 1)
    let _down_cmds = plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1, "Down arrow from [1] Flow must move to [+ Flow]");
    let lines1 = plugin.render_lines(40);
    assert!(lines1.iter().any(|l| l.contains(">   [+ Flow]") || l.contains("> [+ Flow]")), "Cursor > must be on [+ Flow]");

    // Pressing Enter while on [+ Flow] -> creates a new flow!
    let enter_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(enter_cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Created new flow"),
        _ => false,
    }));
    let new_flow = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    assert_ne!(initial_flow, new_flow);

    // From [+ Flow], pressing Down arrow moves to the first saved flow (selected = 2)
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 2, "Down arrow from [+ Flow] must move to first saved flow");

    // From first saved flow, pressing Up arrow moves back up to [+ Flow] (selected = 1)
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 1, "Up arrow from first saved flow must return to [+ Flow]");

    // Pressing Up arrow again moves back up to [1] Flow (selected = 0)
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected, 0, "Up arrow from [+ Flow] must return to [1] Flow");
}

#[test]
fn test_flow_details_removed_below_ask_button() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Create a flow with 1 card
    plugin.active_section = AiCoderSection::AddFlow;
    plugin.custom_flow_workflow.add_condition_card("my test card", CardPayloadKind::Prompt);
    let flow_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // 1. Plain text lines verification
    let lines = plugin.render_lines(40);
    let ask_pos = lines.iter().position(|l| l.contains("[5] Ask")).expect("Should find [5] Ask button");

    let lines_above_ask = &lines[..=ask_pos];
    let lines_below_ask = &lines[ask_pos + 1..];

    // Flow filename should appear above Ask (in the flow list under [1] Flow)
    assert!(lines_above_ask.iter().any(|l| l.contains(&flow_name)), "Flow filename must appear in the flow list under [1] Flow");

    // Flow filename must NOT appear below Ask button
    assert!(!lines_below_ask.iter().any(|l| l.contains(&flow_name)), "Flow filename must NOT appear below Ask button");
    assert!(!lines_below_ask.iter().any(|l| l.starts_with("Flow [")), "Flow [name] must NOT appear below Ask button");

    // Cards, wires count, and status with flow name must NOT appear below Ask
    assert!(!lines_below_ask.iter().any(|l| l.contains("Cards (")), "Cards count must NOT appear below Ask button");
    assert!(!lines_below_ask.iter().any(|l| l.contains("Wires (")), "Wires count must NOT appear below Ask button");

    // Active card and connection must NOT appear below Ask
    assert!(!lines_below_ask.iter().any(|l| l.contains("Active Card:")), "Active Card must NOT appear below Ask button");
    assert!(!lines_below_ask.iter().any(|l| l.contains("Connection:")), "Connection must NOT appear below Ask button");

    // Card prompt should be visible below Ask
    assert!(lines_below_ask.iter().any(|l| l.contains("Card") && l.contains("Prompt")), "Card Prompt should be visible below Ask button");

    // 2. Styled lines verification
    let styled_lines = plugin.render_styled_lines(40);
    let styled_text: Vec<String> = styled_lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|s| s.content.as_ref())
                .collect::<Vec<_>>()
                .join("")
        })
        .collect();

    let styled_ask_pos = styled_text.iter().position(|l| l.contains("[5] Ask")).expect("Should find [5] Ask in styled lines");
    let styled_below_ask = &styled_text[styled_ask_pos + 1..];

    assert!(!styled_below_ask.iter().any(|l| l.contains(&flow_name)), "Flow filename must NOT appear below Ask button in styled lines");
    assert!(!styled_below_ask.iter().any(|l| l.contains("Cards (")), "Cards count must NOT appear below Ask button in styled lines");
    assert!(!styled_below_ask.iter().any(|l| l.contains("Wires (")), "Wires count must NOT appear below Ask button in styled lines");
    assert!(!styled_below_ask.iter().any(|l| l.contains("Active Card:")), "Active Card must NOT appear below Ask button in styled lines");
    assert!(!styled_below_ask.iter().any(|l| l.contains("Connection:")), "Connection must NOT appear below Ask button in styled lines");
}
