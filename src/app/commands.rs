use std::path::{Path, PathBuf};

use crate::layout::SplitDirection;
use crate::plugins::SidebarCommand;

use super::types::{ICONS_PANE_ID, NAV_PANE_ID, PRIMARY_PANE_ID, VimaiApp};

impl VimaiApp {
    pub(crate) fn activate_sidebar_view(&mut self, id: &str) {
        let cmds = self.sidebar_host.activate_view(id);
        self.focused = "sidebar".to_string();
        for c in cmds {
            self.apply_sidebar_command(c);
        }
    }

    fn run_explorer_action(&mut self, action: &str) {
        self.sidebar_host.activate_view("explorer");
        self.focused = "sidebar".to_string();
        let cmds = if let Some(plugin) = self.sidebar_host.get_plugin_mut("explorer") {
            plugin.execute_file_action(action)
        } else {
            Vec::new()
        };
        for c in cmds {
            self.apply_sidebar_command(c);
        }
    }

    fn is_sidebar_focused(&self, include_nav_icons: bool) -> bool {
        let nav_id = NAV_PANE_ID.to_string();
        if self.focused == nav_id || self.focused == "sidebar" {
            return true;
        }
        if include_nav_icons {
            let icons_id = ICONS_PANE_ID.to_string();
            return self.focused == icons_id
                || self.focused == "sidebarNav"
                || self.focused == "0"
                || self.focused == "1";
        }
        false
    }

    pub(crate) fn persist_workspace_roots(&self) {
        let mut state = crate::state::load_state(&self.cwd).unwrap_or_default();
        state.workspace_roots = self.workspace_roots.clone();
        state.workspace_name = self.workspace_name.clone();
        let _ = crate::state::save_state(&self.cwd, &state);
    }

    fn apply_removed_roots(&mut self, removed: Vec<PathBuf>) {
        if removed.is_empty() {
            return;
        }
        if removed.iter().any(|r| r == &self.cwd) {
            if let Some(first) = self.workspace_roots.first().cloned() {
                self.cwd = first;
            }
        }
        let msg = if removed.len() == 1 {
            let r = &removed[0];
            let name = r.file_name().unwrap_or_default().to_string_lossy();
            let display_name = if name.is_empty() {
                r.to_string_lossy()
            } else {
                name
            };
            format!("Removed '{}' from workspace", display_name)
        } else {
            format!("Removed {} folders from workspace", removed.len())
        };
        self.status_message = Some(msg.clone());
        self.announce_polite(&msg);
        self.sidebar_host.notify_roots_changed(&self.workspace_roots);
        self.persist_workspace_roots();
    }

    pub fn remove_folders_from_workspace(&mut self, targets: &[PathBuf]) {
        if self.workspace_roots.len() <= 1 {
            let msg = "Workspace must contain at least one folder".to_string();
            self.status_message = Some(msg.clone());
            self.announce_error(&msg);
            return;
        }

        if targets.is_empty() {
            if let Some(removed) = self.workspace_roots.pop() {
                self.apply_removed_roots(vec![removed]);
            }
            return;
        }

        let mut matched_indices: Vec<usize> = Vec::new();
        for target_path in targets {
            if let Some(pos) = self
                .workspace_roots
                .iter()
                .position(|r| r == target_path)
                .or_else(|| {
                    self.workspace_roots
                        .iter()
                        .position(|r| target_path.starts_with(r))
                })
            {
                if !matched_indices.contains(&pos) {
                    matched_indices.push(pos);
                }
            }
        }

        if matched_indices.is_empty() {
            let msg = "No matching workspace folder selected".to_string();
            self.status_message = Some(msg.clone());
            self.announce_error(&msg);
            return;
        }
        if matched_indices.len() >= self.workspace_roots.len() {
            let msg = "Workspace must contain at least one folder".to_string();
            self.status_message = Some(msg.clone());
            self.announce_error(&msg);
            return;
        }

        matched_indices.sort_unstable_by(|a, b| b.cmp(a));
        let removed: Vec<PathBuf> = matched_indices
            .into_iter()
            .map(|idx| self.workspace_roots.remove(idx))
            .collect();
        self.apply_removed_roots(removed);
    }

