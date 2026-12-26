use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    path::PathBuf,
};

use crate::config::Config;
use crate::layout::LayoutNode;
use crate::plugins::SidebarHost;
use crate::session::{PaneSession, SessionManager};

pub const ICONS_PANE_ID: u32 = 0;
pub const NAV_PANE_ID: u32 = 1;
pub const PRIMARY_PANE_ID: u32 = 2;
pub const SECONDARY_PANE_ID: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OpenFolderPopupMode {
    #[default]
    NewWindow,
    AddToWorkspace,
    RemoveFromWorkspace,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OpenFolderPopup {
    pub is_visible: bool,
    pub mode: OpenFolderPopupMode,
    pub input: String,
    pub selected_index: usize,
    pub suggestions: Vec<PathBuf>,
    pub selected_paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OpenFilePopup {
    pub is_visible: bool,
    pub input: String,
    pub selected_index: usize,
    pub suggestions: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenamePopup {
    pub is_visible: bool,
    pub target_path: PathBuf,
    pub is_dir: bool,
    pub input: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AccessibilityHelpPopup {
    pub is_visible: bool,
    pub scroll_offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrustPopup {
    pub is_visible: bool,
    pub reasons: Vec<String>,
    pub selected: usize,
}

pub struct VimaiApp {
    pub cwd: PathBuf,
    pub config: Config,
    pub layout: LayoutNode,
    pub panes: HashMap<u32, PaneSession>,
    pub focused: String, // "sidebarNav", "sidebar", or pane id as string "3", "4"
    pub sidebar_host: SidebarHost,
    pub session_manager: SessionManager,
    pub help_visible: bool,
    pub help_scroll_offset: usize,
    pub help_visible_height: Cell<usize>,
    pub accessibility_help_visible_height: Cell<usize>,
    pub status_message: Option<String>,
    pub should_quit: bool,
    pub next_pane_id: u32,
    pub workspace_roots: Vec<PathBuf>,
    pub workspace_name: Option<String>,
    pub open_folder_popup: OpenFolderPopup,
    pub open_file_popup: OpenFilePopup,
    pub rename_popup: RenamePopup,
    pub accessibility_help_popup: AccessibilityHelpPopup,
    pub trust_popup: TrustPopup,
    pub trust_mode: crate::trust::TrustMode,
    pub hooks_trusted: bool,
    pub pending_chord: Option<crate::input::KeyCombo>,
    pub active_file: Option<PathBuf>,
    pub comparing_files: Vec<PathBuf>,
    pub file_watcher: crate::watcher::FileWatcher,
    pub pending_editor_reload: bool,
    pub editing_file_override: Option<bool>,
    pub terminal_editing_file: bool,
    pub terminal_editing_override: Option<bool>,
    pub sidebar_scroll_offset: usize,
    pub sidebar_scrollbar_dragging: bool,
    pub sidebar_width_percent: u16,
    pub maximized_pane: Option<u32>,
    pub sidebar_collapsed: bool,
    pub flow_canvas_active: bool,
    pub flow_canvas_mode: FlowCanvasMode,
    pub flow_terminal_collapsed: bool,
    pub flow_canvas: crate::flow_canvas::AgentFlowCanvas,
    pub custom_flow_canvas: crate::flow_canvas::AgentFlowCanvas,
    pub flow_graph_canvas: crate::flow_canvas::AgentFlowCanvas,
    pub announcement_log: RefCell<Vec<String>>,
    pub pending_terminal_alerts: RefCell<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LivePoliteness {
    Polite,
    Assertive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlowCanvasMode {
    #[default]
    DefaultDag,
    Custom,
    FlowGraph,
}

