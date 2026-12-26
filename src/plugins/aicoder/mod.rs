pub mod add_feature;
pub mod click;
pub mod custom_flow;
pub mod input;
pub mod input_flow;
pub mod input_modes;
pub mod navigation;
pub mod openai;
mod plugin;
pub mod prompts;
pub mod render_plain;
pub mod render_styled;
pub mod render_styled_nav;
pub mod text_edit;

use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::plugins::SidebarCommand;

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
    trust_mode: crate::trust::TrustMode,
    hooks_trusted: bool,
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
            trust_mode: crate::trust::TrustMode::Trusted,
            hooks_trusted: true,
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

    pub(super) fn effective_hook_mode(&self) -> crate::trust::TrustMode {
        if self.hooks_trusted || self.trust_mode == crate::trust::TrustMode::Sandbox {
            self.trust_mode
        } else {
            crate::trust::TrustMode::Restricted
        }
    }

    pub(super) fn trigger_post_prompt_hooks(&self, prompt_label: &str) {
        if self.async_io {
            crate::hooks::spawn_post_prompt_hooks_with_mode(
                self.cwd.clone(),
                self.post_prompt_hooks.clone(),
                prompt_label.to_string(),
                self.effective_hook_mode(),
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
        let trust_mode = self.trust_mode;
        let fallback_cards = cards.clone();
        let fallback_edges = edges.clone();
        let fallback_filename = flow_filename.clone();
        std::thread::spawn(move || {
            let outcome = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                custom_flow::execute_graph_snapshot_with_mode(
                    flow_filename,
                    cards,
                    edges,
                    cwd,
                    openai,
                    target_file,
                    trust_mode,
                )
            })) {
                Ok(out) => out,
                Err(_) => custom_flow::FlowExecutionOutcome {
                    flow_filename: fallback_filename,
                    cards: fallback_cards,
                    edges: fallback_edges,
                    last_result: "Flow execution failed (worker thread panicked)".to_string(),
                },
            };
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
