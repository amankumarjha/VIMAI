use super::types::{FlowCanvasMode, VimaiApp, PRIMARY_PANE_ID};

impl VimaiApp {
    pub fn toggle_pane_expand(&mut self) {
        match self.focused.as_str() {
            "sidebarNav" | "0" | "sidebar" | "1" => {
                self.sidebar_collapsed = !self.sidebar_collapsed;
                let msg = if self.sidebar_collapsed {
                    "Sidebar Collapsed"
                } else {
                    "Sidebar Expanded"
                };
                self.status_message = Some(msg.to_string());
                self.announce(msg);
            }
            other => {
                let Ok(id) = other.parse::<u32>() else {
                    return;
                };
                if self.flow_canvas_active && id == PRIMARY_PANE_ID && self.try_toggle_selected_loop() {
                    return;
                }
                if self.flow_canvas_active && (id == PRIMARY_PANE_ID || self.flow_terminal_collapsed) {
                    let next_collapsed = if id == PRIMARY_PANE_ID {
                        !self.flow_terminal_collapsed
                    } else {
                        false
                    };
                    self.set_flow_terminal_collapsed(next_collapsed);
                    let msg = if next_collapsed {
                        "Expanded Flow Canvas (Terminal Hidden)"
                    } else {
                        "Restored Terminal in Flow Mode"
                    };
                    self.status_message = Some(msg.to_string());
                    self.announce(msg);
                    return;
                }
                if self.maximized_pane == Some(id) {
                    self.maximized_pane = None;
                    let label = self.focused_pane_accessible_label();
                    let msg = format!("Restored Split Layout ({})", label);
                    self.status_message = Some(msg.clone());
                    self.announce(&msg);
                } else {
                    self.maximized_pane = Some(id);
                    let label = self.focused_pane_accessible_label();
                    let msg = format!("Expanded {} (Maximized)", label);
                    self.status_message = Some(msg.clone());
                    self.announce(&msg);
                }
            }
        }
    }

    fn try_toggle_selected_loop(&mut self) -> bool {
        let toggled_loop = {
            let canvas = self.active_flow_canvas_mut();
            if !canvas.is_renaming()
                && !canvas.is_renaming_flow()
                && !canvas.is_editing()
                && !canvas.is_linking()
            {
                canvas.toggle_selected_loop_collapse().map(|(loop_id, collapsed)| {
                    let title = canvas
                        .get_card(&loop_id)
                        .map(|c| c.title.clone())
                        .unwrap_or_else(|| "Loop".to_string());
                    (title, collapsed)
                })
            } else {
                None
            }
        };
        if let Some((title, collapsed)) = toggled_loop {
            if self.flow_canvas_mode == FlowCanvasMode::Custom {
                self.autosave_custom_flow();
            }
            let msg = if collapsed {
                format!("Collapsed Loop [{}]", title)
            } else {
                format!("Expanded Loop [{}]", title)
            };
            self.status_message = Some(msg.clone());
            self.announce(&msg);
            true
        } else {
            false
        }
    }

    /// Updates whether the terminal pane is hidden in flow mode and keeps focus/maximize consistent.
    pub(crate) fn set_flow_terminal_collapsed(&mut self, collapsed: bool) {
        self.flow_terminal_collapsed = collapsed;
        self.maximized_pane = None;
        if collapsed
            && self
                .focused
                .parse::<u32>()
                .ok()
                .is_some_and(|id| id != PRIMARY_PANE_ID)
        {
            self.focused = PRIMARY_PANE_ID.to_string();
        }
    }

    pub(crate) fn autosave_custom_flow(&mut self) {
        if let Some(plugin) = self.sidebar_host.get_plugin_mut("aicoder") {
            plugin.autosave_custom_flow();
        }
    }

    fn activate_flow_canvas(
        &mut self,
        mode: Option<FlowCanvasMode>,
        focus_primary: bool,
        rearrange: bool,
    ) {
        let was_active = self.flow_canvas_active;
        if was_active
            && self.flow_canvas_mode == FlowCanvasMode::Custom
            && mode.is_some_and(|m| m != FlowCanvasMode::Custom)
        {
            self.autosave_custom_flow();
        }
        if let Some(m) = mode {
            self.flow_canvas_mode = m;
        }
        self.flow_canvas_active = true;
        if !was_active {
            self.set_flow_terminal_collapsed(true);
        }
        if focus_primary {
            self.focused = PRIMARY_PANE_ID.to_string();
        } else if self.flow_terminal_collapsed {
            self.set_flow_terminal_collapsed(true);
        }
        if rearrange {
            self.active_flow_canvas_mut().rearrange_cards();
        }
    }

    pub fn open_flow_canvas(&mut self) {
        self.activate_flow_canvas(None, true, true);
    }

    pub fn open_custom_flow_canvas(&mut self) {
        self.activate_flow_canvas(Some(FlowCanvasMode::Custom), false, true);
    }

    pub fn open_default_flow_canvas(&mut self) {
        self.activate_flow_canvas(Some(FlowCanvasMode::DefaultDag), true, true);
    }

