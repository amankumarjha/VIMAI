use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::aicoder::openai::AiCoderSection;
use vimai::plugins::aicoder::AiCoderPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn aicoder_custom_flow_disconnect_runs_in_parallel_until_connected() {
    use vimai::flow_canvas::card::{CardStatus, ExecutionKind};

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // 1. Initially on Add Flow
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    // 2. Create Card 1 and Card 2
    let _ = plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    let _ = plugin.handle_key(KeyCode::Char('n'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.custom_flow_workflow.canvas.cards.len(), 2);

    let card1_id = plugin.custom_flow_workflow.canvas.cards[0].id.clone();
    let card2_id = plugin.custom_flow_workflow.canvas.cards[1].id.clone();

    // Both cards start disconnected -> both must have ExecutionKind::Parallel
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card1_id).unwrap().execution_kind, ExecutionKind::Parallel);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().execution_kind, ExecutionKind::Parallel);

    // 3. While disconnected, when pipeline ticks, both run in parallel!
    plugin.custom_flow_workflow.canvas.start_pipeline();
    assert!(plugin.custom_flow_workflow.canvas.is_running);
    plugin.custom_flow_workflow.canvas.tick();
    assert!(matches!(plugin.custom_flow_workflow.canvas.get_card(&card1_id).unwrap().status, CardStatus::Running { .. }));
    assert!(matches!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().status, CardStatus::Running { .. }));

    // Finish pipeline
    while plugin.custom_flow_workflow.canvas.is_running {
        plugin.custom_flow_workflow.canvas.tick();
    }
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card1_id).unwrap().status, CardStatus::Complete);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().status, CardStatus::Complete);

    // 4. Reset statuses to pending, then connect Card 1 ──► Card 2 sequentially
    for card in &mut plugin.custom_flow_workflow.canvas.cards {
        card.status = CardStatus::Pending;
    }
    plugin.custom_flow_workflow.connect_sequential(&card1_id, &card2_id);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().execution_kind, ExecutionKind::Sequential);
    assert_eq!(plugin.custom_flow_workflow.canvas.edges.len(), 1);

    // When connected sequentially, Card 2 waits for Card 1 (Card 1 is Running, Card 2 is Pending)
    plugin.custom_flow_workflow.canvas.start_pipeline();
    plugin.custom_flow_workflow.canvas.tick();
    assert!(matches!(plugin.custom_flow_workflow.canvas.get_card(&card1_id).unwrap().status, CardStatus::Running { .. }));
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().status, CardStatus::Pending);

    // Finish pipeline
    while plugin.custom_flow_workflow.canvas.is_running {
        plugin.custom_flow_workflow.canvas.tick();
    }

    // 5. Now disconnect Card 1 from its right-side cards (Card 2)!
    for card in &mut plugin.custom_flow_workflow.canvas.cards {
        card.status = CardStatus::Pending;
    }
    plugin.custom_flow_workflow.canvas.selected_card_id = Some(card1_id.clone());

    // Disconnect via hotkey 'd'
    let cmds = plugin.handle_key(KeyCode::Char('d'), KeyModifiers::empty(), &cfg);
    assert!(cmds.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Unlinked right-side cards"),
        _ => false,
    }));

    // Verify edges severed and Card 2 reverted to Parallel
    assert_eq!(plugin.custom_flow_workflow.canvas.edges.len(), 0);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().execution_kind, ExecutionKind::Parallel);

    // 6. Ticking DAG again confirms both run in parallel!
    plugin.custom_flow_workflow.canvas.start_pipeline();
    plugin.custom_flow_workflow.canvas.tick();
    assert!(matches!(plugin.custom_flow_workflow.canvas.get_card(&card1_id).unwrap().status, CardStatus::Running { .. }));
    assert!(matches!(plugin.custom_flow_workflow.canvas.get_card(&card2_id).unwrap().status, CardStatus::Running { .. }));
}

#[test]
fn aicoder_add_flow_condition_card_program_and_prompt_execution() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind, CardStatus};

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Switch to Add Flow
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_section, AiCoderSection::AddFlow);

    // 1. Add Condition Card with Program terminal command (Evaluating to TRUE)
    let cond1_id = plugin.custom_flow_workflow.add_condition_card("echo 'Condition verified: PASS'", CardPayloadKind::Program);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&cond1_id).unwrap().card_kind, CardKind::Condition);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&cond1_id).unwrap().payload_kind, CardPayloadKind::Program);

    // 2. Add Condition Card with failing terminal command (Evaluating to FALSE)
    let cond_fail_id = plugin.custom_flow_workflow.add_condition_card("false", CardPayloadKind::Program);

    // 3. Add Condition Card with Prompt
    let cond2_id = plugin.custom_flow_workflow.add_condition_card("Verify code passes tests", CardPayloadKind::Prompt);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&cond2_id).unwrap().card_kind, CardKind::Condition);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&cond2_id).unwrap().payload_kind, CardPayloadKind::Prompt);

    // Run pipeline
    let cmds = plugin.handle_key(KeyCode::Char('r'), KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());

    let card1 = plugin.custom_flow_workflow.canvas.get_card(&cond1_id).unwrap();
    assert_eq!(card1.status, CardStatus::Complete);
    assert!(card1.response.contains("Condition Evaluation"));
    assert!(card1.response.contains("Program"));
    assert!(card1.response.contains("Condition verified: PASS"));
    assert!(card1.response.contains("[TRUE / PASSED]"));
    assert_eq!(card1.summary, "Condition: True");

    let card_fail = plugin.custom_flow_workflow.canvas.get_card(&cond_fail_id).unwrap();
    assert_eq!(card_fail.status, CardStatus::Complete);
    assert!(card_fail.response.contains("[FALSE / NOT MET]"));
    assert_eq!(card_fail.summary, "Condition: False");

    let card2 = plugin.custom_flow_workflow.canvas.get_card(&cond2_id).unwrap();
    assert_eq!(card2.status, CardStatus::Complete);
    assert!(card2.response.contains("Condition Evaluation"));
    assert!(card2.response.contains("Prompt Evaluation"));
}

