use std::fs;
use tempfile::tempdir;
use vimai::plugins::search::SearchPlugin;
use vimai::plugins::SidebarPlugin;

#[test]
fn search_plugin_id_is_correct() {
    let dir = tempdir().unwrap();
    let plugin = SearchPlugin::new(dir.path());
    assert_eq!(plugin.id(), "search");
}

#[test]
fn search_plugin_executes_search_and_finds_results() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    let file = path.join("example.txt");
    fs::write(&file, "first line\nneedle in haystack\nthird line\n").unwrap();

    let mut plugin = SearchPlugin::new(path);
    plugin.query = "needle".to_string();
    plugin.execute_search();

    assert_eq!(plugin.results.len(), 1);
    assert_eq!(plugin.results[0].line_number, 2);
    assert!(plugin.results[0].line_text.contains("needle in haystack"));
}

#[test]
fn search_plugin_no_results_for_missing_term() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    let file = path.join("data.txt");
    fs::write(&file, "hello world\n").unwrap();

    let mut plugin = SearchPlugin::new(path);
    plugin.query = "zzzzz".to_string();
    plugin.execute_search();

    assert!(plugin.results.is_empty());
}

#[test]
fn search_plugin_multiple_matches() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    let file = path.join("code.rs");
    fs::write(&file, "fn foo() {}\nfn foo_bar() {}\nfn baz() {}\n").unwrap();

    let mut plugin = SearchPlugin::new(path);
    plugin.query = "foo".to_string();
    plugin.execute_search();

    assert_eq!(plugin.results.len(), 2);
}

#[test]
fn search_plugin_render_lines_non_empty_after_search() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    let file = path.join("test.txt");
    fs::write(&file, "found\n").unwrap();

    let mut plugin = SearchPlugin::new(path);
    plugin.query = "found".to_string();
    plugin.execute_search();

    let lines = plugin.render_lines(40);
    assert!(!lines.is_empty());
}

#[test]
fn search_plugin_renders_full_meaning_flags_and_toggles() {
    use crossterm::event::{KeyCode, KeyModifiers};
    use vimai::config::Config;

    let dir = tempdir().unwrap();
    let mut plugin = SearchPlugin::new(dir.path());
    let cfg = Config::default();

    let lines = plugin.render_lines(50);
    assert!(lines.iter().any(|l| l.contains("[Case-Insensitive: ON]")));
    assert!(lines.iter().any(|l| l.contains("[Whole Word: OFF]")));

    // Toggle case-insensitive with Alt+C
    plugin.handle_key(KeyCode::Char('c'), KeyModifiers::ALT, &cfg);
    assert!(!plugin.case_insensitive);
    let lines2 = plugin.render_lines(50);
    assert!(lines2.iter().any(|l| l.contains("[Case-Insensitive: OFF]")));

    // Toggle whole word with Alt+W
    plugin.handle_key(KeyCode::Char('w'), KeyModifiers::ALT, &cfg);
    assert!(plugin.whole_word);
    let lines3 = plugin.render_lines(50);
    assert!(lines3.iter().any(|l| l.contains("[Whole Word: ON]")));

    // Toggle by click on row 2
    plugin.handle_click_at(2, 5, &cfg); // click case-insensitive flag
    assert!(plugin.case_insensitive);
    plugin.handle_click_at(2, 30, &cfg); // click whole-word flag
    assert!(!plugin.whole_word);
}

#[test]
fn search_plugin_word_wraps_flags_on_default_width_40() {
    use vimai::config::Config;

    let dir = tempdir().unwrap();
    let mut plugin = SearchPlugin::new(dir.path());
    let cfg = Config::default();

    // In a 40-character sidebar, flags wrap across two lines so text does not overflow
    let lines = plugin.render_lines(40);
    for line in &lines {
        assert!(
            line.chars().count() <= 40,
            "Line exceeds 40 characters: {:?}",
            line
        );
    }

    assert!(lines[2].contains("Flags: [Case-Insensitive: ON]"));
    assert!(lines[3].contains("[Whole Word: OFF]"));
    assert_eq!(lines[4], "─".repeat(40));

    // Clicking row 2 toggles case-insensitive
    plugin.handle_click_at(2, 5, &cfg);
    assert!(!plugin.case_insensitive);
    let lines2 = plugin.render_lines(40);
    assert!(lines2[2].contains("Flags: [Case-Insensitive: OFF]"));

    // Clicking row 3 toggles whole-word
    plugin.handle_click_at(3, 10, &cfg);
    assert!(plugin.whole_word);
    let lines3 = plugin.render_lines(40);
    assert!(lines3[3].contains("[Whole Word: ON]"));
}

