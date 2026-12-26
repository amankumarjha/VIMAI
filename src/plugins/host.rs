use std::path::{Path, PathBuf};

use crate::config::{AccessibilityConfig, Config};

use super::{
    aicoder, command_palette, explorer, file_search, git, layout, search, SidebarCommand,
    SidebarPlugin,
};

pub struct SidebarHost {
    pub plugins: Vec<Box<dyn SidebarPlugin>>,
    pub active_view_id: String,
}

impl SidebarHost {
    pub fn new(cwd: &Path, config: &Config) -> Self {
        let plugins: Vec<Box<dyn SidebarPlugin>> = vec![
            Box::new(explorer::ExplorerPlugin::new(cwd, config)),
            Box::new(search::SearchPlugin::new(cwd)),
            Box::new(file_search::FileSearchPlugin::new(cwd)),
            Box::new(git::GitPlugin::new(cwd)),
            Box::new(aicoder::AiCoderPlugin::new(cwd, config)),
            Box::new(layout::LayoutPlugin::new()),
            Box::new(command_palette::CommandPalettePlugin::new(cwd, config)),
        ];

        let active_view_id = if plugins.iter().any(|p| p.id() == config.commands.pane1_left) {
            config.commands.pane1_left.clone()
        } else if plugins
            .iter()
            .any(|p| p.id() == config.commands.sidebar_default)
        {
            config.commands.sidebar_default.clone()
        } else {
            "aicoder".to_string()
        };

        Self {
            plugins,
            active_view_id,
        }
    }

    pub fn get_all_plugin_ids(&self) -> Vec<String> {
        self.plugins.iter().map(|p| p.id().to_string()).collect()
    }

    pub fn get_active_view_id(&self) -> &str {
        &self.active_view_id
    }

    pub fn get_active_view(&self) -> Option<&dyn SidebarPlugin> {
        self.plugins
            .iter()
            .find(|p| p.id() == self.active_view_id)
            .map(|b| b.as_ref())
    }

    pub fn get_active_view_mut(&mut self) -> Option<&mut Box<dyn SidebarPlugin>> {
        self.plugins
            .iter_mut()
            .find(|p| p.id() == self.active_view_id)
    }

    pub fn get_plugin(&self, id: &str) -> Option<&dyn SidebarPlugin> {
        self.plugins
            .iter()
            .find(|p| p.id() == id)
            .map(|b| b.as_ref())
    }

    pub fn get_plugin_mut(&mut self, id: &str) -> Option<&mut Box<dyn SidebarPlugin>> {
        self.plugins.iter_mut().find(|p| p.id() == id)
    }

    pub fn current_branch(&self) -> Option<String> {
        self.plugins.iter().find_map(|p| p.current_branch())
    }

    pub fn activate_view(&mut self, id: &str) -> Vec<SidebarCommand> {
        if self.plugins.iter().any(|p| p.id() == id) {
            let mut cmds = Vec::new();
            if self.active_view_id != id {
                if let Some(plugin) = self.get_active_view_mut() {
                    cmds.extend(plugin.on_deactivated());
                }
                self.active_view_id = id.to_string();
            }
            if let Some(plugin) = self.get_active_view_mut() {
                cmds.extend(plugin.on_activated());
            }
            return cmds;
        }
        Vec::new()
    }

    pub fn render_active_lines(&self, width: u16) -> Vec<String> {
        self.get_active_view()
            .map(|plugin| plugin.render_lines(width))
            .unwrap_or_default()
    }

