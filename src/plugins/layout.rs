use crossterm::event::{KeyCode, KeyModifiers};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::ui::{
    icons::{ICON_LAYOUT, MARKER_SELECTED, MARKER_UNSELECTED},
    navigate_list_index, wrap_prefixed_words, ListNavMode, UiTheme,
};

pub struct LayoutAction {
    pub label: &'static str,
    pub shortcut: &'static str,
    pub command: SidebarCommand,
}

pub struct LayoutPlugin {
    pub selected: usize,
    pub actions: Vec<LayoutAction>,
    pub row_to_action: std::sync::Mutex<Vec<usize>>,
}

impl Default for LayoutPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutPlugin {
    pub fn new() -> Self {
        let actions = vec![
            LayoutAction { label: "Split Pane Vertically", shortcut: "Alt+v", command: SidebarCommand::SplitVertical },
            LayoutAction { label: "Split Pane Horizontally", shortcut: "Alt+h", command: SidebarCommand::SplitHorizontal },
            LayoutAction { label: "Close Pane", shortcut: "Alt+w / Ctrl+w", command: SidebarCommand::ClosePane },
            LayoutAction { label: "New Tab", shortcut: "Alt+t", command: SidebarCommand::NewTab },
            LayoutAction { label: "Increase Pane Width", shortcut: "Alt+Right", command: SidebarCommand::ResizeWidthIncrease },
            LayoutAction { label: "Decrease Pane Width", shortcut: "Alt+Left", command: SidebarCommand::ResizeWidthDecrease },
            LayoutAction { label: "Increase Pane Height", shortcut: "Alt+Up", command: SidebarCommand::ResizeHeightIncrease },
            LayoutAction { label: "Decrease Pane Height", shortcut: "Alt+Down", command: SidebarCommand::ResizeHeightDecrease },
            LayoutAction { label: "Reset Layout", shortcut: "Alt+r", command: SidebarCommand::ResetLayout },
        ];

        Self {
            selected: 0,
            actions,
            row_to_action: std::sync::Mutex::new(Vec::new()),
        }
    }

    fn select_action(&mut self, index: usize) -> Vec<SidebarCommand> {
        if index < self.actions.len() {
            self.selected = index;
            vec![self.actions[index].command.clone()]
        } else {
            Vec::new()
        }
    }

    fn row_to_action_index(&self, row: usize) -> Option<usize> {
        if let Ok(map) = self.row_to_action.lock() {
            if let Some(&act_idx) = map.get(row) {
                return Some(act_idx);
            }
        }
        (row < self.actions.len()).then_some(row)
    }
}