#[test]
fn search_plugin_wrapped_flags_results_click_and_selected_index() {
    use vimai::config::Config;
    use vimai::plugins::SidebarCommand;

    let dir = tempdir().unwrap();
    let path = dir.path();
    let file = path.join("matched.rs");
    fs::write(&file, "first line\nneedle match\n").unwrap();

    let mut plugin = SearchPlugin::new(path);
    let cfg = Config::default();
    plugin.query = "needle".to_string();
    plugin.execute_search();

    assert_eq!(plugin.results.len(), 1);

    // Render at width 40:
    // row 0: Search
    // row 1: Replace
    // row 2: Flags: [Case-Insensitive: ON]
    // row 3:        [Whole Word: OFF]
    // row 4: ────────────────────────────────────────
    // row 5: > matched.rs:2 - needle match
    let lines = plugin.render_lines(40);
    assert_eq!(lines.len(), 6);
    assert!(lines[5].contains("matched.rs:2 - needle match"));

    // Selected index defaults to 0 (Search input)
    assert_eq!(plugin.selected_index(), Some(0));

    // When result 0 is selected (plugin.selected = 2), selected_index points to visual row 5
    plugin.selected = 2;
    assert_eq!(plugin.selected_index(), Some(5));

    // Clicking on row 5 opens result 0
    let cmds = plugin.handle_click_at(5, 5, &cfg);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        SidebarCommand::OpenFile { path, line, .. } => {
            assert_eq!(path, &file);
            assert_eq!(*line, Some(2));
        }
        other => panic!("Unexpected command: {:?}", other),
    }
}

#[test]
fn search_plugin_executes_search() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    let file = path.join("example.txt");
    fs::write(&file, "first line\nneedle in haystack\nthird line\n").unwrap();

    let mut plugin = SearchPlugin::new(path);
    plugin.query = "needle".to_string();
    plugin.execute_search();

    assert_eq!(plugin.results.len(), 1);
    assert_eq!(plugin.results[0].line_number, 2);
    assert!(plugin.results[0].line_text.contains("needle in haystack"));
}

#[test]
fn search_plugin_replace_updates_files_and_returns_status() {
    use crossterm::event::{KeyCode, KeyModifiers};
    use vimai::config::Config;
    use vimai::plugins::SidebarCommand;

    let dir = tempdir().unwrap();
    let f1 = dir.path().join("a.rs");
    let f2 = dir.path().join("b.rs");
    fs::write(&f1, "fn old_fn() {}\nlet x = old_fn();\n").unwrap();
    fs::write(&f2, "use crate::old_fn;\n").unwrap();

    let cfg = Config::default();
    let mut plugin = SearchPlugin::new(dir.path());
    plugin.query = "old_fn".to_string();
    plugin.execute_search();
    assert_eq!(plugin.results.len(), 3);

    // Move to Replace row (index 1) and verify active cursor renders on Replace line
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(1));
    for ch in "new_fn".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    let lines = plugin.render_lines(80);
    assert!(lines[1].contains("Replace: new_fn_"));

    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(cmds.iter().any(|c| matches!(
        c,
        SidebarCommand::SetStatus(msg) if msg.contains("Replaced 3 occurrence(s) in 2 file(s)")
    )));
    assert_eq!(fs::read_to_string(&f1).unwrap(), "fn new_fn() {}\nlet x = new_fn();\n");
    assert_eq!(fs::read_to_string(&f2).unwrap(), "use crate::new_fn;\n");
    assert!(plugin.results.is_empty());
}

#[test]
fn search_plugin_async_replace_completes_via_poll_events() {
    use crossterm::event::{KeyCode, KeyModifiers};
    use vimai::config::Config;
    use vimai::plugins::SidebarCommand;

    let dir = tempdir().unwrap();
    let f1 = dir.path().join("sample.rs");
    fs::write(&f1, "let alpha = alpha;\n").unwrap();

    let cfg = Config::default();
    let mut plugin = SearchPlugin::new(dir.path());
    plugin.enable_async_io();
    plugin.query = "alpha".to_string();
    plugin.replacement = "beta".to_string();
    plugin.selected = 1;

    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(cmds.iter().any(|c| matches!(c, SidebarCommand::SetStatus(m) if m.contains("background"))));

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut pending = Vec::new();
    while std::time::Instant::now() < deadline {
        if plugin.poll_events() {
            pending = plugin.take_pending_commands();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    assert!(pending.iter().any(|c| matches!(
        c,
        SidebarCommand::SetStatus(m) if m.contains("Replaced 2 occurrence(s) in 1 file(s)")
    )));
    assert_eq!(fs::read_to_string(&f1).unwrap(), "let beta = beta;\n");
    assert!(plugin.results.is_empty());
}


