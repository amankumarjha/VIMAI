use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{backend::TestBackend, Terminal};
use tempfile::tempdir;
use vimai::app::{OpenFolderPopupMode, VimaiApp, PRIMARY_PANE_ID};
use vimai::plugins::SidebarCommand;
use vimai::state::{load_state, save_state, PersistedState};

#[test]
fn remove_folder_from_workspace_prevents_removing_last_root() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert_eq!(app.workspace_roots.len(), 1);
    app.remove_folder_from_workspace(None);
    assert_eq!(app.workspace_roots.len(), 1);
    assert_eq!(
        app.status_message.as_deref(),
        Some("Workspace must contain at least one folder")
    );
}

#[test]
fn remove_folder_from_workspace_removes_second_root() {
    let dir = tempdir().unwrap();
    let dir2 = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    let new_roots = vec![dir.path().to_path_buf(), dir2.path().to_path_buf()];
    app.workspace_roots = new_roots.clone();
    app.sidebar_host.notify_roots_changed(&new_roots);
    app.remove_folder_from_workspace(Some(dir2.path()));
    assert_eq!(app.workspace_roots.len(), 1);
    assert!(app.status_message.as_ref().unwrap().starts_with("Removed '"));
}

#[test]
fn apply_sidebar_command_open_folder_in_new_window_shows_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.apply_sidebar_command(SidebarCommand::OpenFolderInNewWindow(None));
    assert!(app.open_folder_popup.is_visible);
}

#[test]
fn apply_sidebar_command_rename_file_shows_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.apply_sidebar_command(SidebarCommand::RenameFile(None));
    assert!(app.rename_popup.is_visible);
    assert!(!app.rename_popup.is_dir);
}

#[test]
fn apply_sidebar_command_rename_folder_shows_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.apply_sidebar_command(SidebarCommand::RenameFolder(None));
    assert!(app.rename_popup.is_visible);
    assert!(app.rename_popup.is_dir);
}

#[test]
fn open_file_in_editor_sets_editing_state() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.is_editing_file());
    let file_path = dir.path().join("test.txt");
    app.open_file_in_editor(&file_path, None);
    assert!(app.is_editing_file());
    assert_eq!(app.active_file, Some(file_path));
}

#[test]
fn new_file_in_editor_focuses_editor() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.new_file_in_editor();
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn save_file_as_in_editor_focuses_editor() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.save_file_as_in_editor(&dir.path().join("my_new_file.txt"));
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn is_editing_file_false_initially() {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.is_editing_file());
}

#[test]
fn set_editing_file_changes_state() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.set_editing_file(true);
    assert!(app.is_editing_file());
    app.set_editing_file(false);
    assert!(!app.is_editing_file());
}

#[test]
fn is_terminal_editing_file_false_initially() {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.is_terminal_editing_file());
}

#[test]
fn set_terminal_editing_file_changes_state() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.set_terminal_editing_file(true);
    assert!(app.is_terminal_editing_file());
    app.set_terminal_editing_file(false);
    assert!(!app.is_terminal_editing_file());
}

#[test]
fn show_and_close_open_file_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.open_file_popup.is_visible);
    app.show_open_file_popup();
    assert!(app.open_file_popup.is_visible);
    app.close_open_file_popup();
    assert!(!app.open_file_popup.is_visible);
}

#[test]
fn scan_file_suggestions_returns_files() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("test_file.txt");
    std::fs::write(&file, "hello").unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    assert!(app.scan_file_suggestions().iter().any(|p| p == &file));
}

#[test]
fn confirm_open_file_popup_opens_file() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("doc.rs");
    std::fs::write(&file, "// doc").unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_open_file_popup();
    app.open_file_popup.input = file.to_string_lossy().to_string();
    app.confirm_open_file_popup();
    assert!(!app.open_file_popup.is_visible);
    assert_eq!(app.active_file, Some(file));
}

#[test]
fn show_and_close_open_folder_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.open_folder_popup.is_visible);
    app.show_open_folder_popup();
    assert!(app.open_folder_popup.is_visible);
    app.close_open_folder_popup();
    assert!(!app.open_folder_popup.is_visible);
}

