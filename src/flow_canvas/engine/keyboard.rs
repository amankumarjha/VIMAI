use crossterm::event::{KeyCode, KeyModifiers};

use crate::shared::{handle_simple_text_input_key, TextInputAction};

use super::super::card::{CardKind, CardPayloadKind};
use super::super::loop_container::{clamp_inner_card_to_loop, translate_card_recursive};
use super::types::{CanvasAction, DragState};
use super::AgentFlowCanvas;

impl AgentFlowCanvas {
    fn handle_text_mode_key(&mut self, code: KeyCode, modifiers: KeyModifiers) -> Option<CanvasAction> {
        if self.is_renaming_flow() {
            return Some(
                match handle_simple_text_input_key(&mut self.flow_rename_input, code, modifiers, false) {
                    TextInputAction::Cancel => {
                        self.cancel_rename_flow();
                        CanvasAction::StatusMessage("Flow rename cancelled".to_string())
                    }
                    TextInputAction::Submit => self
                        .confirm_rename_flow()
                        .map(|n| CanvasAction::StatusMessage(format!("Renamed flow to [{}]", n)))
                        .unwrap_or(CanvasAction::None),
                    TextInputAction::Changed | TextInputAction::None => CanvasAction::None,
                },
            );
        }

        if self.is_renaming() {
            return Some(
                match handle_simple_text_input_key(&mut self.rename_input, code, modifiers, false) {
                    TextInputAction::Cancel => {
                        self.cancel_rename();
                        CanvasAction::StatusMessage("Card rename cancelled".to_string())
                    }
                    TextInputAction::Submit => self
                        .confirm_rename()
                        .map(|t| CanvasAction::StatusMessage(format!("Renamed card to [{}]", t)))
                        .unwrap_or(CanvasAction::None),
                    TextInputAction::Changed | TextInputAction::None => CanvasAction::None,
                },
            );
        }

        if self.is_editing() {
            if code == KeyCode::Tab {
                self.cycle_file_or_toggle();
                return Some(CanvasAction::None);
            }
            return Some(
                match handle_simple_text_input_key(&mut self.edit_input, code, modifiers, false) {
                    TextInputAction::Cancel => {
                        self.cancel_edit();
                        CanvasAction::StatusMessage("Editing cancelled".to_string())
                    }
                    TextInputAction::Submit => self
                        .confirm_edit()
                        .map(|v| CanvasAction::StatusMessage(format!("Updated card prompt/file to [{}]", v)))
                        .unwrap_or(CanvasAction::None),
                    TextInputAction::Changed | TextInputAction::None => CanvasAction::None,
                },
            );
        }

        None
    }

    fn move_grabbed_card(&mut self, code: KeyCode, shift: bool) {
        let Some(id) = self.selected_card_id.clone() else {
            return;
        };
        let delta = if shift { 3i32 } else { 1i32 };
        let (raw_dx, raw_dy) = match code {
            KeyCode::Up => (0, -delta),
            KeyCode::Down => (0, delta),
            KeyCode::Left => (-delta, 0),
            KeyCode::Right => (delta, 0),
            _ => (0, 0),
        };
        let zoom = self.zoom_level;
        let max_w = self.viewport_width.get().saturating_sub(6).max(40);
        let max_h = self.viewport_height.get().saturating_sub(6).max(20);
        if let Some(card) = self.cards.iter_mut().find(|c| c.id == id) {
            let target_x = ((card.x as i32 + raw_dx).max(1) as u16).min(max_w);
            let target_y = ((card.y as i32 + raw_dy).max(2) as u16).min(max_h);
            let dx = target_x as i32 - card.x as i32;
            let dy = target_y as i32 - card.y as i32;
            translate_card_recursive(card, dx, dy, zoom);
        } else if let Some(parent_id) = self.parent_loop_id_of(&id) {
            if let Some(parent_loop) = self.get_card_mut(&parent_id) {
                if let Some(inner) = parent_loop.inner_cards.iter_mut().find(|c| c.id == id) {
                    translate_card_recursive(inner, raw_dx, raw_dy, zoom);
                }
                clamp_inner_card_to_loop(parent_loop, &id, zoom);
            }
        }
    }

