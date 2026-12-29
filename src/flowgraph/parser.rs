use regex::Regex;
use std::collections::HashSet;
use std::path::Path;
use std::sync::OnceLock;

pub(super) struct ParsedFile {
    pub(super) functions: Vec<String>,
    pub(super) variables: Vec<String>,
    pub(super) types: Vec<String>,
    pub(super) imports: Vec<String>,
    pub(super) has_main: bool,
    pub(super) has_exit_sink: bool,
}

pub(super) fn lang_for_path(path: &Path) -> Option<&'static str> {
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

pub(super) fn is_generic_symbol(sym: &str) -> bool {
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

/// Strips line comments and simple quoted strings so symbol-edge detection avoids comment/string noise.
pub(super) fn extract_identifier_tokens(lang: &str, content: &str) -> HashSet<String> {
    let mut tokens = HashSet::new();
    let mut in_test_mod = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if lang == "rust" && trimmed == "#[cfg(test)]" {
            in_test_mod = true;
        }
        if in_test_mod {
            continue;
        }
        let comment_marker = if lang == "python" { "#" } else { "//" };
        let code_part = line.split(comment_marker).next().unwrap_or("");
        let mut in_quote: Option<char> = None;
        let mut escaped = false;
        let mut ident = String::new();
        for ch in code_part.chars() {
            if let Some(q) = in_quote {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    in_quote = None;
                }
                continue;
            }
            if ch == '"' || (ch == '\'' && lang != "rust") {
                if !ident.is_empty() {
                    tokens.insert(std::mem::take(&mut ident));
                }
                in_quote = Some(ch);
                continue;
            }
            if ch.is_ascii_alphanumeric() || ch == '_' {
                ident.push(ch);
            } else if !ident.is_empty() {
                tokens.insert(std::mem::take(&mut ident));
            }
        }
        if !ident.is_empty() {
            tokens.insert(ident);
        }
    }
    tokens
}

pub(super) fn extract_symbols(lang: &str, content: &str) -> ParsedFile {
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
                    if name == "main" { out.has_main = true; }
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
                    if name == "main" { out.has_main = true; }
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
                if t.contains("__name__") && t.contains("__main__") { out.has_main = true; }
                if t.contains("sys.exit") || t.contains("open(") || t.contains("print(") { out.has_exit_sink = true; }
            }
            "javascript" | "typescript" => {
                if let Some(c) = rx(&JS_FN, r"(?:export\s+)?(?:async\s+)?function\s+([A-Za-z_$][\w$]*)|(?:export\s+)?(?:const|let)\s+([A-Za-z_$][\w$]*)\s*=\s*(?:async\s*)?(?:\([^)]*\)|[A-Za-z_$][\w$]*)\s*=>").captures(line) {
                    let name = c.get(1).or_else(|| c.get(2)).map(|m| m.as_str().to_string()).unwrap_or_default();
                    if name == "main" { out.has_main = true; }
                    push_unique(&mut out.functions, name);
                }
                if let Some(c) = rx(&JS_VAR, r"^(?:export\s+)?(?:const|let|var)\s+([A-Za-z_$][\w$]*)").captures(line) {
                    let name = c[1].to_string();
                    if !out.functions.contains(&name) { push_unique(&mut out.variables, name); }
                }
                if let Some(c) = rx(&JS_TYPE, r"(?:export\s+)?(?:class|interface|type)\s+([A-Za-z_$][\w$]*)").captures(line) {
                    push_unique(&mut out.types, c[1].to_string());
                }
                if let Some(c) = rx(&JS_IMP, r#"(?:from\s+['"]([^'"]+)['"]|require\(\s*['"]([^'"]+)['"]\s*\))"#).captures(line) {
                    let imp = c.get(1).or_else(|| c.get(2)).map(|m| m.as_str().to_string()).unwrap_or_default();
                    push_unique(&mut out.imports, imp);
                }
                if t.contains("process.exit") || t.contains(".listen(") || t.contains("writeFile") { out.has_exit_sink = true; }
            }
            "go" => {
                if let Some(c) = rx(&GO_FN, r"^\s*func\s+(?:\([^)]+\)\s*)?([A-Za-z_][A-Za-z0-9_]*)").captures(line) {
                    let name = c[1].to_string();
                    if name == "main" { out.has_main = true; }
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
                if t.contains("os.Exit") || t.contains("ListenAndServe") { out.has_exit_sink = true; }
            }
            _ => {}
        }
    }
    out
}
