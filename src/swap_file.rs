use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSwapFileResult {
    pub swap_files_found: Vec<PathBuf>,
    pub deleted_swap_files: Vec<PathBuf>,
    pub action_taken: String,
}

fn swap_base_name(file_name: &str) -> Option<&str> {
    if file_name.len() < 4 {
        return None;
    }
    let split = file_name.len() - 4;
    if !file_name.is_char_boundary(split) {
        return None;
    }
    let (base, ext) = file_name.split_at(split);
    let ext_bytes = ext.as_bytes();
    if ext_bytes.len() == 4
        && ext_bytes[0] == b'.'
        && ext_bytes[1].eq_ignore_ascii_case(&b's')
        && ext_bytes[2].eq_ignore_ascii_case(&b'w')
        && matches!(ext_bytes[3].to_ascii_lowercase(), b'a'..=b'p')
    {
        let is_vim_named = base.starts_with('.') || base.contains('%');
        // Exclude bare ".swc" (commonly a JS compiler artifact) while allowing unnamed ".swp"/".swo"/etc.
        let is_bare_unnamed = base.is_empty() && !ext_bytes[3].eq_ignore_ascii_case(&b'c');
        if is_vim_named || is_bare_unnamed {
            return Some(base);
        }
    }
    None
}

pub fn is_any_swap_file(file_name: &str) -> bool {
    swap_base_name(file_name).is_some()
}

pub fn is_vim_temporary_file(file_name: &str) -> bool {
    let lower = file_name.to_lowercase();
    is_any_swap_file(file_name)
        || (lower.starts_with(".viminf") && lower.ends_with(".tmp"))
        || lower == ".viminfo.tmp"
        || lower == ".viminfo.swp"
}

pub fn clean_blank_swap_files(dir: &Path, active_file: Option<&Path>, is_active_modified: bool) {
    if !dir.exists() {
        return;
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Ok(file_type) = entry.file_type() {
                if file_type.is_file() {
                    let name = entry.file_name();
                    let name_str = name.to_string_lossy();
                    if is_vim_temporary_file(&name_str) {
                        if let Some(active) = active_file {
                            if is_active_modified && is_swap_file_for_target(&name_str, active) {
                                continue;
                            }
                        }
                        let _ = fs::remove_file(entry.path());
                    }
                }
            }
        }
    }
}

fn encoded_swap_bases(path: &Path) -> [String; 2] {
    let s = path.to_string_lossy();
    let simple = s.replace('/', "%");
    let escaped = s.replace('%', "%%").replace('/', "%");
    [simple, escaped]
}

pub fn is_swap_file_for_target(file_name: &str, target_path: &Path) -> bool {
    let Some(base) = swap_base_name(file_name) else {
        return false;
    };

    let Some(basename) = target_path
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
    else {
        return false;
    };

    // Standard local Vim swap naming: ".<basename>.sw[a-p]" (and ".<dotfile>.sw[a-p]").
    if base == format!(".{}", basename) || (basename.starts_with('.') && base == basename) {
        return true;
    }

    // Global Vim/Neovim swap naming: exact path-encoded target path.
    let [simple_encoded, escaped_encoded] = encoded_swap_bases(target_path);
    if base == simple_encoded || base == escaped_encoded {
        return true;
    }

    if let Ok(canon) = fs::canonicalize(target_path) {
        let [canon_simple, canon_escaped] = encoded_swap_bases(&canon);
        if base == canon_simple || base == canon_escaped {
            return true;
        }
    }

    false
}

