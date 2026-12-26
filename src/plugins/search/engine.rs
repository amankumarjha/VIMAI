use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use crate::shared::walk_workspace_files;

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

pub(super) fn write_file_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let orig_perms = fs::metadata(path).ok().map(|m| m.permissions());
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("tmp");
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_path = parent.join(format!(".{}.vimai.{}.{}.tmp", file_name, std::process::id(), nanos));

    let write_res = (|| -> std::io::Result<()> {
        let mut f = fs::File::create(&tmp_path)?;
        if let Some(perms) = orig_perms {
            let _ = f.set_permissions(perms);
        }
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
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
