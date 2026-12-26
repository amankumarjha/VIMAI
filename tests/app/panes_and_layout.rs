use ratatui::layout::Rect;
use tempfile::tempdir;
use vimai::app::{VimaiApp, ICONS_PANE_ID, NAV_PANE_ID, PRIMARY_PANE_ID, SECONDARY_PANE_ID};
use vimai::layout::{compute_layout_rects, LayoutNode, SplitDirection, DEFAULT_SPLIT_RATIO};

#[test]
fn layout_height_subtracts_status_bar() {
    assert!(VimaiApp::layout_height(24) < 24);
}

#[test]
fn compute_body_layout_proportions() {
    let area = Rect::new(0, 0, 100, 40);
    let (icons, nav, panes) = VimaiApp::compute_body_layout(area);
    assert_eq!(icons.width, 20);
    assert_eq!(icons.height, 3);
    assert_eq!(icons.y, 0);
    assert_eq!(nav.width, 20);
    assert_eq!(nav.height, 37);
    assert_eq!(nav.y, 3);
    assert_eq!(panes.width, 80);
}

#[test]
fn compute_body_layout_with_custom_width() {
    let area = Rect::new(0, 0, 100, 40);
    let (icons, nav, panes) = VimaiApp::compute_body_layout_with_width(area, 30);
    assert_eq!(icons.width, 30);
    assert_eq!(icons.height, 3);
    assert_eq!(icons.y, 0);
    assert_eq!(nav.width, 30);
    assert_eq!(nav.height, 37);
    assert_eq!(nav.y, 3);
    assert_eq!(panes.width, 70);
}

#[test]
fn get_active_pane_id_returns_focused_pane() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = PRIMARY_PANE_ID.to_string();
    assert_eq!(app.get_active_pane_id(), PRIMARY_PANE_ID);
}

#[test]
fn focus_next_and_previous_pane() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = "sidebarNav".to_string();
    app.focus_next_pane();
    assert_eq!(app.focused, "sidebar");
    app.focus_previous_pane();
    assert_eq!(app.focused, "sidebarNav");
}

#[test]
fn focus_target_sets_focused() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focus_target("sidebarNav");
    assert_eq!(app.focused, "sidebarNav");
}

#[test]
fn save_workspace_state_creates_state_file() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.save_workspace_state().unwrap();
    assert!(dir.path().join(".vimai-state.json").exists());
}

#[test]
fn split_active_pane_vertical_increases_pane_count() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    let initial = app.panes.len();
    app.split_active_pane(SplitDirection::Vertical);
    assert_eq!(app.panes.len(), initial + 1);
}

#[test]
fn split_active_pane_horizontal_increases_pane_count() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    let initial = app.panes.len();
    app.split_active_pane(SplitDirection::Horizontal);
    assert_eq!(app.panes.len(), initial + 1);
}

#[test]
fn add_new_tab_increases_pane_count() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    let initial = app.panes.len();
    app.add_new_tab();
    assert_eq!(app.panes.len(), initial + 1);
}

#[test]
fn close_focused_pane_decreases_pane_count() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.focused = SECONDARY_PANE_ID.to_string();
    let initial = app.panes.len();
    app.close_focused_pane();
    assert_eq!(app.panes.len(), initial - 1);
}

#[test]
fn reset_layout_restores_two_default_panes() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    app.split_active_pane(SplitDirection::Vertical);
    app.split_active_pane(SplitDirection::Horizontal);
    app.reset_layout();
    assert_eq!(app.panes.len(), 2);
    assert!(app.panes.contains_key(&PRIMARY_PANE_ID));
    assert!(app.panes.contains_key(&SECONDARY_PANE_ID));
}

#[test]
fn pane_ids_are_ordered_from_zero_incrementally() {
    assert_eq!(ICONS_PANE_ID, 0);
    assert_eq!(NAV_PANE_ID, 1);
    assert_eq!(PRIMARY_PANE_ID, 2);
    assert_eq!(SECONDARY_PANE_ID, 3);

    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    assert_eq!(app.next_pane_id, 4);
    assert!(app.panes.contains_key(&2) && app.panes.contains_key(&3));

    app.focused = "2".to_string();
    app.split_active_pane(SplitDirection::Vertical);
    assert!(app.panes.contains_key(&4));
    assert_eq!(app.next_pane_id, 5);

    app.split_active_pane(SplitDirection::Horizontal);
    assert!(app.panes.contains_key(&5));
    assert_eq!(app.next_pane_id, 6);

    app.add_new_tab();
    assert!(app.panes.contains_key(&6));
    assert_eq!(app.next_pane_id, 7);
}

#[test]
fn pane_id_by_name_and_name_by_id() {
    assert_eq!(VimaiApp::pane_id_by_name("icons"), Some(ICONS_PANE_ID));
    assert_eq!(VimaiApp::pane_id_by_name("navigation"), Some(ICONS_PANE_ID));
    assert_eq!(VimaiApp::pane_id_by_name("nav-explorer"), Some(NAV_PANE_ID));
    assert_eq!(VimaiApp::pane_id_by_name("editor"), Some(PRIMARY_PANE_ID));
    assert_eq!(VimaiApp::pane_id_by_name("terminal"), Some(SECONDARY_PANE_ID));
    assert_eq!(VimaiApp::pane_id_by_name("pane 4"), Some(4));

    assert_eq!(VimaiApp::pane_name_by_id(0), "icons");
    assert_eq!(VimaiApp::pane_name_by_id(1), "nav-explorer");
    assert_eq!(VimaiApp::pane_name_by_id(2), "editor");
    assert_eq!(VimaiApp::pane_name_by_id(3), "terminal");
    assert_eq!(VimaiApp::pane_name_by_id(4), "pane");
}

