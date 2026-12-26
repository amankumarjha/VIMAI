use std::{
    collections::HashMap,
    env, fs,
    path::Path,
    sync::OnceLock,
};

use regex::{Captures, Regex};

use super::types::Config;

pub struct ConfigManager;

fn env_regexes() -> (
    Option<&'static Regex>,
    Option<&'static Regex>,
    Option<&'static Regex>,
    Option<&'static Regex>,
) {
    static RE_ENV: OnceLock<Option<Regex>> = OnceLock::new();
    static RE_BRACE: OnceLock<Option<Regex>> = OnceLock::new();
    static RE_BRACKET: OnceLock<Option<Regex>> = OnceLock::new();
    static RE_DOLLAR: OnceLock<Option<Regex>> = OnceLock::new();
    (
        RE_ENV
            .get_or_init(|| Regex::new(r"\$\{env:([a-zA-Z0-9_]+)(?::-([^}]*))?\}").ok())
            .as_ref(),
        RE_BRACE
            .get_or_init(|| Regex::new(r"\{\{([a-zA-Z0-9_]+)\}\}").ok())
            .as_ref(),
        RE_BRACKET
            .get_or_init(|| Regex::new(r"\$\{([a-zA-Z0-9_]+)\}").ok())
            .as_ref(),
        RE_DOLLAR
            .get_or_init(|| Regex::new(r"\$([a-zA-Z0-9_]+)").ok())
            .as_ref(),
    )
}

fn merge_toml_values(base: &mut toml::Value, overlay: toml::Value) {
    match (base, overlay) {
        (toml::Value::Table(base_map), toml::Value::Table(overlay_map)) => {
            for (k, v) in overlay_map {
                if let Some(existing) = base_map.get_mut(&k) {
                    merge_toml_values(existing, v);
                } else {
                    base_map.insert(k, v);
                }
            }
        }
        (base_slot, overlay_val) => {
            *base_slot = overlay_val;
        }
    }
}

fn merge_config_file(
    base: &mut toml::Value,
    path: &Path,
    warnings: &mut Vec<String>,
) -> bool {
    if !path.exists() {
        return false;
    }
    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(err) => {
            warnings.push(format!("Failed to read config '{}': {}", path.display(), err));
            return false;
        }
    };
    match toml::from_str::<toml::Value>(&content) {
        Ok(parsed) => {
            merge_toml_values(base, parsed);
            true
        }
        Err(err) => {
            warnings.push(format!("Invalid config TOML '{}': {}", path.display(), err));
            false
        }
    }
}

impl ConfigManager {
    pub fn defaults() -> Config {
        let mut cfg = Config::default();
        Self::expand_placeholders(&mut cfg, &HashMap::new());
        cfg
    }

    pub fn load_env_bindings(cwd: &Path) -> HashMap<String, String> {
        let mut bindings = HashMap::new();

        let candidates = [
            cwd.join("env.dev"),
            cwd.join(".env"),
            cwd.join(".vimai").join(".env"),
        ];

        for path in candidates {
            if let Ok(content) = fs::read_to_string(&path) {
                for line in content.lines() {
                    let line = line.trim();
                    if line.is_empty() || line.starts_with('#') {
                        continue;
                    }
                    let clean = if let Some(stripped) = line.strip_prefix("export ") {
                        stripped.trim()
                    } else {
                        line
                    };
                    if let Some((k, v)) = clean.split_once('=') {
                        let k = k.trim().to_string();
                        let mut v = v.trim().to_string();
                        if v.len() >= 2
                            && ((v.starts_with('"') && v.ends_with('"'))
                                || (v.starts_with('\'') && v.ends_with('\'')))
                        {
                            v = v[1..v.len() - 1].to_string();
                        } else if let Some((before_hash, _)) = v.split_once(" #") {
                            v = before_hash.trim().to_string();
                        }
                        bindings.insert(k, v);
                    }
                }
            }
        }

        bindings
    }

    pub fn expand_env_string(input: &str, env_bindings: &HashMap<String, String>) -> String {
        let (re_env, re_brace, re_bracket, re_dollar) = env_regexes();
        let lookup = |var: &str| -> Option<String> {
            env_bindings
                .get(var)
                .cloned()
                .or_else(|| env::var(var).ok())
        };

        let mut current = input.to_string();
        if let Some(re) = re_env {
            current = re
                .replace_all(&current, |caps: &Captures| {
                    let fallback = caps.get(2).map(|m| m.as_str()).unwrap_or("");
                    lookup(&caps[1]).unwrap_or_else(|| fallback.to_string())
                })
                .into_owned();
        }
        for re in [re_brace, re_bracket, re_dollar].into_iter().flatten() {
            current = re
                .replace_all(&current, |caps: &Captures| {
                    lookup(&caps[1]).unwrap_or_else(|| caps[0].to_string())
                })
                .into_owned();
        }
        current
    }