    pub fn remove_folder_from_workspace(&mut self, target: Option<&Path>) {
        if self.workspace_roots.len() <= 1 {
            self.status_message = Some("Workspace must contain at least one folder".to_string());
            return;
        }

        if let Some(target_path) = target {
            let matched = self
                .workspace_roots
                .iter()
                .position(|r| r == target_path)
                .or_else(|| {
                    self.workspace_roots
                        .iter()
                        .position(|r| target_path.starts_with(r))
                });
            let removed = match matched {
                Some(pos) => self.workspace_roots.remove(pos),
                None => {
                    let msg = "No matching workspace folder selected".to_string();
                    self.status_message = Some(msg.clone());
                    self.announce_error(&msg);
                    return;
                }
            };
            self.apply_removed_roots(vec![removed]);
        } else if let Some(removed) = self.workspace_roots.pop() {
            self.apply_removed_roots(vec![removed]);
        }
    }

    pub fn apply_sidebar_command(&mut self, cmd: SidebarCommand) {
        match cmd {
            SidebarCommand::Noop => {}
            SidebarCommand::FocusEditor => {
                self.on_focus_editor();
                self.focused = PRIMARY_PANE_ID.to_string();
            }
            SidebarCommand::FocusSidebarNav => self.focused = "sidebarNav".to_string(),
            SidebarCommand::ActivateView(id) => self.activate_sidebar_view(&id),
            SidebarCommand::OpenFile { path, line, focus, .. } => {
                self.open_file_in_editor_with_focus(&path, line, focus);
            }
            SidebarCommand::CompareFiles(paths) => self.compare_files_in_editor(&paths),
            SidebarCommand::OpenWorkspacePicker => self.activate_sidebar_view("explorer"),
            SidebarCommand::OpenExternalFilePicker => self.show_open_file_popup(),
            SidebarCommand::OpenExternalFolderPicker => self.show_add_folder_to_workspace_popup(),
            SidebarCommand::OpenFolderInNewWindow(folder) => match folder {
                Some(path) => self.open_folder_in_new_window(&path),
                None => self.show_open_folder_popup(),
            },
            SidebarCommand::RemoveExternal => self.remove_folder_from_workspace(None),
            SidebarCommand::RemoveFolderFromWorkspace(target) => match target {
                Some(path) => self.remove_folder_from_workspace(Some(&path)),
                None if self.workspace_roots.len() <= 1 => self.remove_folder_from_workspace(None),
                None => self.show_remove_folder_from_workspace_popup(),
            },
            SidebarCommand::SplitVertical => self.split_active_pane(SplitDirection::Vertical),
            SidebarCommand::SplitHorizontal => self.split_active_pane(SplitDirection::Horizontal),
            SidebarCommand::ClosePane => self.close_focused_pane(),
            SidebarCommand::NewTab => self.add_new_tab(),
            SidebarCommand::NewFileTab => self.new_file_in_editor(),
            SidebarCommand::SaveFile => self.save_file_in_editor(),
            SidebarCommand::SaveFileAs(target) => self.save_file_as_in_editor(&target),
            SidebarCommand::ResizeWidthIncrease => self.resize_pane_width(0.01),
            SidebarCommand::ResizeWidthDecrease => self.resize_pane_width(-0.01),
            SidebarCommand::ResizeHeightIncrease => self.resize_pane_height(0.01),
            SidebarCommand::ResizeHeightDecrease => self.resize_pane_height(-0.01),
            SidebarCommand::ResetLayout => self.reset_layout(),
            SidebarCommand::SetStatus(msg) => {
                self.announce(&msg);
                self.status_message = Some(msg);
            }
            SidebarCommand::ClearStatus => self.status_message = None,
            SidebarCommand::ToggleAccessibility => self.toggle_accessibility_mode(),
            SidebarCommand::ToggleHighContrast => self.toggle_high_contrast(),
            SidebarCommand::ToggleScreenReader => self.toggle_screen_reader(),
            SidebarCommand::ShowAccessibilityHelp => self.show_accessibility_help(),
            SidebarCommand::TogglePaneExpand => self.toggle_pane_expand(),
            SidebarCommand::FocusTarget => self.focus_next_pane(),
            SidebarCommand::SetWorkspaceRoots(roots) => {
                self.workspace_roots = roots.clone();
                self.sidebar_host.notify_roots_changed(&roots);
            }
            SidebarCommand::RenameFile(target) => self.show_rename_popup(target, Some(false)),
            SidebarCommand::RenameFolder(target) => self.show_rename_popup(target, Some(true)),
            SidebarCommand::CreateFile => self.run_explorer_action("create-auto-file"),
            SidebarCommand::CreateFolder => self.run_explorer_action("create-auto-dir"),
            SidebarCommand::DeleteSelected => self.run_explorer_action("delete"),
            SidebarCommand::RestoreDeleted => self.run_explorer_action("restore"),
            SidebarCommand::SaveWorkspace(name) => self.handle_save_workspace_command(name),
            SidebarCommand::OpenFlowCanvas => {
                let prev = self.focused.clone();
                let was_sidebar = self.is_sidebar_focused(true);
                self.open_flow_graph_canvas();
                if was_sidebar { self.focused = prev; }
            }
            SidebarCommand::OpenCustomFlowCanvas => {
                let prev = self.focused.clone();
                let was_sidebar = self.is_sidebar_focused(true);
                self.open_custom_flow_canvas();
                if was_sidebar { self.focused = prev; }
            }
            SidebarCommand::OpenFlowGraph => self.open_flow_graph_canvas(),
            SidebarCommand::RefreshFlowGraph => self.refresh_flow_graph_canvas(false),
            SidebarCommand::ReloadFlowGraph => self.reload_flow_graph_canvas(),
            SidebarCommand::InspectExtensions(kind) => self.inspect_extensions(&kind),
            SidebarCommand::CloseFlowCanvas => self.close_flow_canvas(),
            SidebarCommand::RunFlowPipeline => self.handle_run_flow_pipeline_command(),
            SidebarCommand::ScrollSidebar(delta) => {
                let max_scroll = self.get_sidebar_total_lines(40).saturating_sub(1);
                self.scroll_sidebar(delta, max_scroll);
            }
            SidebarCommand::RunInTerminal(command) => self.run_command_in_terminal(&command),
            SidebarCommand::TrustWorkspace => self.accept_workspace_trust(),
            SidebarCommand::SandboxWorkspace => self.enable_workspace_sandbox_mode(),
            SidebarCommand::RevokeWorkspaceTrust => self.revoke_current_workspace_trust(),
        }
    }

