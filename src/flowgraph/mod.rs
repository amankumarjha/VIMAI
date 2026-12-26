pub mod html;

use chrono::Utc;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use crate::flow_canvas::card::{ExecutionKind, FlowCard};
use crate::flow_canvas::edge::FlowEdge;
use crate::flow_canvas::engine::AgentFlowCanvas;
use crate::shared::walk_workspace_files;

pub const FLOWGRAPH_DIR: &str = "flowgraph";
pub const FLOWGRAPH_JSON: &str = "graph.json";
pub const FLOWGRAPH_HTML: &str = "index.html";
const MAX_CANVAS_NODES: usize = 40;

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

fn lang_for_path(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_lowercase().as_str() {
        "rs" => Some("rust"),
        "py" => Some("python"),
        "js" | "mjs" | "cjs" | "jsx" => Some("javascript"),
        "ts" | "tsx" => Some("typescript"),
        "go" => Some("go"),
        _ => None,
    }
}

fn rx(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("valid static flowgraph regex"))
}

fn push_unique(vec: &mut Vec<String>, name: String) {
    if !name.is_empty() && !vec.contains(&name) {
        vec.push(name);
    }
}

fn is_generic_symbol(sym: &str) -> bool {
    sym.len() < 4
        || matches!(
            sym,
            "new"
                | "default"
                | "init"
                | "main"
                | "from"
                | "into"
                | "clone"
                | "drop"
                | "parse"
                | "read"
                | "write"
                | "render"
                | "update"
                | "run"
                | "load"
                | "save"
                | "get"
                | "set"
                | "push"
                | "pop"
                | "next"
                | "test"
                | "tests"
                | "help"
                | "close"
                | "open"
                | "clear"
                | "reset"
                | "start"
                | "stop"
                | "build"
                | "check"
                | "handle"
                | "value"
                | "name"
                | "error"
                | "format"
                | "string"
                | "index"
                | "count"
                | "find"
                | "match"
                | "filter"
                | "map"
                | "collect"
        )
}

struct ParsedFile {
    functions: Vec<String>,
    variables: Vec<String>,
    types: Vec<String>,
    imports: Vec<String>,
    has_main: bool,
    has_exit_sink: bool,
}