#[test]
fn focused_pane_id_maps_all_panes() {
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();

    for (focus, id) in [
        ("sidebarNav", 0),
        ("0", 0),
        ("sidebar", 1),
        ("1", 1),
        ("2", 2),
        ("3", 3),
        ("4", 4),
    ] {
        app.focused = focus.to_string();
        assert_eq!(app.get_focused_pane_id(), id);
    }
}

#[test]
fn test_default_split_ratio_decreases_terminal_height_by_5_percent() {
    assert!((DEFAULT_SPLIT_RATIO - 0.60).abs() < 1e-4);

    let dir = tempdir().unwrap();
    let app = VimaiApp::new(dir.path()).unwrap();
    if let LayoutNode::Split { ratio, .. } = app.layout {
        assert!((ratio - 0.60).abs() < 1e-4);
    } else {
        panic!("Expected Split layout node");
    }

    let panes_area = Rect::new(0, 0, 100, 40);
    let mut rects = Vec::new();
    compute_layout_rects(&app.layout, panes_area, &mut rects);
    assert_eq!(rects.len(), 2);
    let (_, editor_rect) = rects.iter().find(|(id, _)| *id == PRIMARY_PANE_ID).unwrap();
    let (_, term_rect) = rects.iter().find(|(id, _)| *id == SECONDARY_PANE_ID).unwrap();
    assert_eq!(editor_rect.height, 24);
    assert_eq!(term_rect.height, 16);
}

#[test]
fn responsive_layouts_cover_mobile_16_9_and_32_9() {
    use ratatui::{backend::TestBackend, Terminal};
    use unicode_width::UnicodeWidthStr;
    use vimai::app::ViewportClass;
    use vimai::config::Config;

    // Mobile (48x24): vertical stack across full width
    assert_eq!(VimaiApp::viewport_class(48), ViewportClass::Mobile);
    let mobile = Rect::new(0, 0, 48, 23);
    let (m_icons, m_nav, m_panes) = VimaiApp::compute_body_layout(mobile);
    assert_eq!(m_icons.width, 48);
    assert_eq!(m_nav.width, 48);
    assert_eq!(m_panes.width, 48);
    assert_eq!(m_icons.y, 0);
    assert_eq!(m_nav.y, m_icons.bottom());
    assert_eq!(m_panes.y, m_nav.bottom());
    assert!(m_panes.height >= 8);

    // 16:9 standard (120x34): horizontal split with 20% sidebar
    assert_eq!(VimaiApp::viewport_class(120), ViewportClass::Standard);
    let std_area = Rect::new(0, 0, 120, 33);
    let (s_icons, s_nav, s_panes) = VimaiApp::compute_body_layout(std_area);
    assert_eq!(s_icons.width, s_nav.width);
    assert_eq!(s_icons.width, 24);
    assert_eq!(s_panes.width, 96);

    // 32:9 ultrawide (320x45): sidebar capped neatly instead of bloating to 64 cols
    assert_eq!(VimaiApp::viewport_class(320), ViewportClass::Ultrawide);
    let ultra = Rect::new(0, 0, 320, 44);
    let (u_icons, u_nav, u_panes) = VimaiApp::compute_body_layout(ultra);
    assert_eq!(u_icons.width, u_nav.width);
    assert_eq!(u_icons.width, 44);
    assert_eq!(u_panes.width, 276);

    // Explicit resize above 22% still expands sidebar on ultrawide
    let (_, u_resized_nav, _) = VimaiApp::compute_body_layout_with_width(ultra, 30);
    assert!(u_resized_nav.width > 44);

    // Width-adaptive status bar never exceeds screen budget on mobile and adds shortcuts on 32:9
    let cfg = Config::default();
    let mobile_bar: String = VimaiApp::build_status_bar_line_for_width(&cfg, 48)
        .spans
        .iter()
        .map(|s| s.content.as_ref())
        .collect();
    assert!(mobile_bar.width() <= 48, "mobile bar overflowed: '{}'", mobile_bar);
    assert!(mobile_bar.contains("alt+m"));

    let ultra_bar: String = VimaiApp::build_status_bar_line_for_width(&cfg, 320)
        .spans
        .iter()
        .map(|s| s.content.as_ref())
        .collect();
    assert!(ultra_bar.contains("Palette alt+p"));
    assert!(ultra_bar.contains("A11y F1"));

    // End-to-end render smoke check across mobile, 16:9, and 32:9 viewports
    let dir = tempdir().unwrap();
    let mut app = VimaiApp::new(dir.path()).unwrap();
    for (w, h) in [(48u16, 24u16), (120, 34), (320, 45)] {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal.draw(|f| app.render(f)).unwrap();
    }
}
