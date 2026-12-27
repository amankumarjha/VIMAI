use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{backend::TestBackend, Terminal};
use tempfile::tempdir;
use vimai::app::VimaiApp;
use vimai::config::Config;

fn buffer_to_string(buf: &ratatui::buffer::Buffer) -> String {
    let mut screen = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            screen.push_str(buf[(x, y)].symbol());
        }
        screen.push('\n');
    }
    screen
}

#[test]
fn status_bar_displays_accessibility_and_wcag_badges() {
    let mut cfg = Config::default();
    let standard = VimaiApp::build_status_bar_content(&cfg);
    assert!(!standard.contains("[WCAG AAA]"));
    assert!(!standard.contains("[A11y: ON]"));
    assert!(!standard.contains("[ScreenReader]"));

    cfg.accessibility.high_contrast = true;
    assert!(VimaiApp::build_status_bar_content(&cfg).contains("[WCAG AAA]"));

    cfg.accessibility.screen_reader_mode = true;
    assert!(VimaiApp::build_status_bar_content(&cfg).contains("[ScreenReader]"));

    cfg.accessibility.high_contrast = false;
    cfg.accessibility.enabled = true;
    assert!(VimaiApp::build_status_bar_content(&cfg).contains("[A11y: ON]"));
}

#[test]
fn focused_pane_accessible_labels_and_announcements() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    app.focused = "0".to_string();
    assert_eq!(app.focused_pane_accessible_label(), "Navigation (Icon Bar)");
    app.focused = "sidebarNav".to_string();
    assert_eq!(app.focused_pane_accessible_label(), "Navigation (Icon Bar)");
    app.focused = "1".to_string();
    assert!(app.focused_pane_accessible_label().contains("Sidebar"));
    app.focused = "2".to_string();
    assert_eq!(app.focused_pane_accessible_label(), "Editor/Terminal Pane 2");

    app.config.accessibility.screen_reader_mode = true;
    app.focus_next_pane();
    assert!(app.focused != "2");
}

#[test]
fn screen_reader_mode_renders_focused_pane_tags() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.config.accessibility.screen_reader_mode = true;

    let line = app.build_tab_bar_line(2, true);
    let rendered: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    assert!(rendered.contains("[FOCUSED]"));
}

#[test]
fn reduced_motion_toggle_shortcut_updates_state_and_renders_badge() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert!(!app.config.accessibility.reduces_motion());

    app.handle_key_event(KeyCode::F(4), KeyModifiers::ALT);
    assert!(app.config.accessibility.reduces_motion());
    assert!(app.config.accessibility.is_active());

    let mut terminal = Terminal::new(TestBackend::new(160, 40)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let screen = buffer_to_string(terminal.backend().buffer());
    assert!(screen.contains("[ReducedMotion]"));

    app.handle_key_event(KeyCode::F(4), KeyModifiers::ALT);
    assert!(!app.config.accessibility.reduces_motion());
}

#[test]
fn skip_to_main_landmark_f6_cycles_landmarks_and_logs_announcements() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.config.accessibility.enabled = true;

    let initial_count = app.recent_announcements().len();
    app.handle_key_event(KeyCode::F(6), KeyModifiers::NONE);
    let after_first = app.recent_announcements().len();
    assert!(after_first > initial_count);

    app.handle_key_event(KeyCode::F(6), KeyModifiers::NONE);
    let announcements = app.recent_announcements();
    assert!(announcements.len() > after_first);
    assert_ne!(
        announcements[announcements.len() - 1],
        announcements[announcements.len() - 2]
    );
}

#[test]
fn wcag_live_region_renders_status_and_alert_announcements_when_a11y_active() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.config.accessibility.enabled = true;

    app.announce_polite("Workspace synced");
    app.status_message = Some("Workspace synced".to_string());
    assert!(
        app.recent_announcements()
            .iter()
            .any(|m| m.contains("[POLITE]") && m.contains("Workspace synced"))
    );

    let mut terminal = Terminal::new(TestBackend::new(140, 40)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let screen = buffer_to_string(terminal.backend().buffer());
    assert!(screen.contains("[STATUS]") && screen.contains("Workspace synced"));

    app.announce_error("File name cannot be empty");
    app.status_message = Some("Error: File name cannot be empty".to_string());
    assert!(
        app.recent_announcements()
            .iter()
            .any(|m| m.contains("[ASSERTIVE]") && m.contains("File name cannot be empty"))
    );
    terminal.draw(|f| app.render(f)).unwrap();
    let alert_screen = buffer_to_string(terminal.backend().buffer());
    assert!(alert_screen.contains("[ALERT]") && alert_screen.contains("File name cannot be empty"));
}

#[test]
fn screen_reader_high_contrast_flow_canvas_and_roles_render_cleanly() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.config.accessibility.enabled = true;
    app.config.accessibility.high_contrast = true;
    app.config.accessibility.screen_reader_mode = true;
    app.config.accessibility.reduced_motion = true;

    app.handle_key_event(KeyCode::Char('N'), KeyModifiers::SHIFT);
    assert!(app.active_flow_canvas().cards.is_empty());
    app.handle_key_event(KeyCode::Char('n'), KeyModifiers::empty());
    assert_eq!(app.active_flow_canvas().cards.len(), 1);

    let mut terminal = Terminal::new(TestBackend::new(160, 45)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let screen = buffer_to_string(terminal.backend().buffer());
    assert!(screen.contains("[CARD 1/1 SELECTED]"));
    assert!(!screen.contains('·'));
}

#[test]
fn dockerfile_does_not_download_antigravity_or_copilot_clis() {
    let dockerfile = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Dockerfile"))
        .expect("Dockerfile should exist");
    let lower = dockerfile.to_lowercase();
    assert!(!lower.contains("antigravity") && !lower.contains("/usr/local/bin/agy") && !lower.contains("copilot"));
}
