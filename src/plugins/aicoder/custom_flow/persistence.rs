use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

use crate::flow_canvas::card::FlowCard;
use crate::flow_canvas::edge::FlowEdge;
use crate::flow_canvas::engine::AgentFlowCanvas;
use crate::flow_canvas::loop_container::{
    collect_all_cards_flat, normalize_legacy_default_titles, sanitize_edges_recursive,
};

use super::AddFlowWorkflow;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedFlowData {
    pub name: String,
    pub created_at_utc: String,
    pub updated_at_utc: String,
    pub cards: Vec<FlowCard>,
    pub edges: Vec<FlowEdge>,
}

#[derive(Debug, Clone)]
pub struct SavedFlowSummary {
    pub filename: String,
    pub display_name: String,
    pub path: PathBuf,
    pub card_count: usize,
    pub edge_count: usize,
    pub created_at_utc: String,
}

fn generate_unique_flow_filename(dir: &Path) -> String {
    let base_ts = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let mut filename = format!("flow_{}.json", base_ts);
    let mut counter = 1;
    while dir.join(&filename).exists() {
        filename = format!("flow_{}_{}.json", base_ts, counter);
        counter += 1;
    }
    filename
}

impl AddFlowWorkflow {
    pub fn set_cwd(&mut self, cwd: &Path) {
        self.cwd = Some(cwd.to_path_buf());
        self.refresh_saved_flows();
        if self.current_flow_filename.is_none() {
            if let Some(first) = self.saved_flows.first() {
                let fname = first.filename.clone();
                self.switch_to_flow(&fname);
            } else {
                self.current_flow_filename = Some(generate_unique_flow_filename(&self.flows_dir()));
            }
        }
    }

    pub fn flows_dir(&self) -> PathBuf {
        match self.cwd {
            Some(ref cwd) => cwd.join("flows"),
            None => PathBuf::from("flows"),
        }
    }