    pub fn expand_placeholders(cfg: &mut Config, env_bindings: &HashMap<String, String>) {
        let base = cfg.shortcuts.base_shortcut.clone();
        let expand = |list: &mut Vec<String>| {
            for item in list.iter_mut() {
                *item = item.replace("${base_shortcut}", &base);
            }
        };

        expand(&mut cfg.shortcuts.split_vertical);
        expand(&mut cfg.shortcuts.split_horizontal);
        expand(&mut cfg.shortcuts.new_tab);
        expand(&mut cfg.shortcuts.next_tab);
        expand(&mut cfg.shortcuts.previous_tab);
        expand(&mut cfg.shortcuts.focus_next);
        expand(&mut cfg.shortcuts.focus_previous);
        expand(&mut cfg.shortcuts.close_pane);
        expand(&mut cfg.shortcuts.reset_layout);
        expand(&mut cfg.shortcuts.resize_width_increase);
        expand(&mut cfg.shortcuts.resize_width_decrease);
        expand(&mut cfg.shortcuts.resize_height_increase);
        expand(&mut cfg.shortcuts.resize_height_decrease);
        expand(&mut cfg.shortcuts.quit);
        expand(&mut cfg.shortcuts.help);
        expand(&mut cfg.shortcuts.save_workspace);
        expand(&mut cfg.shortcuts.command_palette);
        expand(&mut cfg.shortcuts.nav_up);
        expand(&mut cfg.shortcuts.nav_down);
        expand(&mut cfg.shortcuts.nav_page_up);
        expand(&mut cfg.shortcuts.nav_page_down);
        expand(&mut cfg.shortcuts.nav_open);
        expand(&mut cfg.shortcuts.nav_open_alt);
        expand(&mut cfg.shortcuts.nav_left);
        expand(&mut cfg.shortcuts.nav_right);
        expand(&mut cfg.shortcuts.file_search_popup);
        expand(&mut cfg.shortcuts.search);
        expand(&mut cfg.shortcuts.explorer);
        expand(&mut cfg.shortcuts.aicoder);
        expand(&mut cfg.shortcuts.open_file);
        expand(&mut cfg.shortcuts.open_folder);
        expand(&mut cfg.shortcuts.new_file);
        expand(&mut cfg.shortcuts.save_file);
        expand(&mut cfg.shortcuts.rename);
        expand(&mut cfg.shortcuts.accessibility_help);
        expand(&mut cfg.shortcuts.toggle_accessibility);
        expand(&mut cfg.shortcuts.toggle_high_contrast);
        expand(&mut cfg.shortcuts.toggle_screen_reader);
        expand(&mut cfg.shortcuts.toggle_reduced_motion);
        expand(&mut cfg.shortcuts.skip_to_main);
        expand(&mut cfg.shortcuts.toggle_pane_expand);

        cfg.commands.pane1_left =
            Self::expand_env_string(&cfg.commands.pane1_left, env_bindings);
        cfg.commands.pane2_right_top =
            Self::expand_env_string(&cfg.commands.pane2_right_top, env_bindings);
        cfg.commands.pane3_right_bottom =
            Self::expand_env_string(&cfg.commands.pane3_right_bottom, env_bindings);
        if let Some(ref mut ai) = cfg.explorer.ai_commit {
            ai.model = Self::expand_env_string(&ai.model, env_bindings);
        }
    }

    pub fn load_with_diagnostics(config_path: &Path) -> (Config, Vec<String>) {
        let cwd = config_path.parent().unwrap_or_else(|| Path::new("."));
        let env_bindings = Self::load_env_bindings(cwd);
        let mut warnings = Vec::new();

        let mut merged = toml::Value::try_from(Config::default())
            .unwrap_or_else(|_| toml::Value::Table(toml::Table::new()));

        let system_paths = [
            Path::new("/etc/vimai/vimai.toml"),
            Path::new("/usr/local/share/vimai/vimai.toml"),
        ];
        for sys_path in &system_paths {
            if merge_config_file(&mut merged, sys_path, &mut warnings) {
                break;
            }
        }

        if let Some(home) = dirs::home_dir() {
            let global_path = home.join(".vimai").join("vimai.toml");
            let _ = merge_config_file(&mut merged, &global_path, &mut warnings);
        }

        let _ = merge_config_file(&mut merged, config_path, &mut warnings);

        let mut config = match merged.try_into::<Config>() {
            Ok(parsed) => parsed,
            Err(err) => {
                warnings.push(format!("Merged config failed validation: {}", err));
                Config::default()
            }
        };

        Self::expand_placeholders(&mut config, &env_bindings);
        (config, warnings)
    }

    pub fn load(config_path: &Path) -> Config {
        Self::load_with_diagnostics(config_path).0
    }
}