#[test]
fn scan_folder_suggestions_returns_dirs() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("subdir");
    std::fs::create_dir(&sub).unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.open_folder_popup.input = dir.path().to_string_lossy().to_string();
    assert!(app.scan_folder_suggestions().iter().any(|p| p == &sub));
}

#[test]
fn confirm_open_folder_popup_closes_and_sets_status() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_open_folder_popup();
    app.open_folder_popup.input = dir.path().to_string_lossy().to_string();
    app.confirm_open_folder_popup();
    assert!(!app.open_folder_popup.is_visible);
    assert!(app.status_message.as_ref().unwrap().contains("in new window"));
}

#[test]
fn open_folder_in_new_window_sets_status_message() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.open_folder_in_new_window(dir.path());
    assert!(app.status_message.as_ref().unwrap().contains("in new window"));
}

#[test]
fn command_palette_add_folder_opens_add_to_workspace_popup() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.sidebar_host.activate_view("command_palette");
    app.focused = "sidebar".to_string();
    // Item 3 (0-based index 2) is "Add Folder to Workspace"
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());

    assert!(app.open_folder_popup.is_visible);
    assert_eq!(
        app.open_folder_popup.mode,
        OpenFolderPopupMode::AddToWorkspace
    );

    let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let buf = terminal.backend().buffer();
    let mut screen = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            screen.push_str(buf[(x, y)].symbol());
        }
        screen.push('\n');
    }
    assert!(screen.contains("Add Folder to Workspace"));
    assert!(screen.contains("Enter folder path to add to workspace:"));
    assert!(screen.contains("Enter: Add"));
    assert!(!screen.contains("Open Folder (New Window)"));
}

#[test]
fn confirm_add_folder_to_workspace_adds_root_and_updates_plugins() {
    let dir1 = tempdir().unwrap();
    let dir2 = tempdir().unwrap();
    std::fs::write(dir2.path().join("extra.rs"), "fn extra() {}\n").unwrap();

    let mut app = VimaiApp::new(dir1.path()).unwrap();
    app.apply_sidebar_command(SidebarCommand::OpenExternalFolderPicker);
    assert!(app.open_folder_popup.is_visible);
    assert_eq!(
        app.open_folder_popup.mode,
        OpenFolderPopupMode::AddToWorkspace
    );

    app.open_folder_popup.input = dir2.path().to_string_lossy().to_string();
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());

    assert!(!app.open_folder_popup.is_visible);
    assert_eq!(app.workspace_roots.len(), 2);
    assert!(app.workspace_roots.contains(&dir2.path().to_path_buf()));
    assert_eq!(app.sidebar_host.get_active_view_id(), "explorer");
    assert!(app.status_message.as_deref().unwrap().starts_with("Added '"));
    assert!(app.status_message.as_deref().unwrap().ends_with("to workspace"));

    let explorer_lines = app
        .sidebar_host
        .get_plugin("explorer")
        .unwrap()
        .render_lines(80);
    assert!(explorer_lines.iter().any(|l| l.contains("extra.rs")));

    let file_search_lines = app
        .sidebar_host
        .get_plugin("file_search")
        .unwrap()
        .render_lines(80);
    assert!(file_search_lines.iter().any(|l| l.contains("extra.rs")));
}

