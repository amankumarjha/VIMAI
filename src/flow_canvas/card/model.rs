use ratatui::style::Color;
use serde::{Deserialize, Serialize};
use unicode_width::UnicodeWidthStr;

use crate::ui::icons::BADGE_DISABLED;

use super::super::edge::FlowEdge;
use super::kinds::{CardKind, CardPayloadKind, CardStatus, ExecutionKind};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowCard {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub icon: String,
    pub card_kind: CardKind,
    pub execution_kind: ExecutionKind,
    pub status: CardStatus,
    pub is_disabled: bool,
    pub policy: String,
    pub summary: String,
    pub payload_kind: CardPayloadKind,
    pub prompt: String,
    #[serde(default)]
    pub files: Vec<String>,
    pub schedule: Option<String>,
    pub schedule_enabled: bool,
    pub response: String,
    pub base_x: u16,
    pub base_y: u16,
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
    #[serde(default)]
    pub inner_cards: Vec<FlowCard>,
    #[serde(default)]
    pub inner_edges: Vec<FlowEdge>,
    #[serde(default)]
    pub is_collapsed: bool,
}

impl FlowCard {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        icon: impl Into<String>,
        execution_kind: ExecutionKind,
        policy: impl Into<String>,
        summary: impl Into<String>,
        x: u16,
        y: u16,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: subtitle.into(),
            icon: icon.into(),
            card_kind: CardKind::Task,
            execution_kind,
            status: CardStatus::Pending,
            is_disabled: false,
            policy: policy.into(),
            summary: summary.into(),
            payload_kind: CardPayloadKind::Prompt,
            prompt: String::new(),
            files: Vec::new(),
            schedule: None,
            schedule_enabled: false,
            response: String::new(),
            base_x: x,
            base_y: y,
            x,
            y,
            width: 30,
            height: 6,
            inner_cards: Vec::new(),
            inner_edges: Vec::new(),
            is_collapsed: false,
        }
    }

    pub fn with_card_kind(mut self, card_kind: CardKind) -> Self {
        self.card_kind = card_kind;
        self.icon = card_kind.default_icon().to_string();
        self
    }

    pub fn is_condition(&self) -> bool {
        self.card_kind == CardKind::Condition
    }

    pub fn is_if(&self) -> bool {
        self.card_kind == CardKind::Condition
    }

    pub fn is_loop(&self) -> bool {
        self.card_kind == CardKind::Loop
    }

    pub fn is_task(&self) -> bool {
        self.card_kind == CardKind::Task
    }

    pub fn set_card_kind(&mut self, kind: CardKind) -> CardKind {
        self.card_kind = kind;
        self.icon = kind.default_icon().to_string();
        if kind == CardKind::Loop {
            self.is_collapsed = false;
        }
        if let Some(num) = auto_title_number(&self.title, false) {
            self.title = default_title_for_kind(kind, num);
        }
        self.subtitle = self.card_kind.badge().to_string();
        self.card_kind
    }

    pub fn normalize_legacy_title(&mut self) {
        if let Some(num) = auto_title_number(&self.title, true) {
            self.title = default_title_for_kind(self.card_kind, num);
        }
    }

    pub fn toggle_card_kind(&mut self) -> CardKind {
        self.set_card_kind(self.card_kind.toggle())
    }

    pub fn toggle_payload_kind(&mut self) -> CardPayloadKind {
        self.payload_kind = self.payload_kind.toggle();
        self.payload_kind
    }

    pub fn with_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = prompt.into();
        self
    }

    pub fn with_payload_kind(mut self, payload_kind: CardPayloadKind) -> Self {
        self.payload_kind = payload_kind;
        self
    }

    pub fn with_schedule(mut self, schedule: impl Into<String>) -> Self {
        self.schedule = Some(schedule.into());
        self.schedule_enabled = true;
        self
    }

    pub fn border_color(&self) -> Color {
        if self.is_disabled || matches!(self.status, CardStatus::Disabled) {
            Color::Green
        } else {
            self.status.border_color()
        }
    }

    pub fn badge(&self) -> (&'static str, Color) {
        if self.is_disabled || matches!(self.status, CardStatus::Disabled) {
            (BADGE_DISABLED, Color::Green)
        } else {
            self.status.badge()
        }
    }

    pub fn is_loop_container(&self) -> bool {
        self.card_kind == CardKind::Loop && !self.inner_cards.is_empty()
    }

    pub fn is_expanded_loop(&self) -> bool {
        self.is_loop_container() && !self.is_collapsed
    }

    /// Returns `(x, y, width, label)` of a Loop card's expand/collapse button in world coordinates.
    pub fn loop_toggle_button_rect(&self) -> Option<(u16, u16, u16, &'static str)> {
        if self.card_kind != CardKind::Loop || self.width < 10 || self.height < 4 {
            return None;
        }
        let label = if self.width >= 22 {
            if self.is_collapsed { "[▸ Alt+z]" } else { "[▾ Alt+z]" }
        } else if self.is_collapsed {
            "[▸]"
        } else {
            "[▾]"
        };
        let btn_w = label.width() as u16;
        let btn_x = self.x + self.width.saturating_sub(2 + btn_w);
        let btn_y = self.y + 1;
        Some((btn_x, btn_y, btn_w, label))
    }

    pub fn input_port_pos(&self) -> (u16, u16) {
        let port_y = if self.is_expanded_loop() {
            self.y + self.height / 2
        } else {
            self.y + self.height.saturating_sub(2)
        };
        (self.x, port_y)
    }

    pub fn output_port_pos(&self) -> (u16, u16) {
        let port_y = if self.is_expanded_loop() {
            self.y + self.height / 2
        } else {
            self.y + self.height.saturating_sub(2)
        };
        (self.x + self.width.saturating_sub(1), port_y)
    }

    pub fn contains_point(&self, col: u16, row: u16) -> bool {
        col >= self.x && col < self.x + self.width && row >= self.y && row < self.y + self.height
    }

    pub fn is_over_header(&self, col: u16, row: u16) -> bool {
        col >= self.x && col < self.x + self.width && (row == self.y || row == self.y + 1)
    }

    pub fn is_over_input_port(&self, col: u16, row: u16) -> bool {
        let (px, py) = self.input_port_pos();
        col.abs_diff(px) <= 1 && row.abs_diff(py) <= 1
    }

    pub fn is_over_output_port(&self, col: u16, row: u16) -> bool {
        let (px, py) = self.output_port_pos();
        col.abs_diff(px) <= 1 && row.abs_diff(py) <= 1
    }
}

fn auto_title_number(title: &str, include_legacy_node: bool) -> Option<usize> {
    let prefixes: &[&str] = if include_legacy_node {
        &["Task ", "Card ", "Node ", "If ", "Loop "]
    } else {
        &["Task ", "Card ", "If ", "Loop "]
    };
    prefixes
        .iter()
        .find_map(|prefix| title.strip_prefix(prefix).and_then(|rest| rest.parse::<usize>().ok()))
}

fn default_title_for_kind(kind: CardKind, num: usize) -> String {
    match kind {
        CardKind::Task => format!("Task {}", num),
        CardKind::Condition => format!("If {}", num),
        CardKind::Loop => format!("Loop {}", num),
    }
}
