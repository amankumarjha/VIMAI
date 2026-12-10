use super::AgentFlowCanvas;

const FILE_EXTENSIONS: &[&str] = &[
    "py", "js", "ts", "mjs", "cjs", "jsx", "tsx", "sh", "bash", "rs", "go", "rb", "json", "toml",
    "yaml", "yml", "html", "css", "sql", "c", "cpp", "h", "md", "txt",
];

pub fn is_file_token(token: &str) -> bool {
    let lower = token.to_lowercase();
    if FILE_EXTENSIONS
        .iter()
        .any(|ext| lower.ends_with(&format!(".{}", ext)))
    {
        return true;
    }
    std::path::Path::new(token).exists()
}

pub fn extract_files_from_text(text: &str) -> Vec<String> {
    let mut files = Vec::new();
    let tokens: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .map(|s| {
            s.trim_matches(|p: char| {
                p == '\'' || p == '"' || p == '(' || p == ')' || p == '[' || p == ']' || p == '>' || p == '<'
            })
        })
        .filter(|s| !s.is_empty())
        .collect();

    for token in tokens {
        if is_file_token(token) && !files.contains(&token.to_string()) {
            files.push(token.to_string());
        }
    }
    files
}

pub fn is_only_files(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.is_empty() {
        return false;
    }
    words.iter().all(|w| {
        let clean = w.trim_matches(|c: char| c == ',' || c == ';' || c == '\'' || c == '"');
        is_file_token(clean)
    })
}

fn next_cycled_file(files: &[String], current: &str) -> usize {
    match files.iter().position(|f| f == current) {
        Some(i) => (i + 1) % files.len(),
        None => 0,
    }
}

impl AgentFlowCanvas {
    pub fn scan_workspace_files() -> Vec<String> {
        let mut files = Vec::new();

        if let Ok(entries) = std::fs::read_dir(".") {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                    if !fname.starts_with('.') {
                        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                            if FILE_EXTENSIONS.contains(&ext) {
                                files.push(fname.to_string());
                            }
                        }
                    }
                }
            }
        }
        files.sort();
        if files.is_empty() {
            files = vec![
                "script.py".to_string(),
                "server.js".to_string(),
                "index.ts".to_string(),
                "run.sh".to_string(),
            ];
        }
        files
    }

    pub fn cycle_file_or_toggle(&mut self) {
        let files = Self::scan_workspace_files();
        if files.is_empty() {
            return;
        }

        let input = self.edit_input.trim_start();
        if input.is_empty() {
            self.edit_input = format!("Run {}", files[0]);
            return;
        }

        if let Some(rest) = input.strip_prefix("Run ") {
            let tokens: Vec<&str> = rest.split_whitespace().collect();
            if self.edit_input.ends_with(' ') {
                let next_file = files
                    .iter()
                    .find(|f| !tokens.contains(&f.as_str()))
                    .unwrap_or(&files[0]);
                self.edit_input = format!("Run {} {}", rest.trim(), next_file);
            } else if tokens.is_empty() {
                self.edit_input = format!("Run {}", files[0]);
            } else {
                let next_idx = next_cycled_file(&files, tokens[tokens.len() - 1]);
                let prefix = if tokens.len() > 1 {
                    format!("Run {} ", tokens[..tokens.len() - 1].join(" "))
                } else {
                    "Run ".to_string()
                };
                self.edit_input = format!("{}{}", prefix, files[next_idx]);
            }
        } else if is_only_files(input) {
            let next_idx = next_cycled_file(&files, input);
            self.edit_input = format!("Run {}", files[next_idx]);
        } else if self.edit_input.ends_with(' ') {
            self.edit_input.push_str(&files[0]);
        } else {
            let words: Vec<&str> = self.edit_input.split_whitespace().collect();
            if let Some(last) = words.last() {
                if is_file_token(last) {
                    let next_idx = next_cycled_file(&files, last);
                    let prefix = words[..words.len() - 1].join(" ");
                    if prefix.is_empty() {
                        self.edit_input = format!("Run {}", files[next_idx]);
                    } else {
                        self.edit_input = format!("{} {}", prefix, files[next_idx]);
                    }
                } else {
                    self.edit_input.push(' ');
                    self.edit_input.push_str(&files[0]);
                }
            }
        }
    }
}
