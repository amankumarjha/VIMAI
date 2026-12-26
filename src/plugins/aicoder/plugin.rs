use crossterm::event::{KeyCode, KeyModifiers};
use std::path::Path;

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::ui::icons::ICON_AICODER;

use super::{AiCoderNavTarget, AiCoderPlugin, AiCoderSection};

impl SidebarPlugin for AiCoderPlugin {
    fn id(&self) -> &'static str {
        "aicoder"
    }

    fn label(&self) -> &'static str {
        "aicoder"
    }

    fn icon(&self) -> &'static str {
        ICON_AICODER
    }

    fn command_label(&self) -> String {
        "AI Coder".to_string()
    }

    fn render_lines(&self, width: u16) -> Vec<String> {
        self.render_plain(width)
    }

    fn render_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        self.render_styled(width)
    }

    fn selected_index(&self) -> Option<usize> {
        if self.is_editing_ask {
            return Some(self.selected_prompt_row(&self.ask_input, self.ask_cursor));
        }
        if self.is_editing_custom_flow {
            return Some(self.selected_prompt_row(
                &self.custom_flow_workflow.prompt_input,
                self.custom_flow_cursor,
            ));
        }
        Some(self.selected.min(self.max_menu_index()))
    }

    fn set_selected_index(&mut self, index: usize) {
        let clamped = index.min(self.max_menu_index());
        self.selected = clamped;
        match self.nav_target_at(clamped) {
            AiCoderNavTarget::FlowHeader
            | AiCoderNavTarget::NewFlow
            | AiCoderNavTarget::FlowItem(_) => self.active_section = AiCoderSection::AddFlow,
            AiCoderNavTarget::Section(s) => self.active_section = s,
        }
        self.is_editing_ask = false;
        self.is_editing_custom_flow = false;
    }

    fn scroll_by(&mut self, delta: i32) {
        let max_selectable = self.max_menu_index();
        self.selected = if delta < 0 {
            self.selected.saturating_sub((-delta) as usize)
        } else {
            (self.selected + delta as usize).min(max_selectable)
        };
    }

    fn execute_by_index(&mut self, index: usize, _config: &Config) -> Vec<SidebarCommand> {
        let target_idx = index.min(self.max_menu_index());
        let is_already_add_flow = self.active_section == AiCoderSection::AddFlow;
        let mut cmds = self.update_navigation_selection(target_idx);
        match self.nav_target_at(target_idx) {
            AiCoderNavTarget::FlowHeader => {
                if is_already_add_flow {
                    let fname = self.custom_flow_workflow.new_flow();
                    cmds.push(SidebarCommand::SetStatus(format!(
                        "Created new flow [{}] (Total flows: {})",
                        fname,
                        self.custom_flow_workflow.saved_flows.len()
                    )));
                } else {
                    cmds.push(SidebarCommand::FocusEditor);
                }
            }
            AiCoderNavTarget::NewFlow => {
                let fname = self.custom_flow_workflow.new_flow();
                cmds.push(SidebarCommand::SetStatus(format!(
                    "Created new flow [{}] (Total flows: {})",
                    fname,
                    self.custom_flow_workflow.saved_flows.len()
                )));
            }
            AiCoderNavTarget::FlowItem(_) => cmds.push(SidebarCommand::FocusEditor),
            AiCoderNavTarget::Section(AiCoderSection::Ask) => {
                self.is_editing_ask = true;
                self.ask_cursor = self.ask_input.chars().count();
            }
            AiCoderNavTarget::Section(_) => cmds.extend(self.run_active_section()),
        }
        cmds
    }

    fn custom_flow_canvas(&self) -> Option<&crate::flow_canvas::AgentFlowCanvas> {
        Some(&self.custom_flow_workflow.canvas)
    }

    fn custom_flow_canvas_mut(&mut self) -> Option<&mut crate::flow_canvas::AgentFlowCanvas> {
        Some(&mut self.custom_flow_workflow.canvas)
    }

    fn autosave_custom_flow(&mut self) {
        self.custom_flow_workflow.autosave();
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        self.handle_plugin_key(code, modifiers, config)
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        self.handle_click_at(row, 0, config)
    }

    fn handle_click_at(
        &mut self,
        row: usize,
        col: usize,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        self.handle_plugin_click_at(row, col, config)
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        self.custom_flow_workflow.refresh_saved_flows();
        let has_flow_graph = self.has_flow_graph();
        if !self.custom_flow_workflow.saved_flows.is_empty() {
            self.active_section = AiCoderSection::AddFlow;
            self.custom_flow_workflow.is_expanded = true;
            let cur_idx = self
                .custom_flow_workflow
                .current_flow_filename
                .as_deref()
                .and_then(|cur| {
                    self.custom_flow_workflow
                        .saved_flows
                        .iter()
                        .position(|f| f.filename == cur)
                });
            let target_idx = cur_idx.unwrap_or(0);
            if cur_idx.is_none() || self.custom_flow_workflow.canvas.cards.is_empty() {
                let fname = self.custom_flow_workflow.saved_flows[target_idx].filename.clone();
                self.custom_flow_workflow.switch_to_flow(&fname);
            }
            self.selected = if has_flow_graph { 0 } else { 2 + target_idx };
        }
        let mut cmds = vec![SidebarCommand::ClearStatus];
        if self.active_section == AiCoderSection::AddFlow {
            cmds.push(if has_flow_graph {
                SidebarCommand::OpenFlowGraph
            } else {
                SidebarCommand::OpenCustomFlowCanvas
            });
        } else {
            cmds.push(SidebarCommand::CloseFlowCanvas);
        }
        cmds
    }

    fn on_deactivated(&mut self) -> Vec<SidebarCommand> {
        self.is_editing_ask = false;
        self.is_editing_custom_flow = false;
        vec![SidebarCommand::CloseFlowCanvas]
    }

    fn set_active_file(&mut self, path: Option<&Path>) {
        self.active_file = path.map(|p| p.to_path_buf());
    }

    fn set_trust_mode(&mut self, mode: crate::trust::TrustMode, hooks_trusted: bool) {
        self.trust_mode = mode;
        self.hooks_trusted = hooks_trusted;
    }

    fn enable_async_io(&mut self) {
        self.async_io = true;
    }

    fn take_pending_commands(&mut self) -> Vec<SidebarCommand> {
        std::mem::take(&mut self.pending_commands)
    }

    fn run_custom_flow_pipeline(&mut self, file_path: Option<&Path>) -> Vec<SidebarCommand> {
        self.trigger_custom_flow_execution(file_path)
    }

    fn poll_events(&mut self) -> bool {
        let mut changed = false;
        while let Ok(outcome) = self.flow_job_rx.try_recv() {
            self.in_flight_flow_run = false;
            changed = true;
            if outcome.flow_filename == self.custom_flow_workflow.current_flow_filename {
                self.custom_flow_workflow.canvas.cards = outcome.cards;
                self.custom_flow_workflow.canvas.edges = outcome.edges;
                self.custom_flow_workflow.canvas.is_running = false;
                let failed = outcome.last_result.contains("worker thread panicked");
                self.custom_flow_workflow.last_execution_result = Some(outcome.last_result.clone());
                self.custom_flow_workflow.status = if failed {
                    "Pipeline Failed".to_string()
                } else {
                    "Pipeline Executed Successfully".to_string()
                };
                self.status = if failed {
                    "Add Flow Pipeline Failed".to_string()
                } else {
                    "Add Flow Pipeline Executed ✓".to_string()
                };
                self.set_response(outcome.last_result);
                self.custom_flow_workflow.autosave();
                self.pending_commands.push(SidebarCommand::SetStatus(if failed {
                    "AI Coder: Add Flow pipeline failed (worker panicked).".to_string()
                } else {
                    "AI Coder: Add Flow pipeline executed.".to_string()
                }));
                if !failed {
                    self.trigger_post_prompt_hooks(AiCoderSection::AddFlow.title());
                }
            } else {
                self.pending_commands.push(SidebarCommand::SetStatus(
                    "Background flow finished (switched to another flow).".to_string(),
                ));
            }
        }
        while let Ok(outcome) = self.hook_rx.try_recv() {
            changed = true;
            if outcome.flowgraph_updated {
                self.pending_commands.push(SidebarCommand::ReloadFlowGraph);
            }
            if !outcome.errors.is_empty() {
                self.pending_commands.push(SidebarCommand::SetStatus(format!(
                    "Post-prompt hook error: {}",
                    outcome.errors.join("; ")
                )));
            }
        }
        changed
    }
}
