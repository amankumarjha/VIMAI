pub mod execution;
pub mod linking;
pub mod ops;
pub mod persistence;
pub mod render_plain;
pub mod render_styled;
pub mod runner;
pub mod session;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::flow_canvas::engine::AgentFlowCanvas;

use super::openai::{ChatMessage, DummyOpenAiClient};
use execution::execute_graph;
pub use persistence::{SavedFlowData, SavedFlowSummary};
pub use runner::{
    evaluate_condition_truthiness, execute_file_or_command, execute_terminal_command,
};

pub struct FlowExecutionOutcome {
    pub flow_filename: Option<String>,
    pub cards: Vec<crate::flow_canvas::card::FlowCard>,
    pub edges: Vec<crate::flow_canvas::edge::FlowEdge>,
    pub last_result: String,
}

/// Runs a cloned custom-flow graph off the UI thread and returns the completed state snapshot.
pub fn execute_graph_snapshot(
    flow_filename: Option<String>,
    cards: Vec<crate::flow_canvas::card::FlowCard>,
    edges: Vec<crate::flow_canvas::edge::FlowEdge>,
    cwd: Option<PathBuf>,
    openai: DummyOpenAiClient,
    file_path: Option<PathBuf>,
) -> FlowExecutionOutcome {
    execute_graph_snapshot_with_mode(
        flow_filename,
        cards,
        edges,
        cwd,
        openai,
        file_path,
        crate::trust::TrustMode::Trusted,
    )
}

/// Runs a cloned custom-flow graph under the given workspace `TrustMode`.
pub fn execute_graph_snapshot_with_mode(
    flow_filename: Option<String>,
    mut cards: Vec<crate::flow_canvas::card::FlowCard>,
    mut edges: Vec<crate::flow_canvas::edge::FlowEdge>,
    cwd: Option<PathBuf>,
    openai: DummyOpenAiClient,
    file_path: Option<PathBuf>,
    trust_mode: crate::trust::TrustMode,
) -> FlowExecutionOutcome {
    let mut card_sessions: HashMap<String, Vec<ChatMessage>> = HashMap::new();
    let last_result = execute_graph(
        &mut cards,
        &mut edges,
        cwd.as_deref(),
        &openai,
        file_path.as_deref(),
        &[],
        &mut card_sessions,
        trust_mode,
    );
    FlowExecutionOutcome {
        flow_filename,
        cards,
        edges,
        last_result,
    }
}

pub type CustomFlowWorkflow = AddFlowWorkflow;

#[derive(Debug, Clone)]
pub struct AddFlowWorkflow {
    pub canvas: AgentFlowCanvas,
    pub prompt_input: String,
    pub prompt_cursor: usize,
    pub is_editing: bool,
    pub status: String,
    pub last_execution_result: Option<String>,
    pub cwd: Option<PathBuf>,
    pub current_flow_filename: Option<String>,
    pub saved_flows: Vec<SavedFlowSummary>,
    pub is_expanded: bool,
}

impl Default for AddFlowWorkflow {
    fn default() -> Self {
        Self::new()
    }
}

impl AddFlowWorkflow {
    pub fn new() -> Self {
        Self {
            canvas: AgentFlowCanvas::new_empty(),
            prompt_input: String::new(),
            prompt_cursor: 0,
            is_editing: false,
            status: "Ready • Blank Canvas".to_string(),
            last_execution_result: None,
            cwd: None,
            current_flow_filename: None,
            saved_flows: Vec::new(),
            is_expanded: true,
        }
    }

    pub fn execute_pipeline(
        &mut self,
        openai: &DummyOpenAiClient,
        file_path: Option<&Path>,
    ) {
        if self.canvas.cards.is_empty() {
            self.status = "Canvas is blank. Add cards with <n> first.".to_string();
            return;
        }

        self.canvas.start_pipeline();
        let mut card_sessions: HashMap<String, Vec<ChatMessage>> = HashMap::new();
        let last_res = execute_graph(
            &mut self.canvas.cards,
            &mut self.canvas.edges,
            self.cwd.as_deref(),
            openai,
            file_path,
            &[],
            &mut card_sessions,
            crate::trust::TrustMode::Trusted,
        );

        self.canvas.is_running = false;
        self.last_execution_result = Some(last_res);
        self.status = "Pipeline Executed Successfully".to_string();
        self.autosave();
    }
}
