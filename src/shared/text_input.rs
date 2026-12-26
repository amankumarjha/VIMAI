use crossterm::event::{KeyCode, KeyModifiers};

use crate::input::is_plain_text_input;
use crate::shared::prompt_cursor::{
    prompt_move_down, prompt_move_end, prompt_move_home, prompt_move_up,
};

/// Outcome of handling a key event inside a single-line prompt or rename input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextInputAction {
    None,
    Changed,
    Submit,
    Cancel,
}

/// Applies common single-line text editing keys (`Esc`, `Enter`, `Backspace`, optional `Ctrl+U`, `Char`).
pub fn handle_simple_text_input_key(
    buf: &mut String,
    code: KeyCode,
    modifiers: KeyModifiers,
    allow_ctrl_u: bool,
) -> TextInputAction {
    match code {
        KeyCode::Esc => TextInputAction::Cancel,
        KeyCode::Enter => TextInputAction::Submit,
        KeyCode::Backspace => {
            buf.pop();
            TextInputAction::Changed
        }
        KeyCode::Char('u') if allow_ctrl_u && modifiers.contains(KeyModifiers::CONTROL) => {
            buf.clear();
            TextInputAction::Changed
        }
        KeyCode::Char(c) if is_plain_text_input(code, modifiers) => {
            buf.push(c);
            TextInputAction::Changed
        }
        _ => TextInputAction::None,
    }
}

/// Outcome of handling a key event in a multi-line cursor-tracked prompt buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptKeyAction {
    None,
    Changed,
    Submit,
    Cancel,
}

/// Mutable view into a prompt buffer and its character cursor offset.
pub struct PromptBufferMut<'a> {
    pub text: &'a mut String,
    pub cursor: &'a mut usize,
}

impl<'a> PromptBufferMut<'a> {
    pub fn insert_char(&mut self, c: char) {
        prompt_insert_char(self.text, self.cursor, c);
    }

    pub fn backspace(&mut self) {
        prompt_backspace(self.text, self.cursor);
    }

    pub fn delete(&mut self) {
        prompt_delete(self.text, self.cursor);
    }

    pub fn move_left(&mut self) {
        *self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn move_right(&mut self) {
        let max_len = self.text.chars().count();
        if *self.cursor < max_len {
            *self.cursor += 1;
        }
    }

    pub fn move_up(&mut self, wrap_width: usize) {
        *self.cursor = prompt_move_up(self.text, *self.cursor, wrap_width);
    }

    pub fn move_down(&mut self, wrap_width: usize) {
        *self.cursor = prompt_move_down(self.text, *self.cursor, wrap_width);
    }

    pub fn move_home(&mut self, wrap_width: usize) {
        *self.cursor = prompt_move_home(self.text, *self.cursor, wrap_width);
    }

    pub fn move_end(&mut self, wrap_width: usize) {
        *self.cursor = prompt_move_end(self.text, *self.cursor, wrap_width);
    }
}

/// Handles navigation, editing, newline (`Shift+Enter`/`Alt+Enter`), submit (`Enter`), and `Esc`.
pub fn handle_multiline_prompt_key(
    buf: &mut PromptBufferMut<'_>,
    code: KeyCode,
    modifiers: KeyModifiers,
    wrap_width: usize,
) -> PromptKeyAction {
    match code {
        KeyCode::Esc => PromptKeyAction::Cancel,
        KeyCode::Enter if modifiers.contains(KeyModifiers::SHIFT) || modifiers.contains(KeyModifiers::ALT) => {
            buf.insert_char('\n');
            PromptKeyAction::Changed
        }
        KeyCode::Enter => PromptKeyAction::Submit,
        KeyCode::Backspace => {
            buf.backspace();
            PromptKeyAction::Changed
        }
        KeyCode::Delete => {
            buf.delete();
            PromptKeyAction::Changed
        }
        KeyCode::Left => {
            buf.move_left();
            PromptKeyAction::None
        }
        KeyCode::Right => {
            buf.move_right();
            PromptKeyAction::None
        }
        KeyCode::Up => {
            buf.move_up(wrap_width);
            PromptKeyAction::None
        }
        KeyCode::Down => {
            buf.move_down(wrap_width);
            PromptKeyAction::None
        }
        KeyCode::Home => {
            buf.move_home(wrap_width);
            PromptKeyAction::None
        }
        KeyCode::End => {
            buf.move_end(wrap_width);
            PromptKeyAction::None
        }
        KeyCode::Char(c) if is_plain_text_input(code, modifiers) => {
            buf.insert_char(c);
            PromptKeyAction::Changed
        }
        _ => PromptKeyAction::None,
    }
}

pub fn prompt_insert_char(text: &mut String, cursor: &mut usize, c: char) {
    let total_chars = text.chars().count();
    let clamped = (*cursor).min(total_chars);
    let byte_offset = text
        .char_indices()
        .nth(clamped)
        .map(|(b, _)| b)
        .unwrap_or(text.len());
    text.insert(byte_offset, c);
    *cursor = clamped + 1;
}

pub fn prompt_backspace(text: &mut String, cursor: &mut usize) {
    let total_chars = text.chars().count();
    let clamped = (*cursor).min(total_chars);
    if clamped > 0 {
        let remove_idx = clamped - 1;
        if let Some((byte_offset, ch)) = text.char_indices().nth(remove_idx) {
            text.drain(byte_offset..byte_offset + ch.len_utf8());
            *cursor = remove_idx;
        }
    }
}

pub fn prompt_delete(text: &mut String, cursor: &mut usize) {
    let total_chars = text.chars().count();
    let clamped = (*cursor).min(total_chars);
    if clamped < total_chars {
        if let Some((byte_offset, ch)) = text.char_indices().nth(clamped) {
            text.drain(byte_offset..byte_offset + ch.len_utf8());
        }
    }
}

/// Returns a prefix of `s` at most `max_bytes` bytes long without splitting a UTF-8 code point.
pub fn truncate_utf8(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}
