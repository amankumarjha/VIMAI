pub mod input;
pub mod render;

use crossterm::event::{KeyCode, KeyModifiers};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use crate::config::Config;
use crate::plugins::{SidebarCommand, SidebarPlugin};
use crate::shared::walk_workspace_files;
use crate::ui::icons::ICON_SEARCH;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchRowAction {
    SelectSearchInput,
    SelectReplaceInput,
    ToggleCaseInsensitive,
    ToggleWholeWord,
    ToggleCaseOrWord,
    Separator,
    OpenResult(usize),
    Message,
}

#[derive(Debug, Clone)]
pub struct SearchResult {
    pub file: PathBuf,
    pub line_number: usize,
    pub line_text: String,
}

struct SearchReplaceOutcome {
    occurrences: usize,
    files_modified: usize,
    write_errors: usize,
    results: Vec<SearchResult>,
}

fn build_search_regex_for(
    query: &str,
    case_insensitive: bool,
    whole_word: bool,
) -> Option<regex::Regex> {
    if query.is_empty() {
        return None;
    }
    let regex_pattern = if whole_word {
        format!(r"\b{}\b", regex::escape(query))
    } else {
        regex::escape(query)
    };
    let mut builder = regex::RegexBuilder::new(&regex_pattern);
    builder.case_insensitive(case_insensitive);
    builder.build().ok()
}

fn run_search_in_roots(
    roots: &[PathBuf],
    query: &str,
    case_insensitive: bool,
    whole_word: bool,
) -> Vec<SearchResult> {
    let mut results = Vec::new();
    let Some(re) = build_search_regex_for(query, case_insensitive, whole_word) else {
        return results;
    };

    let mut seen_files = HashSet::new();
    for root in roots {
        for path in walk_workspace_files(root, 10, false) {
            if !seen_files.insert(path.clone()) {
                continue;
            }
            if let Ok(content) = fs::read_to_string(&path) {
                for (idx, line) in content.lines().enumerate() {
                    if re.is_match(line) {
                        results.push(SearchResult {
                            file: path.clone(),
                            line_number: idx + 1,
                            line_text: line.trim().to_string(),
                        });
                        if results.len() >= 300 {
                            return results;
                        }
                    }
                }
            }
        }
    }
    results
}

fn run_replace_in_roots(
    roots: &[PathBuf],
    query: &str,
    replacement: &str,
    case_insensitive: bool,
    whole_word: bool,
) -> SearchReplaceOutcome {
    let Some(re) = build_search_regex_for(query, case_insensitive, whole_word) else {
        return SearchReplaceOutcome {
            occurrences: 0,
            files_modified: 0,
            write_errors: 0,
            results: Vec::new(),
        };
    };

    let mut occurrences = 0usize;
    let mut files_modified = 0usize;
    let mut write_errors = 0usize;
    let mut seen_files = HashSet::new();

    for root in roots {
        for path in walk_workspace_files(root, 10, false) {
            if !seen_files.insert(path.clone()) {
                continue;
            }
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            let count = re.find_iter(&content).count();
            if count == 0 {
                continue;
            }
            let replaced = re.replace_all(&content, regex::NoExpand(replacement));
            if fs::write(&path, replaced.as_ref()).is_ok() {
                occurrences += count;
                files_modified += 1;
            } else {
                write_errors += 1;
            }
        }
    }

    let results = run_search_in_roots(roots, query, case_insensitive, whole_word);
    SearchReplaceOutcome {
        occurrences,
        files_modified,
        write_errors,
        results,
    }
}

pub struct SearchPlugin {
    pub cwd: PathBuf,
    pub roots: Vec<PathBuf>,
    pub query: String,
    pub replacement: String,
    pub case_insensitive: bool,
    pub whole_word: bool,
    pub selected: usize,
    pub results: Vec<SearchResult>,
    pub row_actions: Mutex<Vec<SearchRowAction>>,
    async_io: bool,
    in_flight_replace: bool,
    job_tx: std::sync::mpsc::Sender<SearchReplaceOutcome>,
    job_rx: std::sync::mpsc::Receiver<SearchReplaceOutcome>,
    pending_commands: Vec<SidebarCommand>,
}

impl SearchPlugin {
    pub fn new(cwd: &Path) -> Self {
        let (job_tx, job_rx) = std::sync::mpsc::channel();
        Self {
            cwd: cwd.to_path_buf(),
            roots: vec![cwd.to_path_buf()],
            query: String::new(),
            replacement: String::new(),
            case_insensitive: true,
            whole_word: false,
            selected: 0,
            results: Vec::new(),
            row_actions: Mutex::new(Vec::new()),
            async_io: false,
            in_flight_replace: false,
            job_tx,
            job_rx,
            pending_commands: Vec::new(),
        }
    }

    pub fn execute_search(&mut self) {
        self.results = run_search_in_roots(
            &self.roots,
            &self.query,
            self.case_insensitive,
            self.whole_word,
        );
    }