fn extract_symbols(lang: &str, content: &str) -> ParsedFile {
    static RS_FN: OnceLock<Regex> = OnceLock::new();
    static RS_VAR: OnceLock<Regex> = OnceLock::new();
    static RS_TYPE: OnceLock<Regex> = OnceLock::new();
    static RS_USE: OnceLock<Regex> = OnceLock::new();
    static RS_MOD: OnceLock<Regex> = OnceLock::new();
    static PY_FN: OnceLock<Regex> = OnceLock::new();
    static PY_VAR: OnceLock<Regex> = OnceLock::new();
    static PY_TYPE: OnceLock<Regex> = OnceLock::new();
    static PY_IMP: OnceLock<Regex> = OnceLock::new();
    static JS_FN: OnceLock<Regex> = OnceLock::new();
    static JS_VAR: OnceLock<Regex> = OnceLock::new();
    static JS_TYPE: OnceLock<Regex> = OnceLock::new();
    static JS_IMP: OnceLock<Regex> = OnceLock::new();
    static GO_FN: OnceLock<Regex> = OnceLock::new();
    static GO_VAR: OnceLock<Regex> = OnceLock::new();
    static GO_TYPE: OnceLock<Regex> = OnceLock::new();
    static GO_IMP: OnceLock<Regex> = OnceLock::new();

    let mut out = ParsedFile {
        functions: Vec::new(),
        variables: Vec::new(),
        types: Vec::new(),
        imports: Vec::new(),
        has_main: false,
        has_exit_sink: false,
    };

    let mut in_test_mod = false;
    for line in content.lines() {
        let t = line.trim();
        if t.starts_with("//") || t.starts_with('#') && lang != "rust" {
            continue;
        }
        match lang {
            "rust" => {
                if t == "#[cfg(test)]" {
                    in_test_mod = true;
                }
                if in_test_mod {
                    continue;
                }
                if let Some(c) = rx(&RS_FN, r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)").captures(line) {
                    let name = c[1].to_string();
                    if name == "main" {
                        out.has_main = true;
                    }
                    push_unique(&mut out.functions, name);
                }
                if let Some(c) = rx(&RS_VAR, r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const|static)\s+([A-Za-z_][A-Za-z0-9_]*)").captures(line) {
                    push_unique(&mut out.variables, c[1].to_string());
                }
                if let Some(c) = rx(&RS_TYPE, r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum|trait)\s+([A-Za-z_][A-Za-z0-9_]*)").captures(line) {
                    push_unique(&mut out.types, c[1].to_string());
                }
                if let Some(c) = rx(&RS_USE, r"use\s+((?:crate|super|self)::[A-Za-z0-9_:]+)").captures(line) {
                    push_unique(&mut out.imports, c[1].to_string());
                }
                if let Some(c) = rx(&RS_MOD, r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*;").captures(line) {
                    push_unique(&mut out.imports, format!("mod::{}", &c[1]));
                }
                if t.contains("process::exit") || t.contains("fs::write") || t.contains("Terminal::new") || t.contains("stdout()") {
                    out.has_exit_sink = true;
                }
            }
            "python" => {
                if let Some(c) = rx(&PY_FN, r"^\s*(?:async\s+)?def\s+([A-Za-z_][A-Za-z0-9_]*)").captures(line) {
                    let name = c[1].to_string();
                    if name == "main" {
                        out.has_main = true;
                    }
                    push_unique(&mut out.functions, name);
                }
                if let Some(c) = rx(&PY_VAR, r"^([A-Za-z_][A-Za-z0-9_]*)\s*(?::[^=]+)?=").captures(line) {
                    push_unique(&mut out.variables, c[1].to_string());
                }
                if let Some(c) = rx(&PY_TYPE, r"^\s*class\s+([A-Za-z_][A-Za-z0-9_]*)").captures(line) {
                    push_unique(&mut out.types, c[1].to_string());
                }
                if let Some(c) = rx(&PY_IMP, r"^\s*(?:from\s+([.\w]+)\s+import|import\s+([\w.]+))").captures(line) {
                    let imp = c.get(1).or_else(|| c.get(2)).map(|m| m.as_str().to_string()).unwrap_or_default();
                    push_unique(&mut out.imports, imp);
                }
                if t.contains("__name__") && t.contains("__main__") {
                    out.has_main = true;
                }
                if t.contains("sys.exit") || t.contains("open(") || t.contains("print(") {
                    out.has_exit_sink = true;
                }
            }
            "javascript" | "typescript" => {
                if let Some(c) = rx(&JS_FN, r"(?:export\s+)?(?:async\s+)?function\s+([A-Za-z_$][\w$]*)|(?:export\s+)?(?:const|let)\s+([A-Za-z_$][\w$]*)\s*=\s*(?:async\s*)?(?:\([^)]*\)|[A-Za-z_$][\w$]*)\s*=>").captures(line) {
                    let name = c.get(1).or_else(|| c.get(2)).map(|m| m.as_str().to_string()).unwrap_or_default();
                    if name == "main" {
                        out.has_main = true;
                    }
                    push_unique(&mut out.functions, name);
                }
                if let Some(c) = rx(&JS_VAR, r"^(?:export\s+)?(?:const|let|var)\s+([A-Za-z_$][\w$]*)").captures(line) {
                    let name = c[1].to_string();
                    if !out.functions.contains(&name) {
                        push_unique(&mut out.variables, name);
                    }
                }
                if let Some(c) = rx(&JS_TYPE, r"(?:export\s+)?(?:class|interface|type)\s+([A-Za-z_$][\w$]*)").captures(line) {
                    push_unique(&mut out.types, c[1].to_string());
                }
                if let Some(c) = rx(&JS_IMP, r#"(?:from\s+['"]([^'"]+)['"]|require\(\s*['"]([^'"]+)['"]\s*\))"#).captures(line) {
                    let imp = c.get(1).or_else(|| c.get(2)).map(|m| m.as_str().to_string()).unwrap_or_default();
                    push_unique(&mut out.imports, imp);
                }
                if t.contains("process.exit") || t.contains(".listen(") || t.contains("writeFile") {
                    out.has_exit_sink = true;
                }
            }
            "go" => {
                if let Some(c) = rx(&GO_FN, r"^\s*func\s+(?:\([^)]+\)\s*)?([A-Za-z_][A-Za-z0-9_]*)").captures(line) {
                    let name = c[1].to_string();
                    if name == "main" {
                        out.has_main = true;
                    }
                    push_unique(&mut out.functions, name);
                }
                if let Some(c) = rx(&GO_VAR, r"^\s*(?:var|const)\s+([A-Za-z_][A-Za-z0-9_]*)").captures(line) {
                    push_unique(&mut out.variables, c[1].to_string());
                }
                if let Some(c) = rx(&GO_TYPE, r"^\s*type\s+([A-Za-z_][A-Za-z0-9_]*)").captures(line) {
                    push_unique(&mut out.types, c[1].to_string());
                }
                if let Some(c) = rx(&GO_IMP, r#"^\s*(?:import\s+)?['"]([^'"]+)['"]"#).captures(line) {
                    push_unique(&mut out.imports, c[1].to_string());
                }
                if t.contains("os.Exit") || t.contains("ListenAndServe") {
                    out.has_exit_sink = true;
                }
            }
            _ => {}
        }
    }
    out
}