#[test]
fn aicoder_add_flow_loop_card_program_and_prompt_execution() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind, CardStatus};

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    // Switch to Add Flow
    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);

    // 1. Add Loop Card with Program terminal command
    let loop1_id = plugin.custom_flow_workflow.add_loop_card("for i in 0 1 2; do echo \"Step $i\"; done", CardPayloadKind::Program);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&loop1_id).unwrap().card_kind, CardKind::Loop);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&loop1_id).unwrap().payload_kind, CardPayloadKind::Program);

    // 2. Add Loop Card with Prompt
    let loop2_id = plugin.custom_flow_workflow.add_loop_card("Iterate over unit test edge cases", CardPayloadKind::Prompt);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&loop2_id).unwrap().card_kind, CardKind::Loop);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&loop2_id).unwrap().payload_kind, CardPayloadKind::Prompt);

    // Run pipeline
    let cmds = plugin.handle_key(KeyCode::Char('r'), KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());

    let card1 = plugin.custom_flow_workflow.canvas.get_card(&loop1_id).unwrap();
    assert_eq!(card1.status, CardStatus::Complete);
    assert!(card1.response.contains("Loop Execution"));
    assert!(card1.response.contains("Program"));
    assert!(card1.response.contains("Step 0"));
    assert!(card1.response.contains("Step 2"));
    assert_eq!(card1.summary, "Loop Completed");

    let card2 = plugin.custom_flow_workflow.canvas.get_card(&loop2_id).unwrap();
    assert_eq!(card2.status, CardStatus::Complete);
    assert!(card2.response.contains("Loop Execution"));
    assert!(card2.response.contains("Prompt Iteration"));
    assert_eq!(card2.summary, "Loop Completed");
}

#[test]
fn aicoder_add_flow_program_task_runs_any_terminal_command() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind, CardStatus};

    let dir = tempdir().unwrap();
    std::fs::write(dir.path().join("sample.txt"), "hello from workspace\n").unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);

    let pipe_id = plugin.custom_flow_workflow.canvas.add_custom_card_with_kind(
        "cat sample.txt | tr a-z A-Z",
        CardKind::Task,
        CardPayloadKind::Program,
    );
    let fail_id = plugin.custom_flow_workflow.canvas.add_custom_card_with_kind(
        "exit 7",
        CardKind::Task,
        CardPayloadKind::Program,
    );

    let _ = plugin.handle_key(KeyCode::Char('r'), KeyModifiers::empty(), &cfg);

    let pipe_card = plugin.custom_flow_workflow.canvas.get_card(&pipe_id).unwrap();
    assert_eq!(pipe_card.status, CardStatus::Complete);
    assert_eq!(pipe_card.summary, "Completed");
    assert!(pipe_card.response.contains("HELLO FROM WORKSPACE"));

    let fail_card = plugin.custom_flow_workflow.canvas.get_card(&fail_id).unwrap();
    assert_eq!(fail_card.status, CardStatus::Complete);
    assert_eq!(fail_card.summary, "Failed");
    assert!(fail_card.response.contains("Execution Failed"));
}

#[test]
fn aicoder_add_flow_shortcuts_for_loop_and_condition_and_kind() {
    use vimai::flow_canvas::card::{CardKind, CardPayloadKind};

    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(dir.path(), &cfg);

    plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);

    // Press 'i' to add / set If card
    let cmds_o = plugin.handle_key(KeyCode::Char('i'), KeyModifiers::empty(), &cfg);
    assert!(cmds_o.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("If"),
        _ => false,
    }));
    let sel_id = plugin.custom_flow_workflow.canvas.selected_card_id.clone().unwrap();
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().card_kind, CardKind::Condition);

    // Press 't' to toggle payload of Condition card (Prompt -> Program)
    let cmds_t1 = plugin.handle_key(KeyCode::Char('t'), KeyModifiers::empty(), &cfg);
    assert!(cmds_t1.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Program"),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().payload_kind, CardPayloadKind::Program);

    // Press 'f' to change card to Loop
    let cmds_l = plugin.handle_key(KeyCode::Char('f'), KeyModifiers::empty(), &cfg);
    assert!(cmds_l.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Loop"),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().card_kind, CardKind::Loop);

    // Press 'k' to cycle kind (Loop -> Task)
    let cmds_k = plugin.handle_key(KeyCode::Char('k'), KeyModifiers::empty(), &cfg);
    assert!(cmds_k.iter().any(|c| match c {
        SidebarCommand::SetStatus(msg) => msg.contains("Task"),
        _ => false,
    }));
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().card_kind, CardKind::Task);

    // Press 'k' again (Task -> Condition)
    plugin.handle_key(KeyCode::Char('k'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.custom_flow_workflow.canvas.get_card(&sel_id).unwrap().card_kind, CardKind::Condition);
}

#[test]
fn card_payload_kind_deserializes_legacy_python_alias_as_program() {
    use vimai::flow_canvas::card::CardPayloadKind;

    let parsed: CardPayloadKind = serde_json::from_str("\"Python\"").unwrap();
    assert_eq!(parsed, CardPayloadKind::Program);
}
