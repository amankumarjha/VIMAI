use std::fs;
use tempfile::tempdir;
use vimai::swap_file::{
    find_swap_files, is_any_swap_file, is_swap_file_for_target, process_swap_files,
};

#[test]
fn find_swap_files_detects_swp_file() {
    let dir = tempdir().unwrap();
    let target_file = dir.path().join("main.rs");
    fs::write(&target_file, "fn main() {}").unwrap();

    let swap_file = dir.path().join(".main.rs.swp");
    fs::write(&swap_file, "b0VIM").unwrap();

    let found = find_swap_files(&target_file, dir.path());
    assert!(found.contains(&swap_file));
}

#[test]
fn find_swap_files_no_swap_file() {
    let dir = tempdir().unwrap();
    let target_file = dir.path().join("main.rs");
    fs::write(&target_file, "fn main() {}").unwrap();

    let found = find_swap_files(&target_file, dir.path());
    assert!(found.is_empty());
}

#[test]
fn process_swap_files_deletes_swap_file() {
    let dir = tempdir().unwrap();
    let target_file = dir.path().join("main.rs");
    fs::write(&target_file, "fn main() {}").unwrap();

    let swap_file = dir.path().join(".main.rs.swp");
    fs::write(&swap_file, "b0VIM").unwrap();

    let result = process_swap_files(&target_file, "delete", dir.path());
    assert_eq!(result.deleted_swap_files.len(), 1);
    assert!(!swap_file.exists());
}

#[test]
fn process_swap_files_no_op_when_no_swap() {
    let dir = tempdir().unwrap();
    let target_file = dir.path().join("lib.rs");
    fs::write(&target_file, "pub mod app;").unwrap();

    let result = process_swap_files(&target_file, "delete", dir.path());
    assert!(result.deleted_swap_files.is_empty());
}

#[test]
fn switching_files_in_app_deletes_unmodified_swap_file() {
    let dir = tempdir().unwrap();
    let file_a = dir.path().join("file_a.txt");
    let file_b = dir.path().join("file_b.txt");
    fs::write(&file_a, "Hello A").unwrap();
    fs::write(&file_b, "Hello B").unwrap();

    let mut app = vimai::app::VimaiApp::new(dir.path()).unwrap();

    // Open file A
    app.open_file_in_editor_with_focus(&file_a, None, true);
    assert_eq!(app.active_file.as_deref(), Some(file_a.as_path()));

    // Create a swap file for file A
    let swp_a = dir.path().join(".file_a.txt.swp");
    fs::write(&swp_a, "b0VIM").unwrap();
    assert!(swp_a.exists());

    // Switch to file B while file A was NOT modified
    app.open_file_in_editor_with_focus(&file_b, None, false);
    assert_eq!(app.active_file.as_deref(), Some(file_b.as_path()));

    // Swap file for file A should have been automatically deleted
    assert!(!swp_a.exists(), "Unmodified file A's swap file should be deleted on switch");
}

#[test]
fn switching_files_in_app_preserves_modified_swap_file() {
    let dir = tempdir().unwrap();
    let file_a = dir.path().join("file_a.txt");
    let file_b = dir.path().join("file_b.txt");
    fs::write(&file_a, "Hello A").unwrap();
    fs::write(&file_b, "Hello B").unwrap();

    let mut app = vimai::app::VimaiApp::new(dir.path()).unwrap();

    // Open file A
    app.open_file_in_editor_with_focus(&file_a, None, true);
    assert_eq!(app.active_file.as_deref(), Some(file_a.as_path()));

    // Create a swap file for file A
    let swp_a = dir.path().join(".file_a.txt.swp");
    fs::write(&swp_a, "b0VIM").unwrap();
    assert!(swp_a.exists());

    // Simulate file A being modified (Vim displays [+] on statusline)
    if let Some(session) = app.panes.get_mut(&vimai::app::PRIMARY_PANE_ID) {
        let rows = session.terminal.screen().size().0;
        let msg = format!("\x1b[{};1Hfile_a.txt [+] 1,1 All", rows);
        session.process_output(msg.as_bytes());
    }

    // Switch to file B
    app.open_file_in_editor_with_focus(&file_b, None, false);

    // Swap file for file A should be preserved because it was modified
    assert!(swp_a.exists(), "Modified file A's swap file should be preserved on switch");
}

