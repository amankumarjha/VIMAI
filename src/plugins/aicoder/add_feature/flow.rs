use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use std::time::{SystemTime, UNIX_EPOCH};

use super::AddFeatureStage;

/// Visual representation of a Pipeline Flow Card Island.
#[derive(Debug, Clone)]
pub struct ProcessIsland {
    pub stage: AddFeatureStage,
    pub index: usize,
    pub id_tag: &'static str,
    pub title: &'static str,
    pub session_label: &'static str,
    pub policy: &'static str,
    pub output_summary: &'static str,
    pub in_queue: &'static str,
    pub out_queue: &'static str,
}

impl ProcessIsland {
    pub fn all() -> [ProcessIsland; 4] {
        [
            ProcessIsland {
                stage: AddFeatureStage::Implementation,
                index: 0,
                id_tag: "Stage-01 [Impl]",
                title: "▣ S1.1: Feature Implementation (<300L)",
                session_label: "Session 1 (Turn 1) • New Context",
                policy: "Partition logic exceeding 300L into cohesive submodules",
                output_summary: "4 Modular Files (<300L each) • Safe abstractions",
                in_queue: "User Feature Specification",
                out_queue: "Core, Service, Client, Config ASTs",
            },
            ProcessIsland {
                stage: AddFeatureStage::UnitTestsInSession,
                index: 1,
                id_tag: "Stage-02 [Tests]",
                title: "◇ S1.2: Unit Tests (Same Session)",
                session_label: "Session 1 (Turn 2) • In-Session Context",
                policy: "Add unit tests in the same active session",
                output_summary: "3 Test Suites • State transitions & edge cases",
                in_queue: "Generated Modular Source Files",
                out_queue: "Verified Unit Test Modules",
            },
            ProcessIsland {
                stage: AddFeatureStage::CompletenessVerification,
                index: 2,
                id_tag: "Stage-03 [Verify]",
                title: "⌕ S2.1: Completeness & Standards Audit",
                session_label: "Session 2 (Turn 1) • New Session Handshake",
                policy: "Audit requirement fulfillment & repository conventions",
                output_summary: "5/5 PASS • Safe Rust, Result/Option, Zero unwrap",
                in_queue: "Feature Prompt & Code Artifacts",
                out_queue: "Verified Quality & Standards Report",
            },
            ProcessIsland {
                stage: AddFeatureStage::TestCoverageAudit,
                index: 3,
                id_tag: "Stage-04 [MockAudit]",
                title: "◆ S3.1: Branch Coverage & Resource Mocking",
                session_label: "Session 3 (Turn 1) • New Session Handshake",
                policy: "Ample tests for every method/branch + Mock heavy APIs",
                output_summary: "100% Branch Coverage • RAM/CPU/VRAM/Network Mocked",
                in_queue: "Unit Tests & Execution Paths",
                out_queue: "Exhaustive Mock & Coverage Verification",
            },
        ]
    }
}

/// Computes the current animation tick based on system wall-clock time.
pub fn animation_tick() -> usize {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(dur) => (dur.as_millis() / 200) as usize,
        Err(_) => 0,
    }
}

/// Generates a flowing dotted line with an animated traveling packet pulse.
pub fn flowing_dotted_connector(max_w: usize, tick: usize, is_cross_session: bool) -> Vec<String> {
    let w = max_w.clamp(30, 70);
    let dot_space = w.saturating_sub(26).max(8);
    let pulse_idx = tick % dot_space;

    let mut dots = String::new();
    for i in 0..dot_space {
        if i == pulse_idx {
            dots.push('●');
        } else if (i + 1 == pulse_idx) || (pulse_idx > 0 && i == pulse_idx - 1) {
            dots.push('•');
        } else {
            dots.push('·');
        }
    }

    let mut lines = Vec::new();
    if is_cross_session {
        lines.push("    │   ════════► [NEW SESSION HANDSHAKE] ════════►".to_string());
        lines.push(format!("    ▼   {} [Transfer: Code Context] ──►", dots));
    } else {
        lines.push("    │   (Same Session Active Bus)".to_string());
        lines.push(format!("    ▼   {} [FlowFile: In-Transit Data] ──►", dots));
    }
    lines
}

/// Styled variant of the flowing dotted connector.
pub fn styled_flowing_dotted_connector(
    max_w: usize,
    tick: usize,
    is_cross_session: bool,
) -> Vec<Line<'static>> {
    let w = max_w.clamp(30, 70);
    let dot_space = w.saturating_sub(26).max(8);
    let pulse_idx = tick % dot_space;

    let mut spans = Vec::new();
    spans.push(Span::styled("    ▼   ", Style::default().fg(Color::Yellow)));

    for i in 0..dot_space {
        if i == pulse_idx {
            spans.push(Span::styled(
                "●",
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ));
        } else if (i + 1 == pulse_idx) || (pulse_idx > 0 && i == pulse_idx - 1) {
            spans.push(Span::styled("•", Style::default().fg(Color::LightCyan)));
        } else {
            spans.push(Span::styled("·", Style::default().fg(Color::DarkGray)));
        }
    }

    let mut lines = Vec::new();
    if is_cross_session {
        lines.push(Line::from(vec![
            Span::styled("    │   ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                "════════► [NEW SESSION HANDSHAKE] ════════►",
                Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD),
            ),
        ]));
        spans.push(Span::styled(
            " [Transfer: Code Context] ──►",
            Style::default().fg(Color::LightMagenta),
        ));
        lines.push(Line::from(spans));
    } else {
        lines.push(Line::from(vec![
            Span::styled("    │   ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                "(Same Session Active Bus)",
                Style::default().fg(Color::Blue),
            ),
        ]));
        spans.push(Span::styled(
            " [FlowFile: In-Transit Data] ──►",
            Style::default().fg(Color::LightBlue),
        ));
        lines.push(Line::from(spans));
    }
    lines
}

/// Generates a visual progress bar with an animated moving wave/spinner.
pub fn flowing_progress_bar(width: usize, percent: usize, tick: usize) -> (String, String) {
    let bar_width = width.saturating_sub(24).clamp(10, 32);
    let filled = (bar_width * percent) / 100;
    let spinners = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
    let spinner = spinners[tick % spinners.len()];

    let mut bar = String::new();
    for i in 0..bar_width {
        if i < filled {
            bar.push('█');
        } else if i == filled && percent < 100 && percent > 0 {
            bar.push('▒');
        } else {
            bar.push('░');
        }
    }

    let status = if percent >= 100 {
        "100% [✓ Pipeline Complete]".to_string()
    } else if percent > 0 {
        format!("{}% [{} Flowing Active]", percent, spinner)
    } else {
        "0% [◷ In Queue]".to_string()
    };

    (bar, status)
}
