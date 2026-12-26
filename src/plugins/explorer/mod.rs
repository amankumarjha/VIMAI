mod create;
pub mod input;
pub mod operations;
pub mod render;
pub mod selection;
mod snapshot;
pub mod tree;
pub mod types;
pub mod watch;

use crossterm::event::{KeyCode, KeyModifiers};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::swap_file::process_swap_files;
use crate::ui::icons::ICON_EXPLORER;

pub use types::{DeletedEntry, DeletedItem, ExplorerPlugin, TreeItem};

impl ExplorerPlugin {
    pub fn new(cwd: &Path, _config: &Config) -> Self {
        let mut expanded = HashSet::new();
        expanded.insert(PathBuf::from(tree::WORKSPACE_HEADER_PATH));
        expanded.insert(cwd.to_path_buf());

        let mut plugin = Self {
            cwd: cwd.to_path_buf(),
            roots: vec![cwd.to_path_buf()],
            expanded,
            selected: 0,
            selected_files: Vec::new(),
            items: Vec::new(),
            create_mode: None,
            create_name: String::new(),
            external_picker_mode: None,
            deleted_history: Vec::new(),
            last_error: None,
            git_status_cache: HashMap::new(),
            last_selected_root: None,
            workspace_name: None,
            inotify: crate::shared::InotifyHandle::new(),
            watched_wds: HashMap::new(),
            git_dirty: false,
            last_git_event: None,
            last_known_index_mtime: HashMap::new(),
            last_known_head_mtime: HashMap::new(),
        };
        plugin.sync_watches();
        plugin.refresh_git_status();
        plugin.rebuild_tree();
        plugin
    }

    pub fn selectable_count(&self) -> usize {
        self.items.len()
    }

    fn preview_selected_command(&self) -> Vec<SidebarCommand> {
        if let Some(item) = self.items.get(self.selected) {
            if !item.is_dir && item.depth > 0 {
                let open_path = self.get_preview_path_for_item(item);
                return vec![SidebarCommand::OpenFile {
                    path: open_path,
                    line: None,
                    focus: false,
                    add_to_open_editors: false,
                }];
            }
        }
        vec![SidebarCommand::Noop]
    }
}

impl SidebarPlugin for ExplorerPlugin {
    fn id(&self) -> &'static str {
        "explorer"
    }

    fn label(&self) -> &'static str {
        "explorer"
    }

    fn icon(&self) -> &'static str {
        ICON_EXPLORER
    }

    fn command_label(&self) -> String {
        "Explorer".to_string()
    }

    fn render_lines(&self, width: u16) -> Vec<String> {
        self.render_plain_lines(width)
    }

    fn render_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        self.render_styled(width)
    }

    fn selected_index(&self) -> Option<usize> {
        Some(self.selected)
    }

    fn set_selected_index(&mut self, index: usize) {
        if !self.items.is_empty() {
            self.selected = index.min(self.items.len().saturating_sub(1));
            self.update_last_selected_root();
        }
    }

    fn scroll_by(&mut self, delta: i32) {
        if !self.items.is_empty() {
            let max_idx = self.items.len().saturating_sub(1);
            if delta < 0 {
                self.selected = self.selected.saturating_sub((-delta) as usize);
            } else {
                self.selected = (self.selected + delta as usize).min(max_idx);
            }
            self.update_last_selected_root();
        }
    }

    fn execute_by_index(&mut self, index: usize, config: &Config) -> Vec<SidebarCommand> {
        self.selected = index;
        self.update_last_selected_root();
        if let Some(item) = self.items.get(index).cloned() {
            if item.is_dir {
                if !self.expanded.remove(&item.path) {
                    self.expanded.insert(item.path);
                }
                self.rebuild_tree();
                Vec::new()
            } else {
                let open_path = self.get_preview_path_for_item(&item);
                process_swap_files(&open_path, &config.explorer.swap_file_action, &self.cwd);
                vec![SidebarCommand::OpenFile {
                    path: open_path,
                    line: None,
                    focus: true,
                    add_to_open_editors: true,
                }]
            }
        } else {
            Vec::new()
        }
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        self.handle_explorer_key(code, modifiers, config)
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        let index = if self.create_mode.is_some() {
            if row == 0 {
                return Vec::new();
            }
            row - 1
        } else {
            row
        };
        self.execute_by_index(index, config)
    }

    fn get_selected_path(&self) -> Option<PathBuf> {
        self.get_selected_item().map(|(p, _)| p)
    }

    fn selected_files(&self) -> &[PathBuf] {
        &self.selected_files
    }

    fn toggle_selection_at(&mut self, row: usize) -> Vec<SidebarCommand> {
        let index = if self.create_mode.is_some() {
            if row == 0 {
                return Vec::new();
            }
            row - 1
        } else {
            row
        };
        self.toggle_select_file_at(index)
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        let mut cmds = vec![SidebarCommand::ClearStatus];
        if let Some(item) = self.items.get(self.selected) {
            if !item.is_dir && item.depth > 0 {
                let open_path = self.get_preview_path_for_item(item);
                cmds.push(SidebarCommand::OpenFile {
                    path: open_path,
                    line: None,
                    focus: false,
                    add_to_open_editors: false,
                });
            }
        }
        cmds
    }

    fn execute_file_action(&mut self, action_id: &str) -> Vec<SidebarCommand> {
        self.execute_file_action(action_id)
    }

    fn on_roots_changed(&mut self, roots: &[PathBuf]) {
        self.roots = roots.to_vec();
        for r in &self.roots {
            self.expanded.insert(r.clone());
        }
        if let Some(ref last) = self.last_selected_root {
            if !self.roots.contains(last) {
                self.last_selected_root = None;
            }
        }
        self.selected_files.retain(|p| {
            self.roots.iter().any(|r| p.starts_with(r))
                && (p.exists()
                    || self.deleted_history.iter().any(|d| d.original_path == *p)
                    || self.git_status_cache.get(p).is_some_and(|s| s == "D"))
        });
        self.rebuild_tree();
        if self.selected >= self.selectable_count() && self.selectable_count() > 0 {
            self.selected = self.selectable_count() - 1;
        }
    }

    fn set_workspace_name(&mut self, name: Option<String>) {
        self.workspace_name = name;
        self.rebuild_tree();
    }

    fn poll_events(&mut self) -> bool {
        self.poll_events()
    }
}
