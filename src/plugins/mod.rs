pub mod aicoder;
pub mod command_palette;
pub mod explorer;
pub mod file_search;
pub mod git;
pub mod host;
pub mod layout;
pub mod search;

pub use host::{adapt_lines_for_accessibility, SidebarHost};

use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};

use crate::config::Config;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarCommand {
    Noop,
    FocusEditor,
    FocusSidebarNav,
    ActivateView(String),
    OpenFile {
        path: PathBuf,
        line: Option<usize>,
        focus: bool,
        add_to_open_editors: bool,
    },
    CompareFiles(Vec<PathBuf>),
    OpenWorkspacePicker,
    OpenExternalFilePicker,
    OpenExternalFolderPicker,
    OpenFolderInNewWindow(Option<PathBuf>),
    RemoveExternal,
    RemoveFolderFromWorkspace(Option<PathBuf>),
    SplitVertical,
    SplitHorizontal,
    ClosePane,
    NewTab,
    NewFileTab,
    SaveFile,
    SaveFileAs(PathBuf),
    ResizeWidthIncrease,
    ResizeWidthDecrease,
    ResizeHeightIncrease,
    ResizeHeightDecrease,
    ResetLayout,
    SetStatus(String),
    ClearStatus,
    FocusTarget,
    SetWorkspaceRoots(Vec<PathBuf>),
    RenameFile(Option<PathBuf>),
    RenameFolder(Option<PathBuf>),
    CreateFile,
    CreateFolder,
    DeleteSelected,
    RestoreDeleted,
    SaveWorkspace(String),
    ToggleAccessibility,
    ToggleHighContrast,
    ToggleScreenReader,
    ShowAccessibilityHelp,
    TogglePaneExpand,
    OpenFlowCanvas,
    OpenCustomFlowCanvas,
    OpenFlowGraph,
    RefreshFlowGraph,
    ReloadFlowGraph,
    InspectExtensions(String),
    CloseFlowCanvas,
    RunFlowPipeline,
    RunInTerminal(String),
    TrustWorkspace,
    SandboxWorkspace,
    RevokeWorkspaceTrust,
    ScrollSidebar(i32),
}

pub trait SidebarPlugin: Send {
    fn id(&self) -> &'static str;
    fn label(&self) -> &'static str;
    fn icon(&self) -> &'static str;
    fn command_label(&self) -> String;
    fn render_lines(&self, width: u16) -> Vec<String>;
    fn render_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        self.render_lines(width)
            .into_iter()
            .map(ratatui::text::Line::from)
            .collect()
    }
    fn selected_index(&self) -> Option<usize>;
    fn set_selected_index(&mut self, _index: usize) {}
    fn scroll_by(&mut self, _delta: i32) {}
    fn execute_by_index(&mut self, index: usize, config: &Config) -> Vec<SidebarCommand>;
    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &Config,
    ) -> Vec<SidebarCommand>;
    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand>;
    fn handle_click_at(
        &mut self,
        row: usize,
        _col: usize,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        self.handle_click(row, config)
    }
    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        vec![SidebarCommand::ClearStatus]
    }
    fn on_deactivated(&mut self) -> Vec<SidebarCommand> {
        Vec::new()
    }
    fn on_roots_changed(&mut self, _roots: &[PathBuf]) {}
    fn get_selected_path(&self) -> Option<PathBuf> {
        None
    }
    fn selected_files(&self) -> &[PathBuf] {
        &[]
    }
    fn toggle_selection_at(&mut self, _row: usize) -> Vec<SidebarCommand> {
        Vec::new()
    }
    fn execute_file_action(&mut self, _action_id: &str) -> Vec<SidebarCommand> {
        Vec::new()
    }
    fn set_workspace_name(&mut self, _name: Option<String>) {}
    fn set_active_file(&mut self, _path: Option<&Path>) {}
    fn set_trust_mode(&mut self, _mode: crate::trust::TrustMode, _hooks_trusted: bool) {}
    fn current_branch(&self) -> Option<String> {
        None
    }
    fn poll_events(&mut self) -> bool {
        false
    }
    fn enable_async_io(&mut self) {}
    fn take_pending_commands(&mut self) -> Vec<SidebarCommand> {
        Vec::new()
    }
    fn run_custom_flow_pipeline(&mut self, _file_path: Option<&Path>) -> Vec<SidebarCommand> {
        Vec::new()
    }
    fn custom_flow_canvas(&self) -> Option<&crate::flow_canvas::AgentFlowCanvas> {
        None
    }
    fn custom_flow_canvas_mut(&mut self) -> Option<&mut crate::flow_canvas::AgentFlowCanvas> {
        None
    }
    fn autosave_custom_flow(&mut self) {}
}