#[test]
fn command_palette_remove_folder_opens_picker_when_multiple_roots_exist() {
    let dir1 = tempdir().unwrap();
    let dir2 = tempdir().unwrap();
    let dir2_path = dir2.path().to_path_buf();

    let mut app = VimaiApp::new(dir1.path()).unwrap();
    app.add_folder_to_workspace(&dir2_path);
    assert_eq!(app.workspace_roots, vec![dir1.path().to_path_buf(), dir2_path.clone()]);

    app.sidebar_host.activate_view("command_palette");
    app.focused = "sidebar".to_string();
    // Item 4 (0-based index 3) is "Remove Folder from Workspace"
    for _ in 0..3 {
        app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    }
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());

    assert!(app.open_folder_popup.is_visible);
    assert_eq!(
        app.open_folder_popup.mode,
        OpenFolderPopupMode::RemoveFromWorkspace
    );
    assert_eq!(
        app.filtered_folder_suggestions(),
        vec![dir1.path().to_path_buf(), dir2_path.clone()]
    );

    let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let buf = terminal.backend().buffer();
    let mut screen = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            screen.push_str(buf[(x, y)].symbol());
        }
        screen.push('\n');
    }
    assert!(screen.contains("Remove Folder from Workspace"));
    assert!(screen.contains("Select workspace folder to remove:"));

    // Left/Right do not jump to filesystem parent/child browsing in RemoveFromWorkspace
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert!(app.open_folder_popup.input.is_empty());

    // Select second folder with Down and remove with Enter
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());

    assert!(!app.open_folder_popup.is_visible);
    assert_eq!(app.workspace_roots, vec![dir1.path().to_path_buf()]);

    // Re-open with 2 roots, verify Tab completes without '/', and unknown filter removes nothing
    app.add_folder_to_workspace(&dir2_path);
    app.apply_sidebar_command(SidebarCommand::RemoveFolderFromWorkspace(None));
    assert!(app.open_folder_popup.is_visible);
    app.handle_key_event(KeyCode::Tab, KeyModifiers::empty());
    assert!(!app.open_folder_popup.input.ends_with('/'));
    app.open_folder_popup.input = "/no/such/workspace/folder".to_string();
    assert!(app.filtered_folder_suggestions().is_empty());
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert_eq!(app.workspace_roots.len(), 2);
    assert_eq!(
        app.status_message.as_deref(),
        Some("No matching workspace folder selected")
    );
}

#[test]
fn add_and_remove_folder_popups_support_multi_select_with_space() {
    let base = tempdir().unwrap();
    let root = base.path().join("main");
    let extra1 = base.path().join("alpha_proj");
    let nested_parent = base.path().join("beta_group");
    let extra2 = nested_parent.join("sub_proj");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&extra1).unwrap();
    std::fs::create_dir_all(&extra2).unwrap();

    let mut app = VimaiApp::new(&root).unwrap();
    app.apply_sidebar_command(SidebarCommand::OpenExternalFolderPicker);
    app.open_folder_popup.input = format!("{}/", base.path().display());
    app.open_folder_popup.selected_index = 0;

    // Highlight `alpha_proj` and toggle selection with Space
    assert_eq!(app.filtered_folder_suggestions()[0], extra1);
    app.handle_key_event(KeyCode::Char(' '), KeyModifiers::empty());
    assert_eq!(app.open_folder_popup.selected_paths, vec![extra1.clone()]);

    // Drill into `beta_group/` and also select `sub_proj`
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(app.filtered_folder_suggestions(), vec![extra2.clone()]);
    app.handle_key_event(KeyCode::Char(' '), KeyModifiers::empty());
    assert_eq!(
        app.open_folder_popup.selected_paths,
        vec![extra1.clone(), extra2.clone()]
    );

    // Render popup to verify checkbox glyph and count are displayed
    let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let buf = terminal.backend().buffer();
    let mut screen = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            screen.push_str(buf[(x, y)].symbol());
        }
        screen.push('\n');
    }
    assert!(screen.contains("2 selected"));
    assert!(screen.contains("[✓]"));

    // Pressing Enter adds both checked folders
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(!app.open_folder_popup.is_visible);
    assert_eq!(
        app.workspace_roots,
        vec![root.clone(), extra1.clone(), extra2.clone()]
    );
    assert_eq!(
        app.status_message.as_deref(),
        Some("Added 2 folders to workspace")
    );
    assert_eq!(
        load_state(&root).unwrap().workspace_roots,
        vec![root.clone(), extra1.clone(), extra2.clone()]
    );

    // Open Remove Folder from Workspace and check all 3 -> must refuse keeping at least 1
    app.apply_sidebar_command(SidebarCommand::RemoveFolderFromWorkspace(None));
    assert!(app.open_folder_popup.is_visible);
    app.handle_key_event(KeyCode::Char(' '), KeyModifiers::empty()); // root
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char(' '), KeyModifiers::empty()); // extra1
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char(' '), KeyModifiers::empty()); // extra2
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert_eq!(app.workspace_roots.len(), 3);
    assert_eq!(
        app.status_message.as_deref(),
        Some("Workspace must contain at least one folder")
    );

    // Re-open Remove Folder from Workspace, select extra1 and extra2, and remove both
    app.apply_sidebar_command(SidebarCommand::RemoveFolderFromWorkspace(None));
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char(' '), KeyModifiers::empty()); // extra1
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Char(' '), KeyModifiers::empty()); // extra2
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert_eq!(app.workspace_roots, vec![root.clone()]);
    assert_eq!(
        load_state(&root).unwrap().workspace_roots,
        vec![root]
    );
    assert_eq!(
        app.status_message.as_deref(),
        Some("Removed 2 folders from workspace")
    );
}

