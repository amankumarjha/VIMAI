use ratatui::layout::Rect;

use super::super::card::{CardKind, CardPayloadKind, CardStatus, FlowCard};
use super::types::CanvasAction;
use super::AgentFlowCanvas;

impl AgentFlowCanvas {
    pub(super) fn handle_card_bar_click(&mut self, rel_x: u16) -> Option<CanvasAction> {
        let card_prefix_len = "Card Bar: ".len() as u16;
        let mut bx = 2u16 + card_prefix_len;
        let is_card_running = self
            .selected_card()
            .map(|c| matches!(c.status, CardStatus::Running { .. }))
            .unwrap_or(false);
        let run_card_label = if is_card_running {
            "Running Card..."
        } else {
            "Run Card (Enter)"
        };
        let mut bottom_actions = vec![
            "Edit (e)",
            "Rename Card (F2)",
            "Delete Card (x)",
            "Kind (k)",
            "Link (l)",
            "Unlink (u)",
            run_card_label,
        ];
        if self.selected_loop_target_id().is_some() {
            bottom_actions.push("+ Inner (m)");
        }
        for (idx, label) in bottom_actions.iter().enumerate() {
            let btn_len = (label.len() + 3) as u16; // "[label] "
            if rel_x >= bx && rel_x < bx + btn_len {
                let action = match idx {
                    0 => {
                        if self.start_editing_selected() {
                            CanvasAction::StatusMessage(super::editing::EDIT_CARD_STATUS.to_string())
                        } else {
                            CanvasAction::StatusMessage("Select a card to edit.".to_string())
                        }
                    }
                    1 => {
                        if self.start_renaming_selected() {
                            CanvasAction::StatusMessage(
                                "Type new card name, press <Enter> to save, <Esc> to cancel"
                                    .to_string(),
                            )
                        } else {
                            CanvasAction::StatusMessage("Select a card to rename.".to_string())
                        }
                    }
                    2 => match self.try_delete_selected() {
                        Ok(_) => {
                            CanvasAction::StatusMessage("Removed card/wire from Canvas".to_string())
                        }
                        Err(err) => CanvasAction::StatusMessage(err),
                    },
                    3 => {
                        if let Some(kind) = self.toggle_selected_card_kind() {
                            let title = self
                                .selected_card()
                                .map(|c| c.title.as_str())
                                .unwrap_or("Card");
                            CanvasAction::StatusMessage(format!(
                                "Card [{}] kind toggled to {}",
                                title,
                                kind.status_display()
                            ))
                        } else {
                            CanvasAction::None
                        }
                    }
                    4 => self.start_linking_or_auto_link(),
                    5 => {
                        if let Some((title, removed)) = self.disconnect_selected() {
                            if removed {
                                CanvasAction::StatusMessage(format!(
                                    "Unlinked right-side cards from [{}].",
                                    title
                                ))
                            } else {
                                CanvasAction::StatusMessage(format!(
                                    "Card [{}] has no right-side connections to unlink.",
                                    title
                                ))
                            }
                        } else {
                            CanvasAction::StatusMessage(
                                "Select a card to unlink its right-side cards.".to_string(),
                            )
                        }
                    }
                    6 => self.run_selected_card(),
                    7 => {
                        if self.add_inner_card_for_selection().is_some() {
                            CanvasAction::StatusMessage("Added inner card to Loop".to_string())
                        } else {
                            CanvasAction::StatusMessage(
                                "Select a Loop card to add an inner card.".to_string(),
                            )
                        }
                    }
                    _ => CanvasAction::None,
                };
                return Some(action);
            }
            bx += btn_len;
        }
        None
    }