    fn handle_save_workspace_command(&mut self, name: String) {
        let saved_name = (!name.is_empty()).then(|| name.clone());
        self.workspace_name = saved_name.clone();
        self.sidebar_host.notify_workspace_name(saved_name);
        self.status_message = Some(match self.save_workspace_state() {
            Ok(()) if name.is_empty() => "Workspace saved (name cleared)".to_string(),
            Ok(()) => format!("Workspace saved as '{}'", name),
            Err(err) => format!("Failed to save workspace: {}", err),
        });
    }

    fn handle_run_flow_pipeline_command(&mut self) {
        let prev = self.focused.clone();
        let was_sidebar = self.is_sidebar_focused(false);
        self.open_flow_canvas();
        if self.flow_canvas_mode == super::types::FlowCanvasMode::Custom {
            let active_file = self.active_file.clone();
            let cmds = if let Some(plugin) = self.sidebar_host.get_plugin_mut("aicoder") {
                plugin.run_custom_flow_pipeline(active_file.as_deref())
            } else {
                Vec::new()
            };
            for c in cmds {
                self.apply_sidebar_command(c);
            }
        } else {
            self.active_flow_canvas_mut().start_pipeline();
            self.status_message = Some(
                "Default DAG preview run started (open a Custom Flow to run commands)".to_string(),
            );
        }
        if was_sidebar {
            self.focused = prev;
        }
    }
}