#[test]
fn add_folder_to_workspace_rejects_duplicate_missing_and_file_paths() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("not_a_dir.txt");
    std::fs::write(&file, "hello").unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    app.add_folder_to_workspace(dir.path());
    assert_eq!(app.workspace_roots.len(), 1);
    assert!(app.status_message.as_deref().unwrap().contains("already in workspace"));

    app.add_folder_to_workspace(&dir.path().join("missing_folder"));
    assert_eq!(app.workspace_roots.len(), 1);
    assert!(app.status_message.as_deref().unwrap().contains("does not exist"));

    app.add_folder_to_workspace(&file);
    assert_eq!(app.workspace_roots.len(), 1);
    assert!(app.status_message.as_deref().unwrap().contains("not a directory"));
}

#[test]
fn add_folder_popup_starts_at_home_lists_direct_folders_and_browses_levels() {
    let parent = tempdir().unwrap();
    let proj_a = parent.path().join("alpha_proj");
    let alpha_sub = proj_a.join("alpha_sub");
    let proj_b = parent.path().join("beta_proj");
    let beta_sub = proj_b.join("beta_sub");
    std::fs::create_dir_all(&alpha_sub).unwrap();
    std::fs::create_dir_all(&beta_sub).unwrap();

    let mut app = VimaiApp::new(&proj_a).unwrap();
    app.show_add_folder_to_workspace_popup();

    // Starts at a home-like directory path with trailing '/', never listing cwd's subfolders
    assert!(app.open_folder_popup.input.ends_with('/'));
    let initial = app.filtered_folder_suggestions();
    assert!(!initial.iter().any(|p| p == &alpha_sub));

    // Browsing inside `parent/` lists only direct child folders (no parent itself, no subfolders)
    app.open_folder_popup.input = format!("{}/", parent.path().display());
    app.open_folder_popup.selected_index = 0;
    let at_parent = app.filtered_folder_suggestions();
    assert_eq!(at_parent, vec![proj_a.clone(), proj_b.clone()]);

    // Select `beta_proj` and press Right to go inside it -> shows `beta_sub`
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Right, KeyModifiers::empty());
    assert_eq!(
        app.open_folder_popup.input,
        format!("{}/", proj_b.display())
    );
    assert_eq!(app.filtered_folder_suggestions(), vec![beta_sub]);

    // Press Left to go back up to `parent/`, then select `beta_proj` and press Enter to add it
    app.handle_key_event(KeyCode::Left, KeyModifiers::empty());
    assert_eq!(
        app.open_folder_popup.input,
        format!("{}/", parent.path().display())
    );
    app.handle_key_event(KeyCode::Down, KeyModifiers::empty());
    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());

    assert!(!app.open_folder_popup.is_visible);
    assert_eq!(app.workspace_roots, vec![proj_a, proj_b]);
}

#[test]
fn persisted_workspace_roots_restore_into_plugins_on_startup() {
    let dir1 = tempdir().unwrap();
    let dir2 = tempdir().unwrap();
    std::fs::write(dir2.path().join("restored.rs"), "fn restored() {}\n").unwrap();
    std::fs::write(
        dir1.path().join("vimai.toml"),
        "[state]\nload_state_file = true\n",
    )
    .unwrap();

    let state = PersistedState {
        workspace_roots: vec![dir1.path().to_path_buf(), dir2.path().to_path_buf()],
        ..Default::default()
    };
    save_state(dir1.path(), &state).unwrap();

    let app = VimaiApp::new(dir1.path()).unwrap();
    assert_eq!(app.workspace_roots.len(), 2);
    let explorer_lines = app
        .sidebar_host
        .get_plugin("explorer")
        .unwrap()
        .render_lines(80);
    assert!(explorer_lines.iter().any(|l| l.contains("restored.rs")));
}

