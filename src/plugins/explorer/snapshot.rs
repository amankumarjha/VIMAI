use std::{
    collections::hash_map::DefaultHasher,
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
};

use super::types::{DeletedEntry, DeletedItem};

pub(super) const MAX_DELETED_HISTORY: usize = 50;
pub(super) const MAX_SNAPSHOT_FILE_BYTES: u64 = 16 * 1024 * 1024;
pub(super) const MAX_SNAPSHOT_TOTAL_BYTES: u64 = 64 * 1024 * 1024;

pub(super) fn snapshot_dir_entries(
    root: &Path,
    current: &Path,
    total_bytes: &mut u64,
    out: &mut Vec<DeletedEntry>,
) -> Result<(), String> {
    let dir_entries = fs::read_dir(current)
        .map_err(|e| format!("Failed to read '{}': {}", current.display(), e))?;
    for entry_res in dir_entries {
        let entry = entry_res
            .map_err(|e| format!("Failed to inspect '{}': {}", current.display(), e))?;
        let path = entry.path();
        let rel_path = path
            .strip_prefix(root)
            .map_err(|e| format!("Invalid path '{}': {}", path.display(), e))?
            .to_path_buf();
        let file_type = entry
            .file_type()
            .map_err(|e| format!("Failed to stat '{}': {}", path.display(), e))?;
        if file_type.is_symlink() {
            let target = fs::read_link(&path)
                .map_err(|e| format!("Failed to read symlink '{}': {}", path.display(), e))?;
            out.push(DeletedEntry {
                rel_path,
                is_dir: false,
                content: None,
                symlink_target: Some(target),
            });
        } else if file_type.is_dir() {
            out.push(DeletedEntry {
                rel_path,
                is_dir: true,
                content: None,
                symlink_target: None,
            });
            snapshot_dir_entries(root, &path, total_bytes, out)?;
        } else if file_type.is_file() {
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if size > MAX_SNAPSHOT_FILE_BYTES
                || total_bytes.saturating_add(size) > MAX_SNAPSHOT_TOTAL_BYTES
            {
                return Err(format!(
                    "Snapshot exceeds restore buffer limit while deleting '{}'",
                    path.display()
                ));
            }
            let content = fs::read(&path)
                .map_err(|e| format!("Failed to snapshot '{}': {}", path.display(), e))?;
            *total_bytes = total_bytes.saturating_add(content.len() as u64);
            out.push(DeletedEntry {
                rel_path,
                is_dir: false,
                content: Some(content),
                symlink_target: None,
            });
        }
    }
    Ok(())
}

pub(super) fn push_deleted_history(history: &mut Vec<DeletedItem>, item: DeletedItem) {
    if history.len() >= MAX_DELETED_HISTORY {
        history.remove(0);
    }
    history.push(item);
}

pub(super) fn owner_root_for<'a>(path: &Path, roots: &'a [PathBuf], cwd: &'a Path) -> &'a Path {
    roots
        .iter()
        .filter(|r| path.starts_with(r.as_path()))
        .max_by_key(|r| r.as_os_str().len())
        .map(PathBuf::as_path)
        .unwrap_or(cwd)
}

pub(super) fn write_private_preview_file(item_path: &Path, bytes: &[u8]) -> Option<PathBuf> {
    let preview_dir = std::env::temp_dir()
        .join("vimai_preview")
        .join(format!("pid_{}", std::process::id()));
    let mut dir_builder = fs::DirBuilder::new();
    dir_builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        dir_builder.mode(0o700);
    }
    dir_builder.create(&preview_dir).ok()?;

    let mut hasher = DefaultHasher::new();
    item_path.hash(&mut hasher);
    let prefix = format!("{:016x}", hasher.finish());
    let filename = item_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "preview".to_string());
    let preview_file = preview_dir.join(format!("{}_{}", prefix, filename));

    let mut opts = fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(&preview_file).ok()?;
    use std::io::Write;
    file.write_all(bytes).ok()?;
    Some(preview_file)
}
