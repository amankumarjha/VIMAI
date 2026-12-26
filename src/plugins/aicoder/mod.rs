pub mod add_feature;
pub mod click;
pub mod custom_flow;
pub mod input;
pub mod input_flow;
pub mod input_modes;
pub mod navigation;
pub mod openai;
pub mod prompts;
pub mod render_plain;
pub mod render_styled;
pub mod render_styled_nav;
pub mod text_edit;

use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::ui::icons::ICON_AICODER;

pub use crate::shared::prompt_cursor::{
    compute_prompt_visual_lines, find_cursor_visual_pos, prompt_move_down, prompt_move_end,
    prompt_move_home, prompt_move_up, PromptVisualLine,
};
pub use crate::shared::text_input::{prompt_backspace, prompt_delete, prompt_insert_char};
pub use crate::ui::wrap_text_line;
pub use add_feature::{
    AddFeatureSessionData, AddFeatureStage, AddFeatureTurn, AddFeatureViewMode, AddFeatureWorkflow,
    ProcessIsland,
};
pub use custom_flow::{AddFlowWorkflow, CustomFlowWorkflow};
pub use openai::{AiCoderSection, DummyOpenAiClient};
pub use prompts::PromptBook;
pub use text_edit::clean_chat_response;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatTurnItem {
    pub section: AiCoderSection,
    pub user_query: String,
    pub assistant_response: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiCoderNavTarget {
    FlowHeader,
    NewFlow,
    FlowItem(usize),
    Section(AiCoderSection),
}

pub struct AiCoderPlugin {
    pub cwd: PathBuf,
    pub active_file: Option<PathBuf>,
    pub client: DummyOpenAiClient,
    pub selected: usize,
    pub active_section: AiCoderSection,
    pub ask_input: String,
    pub ask_cursor: usize,
    pub is_editing_ask: bool,
    pub custom_flow_workflow: CustomFlowWorkflow,
    pub is_editing_custom_flow: bool,
    pub custom_flow_cursor: usize,
    pub chat_history: Vec<ChatTurnItem>,
    pub response: String,
    pub response_lines: Vec<String>,
    pub status: String,
    pub last_render_width: std::sync::atomic::AtomicU16,
    pub is_renaming_flow: bool,
    pub flow_rename_input: String,
    pub flow_rename_target: Option<String>,
    pub last_click_row: Option<usize>,
    pub last_click_time: Option<std::time::Instant>,
    pub post_prompt_hooks: Vec<String>,
    hook_tx: std::sync::mpsc::Sender<crate::hooks::HookOutcome>,
    hook_rx: std::sync::mpsc::Receiver<crate::hooks::HookOutcome>,
    async_io: bool,
    in_flight_flow_run: bool,
    flow_job_tx: std::sync::mpsc::Sender<custom_flow::FlowExecutionOutcome>,
    flow_job_rx: std::sync::mpsc::Receiver<custom_flow::FlowExecutionOutcome>,
    pending_commands: Vec<SidebarCommand>,
}

impl AiCoderPlugin {
    pub fn new(cwd: &Path, config: &Config) -> Self {
        let model = config.explorer.ai_commit.as_ref().map(|a| a.model.clone());
        let client = DummyOpenAiClient::new(model);
        let mut custom_flow_workflow = CustomFlowWorkflow::new();
        custom_flow_workflow.set_cwd(cwd);
        let selected = if custom_flow_workflow.saved_flows.is_empty() {
            0
        } else {
            2
        };
        let (flow_job_tx, flow_job_rx) = std::sync::mpsc::channel();
        let (hook_tx, hook_rx) = std::sync::mpsc::channel();

        Self {
            cwd: cwd.to_path_buf(),
            active_file: None,
            client,
            selected,
            active_section: AiCoderSection::AddFlow,
            ask_input: String::new(),
            ask_cursor: 0,
            is_editing_ask: false,
            custom_flow_workflow,
            is_editing_custom_flow: false,
            custom_flow_cursor: 0,
            chat_history: Vec::new(),
            response: String::new(),
            response_lines: Vec::new(),
            status: "Ready".to_string(),
            last_render_width: std::sync::atomic::AtomicU16::new(40),
            is_renaming_flow: false,
            flow_rename_input: String::new(),
            flow_rename_target: None,
            last_click_row: None,
            last_click_time: None,
            post_prompt_hooks: config.hooks.post_prompt.clone(),
            hook_tx,
            hook_rx,
            async_io: false,
            in_flight_flow_run: false,
            flow_job_tx,
            flow_job_rx,
            pending_commands: Vec::new(),
        }
    }

    pub(super) fn has_flow_graph(&self) -> bool {
        self.cwd
            .join(crate::flowgraph::FLOWGRAPH_DIR)
            .join(crate::flowgraph::FLOWGRAPH_JSON)
            .is_file()
    }

    pub(super) fn trigger_post_prompt_hooks(&self, prompt_label: &str) {
        if self.async_io && !self.post_prompt_hooks.is_empty() {
            crate::hooks::spawn_post_prompt_hooks(
                self.cwd.clone(),
                self.post_prompt_hooks.clone(),
                prompt_label.to_string(),
                self.hook_tx.clone(),
            );
        }
    }

    pub(super) fn trigger_custom_flow_execution(
        &mut self,
        file_path: Option<&Path>,
    ) -> Vec<SidebarCommand> {
        if self.custom_flow_workflow.canvas.cards.is_empty() {
            let msg = "Canvas is blank. Add cards with <n> first.".to_string();
            self.custom_flow_workflow.status = msg.clone();
            self.status = msg.clone();
            return vec![SidebarCommand::SetStatus(msg)];
        }
        if !self.async_io {
            self.custom_flow_workflow
                .execute_pipeline(&self.client, file_path);
            self.status = "Add Flow Pipeline Executed ✓".to_string();
            if let Some(ref res) = self.custom_flow_workflow.last_execution_result {
                self.set_response(res.clone());
            }
            return vec![
                SidebarCommand::OpenCustomFlowCanvas,
                SidebarCommand::SetStatus("AI Coder: Add Flow pipeline executed.".to_string()),
            ];
        }
        if self.in_flight_flow_run {
            return vec![SidebarCommand::SetStatus(
                "Flow execution already running...".to_string(),
            )];
        }
        self.custom_flow_workflow.canvas.start_pipeline();
        self.custom_flow_workflow.status = "Running pipeline...".to_string();
        self.status = "Running Flow...".to_string();
        let flow_filename = self.custom_flow_workflow.current_flow_filename.clone();
        let cards = self.custom_flow_workflow.canvas.cards.clone();
        let edges = self.custom_flow_workflow.canvas.edges.clone();
        let cwd = self.custom_flow_workflow.cwd.clone();
        let openai = self.client.clone();
        let target_file = file_path.map(Path::to_path_buf);
        let tx = self.flow_job_tx.clone();
        self.in_flight_flow_run = true;
        std::thread::spawn(move || {
            let outcome = custom_flow::execute_graph_snapshot(
                flow_filename,
                cards,
                edges,
                cwd,
                openai,
                target_file,
            );
            let _ = tx.send(outcome);
        });
        vec![
            SidebarCommand::OpenCustomFlowCanvas,
            SidebarCommand::SetStatus("Flow execution started...".to_string()),
        ]
    }

    fn selected_prompt_row(&self, text: &str, cursor: usize) -> usize {
        let width = self
            .last_render_width
            .load(std::sync::atomic::Ordering::Relaxed)
            .max(20) as usize;
        let prompt_lines = compute_prompt_visual_lines(text, width.saturating_sub(2));
        let (cursor_line, _) = find_cursor_visual_pos(&prompt_lines, cursor);
        let total = self.total_lines_count(0);
        let prompt_start = total.saturating_sub(prompt_lines.len());
        (prompt_start + cursor_line).min(total.saturating_sub(1))
    }
}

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
                self.custom_flow_workflow.last_execution_result = Some(outcome.last_result.clone());
                self.custom_flow_workflow.status = "Pipeline Executed Successfully".to_string();
                self.status = "Add Flow Pipeline Executed ✓".to_string();
                self.set_response(outcome.last_result);
                self.custom_flow_workflow.autosave();
                self.pending_commands.push(SidebarCommand::SetStatus(
                    "AI Coder: Add Flow pipeline executed.".to_string(),
                ));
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
