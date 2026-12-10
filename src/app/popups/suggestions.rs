use std::{
    env,
    ffi::OsStr,
    fs,
    path::{Component, Path, PathBuf},
};

/// Filters path suggestions by case-insensitive substring query.
pub(crate) fn filter_path_suggestions(suggestions: &[PathBuf], input: &str) -> Vec<PathBuf> {
    let query = input.trim().to_lowercase();
    if query.is_empty() {
        suggestions.to_vec()
    } else {
        suggestions
            .iter()
            .filter(|p| p.to_string_lossy().to_lowercase().contains(&query))
            .cloned()
            .collect()
    }
}

/// Clamps `selected_index` to `[0, count.saturating_sub(1)]`.
pub(crate) fn clamp_selection_index(selected_index: &mut usize, count: usize) {
    if count == 0 {
        *selected_index = 0;
    } else if *selected_index >= count {
        *selected_index = count - 1;
    }
}

pub(crate) fn normalize_lexical_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(p) => out.push(p.as_os_str()),
            Component::RootDir => out.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                } else if !out.has_root() {
                    out.push(comp.as_os_str());
                }
            }
            Component::Normal(c) => out.push(c),
        }
    }
    if out.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        out
    }
}

fn resolve_host_home_dir_from(
    host_home_env: Option<&OsStr>,
    home_env: Option<&OsStr>,
    cwd: &Path,
) -> Option<PathBuf> {
    if let Some(host_home) = host_home_env
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
    {
        return Some(host_home);
    }
    if let Some(home) = home_env
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
    {
        let has_subdirs = !read_sorted_dir_entries(&home, false, true).is_empty();
        if has_subdirs || home != Path::new("/tmp/vimai-home") {
            return Some(home);
        }
    }
    let comps: Vec<_> = cwd.components().collect();
    if comps.len() >= 4
        && comps[0] == Component::RootDir
        && comps[1].as_os_str() == "var"
        && comps[2].as_os_str() == "home"
    {
        let candidate = PathBuf::from("/var/home").join(comps[3].as_os_str());
        if candidate.is_dir() {
            return Some(candidate);
        }
    } else if comps.len() >= 3
        && comps[0] == Component::RootDir
        && comps[1].as_os_str() == "home"
    {
        let candidate = PathBuf::from("/home").join(comps[2].as_os_str());
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    None
}

/// Resolves the user's host home directory even when containerized `HOME` is `/tmp/vimai-home`.
pub(crate) fn resolve_host_home_dir(cwd: &Path) -> Option<PathBuf> {
    resolve_host_home_dir_from(
        env::var_os("VIMAI_HOST_HOME").as_deref(),
        env::var_os("HOME").as_deref(),
        cwd,
    )
}

fn resolve_user_path_with_env(
    cwd: &Path,
    raw: &str,
    host_home_env: Option<&OsStr>,
    home_env: Option<&OsStr>,
) -> PathBuf {
    let trimmed = raw.trim();
    let resolve_tilde_base = || {
        resolve_host_home_dir_from(host_home_env, home_env, cwd).or_else(|| {
            home_env
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        })
    };
    let expanded = if trimmed == "~" {
        resolve_tilde_base().unwrap_or_else(|| cwd.to_path_buf())
    } else if let Some(rest) = trimmed.strip_prefix("~/") {
        resolve_tilde_base()
            .map(|h| h.join(rest))
            .unwrap_or_else(|| PathBuf::from(trimmed))
    } else {
        PathBuf::from(trimmed)
    };
    let joined = if expanded.is_absolute() {
        expanded
    } else {
        cwd.join(expanded)
    };
    normalize_lexical_path(&joined)
}

pub(crate) fn resolve_user_path(cwd: &Path, raw: &str) -> PathBuf {
    resolve_user_path_with_env(
        cwd,
        raw,
        env::var_os("VIMAI_HOST_HOME").as_deref(),
        env::var_os("HOME").as_deref(),
    )
}

pub(crate) fn is_path_query(trimmed: &str) -> bool {
    trimmed.starts_with('/')
        || trimmed.starts_with('~')
        || trimmed == "."
        || trimmed == ".."
        || trimmed.starts_with("./")
        || trimmed.starts_with("../")
        || trimmed.contains('/')
}

pub(crate) fn read_sorted_dir_entries(
    dir: &Path,
    include_hidden: bool,
    dirs_only: bool,
) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut list: Vec<PathBuf> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if dirs_only && !path.is_dir() {
                return None;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if !include_hidden && name.starts_with('.') {
                return None;
            }
            Some(path)
        })
        .collect();
    list.sort_by(|a, b| {
        let cmp_type = b.is_dir().cmp(&a.is_dir());
        if !dirs_only && cmp_type != std::cmp::Ordering::Equal {
            return cmp_type;
        }
        a.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .cmp(&b.file_name().map(|n| n.to_string_lossy().to_lowercase()))
    });
    list
}

pub(crate) fn browse_path_suggestions(
    cwd: &Path,
    raw_input: &str,
    dirs_only: bool,
    include_browsed_dir: impl FnOnce(&Path) -> bool,
) -> Vec<PathBuf> {
    let trimmed = raw_input.trim();
    let resolved = resolve_user_path(cwd, trimmed);
    let browse_inside = trimmed.ends_with('/')
        || trimmed == "~"
        || trimmed == "."
        || trimmed == ".."
        || resolved == Path::new("/");

    if browse_inside {
        if !resolved.is_dir() {
            return Vec::new();
        }
        let mut results = Vec::new();
        if dirs_only && include_browsed_dir(&resolved) {
            results.push(resolved.clone());
        }
        for entry in read_sorted_dir_entries(&resolved, false, dirs_only) {
            if !results.contains(&entry) {
                results.push(entry);
            }
        }
        return results;
    }

    let Some(parent) = resolved.parent() else {
        return Vec::new();
    };
    if !parent.is_dir() {
        return Vec::new();
    }
    let prefix = resolved
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let include_hidden = prefix.starts_with('.');
    let mut starts = Vec::new();
    let mut contains = Vec::new();
    for entry in read_sorted_dir_entries(parent, include_hidden, dirs_only) {
        let name = entry
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if name.starts_with(&prefix) {
            starts.push(entry);
        } else if name.contains(&prefix) {
            contains.push(entry);
        }
    }
    starts.extend(contains);
    starts
}

#[cfg(test)]
mod tests {
    use super::{resolve_host_home_dir_from, resolve_user_path_with_env};
    use std::ffi::OsStr;
    use tempfile::tempdir;

    #[test]
    fn host_home_env_overrides_container_home_for_browse_and_tilde() {
        let host_home = tempdir().unwrap();
        let container_home = tempdir().unwrap();
        let workspace = tempdir().unwrap();

        let resolved_home = resolve_host_home_dir_from(
            Some(host_home.path().as_os_str()),
            Some(container_home.path().as_os_str()),
            workspace.path(),
        );
        assert_eq!(resolved_home.as_deref(), Some(host_home.path()));

        let expanded = resolve_user_path_with_env(
            workspace.path(),
            "~/Documents",
            Some(host_home.path().as_os_str()),
            Some(OsStr::new("/tmp/vimai-home")),
        );
        assert_eq!(expanded, host_home.path().join("Documents"));
    }
}