fn find_swap_files_with_home(file_path: &Path, cwd: &Path, home_dir: Option<&Path>) -> Vec<PathBuf> {
    let resolved = if file_path.is_absolute() {
        file_path.to_path_buf()
    } else {
        cwd.join(file_path)
    };

    let dir = resolved.parent().unwrap_or(cwd);
    let mut found = HashSet::new();

    // 1. Check target file local directory
    if dir.exists() {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                if let Ok(file_type) = entry.file_type() {
                    if file_type.is_file() {
                        let name = entry.file_name();
                        let name_str = name.to_string_lossy();
                        if is_swap_file_for_target(&name_str, &resolved) {
                            found.insert(entry.path());
                        }
                    }
                }
            }
        }
    }

    // 2. Scan standard swap directories
    let mut candidate_bases = vec![cwd.to_path_buf(), cwd.join(".vimai")];
    if dir != cwd {
        candidate_bases.push(dir.to_path_buf());
        candidate_bases.push(dir.join(".vimai"));
    }

    let swap_subdirs = [
        "vim/swap",
        "vim/state/swap",
        ".vim/swap",
        "nvim/data/nvim/swap",
        "nvim/state/nvim/swap",
        "nvim/cache/nvim/swap",
        "data/nvim/swap",
        "state/nvim/swap",
        "cache/nvim/swap",
        "swap",
    ];

    let mut swap_roots = Vec::new();
    for base in candidate_bases {
        for sub in &swap_subdirs {
            swap_roots.push(base.join(sub));
        }
    }

    if let Some(home) = home_dir {
        swap_roots.push(home.join(".local/share/nvim/swap"));
        swap_roots.push(home.join(".local/state/nvim/swap"));
        swap_roots.push(home.join(".cache/nvim/swap"));
        swap_roots.push(home.join(".local/share/vim/swap"));
        swap_roots.push(home.join(".vim/swap"));
    }

    for root in swap_roots {
        if root.exists() {
            scan_swap_dir(&root, &resolved, 0, &mut found);
        }
    }

    let mut result: Vec<PathBuf> = found.into_iter().collect();
    result.sort();
    result
}

pub fn find_swap_files(file_path: &Path, cwd: &Path) -> Vec<PathBuf> {
    let home = dirs::home_dir();
    find_swap_files_with_home(file_path, cwd, home.as_deref())
}

fn scan_swap_dir(dir: &Path, target: &Path, depth: usize, found: &mut HashSet<PathBuf>) {
    if depth > 1 || !dir.exists() {
        return;
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Ok(ft) = entry.file_type() {
                if ft.is_dir() {
                    scan_swap_dir(&entry.path(), target, depth + 1, found);
                } else if ft.is_file() {
                    let name = entry.file_name();
                    let name_str = name.to_string_lossy();
                    if is_swap_file_for_target(&name_str, target) {
                        found.insert(entry.path());
                    }
                }
            }
        }
    }
}

pub fn process_swap_files(file_path: &Path, action: &str, cwd: &Path) -> ProcessSwapFileResult {
    let swap_files_found = find_swap_files(file_path, cwd);
    let mut deleted_swap_files = Vec::new();

    if !swap_files_found.is_empty() && action == "delete" {
        for swap in &swap_files_found {
            if swap.exists() && fs::remove_file(swap).is_ok() {
                deleted_swap_files.push(swap.clone());
            }
        }
    }

    ProcessSwapFileResult {
        swap_files_found,
        deleted_swap_files,
        action_taken: action.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn detects_and_deletes_swap_file() {
        let dir = tempdir().unwrap();
        let target_file = dir.path().join("main.rs");
        fs::write(&target_file, "fn main() {}").unwrap();

        let swap_file = dir.path().join(".main.rs.swp");
        fs::write(&swap_file, "b0VIM").unwrap();

        let found = find_swap_files(&target_file, dir.path());
        assert!(found.contains(&swap_file));

        let result = process_swap_files(&target_file, "delete", dir.path());
        assert_eq!(result.deleted_swap_files.len(), 1);
        assert!(!swap_file.exists());
    }

    #[test]
    fn global_home_swap_dirs_only_return_matching_target() {
        let project = tempdir().unwrap();
        let fake_home = tempdir().unwrap();
        let target_file = project.path().join("main.rs");
        fs::write(&target_file, "fn main() {}").unwrap();

        let nvim_swap = fake_home.path().join(".local/share/nvim/swap");
        let vim_swap = fake_home.path().join(".vim/swap");
        fs::create_dir_all(&nvim_swap).unwrap();
        fs::create_dir_all(&vim_swap).unwrap();

        let matching_name = format!("{}.swp", target_file.to_string_lossy().replace('/', "%"));
        let matching_swap = nvim_swap.join(&matching_name);
        let unrelated_encoded = nvim_swap.join("%other%project%main.rs.swp");
        let unrelated_other = vim_swap.join(".secret.txt.swp");
        let swift_file = vim_swap.join("App.swift");

        fs::write(&matching_swap, "b0VIM").unwrap();
        fs::write(&unrelated_encoded, "b0VIM").unwrap();
        fs::write(&unrelated_other, "b0VIM").unwrap();
        fs::write(&swift_file, "struct App {}").unwrap();

        let found = find_swap_files_with_home(&target_file, project.path(), Some(fake_home.path()));
        assert_eq!(found, vec![matching_swap]);
    }
}

