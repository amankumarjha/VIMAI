use crossterm::event::{KeyCode, KeyModifiers};
use vimai::config::Config;
use vimai::plugins::layout::LayoutPlugin;
use vimai::plugins::{SidebarCommand, SidebarPlugin};

#[test]
fn layout_plugin_id_is_correct() {
    let plugin = LayoutPlugin::new();
    assert_eq!(plugin.id(), "layout");
}

#[test]
fn layout_plugin_initial_selected_index_is_zero() {
    let plugin = LayoutPlugin::new();
    assert_eq!(plugin.selected_index(), Some(0));
}

#[test]
fn layout_plugin_navigates_down() {
    let mut plugin = LayoutPlugin::new();
    let cfg = Config::default();
    // 'j' does not navigate
    plugin.handle_key(KeyCode::Char('j'), KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));
    // Arrow down navigates
    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(1));
}

#[test]
fn layout_plugin_navigates_up() {
    let mut plugin = LayoutPlugin::new();
    let cfg = Config::default();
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
fn layout_plugin_key_1_triggers_split_vertical() {
    let mut plugin = LayoutPlugin::new();
    let cfg = Config::default();
    let cmds = plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::SplitVertical]);
}

#[test]
fn layout_plugin_key_2_triggers_split_horizontal() {
    let mut plugin = LayoutPlugin::new();
    let cfg = Config::default();
    let cmds = plugin.handle_key(KeyCode::Char('2'), KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::SplitHorizontal]);
}

#[test]
fn layout_plugin_key_9_triggers_reset_layout() {
    let mut plugin = LayoutPlugin::new();
    let cfg = Config::default();
    let cmds = plugin.handle_key(KeyCode::Char('9'), KeyModifiers::empty(), &cfg);
    assert_eq!(cmds, vec![SidebarCommand::ResetLayout]);
}

#[test]
fn layout_plugin_render_lines_count() {
    let plugin = LayoutPlugin::new();
    // At width 80 (unwrapped), all 9 actions fit on single lines
    assert_eq!(plugin.render_lines(80).len(), 9);
    // At width 40, all 9 actions fit cleanly without overflow
    let lines40 = plugin.render_lines(40);
    assert_eq!(lines40.len(), 9);
    for line in &lines40 {
        assert!(line.chars().count() <= 40, "Line exceeds width 40: {:?}", line);
    }
    // At width 32, action 2 (Split Pane Horizontally) wraps to 2 lines
    let lines32 = plugin.render_lines(32);
    assert!(lines32.len() > 9);
    for line in &lines32 {
        assert!(line.chars().count() <= 32, "Line exceeds width 32: {:?}", line);
    }
}

#[test]
fn layout_plugin_render_lines_content() {
    let plugin = LayoutPlugin::new();
    let lines = plugin.render_lines(40);
    assert!(lines[0].contains("Split Pane Vertically"));
    assert!(lines[1].contains("Split Pane Horizontally"));
    assert!(lines[1].contains("[Alt+h]"));
}

#[test]
fn layout_plugin_word_wraps_at_narrow_width() {
    let mut plugin = LayoutPlugin::new();
    let cfg = Config::default();

    // At width 25, labels and shortcuts wrap cleanly
    let lines = plugin.render_lines(25);
    for line in &lines {
        assert!(line.chars().count() <= 25, "Line exceeds width 25: {:?}", line);
    }

    // Verify row mapping correctly maps both visual lines of action 1 (SplitHorizontal)
    let act_1_first_row = plugin.row_to_action.lock().unwrap().iter().position(|&idx| idx == 1).unwrap();
    assert_eq!(plugin.handle_click(act_1_first_row, &cfg), vec![SidebarCommand::SplitHorizontal]);
    assert_eq!(plugin.handle_click(act_1_first_row + 1, &cfg), vec![SidebarCommand::SplitHorizontal]);
}

#[test]
fn layout_plugin_navigation_and_actions() {
    let mut plugin = LayoutPlugin::new();
    let cfg = Config::default();

    assert_eq!(plugin.id(), "layout");
    assert_eq!(plugin.selected_index(), Some(0));

    plugin.handle_key(KeyCode::Down, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(1));

    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.selected_index(), Some(0));

    assert_eq!(
        plugin.handle_key(KeyCode::Char('1'), KeyModifiers::empty(), &cfg),
        vec![SidebarCommand::SplitVertical]
    );
    assert_eq!(
        plugin.handle_key(KeyCode::Char('2'), KeyModifiers::empty(), &cfg),
        vec![SidebarCommand::SplitHorizontal]
    );
    assert_eq!(
        plugin.handle_key(KeyCode::Char('9'), KeyModifiers::empty(), &cfg),
        vec![SidebarCommand::ResetLayout]
    );

    assert_eq!(plugin.render_lines(80).len(), 9);
    let lines = plugin.render_lines(40);
    assert_eq!(lines.len(), 9);
    for line in &lines {
        assert!(line.chars().count() <= 40, "Line exceeds width 40: {:?}", line);
    }
    assert!(lines[0].contains("Split Pane Vertically"));
    assert!(lines[1].contains("Split Pane Horizontally"));
    assert!(lines[1].contains("[Alt+h]"));

    assert_eq!(plugin.handle_click(1, &cfg), vec![SidebarCommand::SplitHorizontal]);
    assert_eq!(plugin.handle_click(2, &cfg), vec![SidebarCommand::ClosePane]);
    assert_eq!(plugin.handle_click(3, &cfg), vec![SidebarCommand::NewTab]);
}

