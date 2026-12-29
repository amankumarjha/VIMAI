use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

/// Standard workspace directory names skipped during file traversal and search.
pub const IGNORED_DIR_NAMES: &[&str] = &[".git", "node_modules", "target", "dist"];

/// Returns `true` when `name` matches an ignored build/SCM/dependency directory.
pub fn is_ignored_dir_name(name: &str) -> bool {
    IGNORED_DIR_NAMES.contains(&name)
}

/// Walks files under `root` up to `max_depth`, pruning ignored directories and optionally dotfiles.
pub fn walk_workspace_files(
    root: &Path,
    max_depth: usize,
    skip_hidden_entries: bool,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let walker = WalkDir::new(root)
        .max_depth(max_depth)
        .into_iter()
        .filter_entry(|entry| {
            let name = entry.file_name().to_string_lossy();
            if entry.depth() > 0 && skip_hidden_entries && name.starts_with('.') {
                return false;
            }
            !(entry.file_type().is_dir() && is_ignored_dir_name(&name))
        });

    for entry in walker.flatten() {
        if entry.file_type().is_file() {
            out.push(entry.into_path());
        }
    }
    out
}

/// Filters items using case-insensitive substring matching (empty query returns all items).
pub fn filter_case_insensitive_contains(items: &[String], query: &str) -> Vec<String> {
    let trimmed = query.trim().to_lowercase();
    if trimmed.is_empty() {
        return items.to_vec();
    }
    items
        .iter()
        .filter(|item| item.to_lowercase().contains(&trimmed))
        .cloned()
        .collect()
}

/// Atomically writes `bytes` to `path` via a temp file in the same directory, `sync_all`, and `rename`.
pub fn write_file_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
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
    let tmp_path = parent.join(format!(
        ".{}.vimai.{}.{}.tmp",
        file_name,
        std::process::id(),
        nanos
    ));

    let write_res = (|| -> std::io::Result<()> {
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        let mut f = opts.open(&tmp_path)?;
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
