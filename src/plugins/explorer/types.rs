use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::{Instant, SystemTime},
};

use crate::shared::InotifyHandle;

#[derive(Debug, Clone)]
pub struct TreeItem {
    pub path: PathBuf,
    pub is_dir: bool,
    pub depth: usize,
    pub name: String,
    pub git_status: Option<String>,
    pub is_deleted: bool,
}

#[derive(Debug, Clone)]
pub struct DeletedEntry {
    pub rel_path: PathBuf,
    pub is_dir: bool,
    pub content: Option<Vec<u8>>,
    pub symlink_target: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct DeletedItem {
    pub original_path: PathBuf,
    pub is_dir: bool,
    pub content: Option<Vec<u8>>,
    pub entries: Vec<DeletedEntry>,
}

pub struct ExplorerPlugin {
    pub cwd: PathBuf,
    pub roots: Vec<PathBuf>,
    pub expanded: HashSet<PathBuf>,
    pub selected: usize,
    pub selected_files: Vec<PathBuf>,
    pub items: Vec<TreeItem>,
    pub create_mode: Option<String>, // "file" or "dir"
    pub create_name: String,
    pub external_picker_mode: Option<String>, // "file" or "dir"
    pub deleted_history: Vec<DeletedItem>,
    pub last_error: Option<String>,
    pub git_status_cache: HashMap<PathBuf, String>,
    pub last_selected_root: Option<PathBuf>,
    pub workspace_name: Option<String>, // user-defined workspace name; None = show "WORKSPACE"

    pub inotify: Option<InotifyHandle>,
    pub watched_wds: HashMap<PathBuf, i32>,
    pub git_dirty: bool,
    pub last_git_event: Option<Instant>,
    pub last_known_index_mtime: HashMap<PathBuf, SystemTime>,
    pub last_known_head_mtime: HashMap<PathBuf, SystemTime>,
}