fn resolve_import_target(from_id: &str, import_raw: &str, known_ids: &HashSet<String>) -> Option<String> {
    let from_dir = Path::new(from_id).parent().unwrap_or_else(|| Path::new(""));
    let candidates: Vec<String> = if let Some(rest) = import_raw.strip_prefix("mod::") {
        let base = if from_dir.as_os_str().is_empty() {
            rest.to_string()
        } else {
            format!("{}/{}", from_dir.to_string_lossy(), rest)
        };
        vec![format!("{}.rs", base), format!("{}/mod.rs", base)]
    } else if let Some(rest) = import_raw.strip_prefix("crate::") {
        let segs: Vec<&str> = rest.split("::").collect();
        let mut cands = Vec::new();
        for len in (1..=segs.len()).rev() {
            let p = segs[..len].join("/");
            cands.push(format!("src/{}.rs", p));
            cands.push(format!("src/{}/mod.rs", p));
        }
        cands
    } else if let Some(rest) = import_raw.strip_prefix("super::") {
        let parent = from_dir.parent().unwrap_or_else(|| Path::new(""));
        let segs: Vec<&str> = rest.split("::").collect();
        let mut cands = Vec::new();
        for len in (1..=segs.len()).rev() {
            let p = segs[..len].join("/");
            let joined = if parent.as_os_str().is_empty() {
                p
            } else {
                format!("{}/{}", parent.to_string_lossy(), p)
            };
            cands.push(format!("{}.rs", joined));
            cands.push(format!("{}/mod.rs", joined));
        }
        cands
    } else if import_raw.starts_with('.') {
        let rel = import_raw.trim_start_matches("./");
        let base = if from_dir.as_os_str().is_empty() {
            rel.replace('.', "/")
        } else {
            let mut dir = from_dir.to_path_buf();
            let mut rem = import_raw;
            while let Some(r) = rem.strip_prefix("../") {
                dir.pop();
                rem = r;
            }
            let r = rem.trim_start_matches("./");
            if dir.as_os_str().is_empty() { r.to_string() } else { format!("{}/{}", dir.to_string_lossy(), r) }
        };
        vec![
            base.clone(),
            format!("{}.py", base),
            format!("{}.ts", base),
            format!("{}.tsx", base),
            format!("{}.js", base),
            format!("{}.jsx", base),
            format!("{}/index.ts", base),
            format!("{}/index.js", base),
        ]
    } else {
        let path_like = import_raw.replace('.', "/");
        vec![format!("{}.py", path_like), format!("{}/__init__.py", path_like)]
    };

    candidates.into_iter().find(|c| c != from_id && known_ids.contains(c))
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
    fs::write(out_dir.join(FLOWGRAPH_HTML), html::render_flow_graph_html(&graph))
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
    let mut contents: HashMap<String, String> = HashMap::new();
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
        contents.insert(rel, content);
    }
    nodes.sort_by(|a, b| a.id.cmp(&b.id));

    let known_ids: HashSet<String> = nodes.iter().map(|n| n.id.clone()).collect();
    let mut edge_map: HashMap<(String, String), (String, BTreeSet<String>)> = HashMap::new();

    // 1. Import / module edges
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

    // 2. Symbol reference edges for uniquely-defined non-generic functions/types
    let mut sym_owners: HashMap<String, Vec<String>> = HashMap::new();
    for node in &nodes {
        for sym in node.functions.iter().chain(node.types.iter()) {
            if !is_generic_symbol(sym) {
                sym_owners.entry(sym.clone()).or_default().push(node.id.clone());
            }
        }
    }
    let unique_syms: Vec<(String, String)> = sym_owners
        .into_iter()
        .filter_map(|(sym, owners)| (owners.len() == 1).then(|| (sym, owners[0].clone())))
        .collect();
    for (id, body) in &contents {
        for (sym, owner) in &unique_syms {
            if owner != id && body.contains(sym.as_str()) {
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
        root: root.file_name().and_then(|n| n.to_str()).unwrap_or("workspace").to_string(),
        generated_at_utc: Utc::now().to_rfc3339(),
        entrypoints,
        exitpoints,
        nodes,
        edges,
    }
}

pub fn format_node_details(node: &FlowGraphNode) -> String {
    let role = match (node.is_entrypoint, node.is_exitpoint) {
        (true, true) => "ENTRYPOINT + EXITPOINT",
        (true, false) => "ENTRYPOINT",
        (false, true) => "EXITPOINT",
        (false, false) => "MODULE",
    };
    let join_or_none = |items: &[String]| {
        if items.is_empty() { "none".to_string() } else { items.join(", ") }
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
        canvas.flow_name = format!(
            "Flow Graph ({} files • {} shown)",
            self.nodes.len(),
            self.nodes.len().min(MAX_CANVAS_NODES)
        );

        let mut ranked: Vec<&FlowGraphNode> = self.nodes.iter().collect();
        ranked.sort_by_key(|n| {
            let role_bonus = if n.is_entrypoint { 1000 } else if n.is_exitpoint { 200 } else { 0 };
            std::cmp::Reverse(role_bonus + n.incoming.len() * 2 + n.outgoing.len() + n.functions.len())
        });
        let shown: Vec<&FlowGraphNode> = ranked.into_iter().take(MAX_CANVAS_NODES).collect();
        let shown_ids: HashSet<&str> = shown.iter().map(|n| n.id.as_str()).collect();

        for (i, node) in shown.iter().enumerate() {
            let badge = match (node.is_entrypoint, node.is_exitpoint) {
                (true, true) => "[ENTRY/EXIT]",
                (true, false) => "[ENTRY]",
                (false, true) => "[EXIT]",
                (false, false) => "[FILE]",
            };
            let kind = if node.is_entrypoint {
                ExecutionKind::Sequential
            } else {
                ExecutionKind::Parallel
            };
            let icon = if node.is_entrypoint { "▶" } else if node.is_exitpoint { "■" } else { "◈" };
            let preview_fns = if node.functions.is_empty() {
                format!("{} lines ({})", node.lines, node.language)
            } else {
                format!("fn: {}", node.functions.iter().take(3).cloned().collect::<Vec<_>>().join(", "))
            };
            let mut card = FlowCard::new(
                node.id.clone(),
                node.label.clone(),
                badge,
                icon,
                kind,
                format!("fn:{} var:{} in:{} out:{}", node.functions.len(), node.variables.len(), node.incoming.len(), node.outgoing.len()),
                preview_fns,
                3 + ((i % 4) as u16) * 34,
                3 + ((i / 4) as u16) * 9,
            );
            card.files = vec![node.file.clone()];
            card.prompt = format!("{} | {}", node.file, badge);
            card.response = format_node_details(node);
            canvas.cards.push(card);
        }

        for (i, edge) in self.edges.iter().enumerate() {
            if shown_ids.contains(edge.from.as_str()) && shown_ids.contains(edge.to.as_str()) {
                canvas.edges.push(FlowEdge::new(format!("cg_{}", i), &edge.from, &edge.to));
            }
        }
        canvas.selected_card_id = canvas.cards.first().map(|c| c.id.clone());
        canvas.rearrange_cards();
        canvas
    }
}