impl SidebarPlugin for LayoutPlugin {
    fn id(&self) -> &'static str {
        "layout"
    }

    fn label(&self) -> &'static str {
        "layout"
    }

    fn icon(&self) -> &'static str {
        ICON_LAYOUT
    }

    fn command_label(&self) -> String {
        "Layout".to_string()
    }

    fn render_lines(&self, width: u16) -> Vec<String> {
        let max_w = if width > 0 { width as usize } else { 80 };
        let mut lines = Vec::new();
        let mut row_map = Vec::new();

        for (i, action) in self.actions.iter().enumerate() {
            let marker = if i == self.selected {
                MARKER_SELECTED
            } else {
                MARKER_UNSELECTED
            };
            let prefix = format!("{}{}. ", marker, i + 1);
            let cont_indent = " ".repeat(prefix.len());
            let shortcut_tag = if action.shortcut.is_empty() {
                String::new()
            } else {
                format!("[{}]", action.shortcut)
            };

            let full_line = if shortcut_tag.is_empty() {
                format!("{}{}", prefix, action.label)
            } else {
                format!("{}{}  {}", prefix, action.label, shortcut_tag)
            };

            if full_line.len() <= max_w {
                lines.push(full_line);
                row_map.push(i);
            } else {
                let mut wrapped = wrap_prefixed_words(&prefix, &cont_indent, action.label, max_w);
                if !shortcut_tag.is_empty() {
                    if let Some(last) = wrapped.last_mut() {
                        if last.len() + 2 + shortcut_tag.len() <= max_w {
                            last.push_str("  ");
                            last.push_str(&shortcut_tag);
                        } else {
                            wrapped.push(format!("{}{}", cont_indent, shortcut_tag));
                        }
                    }
                }
                for line in wrapped {
                    lines.push(line);
                    row_map.push(i);
                }
            }
        }

        if let Ok(mut lock) = self.row_to_action.lock() {
            *lock = row_map;
        }

        lines
    }

    fn render_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        use ratatui::style::{Modifier, Style};
        use ratatui::text::{Line, Span};

        let theme = UiTheme::standard();
        let lines = self.render_lines(width);
        let selected_act = self.selected;
        let map = self.row_to_action.lock().ok();
        let mut styled = Vec::new();

        for (row_idx, line) in lines.into_iter().enumerate() {
            let is_sel = map
                .as_ref()
                .and_then(|m| m.get(row_idx).copied())
                .map(|act| act == selected_act)
                .unwrap_or_else(|| line.starts_with(MARKER_SELECTED));

            let body_style = theme.apply_row_bg(
                Style::default()
                    .fg(if is_sel { theme.fg_focus } else { theme.fg_primary })
                    .add_modifier(if is_sel { Modifier::BOLD } else { Modifier::empty() }),
                is_sel,
            );
            let prefix_style = theme.apply_row_bg(
                Style::default()
                    .fg(if is_sel { theme.fg_focus } else { theme.fg_muted })
                    .add_modifier(Modifier::BOLD),
                is_sel,
            );

            let (body_part, shortcut_part) = if let Some(idx) = line.rfind("  [") {
                (&line[..idx], Some(&line[idx..]))
            } else if line.trim_start().starts_with('[') && line.trim_end().ends_with(']') {
                ("", Some(line.as_str()))
            } else {
                (line.as_str(), None)
            };

            let mut spans = Vec::new();
            if !body_part.is_empty() {
                if let Some(dot_pos) = body_part.find(". ") {
                    let (marker_num, label) = body_part.split_at(dot_pos + 2);
                    spans.push(Span::styled(marker_num.to_string(), prefix_style));
                    spans.push(Span::styled(label.to_string(), body_style));
                } else {
                    spans.push(Span::styled(body_part.to_string(), body_style));
                }
            }

            if let Some(sc) = shortcut_part {
                spans.push(Span::styled(
                    sc.to_string(),
                    theme.apply_row_bg(
                        Style::default().fg(theme.fg_accent).add_modifier(Modifier::BOLD),
                        is_sel,
                    ),
                ));
            }

            styled.push(Line::from(spans));
        }
        styled
    }

    fn selected_index(&self) -> Option<usize> {
        if let Ok(map) = self.row_to_action.lock() {
            if let Some(visual_row) = map.iter().position(|&act_idx| act_idx == self.selected) {
                return Some(visual_row);
            }
        }
        Some(self.selected)
    }

    fn execute_by_index(&mut self, index: usize, _config: &Config) -> Vec<SidebarCommand> {
        self.select_action(index)
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        _config: &Config,
    ) -> Vec<SidebarCommand> {
        if modifiers.is_empty() {
            match code {
                KeyCode::Down => {
                    self.selected = (self.selected + 1) % self.actions.len();
                    return Vec::new();
                }
                KeyCode::Enter => return self.select_action(self.selected),
                KeyCode::Char(c) if c.is_ascii_digit() && c != '0' => {
                    let idx = (c as usize) - ('1' as usize);
                    return self.select_action(idx);
                }
                _ => {
                    if let Some(next) = navigate_list_index(
                        self.selected,
                        self.actions.len(),
                        code,
                        4,
                        ListNavMode::Clamp,
                    ) {
                        self.selected = next;
                        return Vec::new();
                    }
                }
            }
        }
        Vec::new()
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        self.handle_click_at(row, 0, config)
    }

    fn handle_click_at(&mut self, row: usize, _col: usize, _config: &Config) -> Vec<SidebarCommand> {
        let idx = self.row_to_action_index(row).unwrap_or(row);
        self.select_action(idx)
    }
}
