use super::super::card::CardPayloadKind;
use super::files::{extract_files_from_text, is_only_files};
use super::AgentFlowCanvas;

pub(super) const EDIT_CARD_STATUS: &str =
    "Editing card: write prompt, command, or choose file (<Enter> save, <Tab> file, <Esc> cancel)";

impl AgentFlowCanvas {
    pub fn start_renaming_selected(&mut self) -> bool {
        let Some(sel_id) = self.selected_card_id.clone() else {
            return false;
        };
        if let Some(title) = self.get_card(&sel_id).map(|c| c.title.clone()) {
            self.cancel_linking();
            self.ensure_selected_visible();
            self.rename_input = title;
            self.renaming_card_id = Some(sel_id);
            return true;
        }
        false
    }

    pub fn confirm_rename(&mut self) -> Option<String> {
        if let Some(ref card_id) = self.renaming_card_id.clone() {
            let new_title = self.rename_input.trim().to_string();
            if !new_title.is_empty() {
                if let Some(card) = self.get_card_mut(card_id) {
                    card.title = new_title.clone();
                }
            }
            self.renaming_card_id = None;
            self.rename_input.clear();
            return Some(new_title);
        }
        None
    }

    pub fn cancel_rename(&mut self) {
        self.renaming_card_id = None;
        self.rename_input.clear();
    }

    pub fn is_renaming(&self) -> bool {
        self.renaming_card_id.is_some()
    }

    pub fn start_renaming_flow(&mut self) -> bool {
        self.cancel_linking();
        self.renaming_flow = true;
        self.flow_rename_input = self.flow_name.clone();
        true
    }

    pub fn confirm_rename_flow(&mut self) -> Option<String> {
        if self.renaming_flow {
            let new_name = self.flow_rename_input.trim().to_string();
            if !new_name.is_empty() {
                self.flow_name = new_name.clone();
            }
            self.renaming_flow = false;
            self.flow_rename_input.clear();
            return Some(self.flow_name.clone());
        }
        None
    }

    pub fn cancel_rename_flow(&mut self) {
        self.renaming_flow = false;
        self.flow_rename_input.clear();
    }

    pub fn is_renaming_flow(&self) -> bool {
        self.renaming_flow
    }

    pub fn rename_flow(&mut self, new_name: &str) -> String {
        let trimmed = new_name.trim();
        if !trimmed.is_empty() {
            self.flow_name = trimmed.to_string();
        }
        self.flow_name.clone()
    }

    pub fn rename_selected(&mut self, new_title: &str) -> Option<String> {
        if let Some(ref sel_id) = self.selected_card_id.clone() {
            let trimmed = new_title.trim();
            if !trimmed.is_empty() {
                if let Some(card) = self.get_card_mut(sel_id) {
                    card.title = trimmed.to_string();
                    return Some(card.title.clone());
                }
            }
        }
        None
    }

    pub fn start_editing_selected(&mut self) -> bool {
        let Some(sel_id) = self.selected_card_id.clone() else {
            return false;
        };
        let initial = self.get_card(&sel_id).map(|card| {
            if !card.prompt.is_empty() {
                card.prompt.clone()
            } else if !card.files.is_empty() {
                format!("Run {}", card.files.join(" "))
            } else {
                card.policy.clone()
            }
        });
        if let Some(val) = initial {
            self.cancel_linking();
            self.ensure_selected_visible();
            self.edit_input = val;
            self.editing_card_id = Some(sel_id);
            return true;
        }
        false
    }

    pub fn confirm_edit(&mut self) -> Option<String> {
        if let Some(ref card_id) = self.editing_card_id.clone() {
            let val = self.edit_input.trim().to_string();
            let final_prompt = if val.starts_with("Run ") || val.starts_with("run ") {
                val.clone()
            } else if is_only_files(&val) {
                format!("Run {}", val)
            } else {
                val.clone()
            };

            let extracted_files = extract_files_from_text(&final_prompt);

            if let Some(card) = self.get_card_mut(card_id) {
                let was_run_shorthand =
                    card.prompt.starts_with("Run ") || card.prompt.starts_with("run ");
                card.prompt = final_prompt.clone();
                card.policy = final_prompt.clone();
                card.files = extracted_files;

                if final_prompt.starts_with("Run ") || final_prompt.starts_with("run ") {
                    card.payload_kind = CardPayloadKind::Program;
                } else if card.payload_kind != CardPayloadKind::Program || was_run_shorthand {
                    // Preserve explicit Program mode for arbitrary terminal commands; revert Run-<files> shorthand.
                    card.payload_kind = CardPayloadKind::Prompt;
                }
            }
            self.editing_card_id = None;
            self.edit_input.clear();
            return Some(final_prompt);
        }
        None
    }

    pub fn cancel_edit(&mut self) {
        self.editing_card_id = None;
        self.edit_input.clear();
    }

    pub fn is_editing(&self) -> bool {
        self.editing_card_id.is_some()
    }
}