#[test]
fn save_workspace_command_persists_state_file_and_name() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.apply_sidebar_command(SidebarCommand::SaveWorkspace("AlphaWS".to_string()));

    assert_eq!(app.workspace_name.as_deref(), Some("AlphaWS"));
    assert_eq!(
        app.status_message.as_deref(),
        Some("Workspace saved as 'AlphaWS'")
    );
    let loaded = load_state(dir.path()).unwrap();
    assert_eq!(loaded.workspace_name.as_deref(), Some("AlphaWS"));
    assert_eq!(loaded.workspace_roots, vec![dir.path().to_path_buf()]);
}

#[test]
fn open_file_popup_browses_external_dir_and_rejects_directory() {
    let parent = tempdir().unwrap();
    let cwd = parent.path().join("workspace");
    let ext_dir = parent.path().join("external_docs");
    let ext_file = ext_dir.join("notes.md");
    std::fs::create_dir(&cwd).unwrap();
    std::fs::create_dir(&ext_dir).unwrap();
    std::fs::write(&ext_file, "# External").unwrap();

    let mut app = VimaiApp::new(&cwd).unwrap();
    app.show_open_file_popup();
    app.open_file_popup.input = format!("{}/", ext_dir.display());
    let suggestions = app.filtered_file_suggestions();
    assert_eq!(suggestions, vec![ext_file.clone()]);

    app.handle_key_event(KeyCode::Enter, KeyModifiers::empty());
    assert!(!app.open_file_popup.is_visible);
    assert_eq!(app.active_file, Some(ext_file));

    app.show_open_file_popup();
    app.open_file_popup.input = ext_dir.to_string_lossy().to_string();
    app.confirm_open_file_popup();
    assert!(app.status_message.as_deref().unwrap().contains("is a directory"));
    assert_ne!(app.active_file, Some(ext_dir));
}

#[test]
fn open_file_at_line_and_save_file_focuses_editor() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("lines.txt");
    std::fs::write(&file, "line 1\nline 2\nline 3\n").unwrap();

    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.open_file_in_editor(&file, Some(2));
    assert_eq!(app.active_file, Some(file));
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());

    app.focused = "sidebar".to_string();
    app.save_file_in_editor();
    assert_eq!(app.focused, PRIMARY_PANE_ID.to_string());
}

#[test]
fn show_rename_popup_for_file() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("old_name.txt");
    std::fs::write(&file_path, "content").unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(file_path), Some(false));
    assert!(app.rename_popup.is_visible);
    assert_eq!(app.rename_popup.input, "old_name.txt");
    assert!(!app.rename_popup.is_dir);
}

#[test]
fn show_rename_popup_for_folder() {
    let dir = tempdir().unwrap();
    let folder_path = dir.path().join("old_folder");
    std::fs::create_dir(&folder_path).unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(folder_path), Some(true));
    assert!(app.rename_popup.is_visible);
    assert_eq!(app.rename_popup.input, "old_folder");
    assert!(app.rename_popup.is_dir);
}

#[test]
fn close_rename_popup_hides_popup() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("file.txt");
    std::fs::write(&file_path, "").unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(file_path), Some(false));
    app.close_rename_popup();
    assert!(!app.rename_popup.is_visible);
}

#[test]
fn confirm_rename_popup_renames_file() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("old.txt");
    std::fs::write(&file_path, "content").unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(file_path.clone()), Some(false));
    app.rename_popup.input = "new.txt".to_string();
    app.confirm_rename_popup();
    assert!(!file_path.exists());
    assert!(dir.path().join("new.txt").exists());
    assert!(!app.rename_popup.is_visible);
}

