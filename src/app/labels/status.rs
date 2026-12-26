use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

use crate::config::Config;
use crate::ui::{icons::DEFAULT_SEPARATOR, UiTheme};
use unicode_width::UnicodeWidthStr;

use super::super::types::VimaiApp;
use super::routing::ViewportClass;

impl VimaiApp {
    pub fn build_shortcut_help_lines(config: &Config) -> Vec<String> {
        let base = &config.shortcuts.base_shortcut;
        vec![
            format!("Shortcuts Reference (Base: {})", base),
            DEFAULT_SEPARATOR.to_string(),
            format!("  {}+v            : split vertically", base),
            format!("  {}+h            : split horizontally", base),
            format!("  {}+z            : toggle expand/collapse pane", base),
            format!("  {}+t            : new tab", base),
            format!("  {}+]            : next tab", base),
            format!("  {}+[            : previous tab", base),
            format!("  ctrl+w / {}+w   : close pane", base),
            format!("  {}+r            : reset layout", base),
            format!("  {}+Left/Right   : resize width dec/inc", base),
            format!("  {}+Down/Up      : resize height dec/inc", base),
            "  Tab             : focus next panel".to_string(),
            "  Shift+Tab       : focus previous panel".to_string(),
            format!("  {}+m            : toggle shortcuts help", base),
            format!("  {}+s            : save workspace state", base),
            format!("  {}+q            : quit", base),
            format!("  ctrl+e / {}+e   : open file search", base),
            format!("  ctrl+shift+f / {}+f: open search", base),
            format!("  ctrl+shift+e / {}+shift+e: open explorer", base),
            format!("  ctrl+shift+p / {}+p: open command palette", base),
            format!("  ctrl+shift+a / {}+a: open aicoder", base),
            "  ctrl+o          : open file in editor".to_string(),
            "  ctrl+k ctrl+o   : open folder in new window".to_string(),
            "  ctrl+n          : new tab in editor".to_string(),
            "  ctrl+s          : save file in editor".to_string(),
            "".to_string(),
            "Accessibility (WCAG 2.1/2.2):".to_string(),
            format!("  F1 / {}+?        : accessibility & WCAG help guide", base),
            format!("  {}+f1 / {}+f2    : toggle a11y / high contrast", base, base),
            format!("  {}+f3 / {}+f4    : toggle screen reader / reduced motion", base, base),
            "  F6              : skip to main content / cycle landmarks".to_string(),
            "".to_string(),
            "Explorer only:".to_string(),
            "  Space / Shift+Up/Down : select/deselect multiple files".to_string(),
            "  c               : compare selected files (vimdiff)".to_string(),
            "  Esc             : clear multi-file selection".to_string(),
            "  browse and open external file from explorer".to_string(),
            "  browse and add external dir from explorer".to_string(),
            "  open workspace picker from explorer".to_string(),
            "  create file from explorer".to_string(),
            "  create dir from explorer".to_string(),
            "  remove selected external file or dir".to_string(),
            "README.md".to_string(),
        ]
    }

    fn status_bar_items(config: &Config) -> Vec<(&'static str, String)> {
        let base = if config.shortcuts.base_shortcut.is_empty() || config.shortcuts.base_shortcut == "ctrl" {
            "alt"
        } else {
            &config.shortcuts.base_shortcut
        };

        let clean_bind = |raw: Option<&String>, fallback: &str| -> String {
            if let Some(s) = raw {
                let cleaned = s
                    .replace("${base_shortcut}+", "")
                    .replace(&format!("{}+", base), "")
                    .replace("alt+", "")
                    .replace("ctrl+", "");
                if cleaned.is_empty() {
                    fallback.to_string()
                } else {
                    cleaned
                }
            } else {
                fallback.to_string()
            }
        };

        let v_bind = clean_bind(config.shortcuts.split_vertical.first(), "v");
        let h_bind = clean_bind(config.shortcuts.split_horizontal.first(), "h");
        let expand_bind = clean_bind(config.shortcuts.toggle_pane_expand.first(), "z");
        let tab_bind = clean_bind(config.shortcuts.new_tab.first(), "t");
        let reset_bind = clean_bind(config.shortcuts.reset_layout.first(), "r");
        let close_bind = clean_bind(
            config
                .shortcuts
                .close_pane
                .iter()
                .find(|b| b.contains(base) || b.contains("${base_shortcut}")),
            "w",
        );

        vec![
            ("File Search ", format!("{}+e", base)),
            ("Search ", format!("{}+f", base)),
            ("Split ", format!("{}+{},{}", base, v_bind, h_bind)),
            ("Expand/Collapse ", format!("{}+{}", base, expand_bind)),
            ("New Tab ", format!("{}+{}", base, tab_bind)),
            ("Reset Layout ", format!("{}+{}", base, reset_bind)),
            ("Close ", format!("{}+{}", base, close_bind)),
            ("Resize ", format!("{}+arrows", base)),
            ("Focus ", "Tab/Shift+Tab".to_string()),
            ("Help ", format!("{}+m", base)),
            ("Quit ", format!("{}+q", base)),
        ]
    }

