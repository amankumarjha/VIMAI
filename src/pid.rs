use std::{fs, path::Path, process::Command};

fn exe_name_is_vimai(exe_path: &Path) -> bool {
    let Some(name) = exe_path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let clean = name.strip_suffix(" (deleted)").unwrap_or(name);
    clean.eq_ignore_ascii_case("vimai")
}

fn cmdline_argv0_is_vimai(bytes: &[u8]) -> bool {
    let argv0 = bytes.split(|&b| b == 0).next().unwrap_or(&[]);
    if argv0.is_empty() {
        return false;
    }
    let argv0_str = String::from_utf8_lossy(argv0);
    exe_name_is_vimai(Path::new(argv0_str.as_ref()))
}

#[cfg(unix)]
fn pid_owned_by_current_uid(pid: i32) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(proc_meta) = fs::metadata(format!("/proc/{}", pid)) else {
        return false;
    };
    let Ok(self_meta) = fs::metadata("/proc/self") else {
        return false;
    };
    proc_meta.uid() == self_meta.uid()
}

#[cfg(not(unix))]
fn pid_owned_by_current_uid(_pid: i32) -> bool {
    false
}

fn pid_looks_like_vimai(pid: i32) -> bool {
    if pid <= 0 || !pid_owned_by_current_uid(pid) {
        return false;
    }
    if let Ok(exe_path) = fs::read_link(format!("/proc/{}/exe", pid)) {
        return exe_name_is_vimai(&exe_path);
    }
    let Ok(bytes) = fs::read(format!("/proc/{}/cmdline", pid)) else {
        return false;
    };
    cmdline_argv0_is_vimai(&bytes)
}

/// Terminates any stale `vimai` process recorded in `temp/vimai.pid` and writes the current PID.
pub fn kill_existing_vimai_instances(cwd: &Path) {
    let pid_file = cwd.join("temp").join("vimai.pid");
    if pid_file.exists() {
        if let Ok(content) = fs::read_to_string(&pid_file) {
            if let Ok(old_pid) = content.trim().parse::<i32>() {
                let current_pid = std::process::id() as i32;
                if old_pid != current_pid && pid_looks_like_vimai(old_pid) {
                    let _ = Command::new("kill")
                        .args(["-9", &old_pid.to_string()])
                        .output();
                }
            }
        }
    }

    let _ = fs::create_dir_all(cwd.join("temp"));
    let _ = fs::write(&pid_file, std::process::id().to_string());
}

/// Deletes `temp/vimai.pid` on clean exit unless another live `vimai` instance owns it.
pub fn remove_pid_file(cwd: &Path) {
    let pid_file = cwd.join("temp").join("vimai.pid");
    if let Ok(content) = fs::read_to_string(&pid_file) {
        let current_pid = std::process::id() as i32;
        let owned_by_other_live_vimai = content
            .trim()
            .parse::<i32>()
            .ok()
            .is_some_and(|pid| pid != current_pid && pid_looks_like_vimai(pid));
        if !owned_by_other_live_vimai {
            let _ = fs::remove_file(pid_file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exe_and_argv0_checks_reject_non_vimai_processes() {
        assert!(exe_name_is_vimai(Path::new("/usr/local/bin/vimai")));
        assert!(exe_name_is_vimai(Path::new("/tmp/vimai (deleted)")));
        assert!(!exe_name_is_vimai(Path::new("/usr/bin/cat")));
        assert!(!exe_name_is_vimai(Path::new("/usr/bin/vimai-helper")));

        assert!(cmdline_argv0_is_vimai(b"vimai\0--accessible\0"));
        assert!(cmdline_argv0_is_vimai(b"/usr/local/bin/vimai\0"));
        assert!(!cmdline_argv0_is_vimai(b"cat\0vimai.toml\0"));
        assert!(!cmdline_argv0_is_vimai(b"grep\0vimai\0README.md\0"));
        assert!(!cmdline_argv0_is_vimai(b""));
        assert!(!pid_looks_like_vimai(0));
        assert!(!pid_looks_like_vimai(-1));
    }
}