    fn set_kind_or_add_card(&mut self, kind: CardKind, fallback_label: &str) -> CanvasAction {
        if let Some(updated) = self.set_selected_card_kind(kind) {
            let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
            return CanvasAction::StatusMessage(format!(
                "Card [{}] set to {}",
                title,
                updated.status_display()
            ));
        }
        let id = match kind {
            CardKind::Loop => self.add_loop_card("", CardPayloadKind::Prompt),
            CardKind::Condition => self.add_condition_card("", CardPayloadKind::Prompt),
            CardKind::Task => self.add_custom_card(),
        };
        CanvasAction::StatusMessage(format!("Added {} card [{}]", fallback_label, id))
    }

    pub fn handle_key(&mut self, code: KeyCode, modifiers: KeyModifiers) -> CanvasAction {
        if let Some(action) = self.handle_text_mode_key(code, modifiers) {
            return action;
        }
        if self.is_linking() {
            return self.handle_link_popup_key(code, modifiers);
        }

        match code {
            KeyCode::Esc => {
                self.drag_state = DragState::None;
                self.selected_card_id = None;
                CanvasAction::None
            }
            KeyCode::Char('z') | KeyCode::Char('Z') if modifiers == KeyModifiers::ALT => {
                if let Some((loop_id, collapsed)) = self.toggle_selected_loop_collapse() {
                    let title = self.get_card(&loop_id).map(|c| c.title.as_str()).unwrap_or("Loop");
                    let verb = if collapsed { "Collapsed" } else { "Expanded" };
                    return CanvasAction::StatusMessage(format!("{} Loop [{}]", verb, title));
                }
                CanvasAction::None
            }
            KeyCode::Tab if modifiers.contains(KeyModifiers::SHIFT) => {
                self.select_prev_card();
                CanvasAction::None
            }
            KeyCode::Tab => {
                self.select_next_card();
                CanvasAction::None
            }
            KeyCode::BackTab => {
                self.select_prev_card();
                CanvasAction::None
            }
            KeyCode::Char(' ') => {
                if matches!(self.drag_state, DragState::Card { .. }) {
                    self.drag_state = DragState::None;
                    CanvasAction::StatusMessage("Card dropped".to_string())
                } else if let Some(ref sel_id) = self.selected_card_id {
                    self.drag_state = DragState::Card { card_id: sel_id.clone(), offset_x: 2, offset_y: 1 };
                    CanvasAction::StatusMessage(
                        "Card grabbed! Use arrow keys to move, Space/Enter to drop".to_string(),
                    )
                } else {
                    CanvasAction::None
                }
            }
            KeyCode::Enter => {
                if matches!(self.drag_state, DragState::Card { .. }) {
                    self.drag_state = DragState::None;
                    CanvasAction::StatusMessage("Card dropped".to_string())
                } else {
                    self.run_selected_card()
                }
            }
            KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right => {
                if matches!(self.drag_state, DragState::Card { .. }) {
                    self.move_grabbed_card(code, modifiers.contains(KeyModifiers::SHIFT));
                } else {
                    self.select_card_in_direction(code);
                }
                CanvasAction::None
            }
            KeyCode::Char('+') | KeyCode::Char('=') | KeyCode::Char(']') => self.zoom_in(),
            KeyCode::Char('-') | KeyCode::Char('_') | KeyCode::Char('[') => self.zoom_out(),
            KeyCode::Char('0') => self.reset_zoom(),
            KeyCode::Char('r') if modifiers.is_empty() => {
                self.start_pipeline();
                CanvasAction::StatusMessage("Flow run started!".to_string())
            }
            KeyCode::Char('D') if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => self.delete_flow(),
            KeyCode::Char('d') if modifiers == KeyModifiers::SHIFT => self.delete_flow(),
            KeyCode::Char('l') | KeyCode::Char('c') if modifiers.is_empty() => self.start_linking_or_auto_link(),
            KeyCode::Char('u') | KeyCode::Char('d') if modifiers.is_empty() => {
                if let Some((title, removed)) = self.disconnect_selected() {
                    let msg = if removed {
                        format!("Unlinked right-side cards from [{}].", title)
                    } else {
                        format!("Card [{}] has no right-side connections to unlink.", title)
                    };
                    CanvasAction::StatusMessage(msg)
                } else {
                    CanvasAction::StatusMessage(
                        "No card selected. Select a card to unlink its right-side cards.".to_string(),
                    )
                }
            }
            KeyCode::F(3) => {
                self.start_renaming_flow();
                CanvasAction::StatusMessage(format!(
                    "Renaming flow [{}]: type new name, press <Enter> to save, <Esc> to cancel",
                    self.flow_name
                ))
            }
            KeyCode::F(2) if modifiers == KeyModifiers::SHIFT => {
                self.start_renaming_flow();
                CanvasAction::StatusMessage(format!(
                    "Renaming flow [{}]: type new name, press <Enter> to save, <Esc> to cancel",
                    self.flow_name
                ))
            }
            KeyCode::F(2) => {
                let msg = if self.start_renaming_selected() {
                    "Type new card name, press <Enter> to save, <Esc> to cancel"
                } else {
                    "Select a card to rename"
                };
                CanvasAction::StatusMessage(msg.to_string())
            }
            KeyCode::Char('e') | KeyCode::Char('E') => {
                let msg = if self.start_editing_selected() {
                    super::editing::EDIT_CARD_STATUS
                } else {
                    "Select a card to edit."
                };
                CanvasAction::StatusMessage(msg.to_string())
            }
            KeyCode::Char('n') if modifiers.is_empty() => {
                let (_, inside_loop) = self.add_custom_card_for_context();
                CanvasAction::StatusMessage(
                    if inside_loop { "Added inner card to Loop" } else { "Added new card" }.to_string(),
                )
            }
            KeyCode::Char('m') if modifiers.is_empty() => {
                let msg = if self.add_inner_card_for_selection().is_some() {
                    "Added inner card to Loop"
                } else {
                    "Select a Loop card to add an inner card."
                };
                CanvasAction::StatusMessage(msg.to_string())
            }
            KeyCode::Char('N') if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => CanvasAction::NewFlow,
            KeyCode::Char('F') if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT => CanvasAction::SwitchFlow,
            KeyCode::Char('x') | KeyCode::Delete if modifiers.is_empty() => match self.try_delete_selected() {
                Ok(msg) | Err(msg) => CanvasAction::StatusMessage(msg),
            },
            KeyCode::Char('a') if modifiers.is_empty() => self.rearrange_cards(),
            KeyCode::Char('k') if modifiers.is_empty() => self
                .toggle_selected_card_kind()
                .map(|kind| {
                    let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                    CanvasAction::StatusMessage(format!(
                        "Card [{}] kind set to {}",
                        title,
                        kind.status_display()
                    ))
                })
                .unwrap_or(CanvasAction::None),
            KeyCode::Char('f') if modifiers.is_empty() => self.set_kind_or_add_card(CardKind::Loop, "Loop"),
            KeyCode::Char('i') | KeyCode::Char('o') if modifiers.is_empty() => {
                self.set_kind_or_add_card(CardKind::Condition, "If")
            }
            KeyCode::Char('t') if modifiers.is_empty() => self
                .toggle_selected_payload_kind()
                .map(|payload| {
                    let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                    CanvasAction::StatusMessage(format!(
                        "Card [{}] payload set to {}",
                        title,
                        payload.label()
                    ))
                })
                .unwrap_or(CanvasAction::None),
            KeyCode::Char('C') => self
                .toggle_selected_schedule()
                .map(|sched| {
                    let title = self.selected_card().map(|c| c.title.as_str()).unwrap_or("Card");
                    let msg = match sched {
                        Some(cron) => format!("Card [{}] scheduled: {}", title, cron),
                        None => format!("Card [{}] schedule disabled", title),
                    };
                    CanvasAction::StatusMessage(msg)
                })
                .unwrap_or(CanvasAction::None),
            _ => CanvasAction::None,
        }
    }
}
