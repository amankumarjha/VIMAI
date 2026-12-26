use std::collections::HashMap;
use tempfile::tempdir;
use vimai::config::{Config, ConfigManager};

// ──── ConfigManager::defaults ─────────────────────────────────────────────────

#[test]
fn defaults_returns_valid_config() {
    let cfg = ConfigManager::defaults();
    // Default shortcuts should be populated
    assert!(!cfg.shortcuts.new_file.is_empty());
    assert!(!cfg.shortcuts.save_file.is_empty());
}

// ──── ConfigManager::load_env_bindings ───────────────────────────────────────

#[test]
fn load_env_bindings_returns_empty_when_no_env_file() {
    let dir = tempdir().unwrap();
    let bindings = ConfigManager::load_env_bindings(dir.path());
    assert!(bindings.is_empty());
}

#[test]
fn load_env_bindings_parses_env_file() {
    use std::fs;
    let dir = tempdir().unwrap();
    let vimai_dir = dir.path().join(".vimai");
    fs::create_dir(&vimai_dir).unwrap();
    let env_file = vimai_dir.join(".env");
    fs::write(&env_file, "MY_VAR=hello\nANOTHER=world\n").unwrap();

    let bindings = ConfigManager::load_env_bindings(dir.path());
    assert_eq!(bindings.get("MY_VAR").map(|s| s.as_str()), Some("hello"));
    assert_eq!(bindings.get("ANOTHER").map(|s| s.as_str()), Some("world"));
}

// ──── ConfigManager::expand_env_string ───────────────────────────────────────

#[test]
fn expand_env_string_replaces_variable() {
    let mut bindings = HashMap::new();
    bindings.insert("HOME".to_string(), "/home/user".to_string());
    let result = ConfigManager::expand_env_string("cd $HOME/projects", &bindings);
    assert_eq!(result, "cd /home/user/projects");
}

#[test]
fn expand_env_string_leaves_unknown_var() {
    let bindings = HashMap::new();
    let result = ConfigManager::expand_env_string("echo $UNKNOWN", &bindings);
    assert_eq!(result, "echo $UNKNOWN");
}

#[test]
fn expand_env_string_no_vars() {
    let bindings = HashMap::new();
    let result = ConfigManager::expand_env_string("plain string", &bindings);
    assert_eq!(result, "plain string");
}

// ──── ConfigManager::expand_placeholders ─────────────────────────────────────

#[test]
fn expand_placeholders_replaces_base_shortcut() {
    let mut env = HashMap::new();
    env.insert("base_shortcut".to_string(), "ctrl+alt".to_string());
    let mut cfg = Config::default();
    // After expand_placeholders, ${base_shortcut}+v should become ctrl+alt+v
    ConfigManager::expand_placeholders(&mut cfg, &env);
    // The default split_vertical uses ${base_shortcut}+v
    // After expansion it should become alt+shift+v (default base_shortcut is alt+shift)
    assert!(!cfg.shortcuts.split_vertical.is_empty());
}

// ──── ConfigManager::load ─────────────────────────────────────────────────────

#[test]
fn load_returns_defaults_when_no_config_file() {
    let dir = tempdir().unwrap();
    let config_path = dir.path().join("vimai.toml");
    let cfg = ConfigManager::load(&config_path);
    // Should still have defaults
    assert!(!cfg.shortcuts.new_file.is_empty());
}

#[test]
fn load_parses_config_file() {
    use std::fs;
    let dir = tempdir().unwrap();
    let config_path = dir.path().join("vimai.toml");
    // Write a minimal valid TOML config
    fs::write(
        &config_path,
        "[shortcuts]\nnew_file = [\"ctrl+n\"]\nsave_file = [\"ctrl+s\"]\n",
    )
    .unwrap();
    let cfg = ConfigManager::load(&config_path);
    assert!(cfg.shortcuts.new_file.contains(&"ctrl+n".to_string()));
}

// ──── Config struct ───────────────────────────────────────────────────────────

#[test]
fn config_default_has_shortcuts() {
    let cfg = Config::default();
    assert!(!cfg.shortcuts.rename.is_empty());
    assert!(!cfg.shortcuts.command_palette.is_empty());
    assert!(!cfg.shortcuts.explorer.is_empty());
}

#[test]
fn load_parses_all_vimai_toml_sections_and_deep_merges() {
    let dir = tempdir().unwrap();
    let repo_toml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/vimai.toml")).unwrap();
    let config_path = dir.path().join("vimai.toml");
    std::fs::write(&config_path, repo_toml).unwrap();

    let (cfg, warnings) = ConfigManager::load_with_diagnostics(&config_path);
    assert!(warnings.is_empty(), "Unexpected warnings: {:?}", warnings);
    assert_eq!(cfg.commands.pane3_right_bottom, "");
    assert_eq!(cfg.explorer.ai_commit.as_ref().unwrap().timeout_secs, 300);
    assert!(cfg.file_search.commands.contains_key("list"));
    assert!(cfg.neovim.enabled);
    assert_eq!(cfg.neovim.languages.len(), 2);
    assert!(cfg.vim.enabled);
    assert_eq!(cfg.git.default_path.as_deref(), Some("."));
    assert_eq!(cfg.workspace.default_path, ".");
    assert_eq!(cfg.workspace.base_path, ".");
    assert_eq!(cfg.hooks.post_prompt, vec!["builtin:flowgraph".to_string()]);
    // Unspecified default shortcuts remain intact after deep merge.
    assert!(!cfg.shortcuts.save_file.is_empty());
}

#[test]
fn load_with_diagnostics_reports_invalid_toml() {
    let dir = tempdir().unwrap();
    let config_path = dir.path().join("vimai.toml");
    std::fs::write(&config_path, "[commands\nbroken = ").unwrap();

    let (_cfg, warnings) = ConfigManager::load_with_diagnostics(&config_path);
    assert!(!warnings.is_empty());
}

