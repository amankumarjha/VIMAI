use crate::layout::{
    activate_tab, add_tab, collect_leaf_ids, cycle_tab, find_tab_group, remove_leaf,
    resize_focused, split_leaf, LayoutNode, SplitDirection, DEFAULT_SPLIT_RATIO,
};

use super::super::types::{VimaiApp, PRIMARY_PANE_ID, SECONDARY_PANE_ID};

impl VimaiApp {
    pub fn split_active_pane(&mut self, direction: SplitDirection) {
        let active_id = self.get_active_pane_id();
        let new_id = self.next_pane_id;
        self.next_pane_id += 1;
        self.maximized_pane = None;
        self.flow_terminal_collapsed = false;

        if split_leaf(&mut self.layout, active_id, new_id, direction) {
            self.spawn_pane_session(new_id, "bash", None);
            self.focused = new_id.to_string();
        }
    }

    pub fn add_new_tab_to_group(&mut self, target_pane_id: u32) {
        let new_id = self.next_pane_id;
        self.next_pane_id += 1;

        if add_tab(&mut self.layout, target_pane_id, new_id) {
            self.spawn_pane_session(new_id, "bash", None);
            self.focused = new_id.to_string();
        }
    }

    pub fn add_new_tab(&mut self) {
        let active_id = self.get_active_pane_id();
        self.add_new_tab_to_group(active_id);
    }

    pub fn cycle_focused_tab(&mut self, forward: bool) {
        let active_id = self.get_active_pane_id();
        if let Some(new_pane_id) = cycle_tab(&mut self.layout, active_id, forward) {
            let was_focused = self.focused == new_pane_id.to_string();
            self.focused = new_pane_id.to_string();
            if !was_focused && new_pane_id == PRIMARY_PANE_ID {
                self.on_focus_editor();
            }
        }
    }

    pub fn close_focused_pane(&mut self) {
        let active_id = self.get_active_pane_id();
        if self.maximized_pane == Some(active_id) {
            self.maximized_pane = None;
        }
        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);

        if leaf_ids.len() <= 1 {
            return;
        }

        let sibling_to_focus = find_tab_group(&self.layout, active_id).and_then(|(active_idx, panes)| {
            if panes.len() > 1 {
                let next_idx = if active_idx + 1 < panes.len() {
                    active_idx + 1
                } else {
                    active_idx.saturating_sub(1)
                };
                Some(panes[next_idx])
            } else {
                None
            }
        });

        if remove_leaf(&mut self.layout, active_id) {
            if let Some(mut session) = self.panes.remove(&active_id) {
                let _ = session.kill();
            }
            if active_id == PRIMARY_PANE_ID {
                self.clear_active_file_state();
            }
            if let Some(next_id) = sibling_to_focus {
                activate_tab(&mut self.layout, next_id);
                self.focused = next_id.to_string();
            } else {
                let mut remaining = Vec::new();
                collect_leaf_ids(&self.layout, &mut remaining);
                if let Some(&first) = remaining.first() {
                    activate_tab(&mut self.layout, first);
                    self.focused = first.to_string();
                }
            }
        }
    }

    pub fn reset_layout(&mut self) {
        self.next_pane_id = 4;
        self.maximized_pane = None;
        self.sidebar_collapsed = false;
        let include_secondary = !self.config.commands.pane3_right_bottom.trim().is_empty();
        self.layout = if include_secondary {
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
        };

        let to_remove: Vec<u32> = self
            .panes
            .keys()
            .copied()
            .filter(|&id| id != PRIMARY_PANE_ID && (!include_secondary || id != SECONDARY_PANE_ID))
            .collect();
        for id in to_remove {
            if let Some(mut s) = self.panes.remove(&id) {
                let _ = s.kill();
            }
        }

        if !self.panes.contains_key(&PRIMARY_PANE_ID) {
            self.spawn_pane_session(PRIMARY_PANE_ID, "vim", None);
        }
        if include_secondary && !self.panes.contains_key(&SECONDARY_PANE_ID) {
            self.spawn_pane_session(SECONDARY_PANE_ID, &self.config.commands.pane3_right_bottom.clone(), None);
        }

        if self.focused != "sidebarNav"
            && self.focused != "sidebar"
            && !(include_secondary && self.focused == SECONDARY_PANE_ID.to_string())
        {
            self.focused = PRIMARY_PANE_ID.to_string();
        }
        self.sidebar_width_percent = 20;
    }

    pub fn resize_pane_width(&mut self, delta: f32) {
        if self.focused == "sidebar"
            || self.focused == "sidebarNav"
            || self.focused == "0"
            || self.focused == "1"
        {
            self.sidebar_width_percent = if delta > 0.0 {
                (self.sidebar_width_percent + 1).min(50)
            } else {
                self.sidebar_width_percent.saturating_sub(1).max(10)
            };
        } else {
            let id = self.get_active_pane_id();
            if !resize_focused(&mut self.layout, id, delta, SplitDirection::Vertical) {
                self.sidebar_width_percent = if delta > 0.0 {
                    self.sidebar_width_percent.saturating_sub(1).max(10)
                } else {
                    (self.sidebar_width_percent + 1).min(50)
                };
            }
        }
    }

    pub fn resize_pane_height(&mut self, delta: f32) {
        let id = self.get_active_pane_id();
        resize_focused(&mut self.layout, id, delta, SplitDirection::Horizontal);
    }
}
