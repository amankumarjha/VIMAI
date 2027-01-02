use crossterm::event::{KeyCode, KeyModifiers};
use tempfile::tempdir;
use vimai::config::Config;
use vimai::plugins::command_palette::CommandPalettePlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn command_palette_id_is_correct() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(plugin.id(), "command_palette");
}

#[test]
fn command_palette_initial_selected_index_is_zero() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));
}

#[test]
fn command_palette_navigates_down() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    // 'j' does not navigate
    plugin.handle_key(KeyCode::Char('j'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));
    // Arrow down navigates
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(1));
}

#[test]
fn command_palette_navigates_up() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(1));
    // 'k' does not navigate
    plugin.handle_key(KeyCode::Char('k'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(1));
    // Arrow up navigates
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));
}

#[test]
fn command_palette_execute_open_file() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(0, &cfg),
        vec![SidebarCommand::OpenExternalFilePicker]
    );
}

#[test]
fn command_palette_execute_open_folder_picker() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(1, &cfg),
        vec![SidebarCommand::OpenExternalFolderPicker]
    );
}

#[test]
fn command_palette_execute_remove_folder() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(3, &cfg),
        vec![SidebarCommand::RemoveFolderFromWorkspace(None)]
    );
}

#[test]
fn command_palette_execute_open_new_window() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(5, &cfg),
        vec![SidebarCommand::OpenFolderInNewWindow(None)]
    );
}

#[test]
fn command_palette_execute_rename_file() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(6, &cfg),
        vec![SidebarCommand::RenameFile(None)]
    );
}

#[test]
fn command_palette_execute_rename_folder() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(7, &cfg),
        vec![SidebarCommand::RenameFolder(None)]
    );
}

#[test]
fn command_palette_execute_create_file() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(8, &cfg),
        vec![SidebarCommand::CreateFile]
    );
}

#[test]
fn command_palette_execute_create_folder() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(9, &cfg),
        vec![SidebarCommand::CreateFolder]
    );
}

#[test]
fn command_palette_execute_delete_selected() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(10, &cfg),
        vec![SidebarCommand::DeleteSelected]
    );
}

#[test]
fn command_palette_execute_restore_deleted() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(11, &cfg),
        vec![SidebarCommand::RestoreDeleted]
    );
}

#[test]
fn command_palette_render_lines_count() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    // At width 80, all 30 items fit without wrapping
    assert_eq!(plugin.render_lines(80).len(), 30);
    // At width 40, item 13 ("Accessibility Help & WCAG Guide (F1)") wraps to 2 lines
    let lines = plugin.render_lines(40);
    assert_eq!(lines.len(), 31);
    for line in &lines {
        assert!(line.chars().count() <= 40, "Line exceeds width 40: {:?}", line);
    }
}

#[test]
fn command_palette_render_lines_content() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    let lines = plugin.render_lines(40);
    assert!(lines[0].contains("Open File"));
    assert!(lines[5].contains("Open New Window"));
    assert!(lines[6].contains("Rename File"));
    assert!(lines[7].contains("Rename Folder"));
    assert!(lines[13].contains("Accessibility Help & WCAG Guide"));
    assert!(lines[14].contains("(F1)"));
    assert!(lines[15].contains("Toggle Accessibility Mode"));
    assert!(lines[16].contains("Toggle High Contrast"));
    assert!(lines[17].contains("Toggle Screen Reader Mode"));
    assert!(lines[18].contains("Open Flow"));
}

#[test]
fn command_palette_word_wraps_at_narrow_width() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);

    // At width 40: items 0..12 do not wrap; item 13 wraps into rows 13 and 14; item 17 fits on row 18
    let lines40 = plugin.render_lines(40);
    assert_eq!(lines40.len(), 31);
    assert_eq!(plugin.handle_click(13, &cfg), vec![SidebarCommand::ShowAccessibilityHelp]);
    assert_eq!(plugin.handle_click(14, &cfg), vec![SidebarCommand::ShowAccessibilityHelp]);
    assert_eq!(plugin.handle_click(15, &cfg), vec![SidebarCommand::ToggleAccessibility]);
    assert_eq!(plugin.handle_click(18, &cfg), vec![SidebarCommand::OpenFlowCanvas]);

    // At width 28: multiple items wrap with hanging indentation
    let lines28 = plugin.render_lines(28);
    for line in &lines28 {
        assert!(line.chars().count() <= 28, "Line exceeds width 28: {:?}", line);
    }
    // Verify row mapping correctly maps both visual lines of item 13
    let item_13_first_row = plugin.row_to_item.lock().unwrap().iter().position(|&idx| idx == 13).unwrap();
    assert_eq!(plugin.handle_click(item_13_first_row, &cfg), vec![SidebarCommand::ShowAccessibilityHelp]);
    assert_eq!(plugin.handle_click(item_13_first_row + 1, &cfg), vec![SidebarCommand::ShowAccessibilityHelp]);
}

