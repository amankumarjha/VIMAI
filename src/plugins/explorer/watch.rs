use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::{Instant, SystemTime},
};

use crate::shared::{sync_mtime, WATCH_EXPLORER_DIR_MASK};

use super::tree::WORKSPACE_HEADER_PATH;
use super::types::ExplorerPlugin;

fn check_map_mtime(map: &mut HashMap<PathBuf, SystemTime>, path: PathBuf) -> bool {
    let mut cached = map.get(&path).copied();
    if sync_mtime(&path, &mut cached) {
        if let Some(mtime) = cached {
            map.insert(path, mtime);
        }
        true
    } else {
        false
    }
}

impl ExplorerPlugin {
    pub fn sync_watches(&mut self) {
        let Some(ref handle) = self.inotify else {
            return;
        };

        let mut desired = HashSet::new();
        let roots = if self.roots.is_empty() {
            vec![self.cwd.clone()]
        } else {
            self.roots.clone()
        };

        for r in &roots {
            if r.is_dir() {
                desired.insert(r.clone());
                let git_dir = r.join(".git");
                if git_dir.is_dir() {
                    desired.insert(git_dir);
                }
            }
        }

        for exp in &self.expanded {
            if exp.is_dir() && !exp.starts_with(WORKSPACE_HEADER_PATH) {
                desired.insert(exp.clone());
            }
        }

        self.watched_wds.retain(|path, &mut wd| {
            if !desired.contains(path) {
                handle.remove_watch(wd);
                false
            } else {
                true
            }
        });

        for path in desired {
            if let std::collections::hash_map::Entry::Vacant(e) = self.watched_wds.entry(path) {
                if let Some(wd) = handle.add_watch(e.key(), WATCH_EXPLORER_DIR_MASK) {
                    e.insert(wd);
                }
            }
        }
    }

    pub fn poll_events(&mut self) -> bool {
        if let Some(ref handle) = self.inotify {
            if handle.drain_events() {
                self.git_dirty = true;
                self.last_git_event = Some(Instant::now());
            }

            if self.git_dirty {
                if let Some(last) = self.last_git_event {
                    if last.elapsed() >= std::time::Duration::from_millis(80) {
                        self.git_dirty = false;
                        self.last_git_event = None;
                        self.rebuild_tree();
                        return true;
                    }
                }
            }
        }

        self.poll_fallback_git_status()
    }

    pub fn poll_fallback_git_status(&mut self) -> bool {
        let mut changed = false;
        let roots = if self.roots.is_empty() {
            vec![self.cwd.clone()]
        } else {
            self.roots.clone()
        };

        for r in &roots {
            if check_map_mtime(&mut self.last_known_index_mtime, r.join(".git").join("index")) {
                changed = true;
            }
            if check_map_mtime(&mut self.last_known_head_mtime, r.join(".git").join("HEAD")) {
                changed = true;
            }
        }

        if changed {
            self.rebuild_tree();
            true
        } else {
            false
        }
    }
}
