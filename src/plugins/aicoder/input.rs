use crossterm::event::{KeyCode, KeyModifiers};

use crate::config::Config;
use crate::plugins::SidebarCommand;

use super::{AiCoderNavTarget, AiCoderPlugin, AiCoderSection};

impl AiCoderPlugin {
    pub(super) fn handle_plugin_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        _config: &Config,
    ) -> Vec<SidebarCommand> {
        let wrap_w = self
            .last_render_width
            .load(std::sync::atomic::Ordering::Relaxed)
            .max(20) as usize;

        if self.is_editing_ask {
            return self.handle_editing_ask_key(code, modifiers, wrap_w);
        }
        if let Some(cmds) = self.handle_canvas_modal_key(code, modifiers) {
            return cmds;
        }
        if self.is_editing_custom_flow {
            return self.handle_editing_custom_flow_key(code, modifiers, wrap_w);
        }

        if modifiers.contains(KeyModifiers::CONTROL) {
            match code {
                KeyCode::Char('l') => {
                    self.clear_session();
                    return vec![SidebarCommand::SetStatus(
                        "AI Coder: Session history cleared (New session started)".to_string(),
                    )];
                }
                KeyCode::Char('d') | KeyCode::Char('f') => return vec![SidebarCommand::ScrollSidebar(8)],
                KeyCode::Char('u') | KeyCode::Char('b') => return vec![SidebarCommand::ScrollSidebar(-8)],
                _ => {}
            }
        }

        if modifiers.contains(KeyModifiers::SHIFT) && matches!(code, KeyCode::Char('G') | KeyCode::Char('g')) {
            return self.update_navigation_selection(self.max_menu_index());
        }

        if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT {
            if let Some(cmds) = self.handle_add_flow_shortcut(code, modifiers) {
                return cmds;
            }
            match code {
                KeyCode::Left | KeyCode::Right => return vec![SidebarCommand::Noop],
                KeyCode::Up => {
                    return if self.selected > 0 {
                        self.update_navigation_selection(self.selected - 1)
                    } else {
                        vec![SidebarCommand::FocusSidebarNav]
                    };
                }
                KeyCode::Down => {
                    if self.selected < self.max_menu_index() {
                        return self.update_navigation_selection(self.selected + 1);
                    }
                    return vec![SidebarCommand::Noop];
                }
                KeyCode::PageUp => return vec![SidebarCommand::ScrollSidebar(-8)],
                KeyCode::PageDown => return vec![SidebarCommand::ScrollSidebar(8)],
                KeyCode::Home | KeyCode::Char('g') => return self.update_navigation_selection(0),
                KeyCode::End | KeyCode::Char('G') => return self.update_navigation_selection(self.max_menu_index()),
                KeyCode::Enter => return self.handle_nav_enter(),
                KeyCode::Char('i') | KeyCode::Char('a') if self.active_section == AiCoderSection::Ask => {
                    self.active_section = AiCoderSection::Ask;
                    self.is_editing_ask = true;
                    self.ask_cursor = self.ask_input.chars().count();
                    self.scroll_to_bottom();
                    return vec![
                        SidebarCommand::CloseFlowCanvas,
                        SidebarCommand::SetStatus("AI Coder: Ask Copilot (Type question and press Enter)".to_string()),
                    ];
                }
                KeyCode::Char('1') => return self.update_navigation_selection(0),
                KeyCode::Char('2') => return self.jump_and_run_section(AiCoderSection::Summarize),
                KeyCode::Char('3') => return self.jump_and_run_section(AiCoderSection::Explain),
                KeyCode::Char('4') => return self.jump_and_run_section(AiCoderSection::UnitTests),
                KeyCode::Char('5') => {
                    let mut cmds = self.update_navigation_selection(self.index_for_section(AiCoderSection::Ask));
                    self.is_editing_ask = true;
                    self.ask_cursor = self.ask_input.chars().count();
                    cmds.push(SidebarCommand::SetStatus("AI Coder: Ask Copilot (Type question and press Enter)".to_string()));
                    return cmds;
                }
                KeyCode::Char(' ') => return self.toggle_flow_section_expanded(),
                KeyCode::Char('c') => {
                    self.clear_session();
                    return vec![SidebarCommand::SetStatus("AI Coder: Session history cleared (New session started)".to_string())];
                }
                _ => {}
            }
        }
        Vec::new()
    }

    fn handle_nav_enter(&mut self) -> Vec<SidebarCommand> {
        match self.nav_target_at(self.selected) {
            AiCoderNavTarget::FlowHeader => {
                self.active_section = AiCoderSection::AddFlow;
                self.is_editing_custom_flow = false;
                let open_cmd = if self.has_flow_graph() {
                    SidebarCommand::OpenFlowGraph
                } else {
                    SidebarCommand::OpenCustomFlowCanvas
                };
                vec![open_cmd, SidebarCommand::FocusEditor]
            }
            AiCoderNavTarget::NewFlow => {
                self.active_section = AiCoderSection::AddFlow;
                self.is_editing_ask = false;
                self.is_editing_custom_flow = false;
                let fname = self.custom_flow_workflow.new_flow();
                vec![
                    SidebarCommand::OpenCustomFlowCanvas,
                    SidebarCommand::SetStatus(format!(
                        "Created new flow [{}] (Total flows: {})",
                        fname,
                        self.custom_flow_workflow.saved_flows.len()
                    )),
                ]
            }
            AiCoderNavTarget::FlowItem(flow_idx) => {
                self.active_section = AiCoderSection::AddFlow;
                self.is_editing_custom_flow = false;
                if let Some(target_flow) = self.custom_flow_workflow.saved_flows.get(flow_idx) {
                    let fname = target_flow.filename.clone();
                    self.custom_flow_workflow.switch_to_flow(&fname);
                }
                vec![SidebarCommand::OpenCustomFlowCanvas, SidebarCommand::FocusEditor]
            }
            AiCoderNavTarget::Section(AiCoderSection::Ask) => {
                self.active_section = AiCoderSection::Ask;
                self.is_editing_ask = true;
                self.ask_cursor = self.ask_input.chars().count();
                vec![SidebarCommand::CloseFlowCanvas]
            }
            AiCoderNavTarget::Section(_) => self.run_active_section(),
        }
    }

    fn jump_and_run_section(&mut self, section: AiCoderSection) -> Vec<SidebarCommand> {
        let mut cmds = self.update_navigation_selection(self.index_for_section(section));
        cmds.extend(self.run_active_section());
        cmds
    }

    fn toggle_flow_section_expanded(&mut self) -> Vec<SidebarCommand> {
        match self.nav_target_at(self.selected) {
            AiCoderNavTarget::FlowHeader
            | AiCoderNavTarget::NewFlow
            | AiCoderNavTarget::FlowItem(_) => {
                self.custom_flow_workflow.is_expanded = !self.custom_flow_workflow.is_expanded;
                if !self.custom_flow_workflow.is_expanded {
                    self.selected = 0;
                }
                let msg = if self.custom_flow_workflow.is_expanded {
                    "Flow expanded"
                } else {
                    "Flow collapsed"
                };
                vec![SidebarCommand::SetStatus(msg.to_string())]
            }
            _ => vec![SidebarCommand::Noop],
        }
    }
}
