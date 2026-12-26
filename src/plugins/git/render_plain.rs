use crate::ui::icons::{
    DEFAULT_SEPARATOR, GLYPH_BULLET_ACTIVE, GLYPH_BULLET_INACTIVE, MARKER_SELECTED,
    MARKER_UNSELECTED,
};

use super::render::{active_branch_display, entry_display_path, format_repo_summary_tag};
use super::{repo_display_name, GitPlugin};

impl GitPlugin {
    pub(super) fn render_plain_lines(&self, width: u16) -> Vec<String> {
        let mut lines = Vec::new();
        let action_offset = self.action_offset();
        if self.has_multiple_repos() {
            lines.push(format!("Workspace Folders ({}):", self.repo_roots.len()));
            for (i, summary) in self.repo_summaries.iter().enumerate() {
                let marker = if self.selected == i {
                    MARKER_SELECTED
                } else {
                    MARKER_UNSELECTED
                };
                let bullet = if self.active_repo_idx == i {
                    GLYPH_BULLET_ACTIVE
                } else {
                    GLYPH_BULLET_INACTIVE
                };
                lines.push(format!(
                    "{}{} {} {}",
                    marker,
                    bullet,
                    summary.name,
                    format_repo_summary_tag(summary)
                ));
            }
            lines.push(DEFAULT_SEPARATOR.to_string());
            lines.push(format!("Branch: {}", active_branch_display(self)));
        } else {
            let root_name = repo_display_name(self.active_repo());
            lines.push(format!(
                "{} {} | Branch: {}",
                GLYPH_BULLET_ACTIVE,
                root_name,
                active_branch_display(self)
            ));
        }
        lines.push(DEFAULT_SEPARATOR.to_string());

        let actions = [
            "[Stage All]",
            "[Unstage All]",
            "[Commit Changes]",
            "[Checkout Existing Branch]",
            "[Checkout New Branch]",
            "[Git Push]",
        ];
        for (i, action) in actions.iter().enumerate() {
            let marker = if self.selected == action_offset + i {
                MARKER_SELECTED
            } else {
                MARKER_UNSELECTED
            };
            lines.push(format!("{}{}", marker, action));
        }

        if self.commit_mode {
            lines.push(format!(
                "Commit Msg: {}_ (Enter commit, Esc cancel)",
                self.commit_message
            ));
        }
        if self.checkout_new_mode {
            lines.push(format!(
                "New Branch: {}_ (Enter create, Esc cancel)",
                self.new_branch_input
            ));
        }
        if self.checkout_existing_mode {
            let filtered = self.filtered_existing_branches();
            lines.push(format!(
                "Checkout Branch: {}_ (Arrows select, Enter checkout, Esc cancel)",
                self.checkout_existing_input
            ));
            if filtered.is_empty() {
                lines.push("  (no matching branches)".to_string());
            } else {
                for (i, branch) in filtered.iter().enumerate() {
                    let marker = if self.selected_branch_idx == i {
                        MARKER_SELECTED
                    } else {
                        MARKER_UNSELECTED
                    };
                    let cur = if branch == &self.current_branch {
                        " (current)"
                    } else {
                        ""
                    };
                    lines.push(format!("{}{}{}", marker, branch, cur));
                }
            }
        }

        lines.push(DEFAULT_SEPARATOR.to_string());

        let staged_count = self.entries.iter().filter(|e| e.staged).count();
        let unstaged_count = self.entries.len() - staged_count;
        lines.push(format!(
            "Changes ({} staged, {} unstaged):",
            staged_count, unstaged_count
        ));

        let active_repo = self.active_repo();
        for (i, entry) in self.entries.iter().enumerate() {
            let marker = if self.selected == action_offset + 6 + i {
                MARKER_SELECTED
            } else {
                MARKER_UNSELECTED
            };
            let prefix = if entry.staged { "[STAGED] " } else { "" };
            let prefix_len = marker.chars().count()
                + prefix.chars().count()
                + entry.status.chars().count()
                + 2;
            let max_chars = (width as usize).saturating_sub(prefix_len);
            let rel_path = entry_display_path(active_repo, &entry.path, max_chars);
            lines.push(format!("{}{}{}: {}", marker, prefix, entry.status, rel_path));
        }

        lines
    }
}
