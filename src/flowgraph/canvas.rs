use std::collections::HashSet;

use crate::flow_canvas::card::{ExecutionKind, FlowCard};
use crate::flow_canvas::edge::FlowEdge;
use crate::flow_canvas::engine::AgentFlowCanvas;

use super::{FlowGraph, FlowGraphNode};

const MAX_CANVAS_NODES: usize = 40;

pub fn format_node_details(node: &FlowGraphNode) -> String {
    let role = match (node.is_entrypoint, node.is_exitpoint) {
        (true, true) => "ENTRYPOINT + EXITPOINT",
        (true, false) => "ENTRYPOINT",
        (false, true) => "EXITPOINT",
        (false, false) => "MODULE",
    };
    let join_or_none = |items: &[String]| {
        if items.is_empty() {
            "none".to_string()
        } else {
            items.join(", ")
        }
    };
    format!(
        "{} [{}] ({}, {} lines)\nFunctions ({}): {}\nVariables ({}): {}\nTypes ({}): {}\nIncoming ({}): {}\nOutgoing ({}): {}",
        node.file,
        role,
        node.language,
        node.lines,
        node.functions.len(),
        join_or_none(&node.functions),
        node.variables.len(),
        join_or_none(&node.variables),
        node.types.len(),
        join_or_none(&node.types),
        node.incoming.len(),
        join_or_none(&node.incoming),
        node.outgoing.len(),
        join_or_none(&node.outgoing),
    )
}

impl FlowGraph {
    /// Projects this graph onto VIMAI's interactive `AgentFlowCanvas`.
    pub fn to_flow_canvas(&self) -> AgentFlowCanvas {
        let mut canvas = AgentFlowCanvas::new_empty();
        canvas.is_code_graph = true;
        canvas.flow_name = format!(
            "{} files · {} links",
            self.nodes.len(),
            self.edges.len(),
        );

        let mut ranked: Vec<&FlowGraphNode> = self.nodes.iter().collect();
        ranked.sort_by_key(|n| {
            let role_bonus = if n.is_entrypoint {
                1000
            } else if n.is_exitpoint {
                200
            } else {
                0
            };
            std::cmp::Reverse(
                role_bonus + n.incoming.len() * 2 + n.outgoing.len() + n.functions.len(),
            )
        });
        let shown: Vec<&FlowGraphNode> = ranked.into_iter().take(MAX_CANVAS_NODES).collect();
        let shown_ids: HashSet<&str> = shown.iter().map(|n| n.id.as_str()).collect();

        for (i, node) in shown.iter().enumerate() {
            let role_label = match (node.is_entrypoint, node.is_exitpoint) {
                (true, true) => "ENTRY/EXIT",
                (true, false) => "ENTRY",
                (false, true) => "EXIT",
                (false, false) => "",
            };
            let kind = if node.is_entrypoint {
                ExecutionKind::Sequential
            } else {
                ExecutionKind::Parallel
            };
            let icon = if node.is_entrypoint {
                "▶"
            } else if node.is_exitpoint {
                "■"
            } else {
                "◈"
            };
            let summary = if node.functions.is_empty() {
                format!("{} lines", node.lines)
            } else {
                format!(
                    "fn {}",
                    node.functions
                        .iter()
                        .take(3)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
            let meta = format!(
                "{} · {}L · {}→{}",
                node.language,
                node.lines,
                node.incoming.len(),
                node.outgoing.len()
            );
            let mut card = FlowCard::new(
                node.id.clone(),
                node.label.clone(),
                role_label,
                icon,
                kind,
                meta,
                summary,
                3 + ((i % 4) as u16) * 34,
                3 + ((i / 4) as u16) * 9,
            );
            card.files = vec![node.file.clone()];
            card.prompt = node.file.clone();
            card.response = format_node_details(node);
            canvas.cards.push(card);
        }

        for (i, edge) in self.edges.iter().enumerate() {
            if shown_ids.contains(edge.from.as_str()) && shown_ids.contains(edge.to.as_str()) {
                canvas
                    .edges
                    .push(FlowEdge::new(format!("cg_{}", i), &edge.from, &edge.to));
            }
        }
        canvas.selected_card_id = canvas.cards.first().map(|c| c.id.clone());
        canvas.rearrange_cards();
        canvas
    }
}
