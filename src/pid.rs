use std::{fs, path::Path, process::Command};

fn pid_looks_like_vimai(pid: i32) -> bool {
    let cmdline_path = format!("/proc/{}/cmdline", pid);
    let Ok(bytes) = fs::read(cmdline_path) else {
        return false;
    };
    let cmdline = String::from_utf8_lossy(&bytes).to_lowercase();
    cmdline.contains("vimai")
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