#[test]
fn command_palette_execute_accessibility_commands() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = CommandPalettePlugin::new(dir.path(), &cfg);
    assert_eq!(
        plugin.execute_by_index(2, &cfg),
        vec![SidebarCommand::OpenExternalFolderPicker]
    );
    assert_eq!(
        plugin.execute_by_index(4, &cfg),
        vec![SidebarCommand::OpenWorkspacePicker]
    );
    assert_eq!(
        plugin.execute_by_index(13, &cfg),
        vec![SidebarCommand::ShowAccessibilityHelp]
    );
    assert_eq!(
        plugin.execute_by_index(14, &cfg),
        vec![SidebarCommand::ToggleAccessibility]
    );
    assert_eq!(
        plugin.execute_by_index(15, &cfg),
        vec![SidebarCommand::ToggleHighContrast]
    );
    assert_eq!(
        plugin.execute_by_index(16, &cfg),
        vec![SidebarCommand::ToggleScreenReader]
    );
    assert_eq!(
        plugin.execute_by_index(17, &cfg),
        vec![SidebarCommand::OpenFlowCanvas]
    );
    let lines = plugin.render_lines(40);
    for label in [
        "New File",
        "New Folder",
        "Delete",
        "Restore Deleted",
        "Save Workspace",
        "Spec Kit: Init",
        "Spec Kit: Check",
        "Spec Kit: List Integrations",
        "Playwright MCP: Start",
        "Context7 MCP: Start",
        "Ponytail: Install",
        "Flow Graph: Open Canvas",
        "Flow Graph: Rebuild",
        "Flow Graph: Serve HTML",
        "Agents: List",
        "Skills: List",
        "MCP: List Servers",
    ] {
        assert!(lines.iter().any(|l| l.contains(label)), "missing {}", label);
    }
    assert_eq!(plugin.execute_by_index(27, &cfg), vec![SidebarCommand::InspectExtensions("agents".to_string())]);
    assert_eq!(plugin.execute_by_index(28, &cfg), vec![SidebarCommand::InspectExtensions("skills".to_string())]);
    assert_eq!(plugin.execute_by_index(29, &cfg), vec![SidebarCommand::InspectExtensions("mcp".to_string())]);
    assert_eq!(plugin.execute_by_index(24, &cfg), vec![SidebarCommand::OpenFlowGraph]);
    assert_eq!(plugin.execute_by_index(25, &cfg), vec![SidebarCommand::RefreshFlowGraph]);
    assert_eq!(
        plugin.execute_by_index(26, &cfg),
        vec![SidebarCommand::RunInTerminal("python3 -m http.server 8765 --bind 127.0.0.1 --directory flowgraph".to_string())]
    );
    assert_eq!(
        plugin.execute_by_index(18, &cfg),
        vec![SidebarCommand::RunInTerminal("uvx --from git+https://github.com/github/spec-kit.git specify init --here".to_string())]
    );
    assert_eq!(
        plugin.execute_by_index(19, &cfg),
        vec![SidebarCommand::RunInTerminal("uvx --from git+https://github.com/github/spec-kit.git specify check".to_string())]
    );
    assert_eq!(
        plugin.execute_by_index(20, &cfg),
        vec![SidebarCommand::RunInTerminal("uvx --from git+https://github.com/github/spec-kit.git specify integration list".to_string())]
    );
    assert_eq!(
        plugin.execute_by_index(21, &cfg),
        vec![SidebarCommand::RunInTerminal("npx -y @playwright/mcp@latest --headless".to_string())]
    );
    assert_eq!(
        plugin.execute_by_index(22, &cfg),
        vec![SidebarCommand::RunInTerminal("npx -y @upstash/context7-mcp@latest".to_string())]
    );
    assert_eq!(
        plugin.execute_by_index(23, &cfg),
        vec![SidebarCommand::RunInTerminal("npx -y skills add DietrichGebert/ponytail --skill ponytail".to_string())]
    );
}

