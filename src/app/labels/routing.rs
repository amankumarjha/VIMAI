use std::collections::HashMap;
use ratatui::layout::{Constraint, Direction, Layout, Rect};

use super::super::types::{ICONS_PANE_ID, NAV_PANE_ID, PRIMARY_PANE_ID, SECONDARY_PANE_ID, VimaiApp};

/// Responsive terminal width breakpoints for mobile, 16:9 desktop, and 32:9 ultrawide displays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewportClass {
    /// Narrow / phone / Termux / tight split (`width < 72` cols).
    Mobile,
    /// Standard 16:9 / 16:10 laptop & desktop terminals (`72 <= width < 220` cols).
    Standard,
    /// Ultrawide 32:9 monitors (`width >= 220` cols).
    Ultrawide,
}

impl ViewportClass {
    pub const MOBILE_MAX_WIDTH: u16 = 71;
    pub const ULTRAWIDE_MIN_WIDTH: u16 = 220;

    pub fn from_width(width: u16) -> Self {
        if width <= Self::MOBILE_MAX_WIDTH {
            Self::Mobile
        } else if width >= Self::ULTRAWIDE_MIN_WIDTH {
            Self::Ultrawide
        } else {
            Self::Standard
        }
    }
}

impl VimaiApp {
    pub fn builtin_plugin_ids() -> Vec<&'static str> {
        vec![
            "explorer",
            "search",
            "file_search",
            "git",
            "aicoder",
            "layout",
            "command_palette",
        ]
    }

    pub fn resolve_startup_commands(
        pane2_right_top: &str,
        pane3_right_bottom: &str,
        persisted_panes: &HashMap<u32, String>,
    ) -> (String, String) {
        let primary = persisted_panes
            .get(&PRIMARY_PANE_ID)
            .or_else(|| persisted_panes.get(&2))
            .or_else(|| persisted_panes.get(&3))
            .cloned()
            .unwrap_or_else(|| {
                if !pane2_right_top.is_empty() {
                    pane2_right_top.to_string()
                } else {
                    "vim".to_string()
                }
            });

        let secondary = persisted_panes
            .get(&SECONDARY_PANE_ID)
            .or_else(|| persisted_panes.get(&3))
            .or_else(|| persisted_panes.get(&4))
            .cloned()
            .unwrap_or_else(|| pane3_right_bottom.to_string());

        (primary, secondary)
    }

    pub fn resolve_initial_sidebar_view(
        pane1_left: &str,
        sidebar_default: &str,
        persisted_view: Option<&str>,
    ) -> String {
        if let Some(view) = persisted_view {
            if !view.is_empty() {
                return view.to_string();
            }
        }
        if !pane1_left.is_empty() && Self::builtin_plugin_ids().contains(&pane1_left) {
            pane1_left.to_string()
        } else if !sidebar_default.is_empty() {
            sidebar_default.to_string()
        } else {
            "aicoder".to_string()
        }
    }

    pub fn resolve_open_target_pane_id(open_panes: &[u32], active_pane_id: u32) -> u32 {
        if open_panes.contains(&PRIMARY_PANE_ID) {
            PRIMARY_PANE_ID
        } else {
            active_pane_id
        }
    }

    pub fn build_focus_targets(open_panes: &[u32]) -> Vec<String> {
        let mut targets = vec!["sidebarNav".to_string(), "sidebar".to_string()];
        for pane_id in open_panes {
            targets.push(pane_id.to_string());
        }
        targets
    }

    pub fn resolve_relative_focus_target(
        targets: &[String],
        current: &str,
        delta: isize,
    ) -> String {
        if targets.is_empty() {
            return current.to_string();
        }
        let normalized = match current {
            "0" => "sidebarNav",
            "1" => "sidebar",
            other => other,
        };
        let current_idx = targets
            .iter()
            .position(|t| t == current || t == normalized)
            .unwrap_or(0);
        let len = targets.len() as isize;
        let next_idx = (((current_idx as isize + delta) % len) + len) % len;
        targets[next_idx as usize].clone()
    }

    pub fn pane_id_by_name(name: &str) -> Option<u32> {
        match name.to_lowercase().as_str() {
            "navigation" | "icons" | "sidebarnav" => Some(ICONS_PANE_ID),
            "nav" | "nav-explorer" | "nav-aicoder" | "aicoder" | "explorer" | "sidebar" => {
                Some(NAV_PANE_ID)
            }
            "editor" => Some(PRIMARY_PANE_ID),
            "terminal" => Some(SECONDARY_PANE_ID),
            other => {
                if let Some(stripped) = other.strip_prefix("pane") {
                    stripped.trim().parse::<u32>().ok()
                } else {
                    other.parse::<u32>().ok()
                }
            }
        }
    }

    pub fn pane_name_by_id(pane_id: u32) -> &'static str {
        match pane_id {
            ICONS_PANE_ID => "icons",
            NAV_PANE_ID => "nav-explorer",
            PRIMARY_PANE_ID => "editor",
            SECONDARY_PANE_ID => "terminal",
            _ => "pane",
        }
    }

    pub fn layout_height(height: u16) -> u16 {
        height.saturating_sub(1)
    }

    pub fn compute_body_layout(body_area: Rect) -> (Rect, Rect, Rect) {
        Self::compute_body_layout_with_width(body_area, 20)
    }

    pub fn viewport_class(width: u16) -> ViewportClass {
        ViewportClass::from_width(width)
    }

    pub fn compute_body_layout_with_width(
        body_area: Rect,
        sidebar_width_percent: u16,
    ) -> (Rect, Rect, Rect) {
        let sidebar_pct = sidebar_width_percent.clamp(10, 50);

        if ViewportClass::from_width(body_area.width) == ViewportClass::Mobile {
            let icons_height = 3.min(body_area.height);
            let remaining_h = body_area.height.saturating_sub(icons_height);
            let nav_height = if remaining_h <= 4 {
                remaining_h / 2
            } else {
                let target = ((remaining_h as u32 * 35) / 100) as u16;
                target.clamp(4, 12).min(remaining_h.saturating_sub(3))
            };
            let vertical_chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(icons_height),
                    Constraint::Length(nav_height),
                    Constraint::Min(0),
                ])
                .split(body_area);
            return (vertical_chunks[0], vertical_chunks[1], vertical_chunks[2]);
        }

        let horizontal_chunks = if ViewportClass::from_width(body_area.width) == ViewportClass::Ultrawide {
            let raw_w = ((body_area.width as u32 * sidebar_pct as u32) / 100) as u16;
            let max_w = if sidebar_pct <= 22 {
                44
            } else {
                (body_area.width / 2).min(72)
            };
            let sidebar_w = raw_w.clamp(18, max_w.max(18)).min(body_area.width);
            Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Length(sidebar_w), Constraint::Min(0)])
                .split(body_area)
        } else {
            let panes_pct = 100u16.saturating_sub(sidebar_pct);
            Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Percentage(sidebar_pct),
                    Constraint::Percentage(panes_pct),
                ])
                .split(body_area)
        };

        let sidebar_area = horizontal_chunks[0];
        let panes_area = horizontal_chunks[1];

        let icons_height = 3.min(sidebar_area.height);
        let sidebar_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(icons_height), Constraint::Min(0)])
            .split(sidebar_area);

        (sidebar_chunks[0], sidebar_chunks[1], panes_area)
    }
}
