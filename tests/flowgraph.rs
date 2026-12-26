use std::fs;
use tempfile::tempdir;

use vimai::app::{FlowCanvasMode, VimaiApp};
use vimai::flowgraph::{generate_flow_graph, load_flow_graph, FLOWGRAPH_DIR, FLOWGRAPH_HTML, FLOWGRAPH_JSON};
use vimai::hooks::run_post_prompt_hooks_sync;

#[test]
fn generates_flow_graph_json_html_and_canvas_across_languages() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();

    fs::write(
        root.join("src/main.rs"),
        "mod helper;\nconst APP_TAG: &str = \"demo</script>\";\nfn main() {\n    helper::compute_answer();\n    println!(\"{}\", APP_TAG);\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("src/helper.rs"),
        "pub static BASE_VAL: i32 = 42;\npub struct Calc;\npub fn compute_answer() -> i32 { BASE_VAL }\n",
    )
    .unwrap();
    fs::write(
        root.join("app.py"),
        "import helper_py\nMAX_RETRIES = 3\ndef main():\n    return helper_py.fetch_data()\n",
    )
    .unwrap();
    fs::write(
        root.join("helper_py.py"),
        "ENDPOINT = 'local'\ndef fetch_data():\n    return ENDPOINT\n",
    )
    .unwrap();

    let graph = generate_flow_graph(root).unwrap();
    assert_eq!(graph.nodes.len(), 4);
    assert!(graph.entrypoints.contains(&"src/main.rs".to_string()));
    assert!(graph.entrypoints.contains(&"app.py".to_string()));
    assert!(graph.exitpoints.contains(&"src/helper.rs".to_string()));
    assert!(graph.exitpoints.contains(&"helper_py.py".to_string()));

    let main_node = graph.nodes.iter().find(|n| n.id == "src/main.rs").unwrap();
    assert!(main_node.functions.contains(&"main".to_string()));
    assert!(main_node.variables.contains(&"APP_TAG".to_string()));
    assert!(main_node.outgoing.contains(&"src/helper.rs".to_string()));
    assert!(main_node.is_entrypoint);

    let helper_node = graph.nodes.iter().find(|n| n.id == "src/helper.rs").unwrap();
    assert!(helper_node.functions.contains(&"compute_answer".to_string()));
    assert!(helper_node.variables.contains(&"BASE_VAL".to_string()));
    assert!(helper_node.types.contains(&"Calc".to_string()));
    assert!(helper_node.incoming.contains(&"src/main.rs".to_string()));
    assert!(helper_node.is_exitpoint);

    // Persisted JSON and XSS-safe standalone HTML exist.
    let loaded = load_flow_graph(root).unwrap();
    assert_eq!(loaded.nodes.len(), graph.nodes.len());
    assert!(root.join(FLOWGRAPH_DIR).join(FLOWGRAPH_JSON).is_file());
    let html = fs::read_to_string(root.join(FLOWGRAPH_DIR).join(FLOWGRAPH_HTML)).unwrap();
    assert!(html.contains("VIMAI Flow Graph"));

    // Explicit XSS check on `</script>` escaping in node metadata.
    let mut xss_graph = graph.clone();
    xss_graph.nodes[0].label = "demo</script>".to_string();
    let xss_html = vimai::flowgraph::html::render_flow_graph_html(&xss_graph);
    assert!(!xss_html.contains("demo</script>"));
    assert!(xss_html.contains(r"demo<\/script>"));

    // Canvas projection carries file, functions, variables, linkage, and role.
    let canvas = graph.to_flow_canvas();
    assert_eq!(canvas.cards.len(), 4);
    assert!(!canvas.edges.is_empty());
    let helper_card = canvas.cards.iter().find(|c| c.id == "src/helper.rs").unwrap();
    assert_eq!(helper_card.files, vec!["src/helper.rs".to_string()]);
    assert!(helper_card.response.contains("compute_answer"));
    assert!(helper_card.response.contains("BASE_VAL"));
    assert!(helper_card.response.contains("EXITPOINT"));
}

#[test]
fn post_prompt_hooks_update_flow_graph_and_run_shell_hook() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();

    let outcome = run_post_prompt_hooks_sync(
        root,
        &[
            "builtin:flowgraph".to_string(),
            "printf '%s:%s' \"$VIMAI_HOOK_EVENT\" \"$VIMAI_PROMPT\" > hook_marker.txt".to_string(),
        ],
        "Ask",
    );
    assert_eq!(outcome.ran_count, 2);
    assert!(outcome.flowgraph_updated);
    assert!(outcome.errors.is_empty());
    assert!(root.join(FLOWGRAPH_DIR).join(FLOWGRAPH_JSON).is_file());
    assert!(root.join(FLOWGRAPH_DIR).join(FLOWGRAPH_HTML).is_file());
    assert_eq!(
        fs::read_to_string(root.join("hook_marker.txt")).unwrap(),
        "post_prompt:Ask"
    );
}

#[test]
fn app_opens_flow_graph_on_canvas_and_shows_selected_node_details() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/main.rs"), "const X: u8 = 1;\nfn main() {}\n").unwrap();

    let mut app = VimaiApp::new(root).unwrap();
    app.open_flow_graph_canvas();
    assert!(app.flow_canvas_active);
    assert_eq!(app.flow_canvas_mode, FlowCanvasMode::FlowGraph);
    assert_eq!(app.flow_graph_canvas.cards.len(), 1);
    assert!(app.status_message.as_deref().unwrap_or("").contains("Flow Graph:"));
}

