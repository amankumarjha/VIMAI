pub mod clicks;
pub mod layout_ops;

use anyhow::Result;
use ratatui::layout::Rect;
use std::collections::HashMap;

use crate::config::ConfigManager;
use crate::layout::{collect_leaf_ids, compute_layout_rects};
use crate::session::PaneSession;
use crate::state::{save_state, PersistedState};

use super::types::{
    VimaiApp, ICONS_PANE_ID, NAV_PANE_ID, PRIMARY_PANE_ID, SECONDARY_PANE_ID,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabClickAction {
    SelectTab(u32),
    SelectFlowCanvas,
    NewTab(u32),
}

impl VimaiApp {
    /// Spawns a new `PaneSession` with workspace env bindings and optional resize, inserting into `self.panes`.
    pub(crate) fn spawn_pane_session(
        &mut self,
        pane_id: u32,
        cmd: &str,
        size: Option<(u16, u16)>,
    ) -> bool {
        let env_map = ConfigManager::load_env_bindings(&self.cwd);
        let env_vec: Vec<(String, String)> = env_map.into_iter().collect();
        match PaneSession::new(
            pane_id,
            cmd,
            &self.cwd,
            &env_vec,
            self.session_manager.output_tx.clone(),
        ) {
            Ok(mut session) => {
                if let Some((rows, cols)) = size {
                    if let Err(err) = session.resize(rows, cols) {
                        self.status_message = Some(format!("Failed to resize pane {}: {}", pane_id, err));
                    }
                }
                self.panes.insert(pane_id, session);
                true
            }
            Err(err) => {
                self.status_message = Some(format!("Failed to start pane {} ('{}'): {}", pane_id, cmd, err));
                false
            }
        }
    }

    /// Resolves active pane rectangles inside `panes_area`, honoring collapsed Flow and maximized pane state.
    pub fn compute_visible_pane_rects(
        &self,
        panes_area: Rect,
        verify_maximized_exists: bool,
    ) -> Vec<(u32, Rect)> {
        let mut pane_rects = Vec::new();
        if self.flow_canvas_active && self.flow_terminal_collapsed {
            pane_rects.push((PRIMARY_PANE_ID, panes_area));
        } else if let Some(max_id) = self.maximized_pane {
            if !verify_maximized_exists || self.panes.contains_key(&max_id) {
                pane_rects.push((max_id, panes_area));
            } else {
                compute_layout_rects(&self.layout, panes_area, &mut pane_rects);
            }
        } else {
            compute_layout_rects(&self.layout, panes_area, &mut pane_rects);
        }
        pane_rects
    }

    pub(crate) fn spawn_initial_panes(
        &mut self,
        persisted_panes: &HashMap<u32, String>,
    ) -> Result<()> {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);

        let (mut primary_cmd, secondary_cmd) = Self::resolve_startup_commands(
            &self.config.commands.pane2_right_top,
            &self.config.commands.pane3_right_bottom,
            persisted_panes,
        );

        if primary_cmd.contains("${managed_vim_command}") || primary_cmd == "vim" {
            primary_cmd = Self::editor_command_name().to_string();
        }

        for pane_id in leaf_ids {
            let cmd = if pane_id == PRIMARY_PANE_ID {
                primary_cmd.as_str()
            } else if pane_id == SECONDARY_PANE_ID {
                if secondary_cmd.trim().is_empty() {
                    continue;
                }
                secondary_cmd.as_str()
            } else {
                "bash"
            };
            self.spawn_pane_session(pane_id, cmd, None);
        }

        Ok(())
    }

    pub fn get_active_pane_id(&self) -> u32 {
        if self.focused == "sidebarNav"
            || self.focused == "0"
            || self.focused == "sidebar"
            || self.focused == "1"
        {
            PRIMARY_PANE_ID
        } else {
            self.focused.parse::<u32>().unwrap_or(PRIMARY_PANE_ID)
        }
    }

    pub fn get_focused_pane_id(&self) -> u32 {
        match self.focused.as_str() {
            "sidebarNav" | "0" => ICONS_PANE_ID,
            "sidebar" | "1" => NAV_PANE_ID,
            other => other.parse::<u32>().unwrap_or(PRIMARY_PANE_ID),
        }
    }

    fn focus_relative_pane(&mut self, delta: isize) {
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        if self.flow_canvas_active && self.flow_terminal_collapsed {
            leaf_ids.retain(|&id| id == PRIMARY_PANE_ID);
        }
        let targets = Self::build_focus_targets(&leaf_ids);
        self.focused = Self::resolve_relative_focus_target(&targets, &self.focused, delta);
        if let Ok(id) = self.focused.parse::<u32>() {
            crate::layout::activate_tab(&mut self.layout, id);
            if id == PRIMARY_PANE_ID && self.flow_canvas_active {
                let canvas = self.active_flow_canvas_mut();
                if canvas.selected_card_id.is_none() {
                    canvas.selected_card_id = canvas.cards.first().map(|c| c.id.clone());
                }
            }
        }
        if self.config.accessibility.status_announcements
            || self.config.accessibility.screen_reader_mode
        {
            let label = self.focused_pane_accessible_label();
            self.announce(&format!("Focused {}", label));
        }
    }

    pub fn focus_next_pane(&mut self) {
        self.focus_relative_pane(1);
    }

    pub fn focus_previous_pane(&mut self) {
        self.focus_relative_pane(-1);
    }

    pub fn focus_target(&mut self, target: &str) {
        self.focused = match target {
            "0" => "sidebarNav".to_string(),
            "1" => "sidebar".to_string(),
            _ => target.to_string(),
        };
        if let Ok(id) = self.focused.parse::<u32>() {
            crate::layout::activate_tab(&mut self.layout, id);
        }
        if self.config.accessibility.status_announcements
            || self.config.accessibility.screen_reader_mode
        {
            let label = self.focused_pane_accessible_label();
            self.announce(&format!("Focused {}", label));
        }
    }

    pub fn save_workspace_state(&mut self) -> Result<()> {
        let mut panes_map = HashMap::new();
        for (id, session) in &self.panes {
            panes_map.insert(*id, session.last_command.clone());
        }

        let state = PersistedState {
            layout: Some(self.layout.clone()),
            panes: panes_map,
            focused: self.focused.parse::<u32>().ok(),
            active_view: Some(self.sidebar_host.get_active_view_id().to_string()),
            workspace_roots: self.workspace_roots.clone(),
            workspace_name: self.workspace_name.clone(),
            sidebar_width_percent: Some(self.sidebar_width_percent),
        };

        save_state(&self.cwd, &state)?;
        self.status_message = Some("Workspace saved successfully".to_string());
        Ok(())
    }
}
