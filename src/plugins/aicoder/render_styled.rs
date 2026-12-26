use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

use crate::ui::{push_wrapped_prompt_input_lines, UiTheme};

use super::add_feature::markdown::format_markdown_styled;
use super::text_edit::clean_chat_response;
use super::{wrap_text_line, AiCoderPlugin, AiCoderSection, ChatTurnItem};

impl AiCoderPlugin {
    pub(super) fn render_styled(&self, width: u16) -> Vec<Line<'static>> {
        let max_w = if width > 2 { width as usize } else { 40 };
        self.last_render_width
            .store(max_w as u16, std::sync::atomic::Ordering::Relaxed);
        let theme = UiTheme::standard();
        let sep = "─".repeat(max_w.min(50));
        let sep_line = Line::from(Span::styled(sep, Style::default().fg(theme.fg_border)));

        let mut lines = Vec::new();
        self.push_styled_header_and_nav(&mut lines, &theme, &sep_line, max_w);
        lines.push(sep_line.clone());

        if self.active_section == AiCoderSection::Ask {
            lines.push(Line::from(Span::styled(
                "Ask",
                Style::default()
                    .fg(theme.fg_accent)
                    .add_modifier(Modifier::BOLD),
            )));
            if let Some(ref file) = self.active_file {
                lines.push(Line::from(Span::styled(
                    format!(
                        "Target: {}",
                        file.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    Style::default().fg(theme.fg_muted),
                )));
            }

            let ask_turns: Vec<&ChatTurnItem> = self
                .chat_history
                .iter()
                .filter(|t| t.section == AiCoderSection::Ask)
                .collect();
            for turn in &ask_turns {
                lines.push(sep_line.clone());
                for u_line in wrap_text_line(&format!("> {}", turn.user_query), max_w) {
                    lines.push(Line::from(Span::styled(
                        u_line,
                        Style::default()
                            .fg(theme.fg_accent)
                            .add_modifier(Modifier::BOLD),
                    )));
                }
                lines.push(Line::from(Span::raw("")));
                for r_line in clean_chat_response(&turn.assistant_response).lines() {
                    let (formatted, style) = format_markdown_styled(r_line);
                    for wrapped in wrap_text_line(&formatted, max_w) {
                        lines.push(Line::from(Span::styled(wrapped, style)));
                    }
                }
            }

            lines.push(sep_line);
            push_wrapped_prompt_input_lines(
                &mut lines,
                &self.ask_input,
                self.is_editing_ask,
                self.ask_cursor,
                max_w,
                "Ask a question...",
                theme.fg_muted,
            );
        } else if self.active_section == AiCoderSection::AddFlow {
            if self.selected == 0 && self.has_flow_graph() && !self.is_editing_custom_flow {
                lines.push(Line::from(Span::styled(
                    "Code Graph active",
                    Style::default()
                        .fg(theme.fg_accent)
                        .add_modifier(Modifier::BOLD),
                )));
                for hint in wrap_text_line("Select a file node or press Enter to open it.", max_w) {
                    lines.push(Line::from(Span::styled(
                        hint,
                        Style::default().fg(theme.fg_muted),
                    )));
                }
            } else {
                lines.extend(self.custom_flow_workflow.render_styled_card_details(
                    max_w,
                    self.is_editing_custom_flow,
                    self.custom_flow_cursor,
                ));
            }
        } else {
            let prompt_desc = match self.active_section {
                AiCoderSection::Summarize => "Default Copilot /summarize prompt",
                AiCoderSection::Explain => "Default Copilot /explain prompt",
                AiCoderSection::UnitTests => "Default Copilot /tests prompt",
                AiCoderSection::Ask => "Ask Copilot (Q&A)",
                AiCoderSection::AddFlow => "Flow (Live Canvas in Editor)",
            };
            let session_info = if self.chat_history.len() > 1 {
                format!(" [Session Turn: {}]", self.chat_history.len())
            } else {
                String::new()
            };
            for m_line in wrap_text_line(&format!("Active Mode: {}{}", prompt_desc, session_info), max_w) {
                lines.push(Line::from(Span::styled(
                    m_line,
                    Style::default().fg(Color::Yellow),
                )));
            }

            let section_response = self
                .chat_history
                .iter()
                .rev()
                .find(|t| t.section == self.active_section)
                .map(|t| t.assistant_response.as_str())
                .or_else(|| {
                    (self.active_section == AiCoderSection::Summarize && !self.response.is_empty())
                        .then_some(self.response.as_str())
                });

            if let Some(resp) = section_response {
                lines.push(sep_line);
                lines.push(Line::from(Span::styled(
                    "Response:".to_string(),
                    Style::default()
                        .fg(theme.fg_success)
                        .add_modifier(Modifier::BOLD),
                )));
                for r_line in resp.lines() {
                    let (formatted, style) = format_markdown_styled(r_line);
                    for wrapped in wrap_text_line(&formatted, max_w) {
                        lines.push(Line::from(Span::styled(wrapped, style)));
                    }
                }
            }
        }

        lines
    }
}
