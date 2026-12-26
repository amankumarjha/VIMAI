pub mod render;

use crossterm::event::{KeyCode, KeyModifiers};
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::shared::{handle_simple_text_input_key, TextInputAction};
use crate::ui::{icons::ICON_COMMAND_PALETTE, navigate_list_index, ListNavMode};

pub struct CommandPaletteItem {
    pub id: &'static str,
    pub label: &'static str,
    pub command: SidebarCommand,
}

pub struct CommandPalettePlugin {
    pub cwd: PathBuf,
    pub selected: usize,
    pub items: Vec<CommandPaletteItem>,
    /// When Some, we're prompting the user to type a workspace name
    pub save_workspace_input: Option<String>,
    pub row_to_item: std::sync::Mutex<Vec<usize>>,
}

impl CommandPalettePlugin {
    pub fn new(cwd: &Path, _config: &Config) -> Self {
        let items = vec![
            CommandPaletteItem { id: "open_external_file", label: "Open File", command: SidebarCommand::OpenExternalFilePicker },
            CommandPaletteItem { id: "open_external_dir", label: "Open Dir", command: SidebarCommand::OpenExternalFolderPicker },
            CommandPaletteItem { id: "add_folder_to_workspace", label: "Add Folder to Workspace", command: SidebarCommand::OpenExternalFolderPicker },
            CommandPaletteItem { id: "remove_folder_from_workspace", label: "Remove Folder from Workspace", command: SidebarCommand::RemoveFolderFromWorkspace(None) },
            CommandPaletteItem { id: "open_workspace", label: "Open Workspace", command: SidebarCommand::OpenWorkspacePicker },
            CommandPaletteItem { id: "open_new_window", label: "Open New Window", command: SidebarCommand::OpenFolderInNewWindow(None) },
            CommandPaletteItem { id: "rename_file", label: "Rename File", command: SidebarCommand::RenameFile(None) },
            CommandPaletteItem { id: "rename_folder", label: "Rename Folder", command: SidebarCommand::RenameFolder(None) },
            CommandPaletteItem { id: "new_file", label: "New File", command: SidebarCommand::CreateFile },
            CommandPaletteItem { id: "new_folder", label: "New Folder", command: SidebarCommand::CreateFolder },
            CommandPaletteItem { id: "delete", label: "Delete", command: SidebarCommand::DeleteSelected },
            CommandPaletteItem { id: "restore_deleted", label: "Restore Deleted", command: SidebarCommand::RestoreDeleted },
            CommandPaletteItem { id: "save_workspace", label: "Save Workspace", command: SidebarCommand::SaveWorkspace(String::new()) },
            CommandPaletteItem { id: "accessibility_help", label: "Accessibility Help & WCAG Guide (F1)", command: SidebarCommand::ShowAccessibilityHelp },
            CommandPaletteItem { id: "toggle_accessibility", label: "Toggle Accessibility Mode", command: SidebarCommand::ToggleAccessibility },
            CommandPaletteItem { id: "toggle_high_contrast", label: "Toggle High Contrast (WCAG AAA)", command: SidebarCommand::ToggleHighContrast },
            CommandPaletteItem { id: "toggle_screen_reader", label: "Toggle Screen Reader Mode", command: SidebarCommand::ToggleScreenReader },
            CommandPaletteItem { id: "open_flow_canvas", label: "Open Flow Graph / DAG", command: SidebarCommand::OpenFlowCanvas },
            CommandPaletteItem { id: "openspec_init", label: "OpenSpec: Init", command: SidebarCommand::RunInTerminal("npx -y @fission-ai/openspec@latest init".to_string()) },
            CommandPaletteItem { id: "openspec_list", label: "OpenSpec: List", command: SidebarCommand::RunInTerminal("npx -y @fission-ai/openspec@latest list".to_string()) },
            CommandPaletteItem { id: "openspec_validate", label: "OpenSpec: Validate", command: SidebarCommand::RunInTerminal("npx -y @fission-ai/openspec@latest validate --all".to_string()) },
            CommandPaletteItem { id: "playwright_mcp", label: "Playwright MCP: Start", command: SidebarCommand::RunInTerminal("npx -y @playwright/mcp@latest --headless".to_string()) },
            CommandPaletteItem { id: "ponytail_install", label: "Ponytail: Install", command: SidebarCommand::RunInTerminal("npx -y skills add DietrichGebert/ponytail --skill ponytail".to_string()) },
            CommandPaletteItem { id: "flowgraph_open", label: "Flow Graph: Open Canvas", command: SidebarCommand::OpenFlowGraph },
            CommandPaletteItem { id: "flowgraph_rebuild", label: "Flow Graph: Rebuild", command: SidebarCommand::RefreshFlowGraph },
            CommandPaletteItem { id: "flowgraph_serve", label: "Flow Graph: Serve HTML", command: SidebarCommand::RunInTerminal("python3 -m http.server 8765 --bind 127.0.0.1 --directory flowgraph".to_string()) },
            CommandPaletteItem { id: "agents_list", label: "Agents: List", command: SidebarCommand::InspectExtensions("agents".to_string()) },
            CommandPaletteItem { id: "skills_list", label: "Skills: List", command: SidebarCommand::InspectExtensions("skills".to_string()) },
            CommandPaletteItem { id: "mcp_list", label: "MCP: List Servers", command: SidebarCommand::InspectExtensions("mcp".to_string()) },
            CommandPaletteItem { id: "workspace_trust", label: "Workspace: Trust", command: SidebarCommand::TrustWorkspace },
            CommandPaletteItem { id: "workspace_sandbox", label: "Workspace: Sandbox Exec", command: SidebarCommand::SandboxWorkspace },
            CommandPaletteItem { id: "workspace_revoke_trust", label: "Workspace: Revoke Trust", command: SidebarCommand::RevokeWorkspaceTrust },
        ];

        Self {
            cwd: cwd.to_path_buf(),
            selected: 0,
            items,
            save_workspace_input: None,
            row_to_item: std::sync::Mutex::new(Vec::new()),
        }
    }

