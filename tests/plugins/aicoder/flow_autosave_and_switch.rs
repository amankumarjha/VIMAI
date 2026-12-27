use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::aicoder::openai::AiCoderSection;
use vimai::plugins::aicoder::AiCoderPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn aicoder_flow_autosaves_to_json_file_with_utc_timestamp_and_visible_on_left_side() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind};
    use vimai::plugins::aicoder::custom_flow::SavedFlowData;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Switch to Add Flow
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    // Add a condition card and a loop card
    let cond_id = plugin.custom_flow_workflow.add_condition_card("echo 'Condition: PASS'", CardPayloadKind::Program);
    let loop_id = plugin.custom_flow_workflow.add_loop_card("for i in 0 1; do echo $i; done", CardPayloadKind::Program);
    plugin.custom_flow_workflow.connect_sequential(&cond_id, &loop_id);

    // Flows directory must exist and contain at least one json file starting with flow_
    let flows_dir = dir.path().join("flows");
    assert!(flows_dir.exists(), "flows/ directory should have been created by autosave");

    let entries: Vec<_> = std::fs::read_dir(&flows_dir)
        .unwrap()
        .flatten()
        .collect();
    assert!(!entries.is_empty(), "Flow json file should be autosaved");

    let flow_file = entries.iter().find(|e| {
        let name = e.file_name().to_string_lossy().to_string();
        name.starts_with("flow_") && name.ends_with(".json")
    }).expect("Should find flow_<utc_timestamp>.json");

    let content = std::fs::read_to_string(flow_file.path()).unwrap();
    let flow_data: SavedFlowData = serde_json::from_str(&content).expect("Should deserialize flow JSON");
    assert_eq!(flow_data.cards.len(), 2);
    assert_eq!(flow_data.edges.len(), 1);
    assert_eq!(flow_data.cards[0].card_kind, CardKind::Condition);
    assert_eq!(flow_data.cards[1].card_kind, CardKind::Loop);
    assert!(!flow_data.created_at_utc.is_empty());
    assert!(!flow_data.updated_at_utc.is_empty());

    // Verify left-side rendering contains the filename and Saved Flows section
    let fname = flow_file.file_name().to_string_lossy().to_string();
    let lines = plugin.custom_flow_workflow.render_lines(40, false, 0);
    let full_text = lines.join("\n");
    assert!(full_text.contains(&fname), "Left side lines should contain active flow filename");
    assert!(full_text.contains("Saved Flows (flows/):"), "Left side lines should contain Saved Flows section");
    assert!(full_text.contains("●"), "Active flow should have ● indicator");

    // Also verify styled lines
    let styled_lines = plugin.custom_flow_workflow.render_styled_lines(40, false, 0);
    let styled_text: String = styled_lines.iter().map(|l| format!("{:?}", l)).collect::<Vec<_>>().join("\n");
    assert!(styled_text.contains(&fname), "Left side styled lines should contain active flow filename");
    assert!(styled_text.contains("Saved Flows (flows/):"), "Left side styled lines should contain Saved Flows section");
}

#[test]
fn aicoder_multiple_flows_new_and_cycle_and_click_switching() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);

    // 1. First flow: add 1 card
    plugin.custom_flow_workflow.add_condition_card("cond 1", CardPayloadKind::Prompt);
    let flow1_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();

    // Sleep a tiny bit to ensure distinct timestamp if needed
    std::thread::sleep(std::time::Duration::from_millis(50));

    // 2. Press 'N' to start a new flow
    let cmds_new = plugin.handle_key(KeyCode::Char('N'), KeyModifiers::empty(), &cfg);
    assert!(cmds_new.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Created new flow"),
        _ => false,
    }));
    let flow2_name = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    assert_ne!(flow1_name, flow2_name);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 0);

    // Add 2 cards to second flow
    plugin.custom_flow_workflow.add_loop_card("loop 1", CardPayloadKind::Program);
    plugin.custom_flow_workflow.add_loop_card("loop 2", CardPayloadKind::Program);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 2);

    // Verify both files exist in flows/
    let flows_dir = dir.path().join("flows");
    assert!(flows_dir.join(&flow1_name).exists());
    assert!(flows_dir.join(&flow2_name).exists());

    // Both flows should be visible in render_lines
    let lines = plugin.custom_flow_workflow.render_lines(40, false, 0);
    let text = lines.join("\n");
    assert!(text.contains(&flow1_name));
    assert!(text.contains(&flow2_name));

    // 3. Press 'F' to cycle flow back to flow1
    let cmds_cycle = plugin.handle_key(KeyCode::Char('F'), KeyModifiers::empty(), &cfg);
    assert!(cmds_cycle.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Switched to flow"),
        _ => false,
    }));
    // Flow 1 had 1 card
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 1);

    // 4. Test clicking on the flow2 line to switch directly
    let rendered_for_click = plugin.render_lines(40);
    let flow2_row = rendered_for_click.iter().position(|l| l.contains(&flow2_name)).expect("Should find flow2 in rendered lines");
    let click_cmds = plugin.handle_click_at(flow2_row, 0, &cfg);
    assert!(click_cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Loaded flow") && msg.contains(&flow2_name),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 2);
}

