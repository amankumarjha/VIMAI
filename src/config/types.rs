use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub use super::editor_types::{
    AccessibilityConfig, EditorLanguageConfig, EditorPresetConfig, HooksConfig, WorkspaceConfig,
};
use super::shortcuts::ShortcutsConfig;

fn default_pane3_right_bottom() -> String {
    "bash".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandsConfig {
    #[serde(default = "default_pane1_left")]
    pub pane1_left: String,
    #[serde(default = "default_pane2_right_top")]
    pub pane2_right_top: String,
    #[serde(default = "default_pane3_right_bottom")]
    pub pane3_right_bottom: String,
    #[serde(default = "default_sidebar_default")]
    pub sidebar_default: String,
}

fn default_pane1_left() -> String {
    "aicoder".to_string()
}
fn default_pane2_right_top() -> String {
    "${managed_vim_command}".to_string()
}
fn default_sidebar_default() -> String {
    "aicoder".to_string()
}

impl Default for CommandsConfig {
    fn default() -> Self {
        Self {
            pane1_left: default_pane1_left(),
            pane2_right_top: default_pane2_right_top(),
            pane3_right_bottom: default_pane3_right_bottom(),
            sidebar_default: default_sidebar_default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiCommitConfig {
    #[serde(default = "default_ai_model")]
    pub model: String,
    #[serde(default)]
    pub use_thinking_model: bool,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
}

fn default_ai_model() -> String {
    "${env:OPENAI_MODEL:-gpt-4o}".to_string()
}
fn default_timeout_secs() -> u64 {
    300
}

impl Default for AiCommitConfig {
    fn default() -> Self {
        Self {
            model: default_ai_model(),
            use_thinking_model: false,
            timeout_secs: default_timeout_secs(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExplorerConfig {
    #[serde(default = "default_true")]
    pub show_second_explorer_toggle: bool,
    #[serde(default = "default_swap_file_action")]
    pub swap_file_action: String,
    #[serde(default)]
    pub ai_commit: Option<AiCommitConfig>,
    #[serde(default)]
    pub commands: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub shortcuts: HashMap<String, Vec<String>>,
}

fn default_true() -> bool {
    true
}
fn default_swap_file_action() -> String {
    "delete".to_string()
}

impl Default for ExplorerConfig {
    fn default() -> Self {
        let mut shortcuts = HashMap::new();
        shortcuts.insert("tree_up".to_string(), vec!["up".to_string()]);
        shortcuts.insert("tree_down".to_string(), vec!["down".to_string()]);
        shortcuts.insert("tree_open".to_string(), vec!["right".to_string()]);
        shortcuts.insert("tree_select".to_string(), vec!["enter".to_string()]);
        shortcuts.insert("tree_toggle".to_string(), vec!["space".to_string()]);
        shortcuts.insert(
            "tree_parent".to_string(),
            vec![
                "esc".to_string(),
                "left".to_string(),
                "backspace".to_string(),
            ],
        );
        shortcuts.insert("tree_cancel".to_string(), vec!["esc".to_string()]);

        Self {
            show_second_explorer_toggle: true,
            swap_file_action: default_swap_file_action(),
            ai_commit: Some(AiCommitConfig::default()),
            commands: HashMap::new(),
            shortcuts,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StateConfig {
    #[serde(default)]
    pub load_state_file: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SearchConfig {
    #[serde(default)]
    pub flags: HashMap<String, String>,
    #[serde(default)]
    pub commands: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GitConfig {
    #[serde(default)]
    pub commands: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub default_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FileSearchConfig {
    #[serde(default)]
    pub commands: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Config {
    #[serde(default)]
    pub commands: CommandsConfig,
    #[serde(default)]
    pub shortcuts: ShortcutsConfig,
    #[serde(default)]
    pub explorer: ExplorerConfig,
    #[serde(default)]
    pub state: StateConfig,
    #[serde(default)]
    pub search: SearchConfig,
    #[serde(default)]
    pub git: GitConfig,
    #[serde(default)]
    pub file_search: FileSearchConfig,
    #[serde(default)]
    pub plugins: toml::Table,
    #[serde(default)]
    pub neovim: EditorPresetConfig,
    #[serde(default)]
    pub vim: EditorPresetConfig,
    #[serde(default)]
    pub accessibility: AccessibilityConfig,
    #[serde(default)]
    pub workspace: WorkspaceConfig,
    #[serde(default)]
    pub hooks: HooksConfig,
}
