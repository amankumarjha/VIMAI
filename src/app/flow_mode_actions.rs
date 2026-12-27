use crossterm::event::{KeyCode, KeyModifiers};

use crate::flow_canvas::CanvasAction;

use super::types::{FlowCanvasMode, VimaiApp};

impl VimaiApp {
    /// Persists custom flow JSON when a canvas link operation completes.
    pub fn autosave_flow_if_linked(&mut self, msg: &str) {
        if msg.starts_with("Linked [") && self.flow_canvas_mode == FlowCanvasMode::Custom {
            self.autosave_custom_flow();
        }
    }

    /// Applies an emitted `CanvasAction` from keyboard or mouse interaction consistently.
    pub(crate) fn apply_flow_canvas_action(
        &mut self,
        action: CanvasAction,
        prev_selected: Option<String>,
        announce_none_selection: bool,
    ) {
        match action {
            CanvasAction::Close => self.close_flow_canvas(),
            CanvasAction::StatusMessage(msg) => {
                if msg == "Flow run started!" {
                    if self.flow_canvas_mode == FlowCanvasMode::FlowGraph {
                        if let Some(file) = self
                            .flow_graph_canvas
                            .selected_card()
                            .and_then(|c| c.files.first())
                            .cloned()
                        {
                            let full_path = self.cwd.join(&file);
                            self.close_flow_canvas();
                            self.open_file_in_editor(&full_path, None);
                        }
                        return;
                    }
                    if self.flow_canvas_mode == FlowCanvasMode::Custom {
                        let active_file = self.active_file.clone();
                        let cmds = if let Some(plugin) = self.sidebar_host.get_plugin_mut("aicoder") {
                            plugin.run_custom_flow_pipeline(active_file.as_deref())
                        } else {
                            Vec::new()
                        };
                        for c in cmds {
                            self.apply_sidebar_command(c);
                        }
                        return;
                    }
                    let preview_msg =
                        "Default DAG preview run started (open a Custom Flow to run commands)"
                            .to_string();
                    self.announce_polite(&preview_msg);
                    self.status_message = Some(preview_msg);
                    return;
                }
                self.autosave_flow_if_linked(&msg);
                if self.flow_canvas_mode == FlowCanvasMode::Custom
                    && self.active_flow_canvas().cards.is_empty()
                    && (msg.contains("deleted") || msg.contains("removed"))
                {
                    self.autosave_custom_flow();
                }
                let lower = msg.to_lowercase();
                if lower.contains("cannot")
                    || lower.contains("invalid")
                    || lower.contains("at least 1")
                {
                    self.announce_error(&msg);
                } else {
                    self.announce_polite(&msg);
                }
                self.status_message = Some(msg);
            }
            CanvasAction::NewFlow | CanvasAction::SwitchFlow => {
                let ch = if matches!(action, CanvasAction::NewFlow) { 'N' } else { 'F' };
                if let Some(plugin) = self.sidebar_host.get_plugin_mut("aicoder") {
                    let cmds = plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &self.config);
                    for cmd in cmds {
                        self.apply_sidebar_command(cmd);
                    }
                }
            }
            CanvasAction::None if announce_none_selection => {
                if prev_selected != self.active_flow_canvas().selected_card_id {
                    if self.flow_canvas_mode == FlowCanvasMode::FlowGraph {
                        if let Some(card) = self.flow_graph_canvas.selected_card() {
                            let one_line = card.response.replace('\n', " | ");
                            self.status_message = Some(one_line.clone());
                            if self.config.accessibility.screen_reader_mode
                                || self.config.accessibility.enabled
                            {
                                self.announce_polite(&one_line);
                            }
                        }
                    } else if self.config.accessibility.screen_reader_mode
                        || self.config.accessibility.enabled
                    {
                        if let Some(desc) =
                            self.active_flow_canvas().selected_card_accessible_description()
                        {
                            self.status_message = Some(desc.clone());
                            self.announce_polite(&desc);
                        } else {
                            self.announce_polite("No card selected on canvas");
                        }
                    }
                }
            }
            CanvasAction::None => {}
        }
    }
}
