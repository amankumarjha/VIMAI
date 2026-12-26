mod editor_types;
pub mod loader;
pub mod shortcuts;
pub mod types;

pub use loader::ConfigManager;
pub use shortcuts::ShortcutsConfig;
pub use types::{
    AccessibilityConfig, AiCommitConfig, CommandsConfig, Config, ExplorerConfig, GitConfig,
    HooksConfig, SearchConfig, StateConfig,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn default_config_expands_shortcuts() {
        let cfg = ConfigManager::defaults();
        assert_eq!(cfg.shortcuts.base_shortcut, "alt");
        assert!(cfg
            .shortcuts
            .split_vertical
            .contains(&"alt+v".to_string()));
        assert!(cfg
            .shortcuts
            .split_horizontal
            .contains(&"alt+h".to_string()));
        assert!(cfg
            .shortcuts
            .resize_width_increase
            .contains(&"alt+right".to_string()));
        assert!(cfg
            .shortcuts
            .resize_width_decrease
            .contains(&"alt+left".to_string()));
        assert!(cfg
            .shortcuts
            .resize_height_increase
            .contains(&"alt+up".to_string()));
        assert!(cfg
            .shortcuts
            .resize_height_decrease
            .contains(&"alt+down".to_string()));
        assert!(cfg.shortcuts.command_palette.contains(&"ctrl+shift+p".to_string()));
        assert!(cfg.shortcuts.file_search_popup.contains(&"alt+e".to_string()));
        assert!(cfg.shortcuts.search.contains(&"alt+f".to_string()));
        assert!(cfg.shortcuts.close_pane.contains(&"ctrl+w".to_string()));
        assert!(cfg.shortcuts.save_file.contains(&"ctrl+s".to_string()));
        assert!(cfg.shortcuts.rename.contains(&"f2".to_string()));
    }

    #[test]
    fn expand_env_string_works() {
        let mut bindings = HashMap::new();
        bindings.insert("TEST_VAR".to_string(), "hello".to_string());
        let res = ConfigManager::expand_env_string("foo ${env:TEST_VAR:-bar} {{TEST_VAR}}", &bindings);
        assert_eq!(res, "foo hello hello");

        let res2 = ConfigManager::expand_env_string("${env:NONEXISTENT:-fallback_val}", &bindings);
        assert_eq!(res2, "fallback_val");
    }
}

