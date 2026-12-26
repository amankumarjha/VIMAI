pub mod accessibility;
pub mod commands;
mod commands_ext;
pub mod editor;
pub mod flow_mode;
mod flow_mode_actions;
pub mod key_events;
pub mod labels;
pub mod mouse;
pub mod panes;
pub mod popups;
pub mod render;
pub mod types;

use anyhow::Result;
use ratatui::layout::Rect;
use std::{collections::HashMap, path::Path};

use crate::config::ConfigManager;
use crate::layout::{LayoutNode, SplitDirection, DEFAULT_SPLIT_RATIO};
use crate::plugins::SidebarHost;
use crate::session::SessionManager;
use crate::state::load_state;

pub use labels::routing::ViewportClass;
pub use panes::TabClickAction;
pub use types::{
    AccessibilityHelpPopup, FlowCanvasMode, LivePoliteness, OpenFilePopup, OpenFolderPopup,
    OpenFolderPopupMode, RenamePopup, TrustPopup, VimaiApp, ICONS_PANE_ID, NAV_PANE_ID,
    PRIMARY_PANE_ID, SECONDARY_PANE_ID,
};

impl VimaiApp {
    pub fn new(cwd: &Path) -> Result<Self> {
        let config_path = cwd.join("vimai.toml");
        let (config, config_warnings) = ConfigManager::load_with_diagnostics(&config_path);
        let persisted = if config.state.load_state_file {
            load_state(cwd).unwrap_or_default()
        } else {
            crate::state::PersistedState::default()
        };

        let initial_sidebar_view = Self::resolve_initial_sidebar_view(
            &config.commands.pane1_left,
            &config.commands.sidebar_default,
            persisted.active_view.as_deref(),
        );

        let mut sidebar_host = SidebarHost::new(cwd, &config);
        sidebar_host.enable_async_io();
        let initial_view_cmds = sidebar_host.activate_view(&initial_sidebar_view);

        let has_secondary_pane = !config.commands.pane3_right_bottom.trim().is_empty()
            || persisted.panes.contains_key(&SECONDARY_PANE_ID);
        let layout = persisted.layout.unwrap_or_else(|| {
            if has_secondary_pane {
                LayoutNode::Split {
                    direction: SplitDirection::Horizontal,
                    ratio: DEFAULT_SPLIT_RATIO,
                    first: Box::new(LayoutNode::TabGroup {
                        active: 0,
                        panes: vec![PRIMARY_PANE_ID],
                    }),
                    second: Box::new(LayoutNode::TabGroup {
                        active: 0,
                        panes: vec![SECONDARY_PANE_ID],
                    }),
                }
            } else {
                LayoutNode::TabGroup {
                    active: 0,
                    panes: vec![PRIMARY_PANE_ID],
                }
            }
        });

        let focused_id = persisted
            .focused
            .map(|id| id.to_string())
            .unwrap_or_else(|| "sidebar".to_string());

        let has_saved_roots = !persisted.workspace_roots.is_empty();
        let workspace_roots = if has_saved_roots {
            persisted.workspace_roots
        } else {
            vec![cwd.to_path_buf()]
        };

        let initial_flow_graph = crate::flowgraph::load_flow_graph(cwd).ok();
        let initial_flow_mode = if initial_flow_graph.is_some() {
            FlowCanvasMode::FlowGraph
        } else {
            FlowCanvasMode::DefaultDag
        };
        let initial_flow_graph_canvas = initial_flow_graph
            .map(|g| g.to_flow_canvas())
            .unwrap_or_else(crate::flow_canvas::AgentFlowCanvas::new_empty);

        let mut existing_ids = Vec::new();
        crate::layout::collect_leaf_ids(&layout, &mut existing_ids);
        let max_pane_id = existing_ids
            .into_iter()
            .chain(persisted.panes.keys().copied())
            .max()
            .unwrap_or(3);
        let next_pane_id = max_pane_id.saturating_add(1).max(4);

        let (trust_mode, trust_reasons, hooks_trusted) = crate::trust::evaluate_startup_trust(cwd);
        let initial_status = if !trust_reasons.is_empty() {
            let mut parts = config_warnings;
            parts.push("Workspace trust required (Restricted mode active)".to_string());
            Some(parts.join(" | "))
        } else {
            (!config_warnings.is_empty()).then(|| config_warnings.join(" | "))
        };

        let mut app = Self {
            cwd: cwd.to_path_buf(),
            config,
            layout,
            panes: HashMap::new(),
            focused: focused_id,
            sidebar_host,
            session_manager: SessionManager::new(),
            help_visible: false,
            help_scroll_offset: 0,
            help_visible_height: std::cell::Cell::new(20),
            accessibility_help_visible_height: std::cell::Cell::new(15),
            status_message: initial_status,
            should_quit: false,
            next_pane_id,
            workspace_roots,
            workspace_name: persisted.workspace_name.clone(),
            open_folder_popup: OpenFolderPopup::default(),
            open_file_popup: OpenFilePopup::default(),
            rename_popup: RenamePopup::default(),
            accessibility_help_popup: AccessibilityHelpPopup::default(),
            trust_popup: TrustPopup {
                is_visible: !trust_reasons.is_empty(),
                reasons: trust_reasons,
                selected: 0,
            },
            trust_mode,
            hooks_trusted,
            pending_chord: None,
            active_file: None,
            comparing_files: Vec::new(),
            file_watcher: crate::watcher::FileWatcher::new(),
            pending_editor_reload: false,
            editing_file_override: None,
            terminal_editing_file: false,
            terminal_editing_override: None,
            sidebar_scroll_offset: 0,
            sidebar_scrollbar_dragging: false,
            sidebar_width_percent: persisted.sidebar_width_percent.unwrap_or(20),
            maximized_pane: None,
            sidebar_collapsed: false,
            flow_canvas_active: false,
            flow_canvas_mode: initial_flow_mode,
            flow_terminal_collapsed: false,
            flow_canvas: crate::flow_canvas::AgentFlowCanvas::default(),
            custom_flow_canvas: crate::flow_canvas::AgentFlowCanvas::new_empty(),
            flow_graph_canvas: initial_flow_graph_canvas,
            announcement_log: std::cell::RefCell::new(Vec::new()),
            pending_terminal_alerts: std::cell::RefCell::new(Vec::new()),
        };

        app.sidebar_host.notify_trust_mode(trust_mode, hooks_trusted);
        if let Some(ref name) = persisted.workspace_name {
            app.sidebar_host.notify_workspace_name(Some(name.clone()));
        }
        if has_saved_roots {
            app.sidebar_host.notify_roots_changed(&app.workspace_roots);
        }

        let has_saved_flows = app
            .sidebar_host
            .get_plugin("aicoder")
            .and_then(|p| p.custom_flow_canvas())
            .is_some_and(|c| !c.cards.is_empty());
        if initial_sidebar_view == "aicoder" {
            if app.flow_canvas_mode == FlowCanvasMode::FlowGraph {
                let prev_focus = app.focused.clone();
                app.open_flow_graph_canvas();
                app.focused = prev_focus;
            } else if has_saved_flows {
                for cmd in initial_view_cmds {
                    app.apply_sidebar_command(cmd);
                }
            }
        }

        app.spawn_initial_panes(&persisted.panes)?;
        Ok(app)
    }