    fn select_item(&mut self, index: usize) -> Vec<SidebarCommand> {
        if index < self.items.len() {
            self.selected = index;
            if self.items[index].id == "save_workspace" {
                self.save_workspace_input = Some(String::new());
                return Vec::new();
            }
            vec![self.items[index].command.clone()]
        } else {
            Vec::new()
        }
    }

    fn row_to_item_index(&self, row: usize) -> Option<usize> {
        if let Ok(map) = self.row_to_item.lock() {
            if let Some(&item_idx) = map.get(row) {
                return Some(item_idx);
            }
        }
        (row < self.items.len()).then_some(row)
    }
}

impl SidebarPlugin for CommandPalettePlugin {
    fn id(&self) -> &'static str {
        "command_palette"
    }

    fn label(&self) -> &'static str {
        "command_palette"
    }

    fn icon(&self) -> &'static str {
        ICON_COMMAND_PALETTE
    }

    fn command_label(&self) -> String {
        "Command Palette".to_string()
    }

    fn render_lines(&self, width: u16) -> Vec<String> {
        self.render_plain_lines(width)
    }

    fn render_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        self.render_styled(width)
    }

    fn selected_index(&self) -> Option<usize> {
        if let Ok(map) = self.row_to_item.lock() {
            if let Some(visual_row) = map.iter().position(|&item_idx| item_idx == self.selected) {
                return Some(visual_row);
            }
        }
        Some(self.selected)
    }

    fn execute_by_index(&mut self, index: usize, _config: &Config) -> Vec<SidebarCommand> {
        self.select_item(index)
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        _config: &Config,
    ) -> Vec<SidebarCommand> {
        if let Some(ref mut input) = self.save_workspace_input {
            return match handle_simple_text_input_key(input, code, modifiers, false) {
                TextInputAction::Cancel => {
                    self.save_workspace_input = None;
                    Vec::new()
                }
                TextInputAction::Submit => {
                    let name = input.trim().to_string();
                    self.save_workspace_input = None;
                    vec![SidebarCommand::SaveWorkspace(name)]
                }
                TextInputAction::Changed | TextInputAction::None => Vec::new(),
            };
        }

        if modifiers.is_empty() {
            match code {
                KeyCode::Down => {
                    self.selected = (self.selected + 1) % self.items.len();
                    return Vec::new();
                }
                KeyCode::Enter => return self.select_item(self.selected),
                KeyCode::Char(c) if c.is_ascii_digit() && c != '0' => {
                    let idx = (c as usize) - ('1' as usize);
                    return self.select_item(idx);
                }
                _ => {
                    if let Some(next) = navigate_list_index(
                        self.selected,
                        self.items.len(),
                        code,
                        6,
                        ListNavMode::Clamp,
                    ) {
                        self.selected = next;
                        return Vec::new();
                    }
                }
            }
        }
        Vec::new()
    }

    fn on_activated(&mut self) -> Vec<SidebarCommand> {
        Vec::new()
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        self.handle_click_at(row, 0, config)
    }

    fn handle_click_at(&mut self, row: usize, _col: usize, _config: &Config) -> Vec<SidebarCommand> {
        let idx = self.row_to_item_index(row).unwrap_or(row);
        self.select_item(idx)
    }
}