#[test]
fn confirm_rename_popup_renames_folder() {
    let dir = tempdir().unwrap();
    let folder_path = dir.path().join("old_folder");
    std::fs::create_dir(&folder_path).unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.show_rename_popup(Some(folder_path.clone()), Some(true));
    app.rename_popup.input = "new_folder".to_string();
    app.confirm_rename_popup();
    assert!(!folder_path.exists());
    assert!(dir.path().join("new_folder").is_dir());
    assert!(!app.rename_popup.is_visible);
}

#[test]
fn load_state_file_false_ignores_persisted_state() {
    let dir1 = tempdir().unwrap();
    let dir2 = tempdir().unwrap();
    save_state(
        dir1.path(),
        &PersistedState {
            workspace_roots: vec![dir1.path().to_path_buf(), dir2.path().to_path_buf()],
            workspace_name: Some("IgnoredWS".to_string()),
            ..Default::default()
        },
    )
    .unwrap();
    let app = VimaiApp::new(dir1.path()).unwrap();
    assert_eq!(app.workspace_roots, vec![dir1.path().to_path_buf()]);
    assert_eq!(app.workspace_name, None);
}

#[test]
fn empty_pane3_right_bottom_disables_secondary_pane() {
    let dir = tempdir().unwrap();
    std::fs::write(
        dir.path().join("vimai.toml"),
        "[commands]\npane3_right_bottom = \"\"\n",
    )
    .unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    assert!(app.panes.contains_key(&PRIMARY_PANE_ID));
    assert!(!app.panes.contains_key(&vimai::app::SECONDARY_PANE_ID));
}

#[test]
fn escape_vim_fname_escapes_special_chars_and_strips_controls() {
    assert_eq!(
        VimaiApp::escape_vim_fname("my dir/file%#1|a$b\"c'd`e;f!\r\n"),
        "my\\ dir/file\\%\\#1\\|a\\$b\\\"c\\'d\\`e\\;f\\!"
    );
    assert_eq!(VimaiApp::escape_vim_fname("-weird.txt"), "./-weird.txt");
    assert_eq!(VimaiApp::escape_vim_fname("+plus.txt"), "./+plus.txt");
}

#[test]
fn vim_screen_probes_avoid_false_positives_on_code_text() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    let session = app.panes.get_mut(&PRIMARY_PANE_ID).unwrap();
    session.resize(10, 80).unwrap();

    // Code lines containing Bottom/Allow/vec![+]/-- INSERT mid-line must not trigger probes.
    let screen_data = "\x1b[2J\x1b[8;1H// Bottom Allow vec![+] -- INSERT comment\x1b[9;1Hplain line\x1b[10;1H\x1b[5;1H";
    session.process_output(screen_data.as_bytes());
    assert!(!VimaiApp::is_editor_insert_mode(session));
    assert!(!VimaiApp::is_session_buffer_modified(session));
    assert!(!VimaiApp::is_editor_on_last_line(session));

    // Real statusline/ruler/mode banners still trigger properly.
    let real_status = "\x1b[2J\x1b[9;1Hfile.rs [+] │ 100% │ Bot\x1b[10;1H-- INSERT --\x1b[8;1H";
    session.process_output(real_status.as_bytes());
    assert!(VimaiApp::is_editor_insert_mode(session));
    assert!(VimaiApp::is_session_buffer_modified(session));
    assert!(VimaiApp::is_editor_on_last_line(session));

    // Lualine-style leading mode segment also works.
    let lualine = "\x1b[2J\x1b[10;1HINSERT │ file.rs │ 50%\x1b[5;1H";
    session.process_output(lualine.as_bytes());
    assert!(VimaiApp::is_editor_insert_mode(session));
}

#[test]
fn announce_queues_osc_alerts_instead_of_printing_immediately() {
    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    app.announce_error("Boom");
    let alerts = app.drain_terminal_alerts();
    assert!(alerts.iter().any(|s| s == "\x07"));
    assert!(alerts.iter().any(|s| s.starts_with("\x1b]9;VIMAI: ")));
    assert!(alerts.iter().any(|s| s.starts_with("\x1b]777;notify;VIMAI;")));
    assert!(app.drain_terminal_alerts().is_empty());
}