    pub fn build_status_bar_content(config: &Config) -> String {
        let items: Vec<String> = Self::status_bar_items(config)
            .into_iter()
            .map(|(label, key)| format!("{}{}", label, key))
            .collect();
        let mut content = format!(" {}", items.join(" | "));
        if config.accessibility.high_contrast {
            content.push_str(" | [WCAG AAA]");
        } else if config.accessibility.enabled {
            content.push_str(" | [A11y: ON]");
        }
        if config.accessibility.screen_reader_mode {
            content.push_str(" | [ScreenReader]");
        }
        if config.accessibility.reduced_motion {
            content.push_str(" | [ReducedMotion]");
        }
        content
    }

    pub fn build_status_bar_line<'a>(config: &Config) -> Line<'a> {
        Self::build_status_bar_line_for_width(config, u16::MAX)
    }

    /// Builds a width-adaptive status bar for mobile, 16:9 desktop, and 32:9 ultrawide screens.
    pub fn build_status_bar_line_for_width<'a>(config: &Config, max_width: u16) -> Line<'a> {
        let theme = UiTheme::from_config(&config.accessibility);
        let (badge_style, label_style, key_style, sep_style) = if theme.high_contrast {
            (
                Style::default().bg(Color::Black).fg(Color::Yellow).add_modifier(Modifier::BOLD),
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                Style::default().fg(Color::White),
            )
        } else {
            (
                Style::default().bg(theme.bg_status_badge).fg(theme.fg_primary).add_modifier(Modifier::BOLD),
                Style::default().fg(theme.fg_primary).add_modifier(Modifier::BOLD),
                Style::default().fg(theme.fg_focus).add_modifier(Modifier::BOLD),
                Style::default().fg(theme.fg_sep),
            )
        };

        let mut spans = vec![Span::styled(" VIMAI ", badge_style)];
        let mut used_w = " VIMAI ".width();
        let budget = max_width as usize;
        let a11y_badge_style =
            Style::default().bg(Color::Yellow).fg(Color::Black).add_modifier(Modifier::BOLD);

        if config.accessibility.high_contrast {
            spans.push(Span::styled(" [WCAG AAA] ", a11y_badge_style));
            used_w += " [WCAG AAA] ".width();
        } else if config.accessibility.enabled {
            spans.push(Span::styled(" [A11y: ON] ", a11y_badge_style));
            used_w += " [A11y: ON] ".width();
        }
        if config.accessibility.screen_reader_mode {
            spans.push(Span::styled(
                " [ScreenReader] ",
                Style::default().bg(Color::Cyan).fg(Color::Black).add_modifier(Modifier::BOLD),
            ));
            used_w += " [ScreenReader] ".width();
        }
        if config.accessibility.reduced_motion {
            spans.push(Span::styled(
                " [ReducedMotion] ",
                Style::default().bg(Color::White).fg(Color::Black).add_modifier(Modifier::BOLD),
            ));
            used_w += " [ReducedMotion] ".width();
        }

        let items: Vec<(&'static str, String)> = match ViewportClass::from_width(max_width) {
            ViewportClass::Mobile => vec![
                ("Pal ", "alt+p".to_string()),
                ("Help ", "alt+m".to_string()),
                ("Quit ", "alt+q".to_string()),
            ],
            ViewportClass::Standard => Self::status_bar_items(config),
            ViewportClass::Ultrawide => {
                let mut all = Self::status_bar_items(config);
                all.push(("Palette ", "alt+p".to_string()));
                all.push(("Save ", "alt+s".to_string()));
                all.push(("A11y ", "F1".to_string()));
                all
            }
        };

        for (idx, (label, key)) in items.into_iter().enumerate() {
            let sep_text = if idx == 0 { " " } else { " | " };
            let item_w = sep_text.width() + label.width() + key.width();
            if used_w + item_w > budget {
                break;
            }
            spans.push(if idx == 0 {
                Span::raw(" ")
            } else {
                Span::styled(" | ", sep_style)
            });
            spans.push(Span::styled(label, label_style));
            spans.push(Span::styled(key, key_style));
            used_w += item_w;
        }

        Line::from(spans)
    }
}
