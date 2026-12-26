use std::path::Path;

use crate::plugins::SidebarCommand;

use super::openai::ChatMessage;
use super::{AiCoderNavTarget, AiCoderPlugin, AiCoderSection, ChatTurnItem};

impl AiCoderPlugin {
    fn run_standard_section(
        &mut self,
        section: AiCoderSection,
        query_prefix: &str,
        status_label: &str,
        status_banner: &str,
        target_file: Option<&Path>,
        history: &[ChatMessage],
    ) -> Vec<SidebarCommand> {
        let query = match target_file {
            Some(f) => format!(
                "{} {}",
                query_prefix,
                f.file_name().unwrap_or_default().to_string_lossy()
            ),
            None => format!("{} workspace", query_prefix),
        };
        let resp = self
            .client
            .complete_with_history(section, None, target_file, history);
        self.chat_history.push(ChatTurnItem {
            section,
            user_query: query,
            assistant_response: resp.clone(),
        });
        self.set_response(resp);
        self.status = status_label.to_string();
        vec![
            SidebarCommand::CloseFlowCanvas,
            SidebarCommand::SetStatus(status_banner.to_string()),
        ]
    }

    pub fn run_active_section(&mut self) -> Vec<SidebarCommand> {
        let target_file = self.active_file.clone();
        let history = self.get_session_history();

        let pre_prompt_ctx = if self.async_io {
            let prompt_text = match self.active_section {
                AiCoderSection::Ask => Some(self.ask_input.trim_end().to_string()),
                _ => Some(self.active_section.title().to_string()),
            };
            let pre = crate::hooks::run_hook_event_with_mode(
                &self.cwd,
                crate::hooks::HookEvent::UserPromptSubmit,
                &crate::hooks::HookContext {
                    prompt: prompt_text,
                    ..Default::default()
                },
                self.effective_hook_mode(),
            );
            if pre.blocked {
                let reason = pre
                    .reason
                    .unwrap_or_else(|| "blocked by UserPromptSubmit hook".to_string());
                self.status = format!("Blocked: {}", reason);
                return vec![SidebarCommand::SetStatus(format!(
                    "Prompt blocked by hook: {}",
                    reason
                ))];
            }
            pre.additional_context
        } else {
            None
        };

        let cmds = match self.active_section {
            AiCoderSection::Summarize => self.run_standard_section(
                AiCoderSection::Summarize,
                "Summarize code in",
                "Summary Generated",
                "AI Coder: Code summary generated",
                target_file.as_deref(),
                &history,
            ),
            AiCoderSection::Explain => self.run_standard_section(
                AiCoderSection::Explain,
                "Explain code step-by-step in",
                "Code Explained",
                "AI Coder: Code explanation generated",
                target_file.as_deref(),
                &history,
            ),
            AiCoderSection::UnitTests => self.run_standard_section(
                AiCoderSection::UnitTests,
                "Generate missing unit tests for",
                "Unit Tests Generated",
                "AI Coder: Missing unit tests generated",
                target_file.as_deref(),
                &history,
            ),
            AiCoderSection::Ask => {
                let trimmed = self.ask_input.trim_end();
                if trimmed.is_empty() {
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Question cannot be empty. Please enter a question.".to_string(),
                    )];
                }
                let question = match pre_prompt_ctx {
                    Some(ref ctx) => format!("{}\n\n[Hook context]\n{}", trimmed, ctx),
                    None => trimmed.to_string(),
                };
                self.ask_input.clear();
                self.ask_cursor = 0;
                let resp = self.client.complete_with_history(
                    AiCoderSection::Ask,
                    Some(&question),
                    target_file.as_deref(),
                    &history,
                );
                self.chat_history.push(ChatTurnItem {
                    section: AiCoderSection::Ask,
                    user_query: question,
                    assistant_response: resp.clone(),
                });
                self.set_response(resp);
                self.status = "Answer Generated".to_string();
                self.scroll_to_bottom();
                vec![
                    SidebarCommand::CloseFlowCanvas,
                    SidebarCommand::SetStatus("AI Coder: Copilot answered question".to_string()),
                ]
            }
            AiCoderSection::AddFlow => self.trigger_custom_flow_execution(target_file.as_deref()),
        };
        if self.active_section != AiCoderSection::AddFlow
            || (!self.async_io && !self.custom_flow_workflow.canvas.cards.is_empty())
        {
            self.trigger_post_prompt_hooks(self.active_section.title());
        }
        cmds
    }

    pub fn has_add_flow_item(&self) -> bool {
        self.custom_flow_workflow.is_expanded && !self.custom_flow_workflow.saved_flows.is_empty()
    }

    pub fn num_saved_flows(&self) -> usize {
        if self.has_add_flow_item() {
            self.custom_flow_workflow.saved_flows.len()
        } else {
            0
        }
    }

    pub fn max_menu_index(&self) -> usize {
        let add_flow_offset = if self.has_add_flow_item() { 1 } else { 0 };
        add_flow_offset + self.num_saved_flows() + 4
    }

    pub fn nav_target_at(&self, idx: usize) -> AiCoderNavTarget {
        let has_add = self.has_add_flow_item();
        let num_flows = self.num_saved_flows();
        if idx == 0 {
            AiCoderNavTarget::FlowHeader
        } else if has_add && idx == 1 {
            AiCoderNavTarget::NewFlow
        } else {
            let flow_base = if has_add { 2 } else { 1 };
            if idx >= flow_base && idx < flow_base + num_flows {
                AiCoderNavTarget::FlowItem(idx - flow_base)
            } else {
                match idx.saturating_sub(flow_base + num_flows) {
                    0 => AiCoderNavTarget::Section(AiCoderSection::Summarize),
                    1 => AiCoderNavTarget::Section(AiCoderSection::Explain),
                    2 => AiCoderNavTarget::Section(AiCoderSection::UnitTests),
                    _ => AiCoderNavTarget::Section(AiCoderSection::Ask),
                }
            }
        }
    }

    pub fn index_for_section(&self, section: AiCoderSection) -> usize {
        let has_add = self.has_add_flow_item();
        let flow_base = if has_add { 2 } else { 1 };
        let num_flows = self.num_saved_flows();
        match section {
            AiCoderSection::AddFlow => 0,
            AiCoderSection::Summarize => flow_base + num_flows,
            AiCoderSection::Explain => flow_base + num_flows + 1,
            AiCoderSection::UnitTests => flow_base + num_flows + 2,
            AiCoderSection::Ask => flow_base + num_flows + 3,
        }
    }

    pub fn update_navigation_selection(&mut self, new_selected: usize) -> Vec<SidebarCommand> {
        self.custom_flow_workflow.refresh_saved_flows();
        let max_selectable = self.max_menu_index();
        let clamped = new_selected.min(max_selectable);
        self.selected = clamped;

        match self.nav_target_at(clamped) {
            AiCoderNavTarget::FlowHeader => {
                self.active_section = AiCoderSection::AddFlow;
                self.is_editing_ask = false;
                self.is_editing_custom_flow = false;
                if self.has_flow_graph() {
                    vec![SidebarCommand::OpenFlowGraph]
                } else {
                    self.custom_flow_workflow.canvas.rearrange_cards();
                    vec![SidebarCommand::OpenCustomFlowCanvas]
                }
            }
            AiCoderNavTarget::NewFlow => {
                self.active_section = AiCoderSection::AddFlow;
                self.is_editing_ask = false;
                self.is_editing_custom_flow = false;
                vec![
                    SidebarCommand::OpenCustomFlowCanvas,
                    SidebarCommand::SetStatus(
                        "AI Coder: [+ Flow] (Press <Enter> to create a new flow)".to_string(),
                    ),
                ]
            }
            AiCoderNavTarget::FlowItem(flow_idx) => {
                self.active_section = AiCoderSection::AddFlow;
                self.is_editing_ask = false;
                self.is_editing_custom_flow = false;
                if let Some(target_flow) = self.custom_flow_workflow.saved_flows.get(flow_idx) {
                    let fname = target_flow.filename.clone();
                    if self.custom_flow_workflow.current_flow_filename.as_deref() != Some(&fname) {
                        self.custom_flow_workflow.switch_to_flow(&fname);
                    } else {
                        self.custom_flow_workflow.canvas.rearrange_cards();
                    }
                    return vec![
                        SidebarCommand::OpenCustomFlowCanvas,
                        SidebarCommand::SetStatus(format!("Loaded flow [{}] (Switched to flow)", fname)),
                    ];
                }
                vec![SidebarCommand::OpenCustomFlowCanvas]
            }
            AiCoderNavTarget::Section(section) => {
                self.active_section = section;
                self.is_editing_ask = false;
                self.is_editing_custom_flow = false;
                vec![SidebarCommand::CloseFlowCanvas]
            }
        }
    }
}
