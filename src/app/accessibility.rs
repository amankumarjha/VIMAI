use super::types::{LivePoliteness, VimaiApp, PRIMARY_PANE_ID, SECONDARY_PANE_ID};

impl VimaiApp {
    pub fn toggle_accessibility_mode(&mut self) {
        self.config.accessibility.enabled = !self.config.accessibility.enabled;
        let status = if self.config.accessibility.enabled { "Enabled" } else { "Disabled" };
        let msg = format!("Accessibility Mode {}", status);
        self.status_message = Some(msg.clone());
        self.announce(&msg);
    }

    pub fn toggle_high_contrast(&mut self) {
        self.config.accessibility.high_contrast = !self.config.accessibility.high_contrast;
        let status = if self.config.accessibility.high_contrast {
            "Enabled (WCAG AAA >= 7:1)"
        } else {
            "Disabled"
        };
        let msg = format!("High-Contrast Mode {}", status);
        self.status_message = Some(msg.clone());
        self.announce(&msg);
    }

    pub fn toggle_screen_reader(&mut self) {
        self.config.accessibility.screen_reader_mode = !self.config.accessibility.screen_reader_mode;
        let status = if self.config.accessibility.screen_reader_mode {
            "Enabled (Plain text headers)"
        } else {
            "Disabled"
        };
        let msg = format!("Screen-Reader Mode {}", status);
        self.status_message = Some(msg.clone());
        self.announce(&msg);
    }

    pub fn toggle_reduced_motion(&mut self) {
        self.config.accessibility.reduced_motion = !self.config.accessibility.reduced_motion;
        let status = if self.config.accessibility.reduced_motion {
            "Enabled (Animations paused)"
        } else {
            "Disabled"
        };
        let msg = format!("Reduced-Motion Mode {}", status);
        self.status_message = Some(msg.clone());
        self.announce(&msg);
    }

    /// Cycles major ARIA-style landmarks (Sidebar -> Main Pane -> Terminal) to bypass blocks (WCAG 2.4.1).
    pub fn skip_to_main_content(&mut self) {
        let mut leaf_ids = Vec::new();
        crate::layout::collect_leaf_ids(&self.layout, &mut leaf_ids);
        if self.flow_canvas_active && self.flow_terminal_collapsed {
            leaf_ids.retain(|&id| id == PRIMARY_PANE_ID);
        }
        let target = match self.focused.as_str() {
            "sidebarNav" | "0" | "sidebar" | "1" => PRIMARY_PANE_ID.to_string(),
            other => {
                if other.parse::<u32>() == Ok(PRIMARY_PANE_ID)
                    && leaf_ids.contains(&SECONDARY_PANE_ID)
                {
                    SECONDARY_PANE_ID.to_string()
                } else {
                    "sidebar".to_string()
                }
            }
        };
        self.focused = target;
        if let Ok(id) = self.focused.parse::<u32>() {
            crate::layout::activate_tab(&mut self.layout, id);
            if id == PRIMARY_PANE_ID && self.flow_canvas_active {
                let canvas = self.active_flow_canvas_mut();
                if canvas.selected_card_id.is_none() {
                    canvas.selected_card_id = canvas.cards.first().map(|c| c.id.clone());
                }
            }
        }
        let label = self.focused_pane_accessible_label();
        let msg = format!("Landmark: {}", label);
        self.status_message = Some(msg.clone());
        self.announce_with_politeness(LivePoliteness::Polite, &msg);
    }

    pub fn announce(&self, message: &str) {
        self.announce_with_politeness(LivePoliteness::Assertive, message);
    }

    pub fn announce_polite(&self, message: &str) {
        self.announce_with_politeness(LivePoliteness::Polite, message);
    }

    pub fn announce_error(&self, message: &str) {
        let formatted = if message.starts_with("Error:") || message.starts_with("Failed") {
            message.to_string()
        } else {
            format!("Error: {}", message)
        };
        self.announce_with_politeness(LivePoliteness::Assertive, &formatted);
    }

    pub fn announce_with_politeness(&self, politeness: LivePoliteness, message: &str) {
        let tag = match politeness {
            LivePoliteness::Polite => "[POLITE]",
            LivePoliteness::Assertive => "[ASSERTIVE]",
        };
        if let Ok(mut log) = self.announcement_log.try_borrow_mut() {
            log.push(format!("{} {}", tag, message));
            if log.len() > 50 {
                let excess = log.len() - 50;
                log.drain(0..excess);
            }
        }
        if let Ok(mut alerts) = self.pending_terminal_alerts.try_borrow_mut() {
            if politeness == LivePoliteness::Assertive && self.config.accessibility.audio_alerts {
                alerts.push("\x07".to_string());
            }
            if self.config.accessibility.status_announcements {
                let safe_msg = crate::ui::sanitize_osc_text(message);
                if !safe_msg.is_empty() {
                    alerts.push(format!("\x1b]9;VIMAI: {}\x07", safe_msg));
                    alerts.push(format!("\x1b]777;notify;VIMAI;{}\x07", safe_msg));
                }
            }
            if alerts.len() > 64 {
                let excess = alerts.len() - 64;
                alerts.drain(0..excess);
            }
        }
    }

    /// Drains queued bell/OSC terminal notifications so the event loop can flush them outside frame draws.
    pub fn drain_terminal_alerts(&self) -> Vec<String> {
        self.pending_terminal_alerts
            .try_borrow_mut()
            .map(|mut q| std::mem::take(&mut *q))
            .unwrap_or_default()
    }

    pub fn is_live_region_visible(&self, total_height: u16) -> bool {
        let main_height = Self::layout_height(total_height);
        self.status_message.is_some() && main_height >= 8
    }

    pub fn effective_body_height(&self, total_height: u16) -> u16 {
        let main_height = Self::layout_height(total_height);
        if self.is_live_region_visible(total_height) {
            main_height.saturating_sub(1)
        } else {
            main_height
        }
    }

    pub fn recent_announcements(&self) -> Vec<String> {
        self.announcement_log.borrow().clone()
    }

    pub fn focused_pane_accessible_label(&self) -> String {
        match self.focused.as_str() {
            "sidebarNav" | "0" => "Navigation (Icon Bar)".to_string(),
            "sidebar" | "1" => format!("Sidebar ({})", self.sidebar_host.get_active_view_id()),
            other => {
                if let Ok(id) = other.parse::<u32>() {
                    format!("Editor/Terminal Pane {}", id)
                } else {
                    format!("Pane {}", other)
                }
            }
        }
    }
}
