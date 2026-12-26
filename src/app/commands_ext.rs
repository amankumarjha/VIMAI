use crate::layout::{activate_tab, collect_leaf_ids, split_leaf, SplitDirection};

use super::types::{VimaiApp, PRIMARY_PANE_ID, SECONDARY_PANE_ID};

impl VimaiApp {
    /// Opens or reuses the terminal pane and executes `command` inside it.
    pub fn run_command_in_terminal(&mut self, command: &str) {
        self.flow_terminal_collapsed = false;
        self.maximized_pane = None;

        let mut leaf_ids = Vec::new();
        collect_leaf_ids(&self.layout, &mut leaf_ids);
        if !leaf_ids.contains(&SECONDARY_PANE_ID) {
            let anchor = if leaf_ids.contains(&PRIMARY_PANE_ID) {
                PRIMARY_PANE_ID
            } else {
                self.get_active_pane_id()
            };
            split_leaf(
                &mut self.layout,
                anchor,
                SECONDARY_PANE_ID,
                SplitDirection::Horizontal,
            );
        }

        let is_alive = self
            .panes
            .get_mut(&SECONDARY_PANE_ID)
            .is_some_and(|s| s.is_alive());
        if !is_alive {
            self.spawn_pane_session(SECONDARY_PANE_ID, "bash", None);
        }

        let line = format!("{}\r", command);
        let write_err = self
            .panes
            .get_mut(&SECONDARY_PANE_ID)
            .and_then(|s| s.write_bytes(line.as_bytes()).err())
            .map(|e| e.to_string());

        activate_tab(&mut self.layout, SECONDARY_PANE_ID);
        self.focused = SECONDARY_PANE_ID.to_string();
        self.status_message = Some(match write_err {
            Some(err) => format!("Failed to run '{}': {}", command, err),
            None => format!("Running: {}", command),
        });
    }

    /// Displays discovered subagents, skills, or `.mcp.json` servers in the status bar.
    pub fn inspect_extensions(&mut self, kind: &str) {
        let msg = match kind {
            "agents" => {
                let names: Vec<String> = crate::agents::list_agents(&self.cwd)
                    .into_iter()
                    .map(|a| format!("{} ({})", a.name, a.source))
                    .collect();
                format!("Subagents ({}): {}", names.len(), names.join(", "))
            }
            "skills" => {
                let skills = crate::agents::list_skills(&self.cwd);
                if skills.is_empty() {
                    "Skills (0): none found in .claude/skills/ or .agents/skills/".to_string()
                } else {
                    let names: Vec<&str> = skills.iter().map(|s| s.name.as_str()).collect();
                    format!("Skills ({}): {}", names.len(), names.join(", "))
                }
            }
            "mcp" => {
                let mut names: Vec<String> = crate::mcp_config::load_mcp_servers(&self.cwd)
                    .into_keys()
                    .collect();
                names.sort();
                if names.is_empty() {
                    "MCP (0): no servers in .mcp.json".to_string()
                } else {
                    format!("MCP (.mcp.json, {}): {}", names.len(), names.join(", "))
                }
            }
            _ => return,
        };
        self.announce_polite(&msg);
        self.status_message = Some(msg);
    }
}