#[test]
fn open_flow_command_and_flow_tab_show_flow_graph_instead_of_default_dag() {
    use ratatui::layout::Rect;
    use vimai::plugins::SidebarCommand;

    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();

    // Command Palette "Open Flow" generates/loads FlowGraph rather than dummy DefaultDag.
    let mut app = VimaiApp::new(root).unwrap();
    app.apply_sidebar_command(SidebarCommand::OpenFlowCanvas);
    assert!(app.flow_canvas_active);
    assert_eq!(app.flow_canvas_mode, FlowCanvasMode::FlowGraph);
    assert_eq!(app.active_flow_canvas().cards[0].id, "src/main.rs");

    // Reopening app with flowgraph/graph.json present initializes directly in FlowGraph mode.
    let mut reopened = VimaiApp::new(root).unwrap();
    assert_eq!(reopened.flow_canvas_mode, FlowCanvasMode::FlowGraph);
    assert_eq!(reopened.flow_graph_canvas.cards[0].id, "src/main.rs");

    // Clicking the [2: FLOW] tab opens FlowGraph instead of dummy DefaultDag.
    let panes_area = Rect::new(20, 0, 80, 20);
    let flow_tab_col = 20 + " [* 1: EDITOR] [2: FLOW".len() as u16 - 2;
    reopened.handle_panes_click(panes_area, flow_tab_col, 0);
    assert!(reopened.flow_canvas_active);
    assert_eq!(reopened.flow_canvas_mode, FlowCanvasMode::FlowGraph);
    assert_eq!(reopened.active_flow_canvas().cards[0].id, "src/main.rs");
}

#[test]
fn flow_graph_click_updates_status_and_preserves_selection_on_reopen_or_reload() {
    use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
    use ratatui::layout::Rect;

    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/main.rs"), "mod helper;\nfn main() { helper::work(); }\n").unwrap();
    fs::write(root.join("src/helper.rs"), "pub fn work() {}\n").unwrap();

    let mut app = VimaiApp::new(root).unwrap();
    app.open_flow_graph_canvas();
    let term = Rect::new(0, 0, 120, 35);
    let body = Rect::new(0, 0, 120, app.effective_body_height(term.height));
    let (_, _, panes_area) = app.compute_current_body_layout(body);
    let inner = Rect::new(panes_area.x + 1, panes_area.y + 1, panes_area.width - 2, panes_area.height - 2);

    // Click the second card (src/helper.rs) directly via handle_mouse_event.
    let helper_card = app.flow_graph_canvas.cards.iter().find(|c| c.id == "src/helper.rs").unwrap();
    let click_x = inner.x + helper_card.x + 2 - app.flow_graph_canvas.scroll_x;
    let click_y = inner.y + helper_card.y + 2 - app.flow_graph_canvas.scroll_y;
    app.flow_graph_canvas.selected_card_id = Some("src/main.rs".to_string());
    app.handle_mouse_event(
        MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: click_x,
            row: click_y,
            modifiers: KeyModifiers::empty(),
        },
        term,
    );
    assert_eq!(app.flow_graph_canvas.selected_card_id.as_deref(), Some("src/helper.rs"));
    assert!(app.status_message.as_deref().unwrap_or("").contains("src/helper.rs"));

    // Reopening or reloading after a hook keeps the selected card intact.
    app.open_flow_graph_canvas();
    assert_eq!(app.flow_graph_canvas.selected_card_id.as_deref(), Some("src/helper.rs"));
    app.reload_flow_graph_canvas();
    assert_eq!(app.flow_graph_canvas.selected_card_id.as_deref(), Some("src/helper.rs"));
}

#[test]
fn saved_custom_flows_do_not_hijack_flow_graph_on_startup_or_aicoder_activate() {
    use vimai::plugins::SidebarCommand;

    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
    // Create both a saved custom task flow (Task 1: Print hello) and flowgraph/graph.json.
    fs::create_dir_all(root.join("flows")).unwrap();
    fs::write(
        root.join("flows/flow_20261226T000000Z.json"),
        r#"{"name":"Task Flow","created_at_utc":"2026-12-26T00:00:00Z","updated_at_utc":"2026-12-26T00:00:00Z","cards":[{"id":"custom_1","title":"Task 1","subtitle":"[TASK]","icon":"◈","card_kind":"Task","execution_kind":"Parallel","status":"Pending","is_disabled":false,"policy":"","summary":"","payload_kind":"Prompt","prompt":"Print hello","files":[],"schedule":null,"schedule_enabled":false,"response":"","base_x":4,"base_y":4,"x":4,"y":4,"width":30,"height":6,"inner_cards":[],"inner_edges":[],"is_collapsed":false}],"edges":[]}"#,
    )
    .unwrap();
    generate_flow_graph(root).unwrap();

    let mut app = VimaiApp::new(root).unwrap();
    assert!(app.flow_canvas_active);
    assert_eq!(app.flow_canvas_mode, FlowCanvasMode::FlowGraph);
    assert_eq!(app.active_flow_canvas().cards[0].id, "src/main.rs");

    // Re-activating AiCoder keeps FlowGraph (does not switch to Task 1 custom flow).
    let cmds = app.sidebar_host.activate_view("aicoder");
    assert!(cmds.contains(&SidebarCommand::OpenFlowGraph));
    assert!(!cmds.contains(&SidebarCommand::OpenCustomFlowCanvas));
    for c in cmds {
        app.apply_sidebar_command(c);
    }
    assert_eq!(app.flow_canvas_mode, FlowCanvasMode::FlowGraph);
    assert_eq!(app.active_flow_canvas().cards[0].id, "src/main.rs");

    // Clicking/selecting [1] Flow header also opens FlowGraph.
    let header_cmds = app
        .sidebar_host
        .get_plugin_mut("aicoder")
        .unwrap()
        .execute_by_index(0, &app.config);
    assert!(header_cmds.contains(&SidebarCommand::OpenFlowGraph));
}