#[test]
fn aicoder_flow_autosaves_on_prompt_edit_and_pipeline_execution() {
    use vimai::flow_canvas::card::{CardPayloadKind, CardStatus};
    use vimai::plugins::aicoder::custom_flow::SavedFlowData;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);

    // Add card
    let _card_id = plugin.custom_flow_workflow.add_condition_card("initial prompt", CardPayloadKind::Program);
    let fname = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    let file_path = dir.path().join("flows").join(&fname);

    // Edit prompt via input field
    plugin.custom_flow_workflow.prompt_input = "echo 'updated code: true'".to_string();
    plugin.custom_flow_workflow.sync_prompt_to_selected();

    // Verify file on disk has updated prompt
    let content = std::fs::read_to_string(&file_path).unwrap();
    let data: SavedFlowData = serde_json::from_str(&content).unwrap();
    assert_eq!(data.cards[0].prompt, "echo 'updated code: true'");

    // Execute pipeline
    plugin.handle_key(KeyCode::Char('r'), KeyModifiers::empty(), &cfg);

    // Verify file on disk has updated status and output
    let content2 = std::fs::read_to_string(&file_path).unwrap();
    let data2: SavedFlowData = serde_json::from_str(&content2).unwrap();
    assert_eq!(data2.cards[0].status, CardStatus::Complete);
    assert!(data2.cards[0].response.contains("Condition Evaluation"));
}

#[test]
fn aicoder_autosave_persists_display_flow_name_and_restores_it() {
    use vimai::flow_canvas::card::CardPayloadKind;
    use vimai::plugins::aicoder::custom_flow::SavedFlowData;

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    plugin.custom_flow_workflow.add_condition_card("echo true", CardPayloadKind::Program);
    plugin.custom_flow_workflow.canvas.rename_flow("Release Pipeline");
    plugin.custom_flow_workflow.autosave();

    let fname = plugin.custom_flow_workflow.current_flow_filename.clone().unwrap();
    let content = std::fs::read_to_string(dir.path().join("flows").join(&fname)).unwrap();
    let data: SavedFlowData = serde_json::from_str(&content).unwrap();
    assert_eq!(data.name, "Release Pipeline");

    let mut reloaded = AiCoderPlugin::new(dir.path(), &cfg);
    assert!(reloaded.custom_flow_workflow.switch_to_flow(&fname));
    assert_eq!(reloaded.custom_flow_workflow.canvas.flow_name, "Release Pipeline");
}

#[test]
fn openai_client_truncates_multibyte_utf8_safely_at_3000_bytes() {
    use vimai::plugins::aicoder::openai::{AiCoderSection, DummyOpenAiClient};

    let dir = tempdir().unwrap();
    let file_path = dir.path().join("utf8.txt");
    // 1000 copies of a 4-byte emoji straddles byte 3000 cleanly without panic.
    let content = "a".repeat(2999) + "😀" + "tail";
    std::fs::write(&file_path, content).unwrap();

    let client = DummyOpenAiClient::new(None);
    let response = client.complete(AiCoderSection::Summarize, None, Some(&file_path));
    assert!(!response.is_empty());
}

#[test]
fn vimai_app_flow_canvas_r_runs_real_program_card_in_background() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind, CardStatus};

    let dir = tempdir().unwrap();
    let mut app = vimai::app::VimaiApp::new(dir.path()).unwrap();
    let cmds = app.sidebar_host.activate_view("aicoder");
    for c in cmds {
        app.apply_sidebar_command(c);
    }

    let canvas = app.active_flow_canvas_mut();
    canvas.cards.clear();
    canvas.edges.clear();
    let cid = canvas.add_custom_card_with_kind(
        "echo REAL_FLOW_OK",
        CardKind::Task,
        CardPayloadKind::Program,
    );
    canvas.selected_card_id = Some(cid.clone());
    app.focused = vimai::app::PRIMARY_PANE_ID.to_string();

    app.handle_key_event(KeyCode::Char('r'), KeyModifiers::empty());
    assert!(app.active_flow_canvas().is_running);

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while app.active_flow_canvas().is_running && std::time::Instant::now() < deadline {
        app.poll_sessions();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    assert!(!app.active_flow_canvas().is_running);
    let card = app.active_flow_canvas().get_card(&cid).unwrap();
    assert_eq!(card.status, CardStatus::Complete);
    assert!(card.response.contains("REAL_FLOW_OK"), "Got: {}", card.response);
}
