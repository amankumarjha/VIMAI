use ratatui::style::Color;
use serde::{Deserialize, Serialize};

use crate::ui::icons::{
    BADGE_COMPLETE, BADGE_DISABLED, BADGE_FAILED, BADGE_FINALIZING, BADGE_RUNNING,
    GLYPH_CONDITION, GLYPH_GEAR, GLYPH_LOOP, GLYPH_PARALLEL, GLYPH_TASK,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardStatus {
    Pending,
    Queued,
    Running { progress: u8 },
    Complete,
    Failed,
    Disabled,
}

impl CardStatus {
    pub fn badge(&self) -> (&'static str, Color) {
        match self {
            CardStatus::Pending | CardStatus::Queued => ("", Color::Blue),
            CardStatus::Running { progress } => {
                if *progress > 80 {
                    (BADGE_FINALIZING, Color::Yellow)
                } else {
                    (BADGE_RUNNING, Color::Yellow)
                }
            }
            CardStatus::Complete => (BADGE_COMPLETE, Color::Green),
            CardStatus::Failed => (BADGE_FAILED, Color::Red),
            CardStatus::Disabled => (BADGE_DISABLED, Color::Green),
        }
    }

    pub fn border_color(&self) -> Color {
        match self {
            CardStatus::Running { .. } => Color::Yellow,
            CardStatus::Complete => Color::Green,
            CardStatus::Failed => Color::Red,
            CardStatus::Pending | CardStatus::Queued => Color::Blue,
            CardStatus::Disabled => Color::Green,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutionKind {
    Sequential,
    Parallel,
}

impl ExecutionKind {
    pub fn label(&self) -> &'static str {
        match self {
            ExecutionKind::Sequential => const_sequential(),
            ExecutionKind::Parallel => const_parallel(),
        }
    }

    pub fn color(&self) -> Color {
        match self {
            ExecutionKind::Sequential => Color::Magenta,
            ExecutionKind::Parallel => Color::Cyan,
        }
    }
}

const fn const_sequential() -> &'static str {
    let _ = GLYPH_GEAR;
    "⚙ SEQUENTIAL"
}

const fn const_parallel() -> &'static str {
    let _ = GLYPH_PARALLEL;
    "✶ PARALLEL"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CardKind {
    #[default]
    Task,
    #[serde(alias = "If")]
    Condition,
    Loop,
}

impl CardKind {
    pub fn label(&self) -> &'static str {
        match self {
            CardKind::Task => "Task",
            CardKind::Condition => "If",
            CardKind::Loop => "Loop",
        }
    }

    pub fn badge(&self) -> &'static str {
        match self {
            CardKind::Task => "",
            CardKind::Condition => "[IF]",
            CardKind::Loop => "[LOOP]",
        }
    }

    pub fn status_display(&self) -> &'static str {
        match self {
            CardKind::Task => "Task",
            CardKind::Condition => "[IF] If",
            CardKind::Loop => "[LOOP] Loop",
        }
    }

    pub fn default_icon(&self) -> &'static str {
        match self {
            CardKind::Task => GLYPH_TASK,
            CardKind::Condition => GLYPH_CONDITION,
            CardKind::Loop => GLYPH_LOOP,
        }
    }

    pub fn toggle(&self) -> Self {
        match self {
            CardKind::Task => CardKind::Condition,
            CardKind::Condition => CardKind::Loop,
            CardKind::Loop => CardKind::Task,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CardPayloadKind {
    #[default]
    Prompt,
    #[serde(alias = "Python")]
    Program,
}

impl CardPayloadKind {
    pub fn label(&self) -> &'static str {
        match self {
            CardPayloadKind::Prompt => "Prompt",
            CardPayloadKind::Program => "Program",
        }
    }

    pub fn badge(&self) -> &'static str {
        match self {
            CardPayloadKind::Prompt => "[PROMPT]",
            CardPayloadKind::Program => "[PROG]",
        }
    }

    pub fn toggle(&self) -> Self {
        match self {
            CardPayloadKind::Prompt => CardPayloadKind::Program,
            CardPayloadKind::Program => CardPayloadKind::Prompt,
        }
    }
}
