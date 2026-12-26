use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;

use vimai::config::Config;
use vimai::plugins::command_palette::CommandPalettePlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn test_nav_command_palette_ui_arrow_keys_navigation_and_clamping() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(root, &cfg);

    assert_eq!(plugin.selected_index(), Some(0));

    // ── 1. Down Arrow Navigation across command items ─────────────────────────
    for expected in 1..plugin.items.len() {
        plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
        assert_eq!(plugin.selected_index(), Some(expected));
    }

    // Down arrow wraps around to 0
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));

    // ── 2. Up Arrow Navigation ────────────────────────────────────────────────
    plugin.selected = plugin.items.len() - 1;
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(plugin.items.len() - 2));

    for _ in 0..30 {
        plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.selected_index(), Some(0), "Up arrow clamps at 0");
}

#[test]
fn test_nav_command_palette_ui_enter_executes_selected_commands_and_visual_marker() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(root, &cfg);

    // ── 1. Enter Key executes selected commands ───────────────────────────────
    // Item 0: OpenExternalFilePicker
    plugin.selected = 0;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::OpenExternalFilePicker]);

    // Item 1: OpenExternalFolderPicker
    plugin.selected = 1;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::OpenExternalFolderPicker]);

    // Item 5: OpenFolderInNewWindow(None)
    plugin.selected = 5;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::OpenFolderInNewWindow(None)]);

    // Item 6: RenameFile(None)
    plugin.selected = 6;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::RenameFile(None)]);

    // Item 8: CreateFile
    plugin.selected = 8;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::CreateFile]);

    // Item 9: CreateFolder
    plugin.selected = 9;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::CreateFolder]);

    // Item 10: DeleteSelected
    plugin.selected = 10;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::DeleteSelected]);

    // Item 11: RestoreDeleted
    plugin.selected = 11;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::RestoreDeleted]);

    // Item 17: OpenFlowCanvas
    plugin.selected = 17;
    assert_eq!(plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg), vec![SidebarCommand::OpenFlowCanvas]);

    // Item 28: MCP: List Servers
    plugin.selected = 28;
    assert_eq!(
        plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg),
        vec![SidebarCommand::InspectExtensions("mcp".to_string())]
    );

    // Last Item: Workspace: Revoke Trust
    let last_idx = plugin.items.len() - 1;
    plugin.selected = last_idx;
    assert_eq!(
        plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg),
        vec![SidebarCommand::RevokeWorkspaceTrust]
    );

    // ── 2. Verify visual indicator > on selected row ──────────────────────────
    plugin.selected = 0;
    let lines = plugin.render_lines(80);
    assert!(lines[0].starts_with("> 1. Open File"));
}