    /// Replaces all workspace occurrences matching `self.query` with `self.replacement`.
    /// Returns `(occurrences_replaced, files_modified)`.
    pub fn execute_replace(&mut self) -> (usize, usize) {
        let outcome = run_replace_in_roots(
            &self.roots,
            &self.query,
            &self.replacement,
            self.case_insensitive,
            self.whole_word,
        );
        self.results = outcome.results;
        (outcome.occurrences, outcome.files_modified)
    }

    pub(super) fn trigger_replace(&mut self) -> Vec<SidebarCommand> {
        if self.query.is_empty() {
            return vec![SidebarCommand::SetStatus(
                "Enter a search query before replacing".to_string(),
            )];
        }
        if !self.async_io {
            let outcome = run_replace_in_roots(
                &self.roots,
                &self.query,
                &self.replacement,
                self.case_insensitive,
                self.whole_word,
            );
            let status = format_replace_status(&outcome);
            self.results = outcome.results;
            return vec![SidebarCommand::SetStatus(status)];
        }
        if self.in_flight_replace {
            return vec![SidebarCommand::SetStatus(
                "Search replace already running...".to_string(),
            )];
        }
        let roots = self.roots.clone();
        let query = self.query.clone();
        let replacement = self.replacement.clone();
        let case_insensitive = self.case_insensitive;
        let whole_word = self.whole_word;
        let tx = self.job_tx.clone();
        self.in_flight_replace = true;
        std::thread::spawn(move || {
            let outcome =
                run_replace_in_roots(&roots, &query, &replacement, case_insensitive, whole_word);
            let _ = tx.send(outcome);
        });
        vec![SidebarCommand::SetStatus(
            "Replacing occurrences in background...".to_string(),
        )]
    }
}

fn format_replace_status(outcome: &SearchReplaceOutcome) -> String {
    if outcome.occurrences == 0 && outcome.write_errors == 0 {
        "No matches found to replace".to_string()
    } else if outcome.write_errors == 0 {
        format!(
            "Replaced {} occurrence(s) in {} file(s)",
            outcome.occurrences, outcome.files_modified
        )
    } else {
        format!(
            "Replaced {} occurrence(s) in {} file(s) ({} file write error(s))",
            outcome.occurrences, outcome.files_modified, outcome.write_errors
        )
    }
}

impl SidebarPlugin for SearchPlugin {
    fn id(&self) -> &'static str {
        "search"
    }

    fn label(&self) -> &'static str {
        "search"
    }

    fn icon(&self) -> &'static str {
        ICON_SEARCH
    }

    fn command_label(&self) -> String {
        "Search".to_string()
    }

    fn render_lines(&self, width: u16) -> Vec<String> {
        self.render_plain_lines(width)
    }

    fn render_styled_lines(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        self.render_styled(width)
    }

    fn selected_index(&self) -> Option<usize> {
        let Ok(actions) = self.row_actions.lock() else {
            return Some(self.selected);
        };
        if self.selected == 0 {
            actions
                .iter()
                .position(|a| *a == SearchRowAction::SelectSearchInput)
                .or(Some(0))
        } else if self.selected == 1 {
            actions
                .iter()
                .position(|a| *a == SearchRowAction::SelectReplaceInput)
                .or(Some(1))
        } else {
            let target_res = self.selected - 2;
            actions
                .iter()
                .position(|a| *a == SearchRowAction::OpenResult(target_res))
                .or(Some(self.selected))
        }
    }

    fn execute_by_index(&mut self, index: usize, _config: &Config) -> Vec<SidebarCommand> {
        self.selected = index;
        if index >= 2 {
            let res_idx = index - 2;
            if let Some(res) = self.results.get(res_idx) {
                return vec![SidebarCommand::OpenFile {
                    path: res.file.clone(),
                    line: Some(res.line_number),
                    focus: true,
                    add_to_open_editors: true,
                }];
            }
        }
        Vec::new()
    }

    fn handle_key(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        self.handle_search_key(code, modifiers, config)
    }

    fn handle_click(&mut self, row: usize, config: &Config) -> Vec<SidebarCommand> {
        self.handle_click_at(row, 0, config)
    }

    fn handle_click_at(
        &mut self,
        row: usize,
        col: usize,
        config: &Config,
    ) -> Vec<SidebarCommand> {
        self.handle_search_click_at(row, col, config)
    }

    fn on_roots_changed(&mut self, roots: &[PathBuf]) {
        self.roots = roots.to_vec();
        self.execute_search();
    }

    fn enable_async_io(&mut self) {
        self.async_io = true;
    }

    fn take_pending_commands(&mut self) -> Vec<SidebarCommand> {
        std::mem::take(&mut self.pending_commands)
    }

    fn poll_events(&mut self) -> bool {
        let mut changed = false;
        while let Ok(outcome) = self.job_rx.try_recv() {
            self.in_flight_replace = false;
            let status = format_replace_status(&outcome);
            self.results = outcome.results;
            self.pending_commands.push(SidebarCommand::SetStatus(status));
            changed = true;
        }
        changed
    }
}
