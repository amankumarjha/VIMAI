use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use tempfile::tempdir;

use vimai::app::VimaiApp;
use vimai::config::Config;
use vimai::plugins::git::GitPlugin;
use vimai::plugins::SidebarPlugin;

/// Helper: make test terminal and render full app into a string.
fn render_app_to_string(app: &mut VimaiApp, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let buffer = terminal.backend().buffer();
    let mut text = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            text.push_str(buffer[(x, y)].symbol());
        }
        text.push('\n');
    }
    text
}

#[test]
fn test_nav_git_ui_rendering_and_metadata() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let mut app = VimaiApp::new(root).unwrap();
    app.sidebar_host.activate_view("git");
    app.focused = "sidebar".to_string();

    let rendered = render_app_to_string(&mut app, 120, 40);

    // 1. Verify Navigation Header displays NAV-GIT
    assert!(rendered.contains("NAV-GIT"), "Must render NAV-GIT header");

    // 2. Verify Action buttons are rendered
    assert!(rendered.contains("Stage All"), "Must render Stage All action");
    assert!(rendered.contains("Commit"), "Must render Commit action");
    assert!(rendered.contains("Checkout"), "Must render Checkout action");

    // 3. Verify Plugin metadata
    let plugin = app.sidebar_host.get_plugin("git").unwrap();
    assert_eq!(plugin.id(), "git");
    assert_eq!(plugin.label(), "git");
    assert_eq!(plugin.icon(), "⎇");
}

#[test]
fn test_nav_git_ui_interactive_typing_shortcuts_and_cancel() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cfg = Config::default();

    let mut plugin = GitPlugin::new(root);

    // ── 1. Commit Mode Typing, Backspace, and Esc ─────────────────────────────
    plugin.commit_mode = true;
    plugin.commit_message.clear();

    for ch in "feat: add ui tests".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.commit_message, "feat: add ui tests");

    plugin.handle_key(KeyCode::Backspace, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.commit_message, "feat: add ui test");

    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.commit_mode);
    assert!(plugin.commit_message.is_empty());

    // ── 2. New Branch Mode Typing, Backspace, and Esc ─────────────────────────
    plugin.checkout_new_mode = true;
    plugin.new_branch_input.clear();

    for ch in "feature/fast-search".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.new_branch_input, "feature/fast-search");

    plugin.handle_key(KeyCode::Esc, KeyModifiers::empty(), &cfg);
    assert!(!plugin.checkout_new_mode);
    assert!(plugin.new_branch_input.is_empty());
}

#[test]
fn test_nav_git_ui_cursor_clicks_on_actions() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cfg = Config::default();

    let mut plugin = GitPlugin::new(root);

    // ── 1. Cursor Click on Stage All button (row 2) ───────────────────────────
    let click_stage = plugin.handle_click(2, &cfg);
    assert!(click_stage.iter().any(|c| matches!(
        c,
        vimai::plugins::SidebarCommand::SetStatus(msg) if msg.contains("Stage failed:")
    )));
    assert_eq!(plugin.selected, 0);

    // ── 2. Cursor Click on Commit button (row 4) ──────────────────────────────
    let _ = plugin.handle_click(4, &cfg);
    assert!(plugin.commit_mode, "Clicking Commit button row must activate commit mode");
    plugin.commit_mode = false;

    // ── 3. Cursor Click on New Branch button (row 6) ──────────────────────────
    let _ = plugin.handle_click(6, &cfg);
    assert!(plugin.checkout_new_mode, "Clicking New Branch row must activate new branch mode");
    plugin.checkout_new_mode = false;
}
