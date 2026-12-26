mod canvas;
pub mod html;
mod imports;
mod parser;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;

use crate::shared::walk_workspace_files;

pub use canvas::format_node_details;
use imports::resolve_import_target;
use parser::{extract_identifier_tokens, extract_symbols, is_generic_symbol, lang_for_path};

pub const FLOWGRAPH_DIR: &str = "flowgraph";
pub const FLOWGRAPH_JSON: &str = "graph.json";
pub const FLOWGRAPH_HTML: &str = "index.html";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowGraphNode {
    pub id: String,
    pub label: String,
    pub file: String,
    pub language: String,
    pub functions: Vec<String>,
    pub variables: Vec<String>,
    pub types: Vec<String>,
    pub imports: Vec<String>,
    pub incoming: Vec<String>,
    pub outgoing: Vec<String>,
    pub is_entrypoint: bool,
    pub is_exitpoint: bool,
    pub entry_reason: Option<String>,
    pub exit_reason: Option<String>,
    pub lines: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowGraphEdge {
    pub from: String,
    pub to: String,
    pub kind: String,
    pub symbols: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowGraph {
    pub root: String,
    pub generated_at_utc: String,
    pub entrypoints: Vec<String>,
    pub exitpoints: Vec<String>,
    pub nodes: Vec<FlowGraphNode>,
    pub edges: Vec<FlowGraphEdge>,
}

/// Scans `root`, builds the full dependency/symbol graph, and writes `flowgraph/graph.json` and `flowgraph/index.html`.
pub fn generate_flow_graph(root: &Path) -> Result<FlowGraph, String> {
    let graph = build_flow_graph(root);
    let out_dir = root.join(FLOWGRAPH_DIR);
    fs::create_dir_all(&out_dir)
        .map_err(|e| format!("Failed to create '{}': {}", out_dir.display(), e))?;
    let json = serde_json::to_string_pretty(&graph)
        .map_err(|e| format!("Failed to serialize flow graph: {}", e))?;
    fs::write(out_dir.join(FLOWGRAPH_JSON), json)
        .map_err(|e| format!("Failed to write graph.json: {}", e))?;
    fs::write(
        out_dir.join(FLOWGRAPH_HTML),
        html::render_flow_graph_html(&graph),
    )
    .map_err(|e| format!("Failed to write index.html: {}", e))?;
    Ok(graph)
}

pub fn load_flow_graph(root: &Path) -> Result<FlowGraph, String> {
    let path = root.join(FLOWGRAPH_DIR).join(FLOWGRAPH_JSON);
    let content = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read '{}': {}", path.display(), e))?;
    serde_json::from_str(&content)
        .map_err(|e| format!("Invalid flow graph JSON '{}': {}", path.display(), e))
}

/// Builds an in-memory `FlowGraph` across Rust, Python, JS/TS, and Go files under `root`.
pub fn build_flow_graph(root: &Path) -> FlowGraph {
    let mut nodes: Vec<FlowGraphNode> = Vec::new();
    let mut tokens_by_file: HashMap<String, HashSet<String>> = HashMap::new();
    let mut exit_sinks: HashSet<String> = HashSet::new();
    let mut main_files: HashSet<String> = HashSet::new();

    for path in walk_workspace_files(root, 12, false) {
        let Some(lang) = lang_for_path(&path) else {
            continue;
        };
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if rel.starts_with("tests/") || rel.starts_with("flowgraph/") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let parsed = extract_symbols(lang, &content);
        if parsed.has_main {
            main_files.insert(rel.clone());
        }
        if parsed.has_exit_sink {
            exit_sinks.insert(rel.clone());
        }
        let label = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&rel)
            .to_string();
        nodes.push(FlowGraphNode {
            id: rel.clone(),
            label,
            file: rel.clone(),
            language: lang.to_string(),
            functions: parsed.functions,
            variables: parsed.variables,
            types: parsed.types,
            imports: parsed.imports,
            incoming: Vec::new(),
            outgoing: Vec::new(),
            is_entrypoint: false,
            is_exitpoint: false,
            entry_reason: None,
            exit_reason: None,
            lines: content.lines().count(),
        });
        tokens_by_file.insert(rel, extract_identifier_tokens(lang, &content));
    }
    nodes.sort_by(|a, b| a.id.cmp(&b.id));

    let known_ids: HashSet<String> = nodes.iter().map(|n| n.id.clone()).collect();
    let mut edge_map: HashMap<(String, String), (String, BTreeSet<String>)> = HashMap::new();

    for node in &nodes {
        for imp in &node.imports {
            if let Some(target) = resolve_import_target(&node.id, imp, &known_ids) {
                let entry = edge_map
                    .entry((node.id.clone(), target))
                    .or_insert_with(|| ("import".to_string(), BTreeSet::new()));
                entry.1.insert(imp.clone());
            }
        }
    }

    let mut sym_owners: HashMap<String, Vec<String>> = HashMap::new();
    for node in &nodes {
        for sym in node.functions.iter().chain(node.types.iter()) {
            if !is_generic_symbol(sym) {
                sym_owners
                    .entry(sym.clone())
                    .or_default()
                    .push(node.id.clone());
            }
        }
    }
    let unique_syms: Vec<(String, String)> = sym_owners
        .into_iter()
        .filter_map(|(sym, owners)| (owners.len() == 1).then(|| (sym, owners[0].clone())))
        .collect();
    for (id, file_tokens) in &tokens_by_file {
        for (sym, owner) in &unique_syms {
            if owner != id && file_tokens.contains(sym.as_str()) {
                let entry = edge_map
                    .entry((id.clone(), owner.clone()))
                    .or_insert_with(|| ("call".to_string(), BTreeSet::new()));
                if entry.1.len() < 8 {
                    entry.1.insert(sym.clone());
                }
            }
        }
    }

    let mut edges: Vec<FlowGraphEdge> = edge_map
        .into_iter()
        .map(|((from, to), (kind, symbols))| FlowGraphEdge {
            from,
            to,
            kind,
            symbols: symbols.into_iter().collect(),
        })
        .collect();
    edges.sort_by(|a, b| (&a.from, &a.to).cmp(&(&b.from, &b.to)));

    let node_idx: HashMap<String, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.clone(), i))
        .collect();
    for e in &edges {
        if let (Some(&fi), Some(&ti)) = (node_idx.get(&e.from), node_idx.get(&e.to)) {
            if !nodes[fi].outgoing.contains(&e.to) {
                nodes[fi].outgoing.push(e.to.clone());
            }
            if !nodes[ti].incoming.contains(&e.from) {
                nodes[ti].incoming.push(e.from.clone());
            }
        }
    }

    let mut entrypoints = Vec::new();
    let mut exitpoints = Vec::new();
    for node in &mut nodes {
        let base = node.label.as_str();
        if main_files.contains(&node.id) {
            node.is_entrypoint = true;
            node.entry_reason = Some("defines main entrypoint".to_string());
        } else if matches!(base, "lib.rs" | "index.ts" | "index.js" | "app.py" | "__init__.py") {
            node.is_entrypoint = true;
            node.entry_reason = Some("package/module root".to_string());
        } else if node.incoming.is_empty() && !node.outgoing.is_empty() {
            node.is_entrypoint = true;
            node.entry_reason = Some("root node (no incoming links)".to_string());
        }
        if !node.incoming.is_empty() && node.outgoing.is_empty() {
            node.is_exitpoint = true;
            node.exit_reason = Some("leaf node (no outgoing links)".to_string());
        } else if exit_sinks.contains(&node.id) {
            node.is_exitpoint = true;
            node.exit_reason = Some("I/O, server, or process exit sink".to_string());
        }
        if node.is_entrypoint {
            entrypoints.push(node.id.clone());
        }
        if node.is_exitpoint {
            exitpoints.push(node.id.clone());
        }
    }

    FlowGraph {
        root: root
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("workspace")
            .to_string(),
        generated_at_utc: Utc::now().to_rfc3339(),
        entrypoints,
        exitpoints,
        nodes,
        edges,
    }
}
