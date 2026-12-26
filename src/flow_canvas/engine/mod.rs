pub mod cards;
pub mod editing;
pub mod files;
pub mod hit_test;
pub mod keyboard;
pub mod link_popup;
pub mod linking;
pub mod loops;
pub mod mouse;
pub mod navigation;
pub mod pipeline;
pub mod tick;
pub mod types;
pub mod viewport;

use std::cell::Cell;

use super::card::{ExecutionKind, FlowCard};
use super::edge::FlowEdge;

pub use files::{extract_files_from_text, is_file_token, is_only_files};
pub use types::{
    link_popup_geometry, link_popup_scroll_offset, CanvasAction, CanvasScrollMetrics, DragState,
    LinkCandidate, ZoomLevel,
};
pub use viewport::scrollbar_thumb;

#[derive(Debug, Clone)]
pub struct AgentFlowCanvas {
    pub cards: Vec<FlowCard>,
    pub edges: Vec<FlowEdge>,
    pub selected_card_id: Option<String>,
    pub drag_state: DragState,
    pub is_running: bool,
    pub execution_step: usize,
    pub step_progress: u8,
    pub anim_tick: usize,
    pub next_card_counter: usize,
    pub zoom_level: ZoomLevel,
    pub pipeline_schedule: Option<String>,
    pub pipeline_scheduled: bool,
    pub viewport_width: Cell<u16>,
    pub viewport_height: Cell<u16>,
    pub scroll_x: u16,
    pub scroll_y: u16,
    pub renaming_card_id: Option<String>,
    pub rename_input: String,
    pub flow_name: String,
    pub renaming_flow: bool,
    pub flow_rename_input: String,
    pub editing_card_id: Option<String>,
    pub edit_input: String,
    pub linking_from_card_id: Option<String>,
    pub linking_target_card_id: Option<String>,
    pub link_input: String,
    pub link_selected_index: usize,
    pub link_session_index: usize,
    pub link_candidates: Vec<LinkCandidate>,
    pub last_clicked_card_id: Option<String>,
    pub last_click_time: Option<std::time::Instant>,
    pub is_code_graph: bool,
}

impl Default for AgentFlowCanvas {
    fn default() -> Self {
        Self::new_default_dag()
    }
}

impl AgentFlowCanvas {
    /// Creates a blank canvas with no cards or edges.
    pub fn new_empty() -> Self {
        Self {
            cards: Vec::new(),
            edges: Vec::new(),
            selected_card_id: None,
            drag_state: DragState::None,
            is_running: false,
            execution_step: 0,
            step_progress: 0,
            anim_tick: 0,
            next_card_counter: 0,
            zoom_level: ZoomLevel::Normal,
            pipeline_schedule: None,
            pipeline_scheduled: false,
            viewport_width: Cell::new(140),
            viewport_height: Cell::new(40),
            scroll_x: 0,
            scroll_y: 0,
            renaming_card_id: None,
            rename_input: String::new(),
            flow_name: "Agent Workflow".to_string(),
            renaming_flow: false,
            flow_rename_input: String::new(),
            editing_card_id: None,
            edit_input: String::new(),
            linking_from_card_id: None,
            linking_target_card_id: None,
            link_input: String::new(),
            link_selected_index: 0,
            link_session_index: 0,
            link_candidates: Vec::new(),
            last_clicked_card_id: None,
            last_click_time: None,
            is_code_graph: false,
        }
    }

    /// Creates a new custom flow pre-populated with 3 default sequential tasks.
    pub fn new_with_default_tasks() -> Self {
        let mut canvas = Self::new_empty();
        let t1 = canvas.add_custom_card_with_details("Print hello", ExecutionKind::Parallel);
        let t2 = canvas.add_custom_card_with_details(
            "Add unit tests for it only if needed",
            ExecutionKind::Sequential,
        );
        let t3 = canvas.add_custom_card_with_details(
            "Run unit tests only if needed",
            ExecutionKind::Sequential,
        );
        canvas.connect(&t1, &t2);
        canvas.connect(&t2, &t3);
        canvas.selected_card_id = Some(t1);
        canvas.ensure_selected_visible();
        canvas
    }

    /// Creates the default Agent Workflow DAG.
    pub fn new_default_dag() -> Self {
        let cards = vec![
            FlowCard::new(
                "spec",
                "Feature Specification",
                "Root Specification",
                "◎",
                ExecutionKind::Sequential,
                "Decompose prompt & architecture",
                "",
                3,
                10,
            ),
            FlowCard::new(
                "code_impl",
                "Code Implementation",
                "Worker A",
                "▣",
                ExecutionKind::Parallel,
                "Partition logic into modules",
                "",
                36,
                2,
            ),
            FlowCard::new(
                "unit_tests",
                "Unit Test Generator",
                "Worker B",
                "◇",
                ExecutionKind::Parallel,
                "Method & state tests",
                "",
                36,
                10,
            ),
            FlowCard::new(
                "sec_audit",
                "Security Audit",
                "Worker C",
                "◆",
                ExecutionKind::Parallel,
                "Zero panic & memory safety",
                "",
                36,
                18,
            ),
            FlowCard::new(
                "completeness",
                "Completeness Gate",
                "Join Barrier",
                "⌕",
                ExecutionKind::Sequential,
                "Standard verification & merge",
                "",
                70,
                10,
            ),
            FlowCard::new(
                "mock_audit",
                "Coverage Reporter",
                "Final Verification",
                "▤",
                ExecutionKind::Sequential,
                "Branch coverage & release audit",
                "",
                104,
                10,
            ),
        ];

        let edges = vec![
            FlowEdge::new("e1", "spec", "code_impl"),
            FlowEdge::new("e2", "spec", "unit_tests"),
            FlowEdge::new("e3", "spec", "sec_audit"),
            FlowEdge::new("e4", "code_impl", "completeness"),
            FlowEdge::new("e5", "unit_tests", "completeness"),
            FlowEdge::new("e6", "sec_audit", "completeness"),
            FlowEdge::new("e7", "completeness", "mock_audit"),
        ];

        let mut canvas = Self::new_empty();
        canvas.cards = cards;
        canvas.edges = edges;
        canvas.selected_card_id = Some("spec".to_string());
        canvas.next_card_counter = 1;
        canvas
    }
}
