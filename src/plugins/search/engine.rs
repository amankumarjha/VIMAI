use std::{
    collections::HashSet,
    fs,
    path::PathBuf,
};

use crate::shared::{walk_workspace_files, write_file_atomic};

use super::SearchResult;

pub(super) struct SearchReplaceOutcome {
    pub(super) occurrences: usize,
    pub(super) files_modified: usize,
    pub(super) write_errors: usize,
    pub(super) results: Vec<SearchResult>,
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

pub(super) fn run_search_in_roots(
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

pub(super) fn run_replace_in_roots(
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
            if write_file_atomic(&path, replaced.as_bytes()).is_ok() {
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