    pub(super) fn handle_toolbar_click(
        &mut self,
        rel_x: u16,
        rel_y: u16,
        area: Rect,
    ) -> (Option<CanvasAction>, u16) {
        let (toolbar_buttons, sep_y) = self.toolbar_button_layout(area.width, area.height);
        for (bx, by, text, idx) in toolbar_buttons {
            let btn_w = unicode_width::UnicodeWidthStr::width(text.as_str()) as u16;
            if rel_y == by && rel_x >= bx && rel_x < bx + btn_w + 2 {
                if self.is_code_graph {
                    let action = match idx {
                        0 => CanvasAction::StatusMessage("Flow run started!".to_string()),
                        1 => self.zoom_out(),
                        2 => self.reset_zoom(),
                        3 => self.zoom_in(),
                        4 => self.rearrange_cards(),
                        _ => CanvasAction::None,
                    };
                    return (Some(action), sep_y);
                }
                let action = match idx {
                    0 => {
                        self.start_pipeline();
                        CanvasAction::StatusMessage("Flow run started!".to_string())
                    }
                    1 => {
                        let (_, inside_loop) = self.add_custom_card_for_context();
                        let msg = if inside_loop {
                            "Added inner card to Loop"
                        } else {
                            "Added new card to Flow Canvas"
                        };
                        CanvasAction::StatusMessage(msg.to_string())
                    }
                    2 => {
                        if let Some(kind) = self.set_selected_card_kind(CardKind::Condition) {
                            let title = self
                                .selected_card()
                                .map(|c| c.title.as_str())
                                .unwrap_or("Card");
                            CanvasAction::StatusMessage(format!(
                                "Card [{}] set to {}",
                                title,
                                kind.status_display()
                            ))
                        } else {
                            let id = self.add_condition_card("", CardPayloadKind::Prompt);
                            CanvasAction::StatusMessage(format!("Added If card [{}]", id))
                        }
                    }
                    3 => {
                        if let Some(kind) = self.set_selected_card_kind(CardKind::Loop) {
                            let title = self
                                .selected_card()
                                .map(|c| c.title.as_str())
                                .unwrap_or("Card");
                            CanvasAction::StatusMessage(format!(
                                "Card [{}] set to {}",
                                title,
                                kind.status_display()
                            ))
                        } else {
                            let id = self.add_loop_card("", CardPayloadKind::Prompt);
                            CanvasAction::StatusMessage(format!("Added Loop card [{}]", id))
                        }
                    }
                    4 => self.zoom_in(),
                    5 => self.zoom_out(),
                    6 => self.reset_zoom(),
                    7 => self.rearrange_cards(),
                    8 => self.delete_flow(),
                    _ => CanvasAction::None,
                };
                return (Some(action), sep_y);
            }
        }
        (None, sep_y)
    }
}

pub(super) fn find_clicked_loop_toggle(cards: &[FlowCard], x: u16, y: u16) -> Option<String> {
    for card in cards.iter().rev() {
        if card.is_expanded_loop() {
            if let Some(hit) = find_clicked_loop_toggle(&card.inner_cards, x, y) {
                return Some(hit);
            }
        }
        if let Some((bx, by, bw, _)) = card.loop_toggle_button_rect() {
            if y == by && x >= bx && x < bx + bw {
                return Some(card.id.clone());
            }
        }
    }
    None
}

pub(super) fn find_clicked_output_port(
    cards: &[FlowCard],
    x: u16,
    y: u16,
) -> Option<(String, String, (u16, u16))> {
    for card in cards.iter().rev() {
        if card.is_expanded_loop() {
            if let Some(hit) = find_clicked_output_port(&card.inner_cards, x, y) {
                return Some(hit);
            }
        }
        if card.is_over_output_port(x, y) {
            return Some((card.id.clone(), card.title.clone(), card.output_port_pos()));
        }
    }
    None
}

pub(super) fn find_clicked_card(
    cards: &[FlowCard],
    x: u16,
    y: u16,
) -> Option<(String, bool, (u16, u16))> {
    for card in cards.iter().rev() {
        if card.is_expanded_loop() {
            if let Some(hit) = find_clicked_card(&card.inner_cards, x, y) {
                return Some(hit);
            }
        }
        if card.contains_point(x, y) {
            return Some((
                card.id.clone(),
                card.is_over_header(x, y),
                (x.saturating_sub(card.x), y.saturating_sub(card.y)),
            ));
        }
    }
    None
}

pub(super) fn find_drop_target_card(
    cards: &[FlowCard],
    from_id: &str,
    x: u16,
    y: u16,
) -> Option<(String, String)> {
    for card in cards.iter().rev() {
        if card.is_expanded_loop() {
            if let Some(hit) = find_drop_target_card(&card.inner_cards, from_id, x, y) {
                return Some(hit);
            }
        }
        if card.id != from_id && (card.contains_point(x, y) || card.is_over_input_port(x, y)) {
            return Some((card.id.clone(), card.title.clone()));
        }
    }
    None
}