    pub fn current_git_branch(&self) -> String {
        self.sidebar_host
            .current_branch()
            .unwrap_or_else(|| crate::plugins::git::query_current_branch(&self.cwd))
    }

    pub fn window_title(&self) -> String {
        let branch = self.current_git_branch();
        if branch.is_empty() {
            "VIMAI".to_string()
        } else {
            format!("VIMAI - {}", branch)
        }
    }

    pub fn compute_current_body_layout(&self, body_area: Rect) -> (Rect, Rect, Rect) {
        if self.sidebar_collapsed {
            (
                Rect::new(body_area.x, body_area.y, 0, 0),
                Rect::new(body_area.x, body_area.y, 0, 0),
                body_area,
            )
        } else {
            Self::compute_body_layout_with_width(body_area, self.sidebar_width_percent)
        }
    }

    pub fn poll_sessions(&mut self) -> bool {
        let mut had_output = false;
        while let Ok(output) = self.session_manager.output_rx.try_recv() {
            if let Some(session) = self.panes.get_mut(&output.pane_id) {
                session.process_output(&output.bytes);
                had_output = true;
            }
        }
        if self.active_file.is_some() {
            if let Some(session) = self.panes.get_mut(&PRIMARY_PANE_ID) {
                if !session.is_alive() {
                    self.active_file = None;
                    self.comparing_files.clear();
                    self.file_watcher.unwatch();
                    self.pending_editor_reload = false;
                    self.editing_file_override = Some(false);
                    had_output = true;
                }
            }
        }

        if (self.file_watcher.poll_file_changed() || self.pending_editor_reload)
            && self.try_reload_active_file()
        {
            had_output = true;
        }

        if self.sidebar_host.poll_events() {
            let pending = self.sidebar_host.take_pending_commands();
            for cmd in pending {
                self.apply_sidebar_command(cmd);
            }
            had_output = true;
        }

        had_output
    }
}