    pub fn render_active_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        self.get_active_view()
            .map(|plugin| plugin.render_styled_lines(width))
            .unwrap_or_default()
    }

    pub fn render_accessible_styled_lines(
        &self,
        width: u16,
        a11y: &AccessibilityConfig,
    ) -> Vec<ratatui::text::Line<'static>> {
        let lines = self.render_active_styled_lines(width);
        adapt_lines_for_accessibility(lines, a11y)
    }

    pub fn set_selected_index(&mut self, index: usize) {
        if let Some(p) = self.get_active_view_mut() {
            p.set_selected_index(index);
        }
    }

    pub fn scroll_by(&mut self, delta: i32) {
        if let Some(p) = self.get_active_view_mut() {
            p.scroll_by(delta);
        }
    }

    pub fn notify_roots_changed(&mut self, roots: &[PathBuf]) {
        for plugin in &mut self.plugins {
            plugin.on_roots_changed(roots);
        }
    }

    pub fn notify_workspace_name(&mut self, name: Option<String>) {
        for plugin in &mut self.plugins {
            plugin.set_workspace_name(name.clone());
        }
    }

    pub fn notify_active_file(&mut self, file: Option<&Path>) {
        for plugin in &mut self.plugins {
            plugin.set_active_file(file);
        }
    }

    pub fn notify_trust_mode(&mut self, mode: crate::trust::TrustMode, hooks_trusted: bool) {
        for plugin in &mut self.plugins {
            plugin.set_trust_mode(mode, hooks_trusted);
        }
    }

    pub fn poll_events(&mut self) -> bool {
        let mut had_event = false;
        for plugin in &mut self.plugins {
            if plugin.poll_events() {
                had_event = true;
            }
        }
        had_event
    }

    pub fn enable_async_io(&mut self) {
        for plugin in &mut self.plugins {
            plugin.enable_async_io();
        }
    }

    pub fn take_pending_commands(&mut self) -> Vec<SidebarCommand> {
        let mut cmds = Vec::new();
        for plugin in &mut self.plugins {
            cmds.extend(plugin.take_pending_commands());
        }
        cmds
    }
}

/// Adapts styled sidebar lines for High-Contrast AAA, Screen-Reader outline, and semantic role labels.
pub fn adapt_lines_for_accessibility(
    lines: Vec<ratatui::text::Line<'static>>,
    a11y: &AccessibilityConfig,
) -> Vec<ratatui::text::Line<'static>> {
    use ratatui::style::{Color, Modifier, Style};
    use ratatui::text::{Line, Span};

    if !a11y.is_active() {
        return lines;
    }

    let hc = a11y.high_contrast;
    let sr = a11y.screen_reader_mode;
    let roles = a11y.uses_roles();

    lines
        .into_iter()
        .map(|line| {
            let full_text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
            let trimmed = full_text.trim();
            let is_separator = !trimmed.is_empty()
                && trimmed.chars().all(|c| c == '─' || c == '━' || c == '═');

            if sr && is_separator {
                let style = line
                    .spans
                    .first()
                    .map(|s| s.style)
                    .unwrap_or_default()
                    .fg(Color::White);
                return Line::from(Span::styled("---".to_string(), style));
            }

            let is_selected_row = full_text.trim_start().starts_with("> ");
            let mut out_spans: Vec<Span<'static>> = line
                .spans
                .into_iter()
                .map(|mut span| {
                    if hc {
                        if let Some(fg) = span.style.fg {
                            span.style = span
                                .style
                                .fg(crate::ui::upgrade_fg_for_high_contrast(fg));
                        }
                        if let Some(bg) = span.style.bg {
                            if bg != Color::Black && bg != Color::Yellow && bg != Color::White {
                                span.style = span.style.bg(Color::Black);
                            }
                        }
                        if is_selected_row {
                            span.style = span.style.fg(Color::Yellow).add_modifier(Modifier::BOLD);
                        }
                    }
                    if sr {
                        let cleaned = span
                            .content
                            .replace(['│', '├', '└'], " ")
                            .replace('─', "-");
                        span.content = cleaned.into();
                    }
                    span
                })
                .collect();

            if roles && is_selected_row && !full_text.contains("[SELECTED]") {
                out_spans.push(Span::styled(
                    " [SELECTED]",
                    Style::default()
                        .fg(if hc { Color::Yellow } else { Color::Cyan })
                        .add_modifier(Modifier::BOLD),
                ));
            }

            Line::from(out_spans)
        })
        .collect()
}
