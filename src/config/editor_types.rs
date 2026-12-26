use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}
fn default_app_name() -> String {
    "vimai".to_string()
}
fn default_base_command() -> String {
    "vim -n -p".to_string()
}
fn default_dot() -> String {
    ".".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EditorLanguageConfig {
    pub id: String,
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub treesitter: Vec<String>,
    #[serde(default)]
    pub lsp_servers: Vec<String>,
    #[serde(default)]
    pub formatters: Vec<String>,
    #[serde(default)]
    pub mason_packages: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorPresetConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_app_name")]
    pub app_name: String,
    #[serde(default = "default_base_command")]
    pub base_command: String,
    #[serde(default = "default_true")]
    pub auto_install: bool,
    #[serde(default = "default_true")]
    pub format_on_save: bool,
    #[serde(default)]
    pub extra_mason_packages: Vec<String>,
    #[serde(default)]
    pub custom_lua_files: Vec<String>,
    #[serde(default)]
    pub languages: Vec<EditorLanguageConfig>,
}

impl Default for EditorPresetConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            app_name: default_app_name(),
            base_command: default_base_command(),
            auto_install: true,
            format_on_save: true,
            extra_mason_packages: Vec::new(),
            custom_lua_files: Vec::new(),
            languages: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceConfig {
    #[serde(default = "default_dot")]
    pub default_path: String,
    #[serde(default = "default_dot")]
    pub base_path: String,
}

impl Default for WorkspaceConfig {
    fn default() -> Self {
        Self {
            default_path: default_dot(),
            base_path: default_dot(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessibilityConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub high_contrast: bool,
    #[serde(default)]
    pub screen_reader_mode: bool,
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default = "default_true")]
    pub show_roles: bool,
    #[serde(default = "default_true")]
    pub audio_alerts: bool,
    #[serde(default = "default_true")]
    pub status_announcements: bool,
}

impl AccessibilityConfig {
    pub fn is_active(&self) -> bool {
        self.enabled || self.high_contrast || self.screen_reader_mode || self.reduced_motion
    }

    pub fn uses_roles(&self) -> bool {
        self.show_roles && (self.enabled || self.screen_reader_mode)
    }

    pub fn uses_high_contrast(&self) -> bool {
        self.high_contrast
    }

    pub fn reduces_motion(&self) -> bool {
        self.reduced_motion
    }
}

impl Default for AccessibilityConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            high_contrast: false,
            screen_reader_mode: false,
            reduced_motion: false,
            show_roles: true,
            audio_alerts: true,
            status_announcements: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HooksConfig {
    #[serde(default)]
    pub post_prompt: Vec<String>,
}
