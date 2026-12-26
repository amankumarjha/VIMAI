use std::fs;
use tempfile::tempdir;
use vimai::config::Config;
use vimai::plugins::explorer::ExplorerPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn explorer_plugin_id_is_correct() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = ExplorerPlugin::new(dir.path(), &cfg);
    assert_eq!(plugin.id(), "explorer");
}

#[test]
fn explorer_plugin_selectable_count_non_zero() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("file.txt"), "content").unwrap();
    let cfg = Config::default();
    let plugin = ExplorerPlugin::new(dir.path(), &cfg);
    assert!(plugin.selectable_count() >= 1);
}

#[test]
fn explorer_lines_do_not_contain_action_buttons() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let lines = plugin.render_lines(40);
    assert!(!lines.iter().any(|l| l.contains("+ New File")));
    assert!(!lines.iter().any(|l| l.contains("+ New Folder")));
    assert!(!lines.iter().any(|l| l.contains("🗑 Delete")));
    assert!(!lines.iter().any(|l| l.contains("↺ Restore Deleted")));
}

#[test]
fn execute_file_action_remove_folder_from_workspace() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let cmd = plugin.execute_file_action("remove-folder-from-workspace");
    assert_eq!(cmd, vec![SidebarCommand::RemoveFolderFromWorkspace(None)]);
}

#[test]
fn execute_file_action_remove_folder_with_multiple_roots() {
    let dir = tempdir().unwrap();
    let extra_dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.on_roots_changed(&[dir.path().to_path_buf(), extra_dir.path().to_path_buf()]);
    assert_eq!(plugin.roots.len(), 2);
    let extra_pos = plugin.items.iter().position(|i| i.path == extra_dir.path()).unwrap();
    plugin.selected = extra_pos;
    let cmd = plugin.execute_file_action("remove-folder-from-workspace");
    assert_eq!(
        cmd,
        vec![SidebarCommand::RemoveFolderFromWorkspace(Some(
            extra_dir.path().to_path_buf()
        ))]
    );
}

#[test]
fn execute_file_action_create_file_enters_create_mode() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.selected = 0;
    plugin.execute_file_action("create-file");
    assert_eq!(plugin.create_mode.as_deref(), Some("file"));
}

#[test]
fn execute_file_action_create_dir_enters_create_mode() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.selected = 0;
    plugin.execute_file_action("create-dir");
    assert_eq!(plugin.create_mode.as_deref(), Some("dir"));
}

#[test]
fn get_selected_root_returns_root_path() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let plugin = ExplorerPlugin::new(dir.path(), &cfg);
    assert!(plugin.get_selected_root().is_some());
}

#[test]
fn delete_selected_removes_file_and_restore_brings_it_back() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("subdir");
    fs::create_dir(&sub).unwrap();
    let test_file = sub.join("test.txt");
    fs::write(&test_file, "hello world").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let subdir_pos = plugin.items.iter().position(|i| i.path == sub).unwrap();
    plugin.execute_by_index(subdir_pos, &cfg);
    plugin.rebuild_tree();

    let file_pos = plugin.items.iter().position(|i| i.path == test_file).unwrap();
    plugin.selected = file_pos;

    plugin.delete_selected();
    assert!(!test_file.exists());
    assert_eq!(plugin.deleted_history.len(), 1);

    plugin.restore_last_deleted();
    assert!(test_file.exists());
    assert!(plugin.deleted_history.is_empty());
}

#[test]
fn delete_selected_folder_restores_nested_files_and_empty_subdirs() {
    let dir = tempdir().unwrap();
    let folder = dir.path().join("my_folder");
    let nested = folder.join("nested");
    let empty_sub = folder.join("empty_sub");
    fs::create_dir_all(&nested).unwrap();
    fs::create_dir_all(&empty_sub).unwrap();
    fs::write(folder.join("top.txt"), "top content").unwrap();
    fs::write(nested.join("inner.rs"), "fn inner() {}\n").unwrap();

    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    let folder_pos = plugin.items.iter().position(|i| i.path == folder).unwrap();
    plugin.selected = folder_pos;

    plugin.delete_selected();
    assert!(!folder.exists());
    assert_eq!(plugin.deleted_history.len(), 1);
    assert!(plugin.last_error.is_none());

    plugin.restore_last_deleted();
    assert!(folder.is_dir());
    assert!(empty_sub.is_dir());
    assert_eq!(fs::read_to_string(folder.join("top.txt")).unwrap(), "top content");
    assert_eq!(
        fs::read_to_string(nested.join("inner.rs")).unwrap(),
        "fn inner() {}\n"
    );
    assert!(plugin.deleted_history.is_empty());
    assert!(plugin.last_error.is_none());
}

#[test]
fn commit_create_creates_file_on_disk() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.selected = 0;
    plugin.execute_file_action("create-file");
    plugin.create_name = "created.txt".to_string();
    plugin.commit_create();
    assert!(dir.path().join("created.txt").exists());
}

#[test]
fn commit_create_creates_directory_on_disk() {
    let dir = tempdir().unwrap();
    let cfg = Config::default();
    let mut plugin = ExplorerPlugin::new(dir.path(), &cfg);
    plugin.selected = 0;
    plugin.execute_file_action("create-dir");
    plugin.create_name = "new_dir".to_string();
    plugin.commit_create();
    assert!(dir.path().join("new_dir").is_dir());
}

#[test]
fn get_selected_item_returns_item() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("foo.txt"), "").unwrap();
    let cfg = Config::default();
    let plugin = ExplorerPlugin::new(dir.path(), &cfg);
    assert!(plugin.get_selected_item().is_some());
}