    pub fn refresh_saved_flows(&mut self) {
        let dir = self.flows_dir();
        let mut list = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                    if !fname.starts_with('.') && fname.ends_with(".json") {
                        if let Ok(content) = std::fs::read_to_string(&path) {
                            if let Ok(data) = serde_json::from_str::<SavedFlowData>(&content) {
                                if data.cards.is_empty() {
                                    let _ = std::fs::remove_file(&path);
                                    continue;
                                }
                                list.push(SavedFlowSummary {
                                    filename: fname.to_string(),
                                    display_name: data
                                        .name
                                        .strip_suffix(".json")
                                        .unwrap_or(&data.name)
                                        .to_string(),
                                    path: path.clone(),
                                    card_count: data.cards.len(),
                                    edge_count: data.edges.len(),
                                    created_at_utc: data.created_at_utc,
                                });
                            }
                        }
                    }
                }
            }
        }
        list.sort_by(|a, b| b.filename.cmp(&a.filename));
        self.saved_flows = list;
    }

    pub fn autosave(&mut self) {
        let dir = self.flows_dir();

        if self.canvas.cards.is_empty() {
            if let Some(ref fname) = self.current_flow_filename {
                let file_path = dir.join(fname);
                if file_path.exists() {
                    if let Err(err) = std::fs::remove_file(&file_path) {
                        self.status = format!("Failed to remove empty flow '{}': {}", fname, err);
                    }
                }
            }
            self.refresh_saved_flows();
            return;
        }

        if let Err(err) = std::fs::create_dir_all(&dir) {
            self.status = format!("Failed to create flows dir '{}': {}", dir.display(), err);
            return;
        }

        let fname = if let Some(ref name) = self.current_flow_filename {
            name.clone()
        } else {
            let generated = generate_unique_flow_filename(&dir);
            self.current_flow_filename = Some(generated.clone());
            generated
        };

        let file_path = dir.join(&fname);
        let now_utc = chrono::Utc::now().to_rfc3339();
        let existing_created = std::fs::read_to_string(&file_path)
            .ok()
            .and_then(|old_json| serde_json::from_str::<SavedFlowData>(&old_json).ok())
            .map(|old_data| old_data.created_at_utc);
        let created_at_utc = existing_created.unwrap_or_else(|| now_utc.clone());

        let persisted_name = {
            let trimmed = self.canvas.flow_name.trim();
            if trimmed.is_empty() {
                fname.strip_suffix(".json").unwrap_or(&fname).to_string()
            } else {
                trimmed.to_string()
            }
        };

        let data = SavedFlowData {
            name: persisted_name,
            created_at_utc,
            updated_at_utc: now_utc,
            cards: self.canvas.cards.clone(),
            edges: self.canvas.edges.clone(),
        };

        match serde_json::to_string_pretty(&data) {
            Ok(json_str) => {
                if let Err(err) = std::fs::write(&file_path, json_str) {
                    self.status = format!("Failed to save flow '{}': {}", fname, err);
                }
            }
            Err(err) => {
                self.status = format!("Failed to serialize flow '{}': {}", fname, err);
            }
        }

        self.refresh_saved_flows();
    }

    pub fn new_flow(&mut self) -> String {
        self.autosave();
        self.canvas = AgentFlowCanvas::new_with_default_tasks();
        self.prompt_input.clear();
        self.prompt_cursor = 0;
        self.last_execution_result = None;

        let filename = generate_unique_flow_filename(&self.flows_dir());
        self.current_flow_filename = Some(filename.clone());

        self.sync_prompt_from_selected();
        self.autosave();
        self.status = format!("Started new flow [{}]", filename);
        filename
    }

    pub fn switch_to_flow(&mut self, filename: &str) -> bool {
        self.autosave();
        let file_path = self.flows_dir().join(filename);
        if let Ok(content) = std::fs::read_to_string(&file_path) {
            if let Ok(data) = serde_json::from_str::<SavedFlowData>(&content) {
                self.canvas.cards = data.cards;
                self.canvas.edges = data.edges;
                let restored_name = data
                    .name
                    .trim()
                    .strip_suffix(".json")
                    .unwrap_or(data.name.trim())
                    .to_string();
                if !restored_name.is_empty() {
                    self.canvas.flow_name = restored_name;
                }
                normalize_legacy_default_titles(&mut self.canvas.cards);
                self.canvas.ensure_loop_containers();
                sanitize_edges_recursive(&mut self.canvas.cards, &mut self.canvas.edges);
                let mut flat = Vec::new();
                collect_all_cards_flat(&self.canvas.cards, &mut flat);
                self.canvas.next_card_counter = flat
                    .iter()
                    .filter_map(|c| c.id.strip_prefix("custom_").and_then(|s| s.parse::<usize>().ok()))
                    .max()
                    .unwrap_or(flat.len());
                self.canvas.cancel_rename();
                self.canvas.cancel_rename_flow();
                self.canvas.cancel_edit();
                self.canvas.cancel_linking();
                self.canvas.drag_state = crate::flow_canvas::DragState::None;
                self.canvas.scroll_x = 0;
                self.canvas.scroll_y = 0;
                self.canvas.is_running = false;
                self.canvas.finalize_graph_change();
                self.canvas.selected_card_id = self.canvas.cards.first().map(|c| c.id.clone());
                self.current_flow_filename = Some(filename.to_string());
                self.status = format!("Loaded flow [{}]", filename);
                self.sync_prompt_from_selected();
                self.refresh_saved_flows();
                return true;
            }
        }
        false
    }

    pub fn rename_flow(&mut self, old_name: &str, new_name: &str) -> Option<String> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return None;
        }

        let dir = self.flows_dir();
        let old_clean = if old_name.ends_with(".json") {
            old_name.to_string()
        } else {
            format!("{}.json", old_name)
        };
        let new_clean = if trimmed.ends_with(".json") {
            trimmed.to_string()
        } else {
            format!("{}.json", trimmed)
        };
        let display_name = trimmed.strip_suffix(".json").unwrap_or(trimmed).to_string();

        let old_path = dir.join(&old_clean);
        let new_path = dir.join(&new_clean);
        if old_path.exists() && old_clean != new_clean {
            if let Err(err) = std::fs::rename(&old_path, &new_path) {
                self.status = format!("Failed to rename flow '{}': {}", old_clean, err);
                return None;
            }
        }

        self.canvas.flow_name = display_name.clone();
        if self.current_flow_filename.as_deref() == Some(old_name)
            || self.current_flow_filename.as_deref() == Some(&old_clean)
            || self.current_flow_filename.is_none()
        {
            self.current_flow_filename = Some(new_clean);
        }

        self.autosave();
        self.refresh_saved_flows();
        self.status = format!("Renamed flow to [{}]", display_name);
        Some(display_name)
    }

    fn cycle_flow_by(&mut self, forward: bool) -> Option<String> {
        self.refresh_saved_flows();
        if self.saved_flows.is_empty() {
            return None;
        }
        let len = self.saved_flows.len();
        let cur_idx = self
            .saved_flows
            .iter()
            .position(|f| self.current_flow_filename.as_deref() == Some(&f.filename));
        let target_idx = match cur_idx {
            Some(idx) if forward => (idx + 1) % len,
            Some(0) => len.saturating_sub(1),
            Some(idx) => idx - 1,
            None => 0,
        };
        let target_fname = self.saved_flows[target_idx].filename.clone();
        self.switch_to_flow(&target_fname).then_some(target_fname)
    }

    pub fn cycle_flow(&mut self) -> Option<String> {
        self.cycle_flow_by(true)
    }

    pub fn cycle_prev_flow(&mut self) -> Option<String> {
        self.cycle_flow_by(false)
    }
}