    pub fn open_flow_graph_canvas(&mut self) {
        if !self.flow_graph_canvas.cards.is_empty() {
            if let Ok(g) = crate::flowgraph::load_flow_graph(&self.cwd) {
                let _ = self.apply_reloaded_flow_graph(&g);
            }
            self.activate_flow_canvas(Some(FlowCanvasMode::FlowGraph), true, false);
            return;
        }
        let graph = crate::flowgraph::load_flow_graph(&self.cwd)
            .or_else(|_| crate::flowgraph::generate_flow_graph(&self.cwd));
        match graph {
            Ok(g) => {
                let summary = format!(
                    "Flow Graph: {} files, {} links, {} entry, {} exit ({}/{})",
                    g.nodes.len(),
                    g.edges.len(),
                    g.entrypoints.len(),
                    g.exitpoints.len(),
                    crate::flowgraph::FLOWGRAPH_DIR,
                    crate::flowgraph::FLOWGRAPH_HTML
                );
                self.flow_graph_canvas = g.to_flow_canvas();
                self.activate_flow_canvas(Some(FlowCanvasMode::FlowGraph), true, true);
                self.status_message = Some(summary);
            }
            Err(err) => {
                self.status_message = Some(format!("Flow Graph failed: {}", err));
            }
        }
    }

    fn apply_reloaded_flow_graph(&mut self, g: &crate::flowgraph::FlowGraph) -> String {
        let prev_sel = self.flow_graph_canvas.selected_card_id.clone();
        let prev_sx = self.flow_graph_canvas.scroll_x;
        let prev_sy = self.flow_graph_canvas.scroll_y;
        let mut next_canvas = g.to_flow_canvas();
        if let Some(ref sel) = prev_sel {
            if next_canvas.cards.iter().any(|c| &c.id == sel) {
                next_canvas.selected_card_id = Some(sel.clone());
            }
        }
        next_canvas.scroll_x = prev_sx;
        next_canvas.scroll_y = prev_sy;
        self.flow_graph_canvas = next_canvas;
        format!(
            "Flow Graph updated: {} files, {} links ({}/{})",
            g.nodes.len(),
            g.edges.len(),
            crate::flowgraph::FLOWGRAPH_DIR,
            crate::flowgraph::FLOWGRAPH_HTML
        )
    }

    pub fn reload_flow_graph_canvas(&mut self) {
        if let Ok(g) = crate::flowgraph::load_flow_graph(&self.cwd) {
            self.status_message = Some(self.apply_reloaded_flow_graph(&g));
        }
    }

    pub fn refresh_flow_graph_canvas(&mut self, open_if_closed: bool) {
        match crate::flowgraph::generate_flow_graph(&self.cwd) {
            Ok(g) => {
                let summary = self.apply_reloaded_flow_graph(&g);
                if open_if_closed {
                    self.activate_flow_canvas(Some(FlowCanvasMode::FlowGraph), true, false);
                }
                self.status_message = Some(summary);
            }
            Err(err) => {
                self.status_message = Some(format!("Flow Graph update failed: {}", err));
            }
        }
    }

    pub fn close_flow_canvas(&mut self) {
        if self.flow_canvas_active && self.flow_canvas_mode == FlowCanvasMode::Custom {
            self.autosave_custom_flow();
        }
        self.flow_canvas_active = false;
        self.flow_terminal_collapsed = false;
    }

    pub fn toggle_flow_canvas(&mut self) {
        if self.flow_canvas_active {
            self.close_flow_canvas();
        } else {
            self.activate_flow_canvas(None, true, true);
        }
    }

    pub fn toggle_flow_terminal(&mut self) {
        self.set_flow_terminal_collapsed(!self.flow_terminal_collapsed);
    }

    pub fn is_flow_canvas_active(&self) -> bool {
        self.flow_canvas_active
    }

    pub fn active_flow_canvas(&self) -> &crate::flow_canvas::AgentFlowCanvas {
        match self.flow_canvas_mode {
            FlowCanvasMode::Custom => self
                .sidebar_host
                .get_plugin("aicoder")
                .and_then(|p| p.custom_flow_canvas())
                .unwrap_or(&self.custom_flow_canvas),
            FlowCanvasMode::FlowGraph => &self.flow_graph_canvas,
            FlowCanvasMode::DefaultDag => &self.flow_canvas,
        }
    }

    pub fn active_flow_canvas_mut(&mut self) -> &mut crate::flow_canvas::AgentFlowCanvas {
        match self.flow_canvas_mode {
            FlowCanvasMode::Custom => self
                .sidebar_host
                .get_plugin_mut("aicoder")
                .and_then(|p| p.custom_flow_canvas_mut())
                .unwrap_or(&mut self.custom_flow_canvas),
            FlowCanvasMode::FlowGraph => &mut self.flow_graph_canvas,
            FlowCanvasMode::DefaultDag => &mut self.flow_canvas,
        }
    }
}