#[test]
fn clean_blank_swap_files_removes_stale_and_temp_files() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("foo.rs");
    fs::write(&file, "fn foo() {}").unwrap();

    let swp = dir.path().join(".foo.rs.swp");
    fs::write(&swp, "b0VIM").unwrap();
    let tmp = dir.path().join(".viminfa.tmp");
    fs::write(&tmp, "").unwrap();

    assert!(swp.exists());
    assert!(tmp.exists());

    vimai::swap_file::clean_blank_swap_files(dir.path(), None, false);

    assert!(!swp.exists(), "Swap file should be removed");
    assert!(!tmp.exists(), "Viminfo tmp file should be removed");
}

#[test]
fn is_any_swap_file_rejects_source_and_artifact_extensions() {
    assert!(!is_any_swap_file("foo.swift"));
    assert!(!is_any_swap_file("my.switch"));
    assert!(!is_any_swap_file("app.swagger"));
    assert!(!is_any_swap_file("bundle.swc"));
    assert!(!is_any_swap_file("icon.svg"));
    assert!(!is_any_swap_file(".swc"));
    assert!(!is_any_swap_file("main.rs.swp.bak"));
    assert!(!is_any_swap_file(".main.rs.swz"));

    assert!(is_any_swap_file(".main.rs.swp"));
    assert!(is_any_swap_file(".main.rs.swo"));
    assert!(is_any_swap_file(".main.rs.swn"));
    assert!(is_any_swap_file(".main.rs.swa"));
    assert!(is_any_swap_file(".main.rs.swc"));
    assert!(is_any_swap_file("%home%user%main.rs.swp"));
    assert!(is_any_swap_file(".swp"));
}

#[test]
fn is_swap_file_for_target_requires_exact_match() {
    let target = std::path::Path::new("/tmp/project/main.rs");
    assert!(is_swap_file_for_target(".main.rs.swp", target));
    assert!(is_swap_file_for_target(".main.rs.swo", target));
    assert!(is_swap_file_for_target("%tmp%project%main.rs.swp", target));

    assert!(!is_swap_file_for_target(".domain.rs.swp", target));
    assert!(!is_swap_file_for_target(".main.rs.bak.swp", target));
    assert!(!is_swap_file_for_target("%other%project%main.rs.swp", target));
    assert!(!is_swap_file_for_target(".main.py.swp", target));
    assert!(!is_swap_file_for_target(".main.rs.swp", std::path::Path::new("/")));
}

#[test]
fn find_swap_files_in_swap_dir_only_returns_matching_target() {
    let dir = tempdir().unwrap();
    let target = dir.path().join("main.rs");
    fs::write(&target, "fn main() {}").unwrap();

    let swap_dir = dir.path().join(".vim/swap");
    fs::create_dir_all(&swap_dir).unwrap();
    let expected = swap_dir.join(format!("{}.swp", target.to_string_lossy().replace('/', "%")));
    let unrelated = swap_dir.join(".other.rs.swp");
    let unrelated_same_name = swap_dir.join("%elsewhere%main.rs.swp");
    let swift_file = swap_dir.join("View.swift");
    fs::write(&expected, "b0VIM").unwrap();
    fs::write(&unrelated, "b0VIM").unwrap();
    fs::write(&unrelated_same_name, "b0VIM").unwrap();
    fs::write(&swift_file, "struct View {}").unwrap();

    let found = find_swap_files(&target, dir.path());
    assert_eq!(found, vec![expected]);
}

