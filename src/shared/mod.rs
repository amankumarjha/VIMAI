//! Shared non-UI domain helpers (file walking, text input editing, git helpers, double-click tracking).

pub mod click;
pub mod fs_walk;
pub mod git_ops;
pub mod inotify;
pub mod prompt_cursor;
pub mod text_input;

pub use click::ClickTracker;
pub use fs_walk::{
    filter_case_insensitive_contains, is_ignored_dir_name, walk_workspace_files, write_file_atomic,
    IGNORED_DIR_NAMES,
};
pub use git_ops::{parse_porcelain_line, run_git_porcelain, sync_mtime, GitPorcelainLine};
pub use inotify::{InotifyHandle, WATCH_DIR_MASK, WATCH_EXPLORER_DIR_MASK, WATCH_FILE_MASK};
pub use prompt_cursor::{
    compute_prompt_visual_lines, find_cursor_visual_pos, prompt_move_down, prompt_move_end,
    prompt_move_home, prompt_move_up, PromptVisualLine,
};
pub use text_input::{
    handle_multiline_prompt_key, handle_simple_text_input_key, prompt_backspace, prompt_delete,
    prompt_insert_char, truncate_utf8, PromptBufferMut, PromptKeyAction, TextInputAction,
};
