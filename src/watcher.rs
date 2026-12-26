use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::shared::{InotifyHandle, WATCH_DIR_MASK, WATCH_FILE_MASK};

#[derive(Debug)]
pub struct FileWatcher {
    inotify: Option<InotifyHandle>,
    file_wd: Option<i32>,
    dir_wd: Option<i32>,

    pub watched_file: Option<PathBuf>,
    pub last_mtime: Option<SystemTime>,
    pub last_size: u64,
}

impl Default for FileWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl FileWatcher {
    pub fn new() -> Self {
        Self {
            inotify: InotifyHandle::new(),
            file_wd: None,
            dir_wd: None,
            watched_file: None,
            last_mtime: None,
            last_size: 0,
        }
    }

    pub fn watch_file(&mut self, path: &Path) {
        let abs_path = if path.is_absolute() {
            path.to_path_buf()
        } else if let Ok(cwd) = std::env::current_dir() {
            cwd.join(path)
        } else {
            path.to_path_buf()
        };

        // If already watching this exact path, keep watches intact but refresh metadata
        if self.watched_file.as_deref() == Some(&abs_path) {
            self.refresh_metadata();
            return;
        }

        self.unwatch();

        self.watched_file = Some(abs_path.clone());
        self.refresh_metadata();

        if let Some(ref handle) = self.inotify {
            if abs_path.exists() {
                self.file_wd = handle.add_watch(&abs_path, WATCH_FILE_MASK);
            }
            if let Some(parent) = abs_path.parent() {
                self.dir_wd = handle.add_watch(parent, WATCH_DIR_MASK);
            }
        }
    }

    pub fn unwatch(&mut self) {
        if let Some(ref handle) = self.inotify {
            if let Some(wd) = self.file_wd.take() {
                handle.remove_watch(wd);
            }
            if let Some(wd) = self.dir_wd.take() {
                handle.remove_watch(wd);
            }
        }
        self.watched_file = None;
        self.last_mtime = None;
        self.last_size = 0;
    }

    pub fn refresh_metadata(&mut self) {
        if let Some(ref path) = self.watched_file {
            self.last_mtime = fs::metadata(path).and_then(|m| m.modified()).ok();
            self.last_size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        }
    }

    /// Check if metadata on disk has changed compared to last known mtime/size.
    /// If changed, updates last_mtime/last_size and returns true.
    pub fn check_and_update(&mut self) -> bool {
        let path = match &self.watched_file {
            Some(p) => p.clone(),
            None => return false,
        };

        let cur_mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
        let cur_size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);

        if cur_mtime != self.last_mtime || cur_size != self.last_size {
            self.last_mtime = cur_mtime;
            self.last_size = cur_size;
            true
        } else {
            false
        }
    }

    /// Polls for filesystem events. Non-blocking.
    /// Returns true if an event occurred that modified the watched file.
    pub fn poll_file_changed(&mut self) -> bool {
        let watched_file = match &self.watched_file {
            Some(p) => p.clone(),
            None => return false,
        };

        if let Some(ref handle) = self.inotify {
            if handle.drain_events() {
                // Re-arm file watch if needed (e.g. after atomic move/replace)
                if self.file_wd.is_none() || watched_file.exists() {
                    if let Some(wd) = handle.add_watch(&watched_file, WATCH_FILE_MASK) {
                        self.file_wd = Some(wd);
                    }
                }
                return self.check_and_update();
            }
            return false;
        }

        // Fallback for non-Linux platforms or when inotify initialization fails
        self.check_and_update()
    }
}

impl Drop for FileWatcher {
    fn drop(&mut self) {
        self.unwatch();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn file_watcher_detects_in_place_write() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("test.txt");
        fs::write(&file_path, "version 1").unwrap();

        let mut watcher = FileWatcher::new();
        watcher.watch_file(&file_path);

        assert!(!watcher.poll_file_changed());

        // Modify file
        fs::write(&file_path, "version 2 with more content").unwrap();

        // Inotify should report changed
        assert!(watcher.poll_file_changed());

        // Subsequent poll with no writes should return false
        assert!(!watcher.poll_file_changed());
    }

    #[test]
    fn file_watcher_detects_atomic_rename() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("atomic.txt");
        let tmp_path = dir.path().join("atomic.txt.tmp");
        fs::write(&file_path, "initial").unwrap();

        let mut watcher = FileWatcher::new();
        watcher.watch_file(&file_path);

        assert!(!watcher.poll_file_changed());

        // Atomic write via temp file rename
        fs::write(&tmp_path, "updated content through rename").unwrap();
        fs::rename(&tmp_path, &file_path).unwrap();

        assert!(watcher.poll_file_changed());
        assert!(!watcher.poll_file_changed());
    }

    #[test]
    fn file_watcher_unwatch_stops_notifications() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("unwatch.txt");
        fs::write(&file_path, "initial").unwrap();

        let mut watcher = FileWatcher::new();
        watcher.watch_file(&file_path);
        watcher.unwatch();

        fs::write(&file_path, "updated").unwrap();
        assert!(!watcher.poll_file_changed());
    }
}
