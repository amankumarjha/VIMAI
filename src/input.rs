use crossterm::event::{KeyCode, KeyModifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyCombo {
    pub code: KeyCode,
    pub modifiers: KeyModifiers,
}

pub fn parse_key_combo(s: &str) -> Option<KeyCombo> {
    let s = s.trim().to_lowercase();
    if s.is_empty() {
        return None;
    }

    let parts: Vec<&str> = s.split('+').collect();
    let mut modifiers = KeyModifiers::empty();

    let mut key_part = "";
    for (i, &part) in parts.iter().enumerate() {
        if i == parts.len() - 1 {
            key_part = part;
        } else {
            match part {
                "ctrl" | "control" => modifiers.insert(KeyModifiers::CONTROL),
                "alt" | "opt" | "option" | "meta" => modifiers.insert(KeyModifiers::ALT),
                "shift" => modifiers.insert(KeyModifiers::SHIFT),
                _ => {}
            }
        }
    }

    let code = match key_part {
        "enter" | "return" => KeyCode::Enter,
        "tab" => {
            if modifiers.contains(KeyModifiers::SHIFT) {
                KeyCode::BackTab
            } else {
                KeyCode::Tab
            }
        }
        "backtab" => {
            modifiers.insert(KeyModifiers::SHIFT);
            KeyCode::BackTab
        }
        "esc" | "escape" => KeyCode::Esc,
        "backspace" => KeyCode::Backspace,
        "space" => KeyCode::Char(' '),
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "insert" => KeyCode::Insert,
        "delete" => KeyCode::Delete,
        f if f.starts_with('f') && f.len() >= 2 => {
            if let Ok(num) = f[1..].parse::<u8>() {
                if (1..=12).contains(&num) {
                    KeyCode::F(num)
                } else {
                    return None;
                }
            } else {
                return None;
            }
        }
        c if c.chars().count() == 1 => {
            let ch = c.chars().next()?;
            KeyCode::Char(ch)
        }
        _ => return None,
    };

    Some(KeyCombo { code, modifiers })
}

pub fn matches_key_combo(code: KeyCode, modifiers: KeyModifiers, expected: &str) -> bool {
    let Some(target) = parse_key_combo(expected) else {
        return false;
    };

    // Normalize characters to lowercase if matching Char
    let code_matches = match (code, target.code) {
        (KeyCode::Char(c1), KeyCode::Char(c2)) => c1.eq_ignore_ascii_case(&c2),
        (KeyCode::BackTab, KeyCode::Tab) | (KeyCode::Tab, KeyCode::BackTab) => true,
        (a, b) => a == b,
    };

    if !code_matches {
        return false;
    }

    // Check modifiers
    let mut actual_mods = modifiers;
    if code == KeyCode::BackTab {
        actual_mods.insert(KeyModifiers::SHIFT);
    }

    // Ignore SHIFT if code is an uppercase character
    let mut expected_mods = target.modifiers;
    if let KeyCode::Char(c) = code {
        if c.is_ascii_uppercase() && actual_mods.contains(KeyModifiers::SHIFT) {
            actual_mods.remove(KeyModifiers::SHIFT);
            expected_mods.remove(KeyModifiers::SHIFT);
        }
    }

    actual_mods == expected_mods
}

pub fn matches_any_binding(code: KeyCode, modifiers: KeyModifiers, bindings: &[String]) -> bool {
    bindings
        .iter()
        .any(|b| matches_key_combo(code, modifiers, b))
}

pub fn parse_chord_binding(s: &str) -> Option<Vec<KeyCombo>> {
    let mut combos = Vec::new();
    for part in s.split_whitespace() {
        combos.push(parse_key_combo(part)?);
    }
    if combos.is_empty() {
        None
    } else {
        Some(combos)
    }
}

pub fn matches_chord(
    history: &[KeyCombo],
    current: KeyCombo,
    binding: &str,
) -> bool {
    let Some(expected_chord) = parse_chord_binding(binding) else {
        return false;
    };
    if expected_chord.is_empty() {
        return false;
    }
    if expected_chord.len() == 1 && history.is_empty() {
        return combo_matches(current, &expected_chord[0]);
    }
    if expected_chord.len() == history.len() + 1 {
        for (h, exp) in history.iter().zip(&expected_chord[..history.len()]) {
            if !combo_matches(*h, exp) {
                return false;
            }
        }
        return combo_matches(current, &expected_chord[history.len()]);
    }
    false
}

pub fn matches_any_chord(
    history: &[KeyCombo],
    current: KeyCombo,
    bindings: &[String],
) -> bool {
    bindings.iter().any(|b| matches_chord(history, current, b))
}

pub fn is_chord_prefix(
    history: &[KeyCombo],
    current: KeyCombo,
    binding: &str,
) -> bool {
    let Some(expected_chord) = parse_chord_binding(binding) else {
        return false;
    };
    if expected_chord.len() <= history.len() + 1 {
        return false;
    }
    for (h, exp) in history.iter().zip(&expected_chord[..history.len()]) {
        if !combo_matches(*h, exp) {
            return false;
        }
    }
    combo_matches(current, &expected_chord[history.len()])
}

pub fn is_any_chord_prefix(
    history: &[KeyCombo],
    current: KeyCombo,
    bindings: &[String],
) -> bool {
    bindings.iter().any(|b| is_chord_prefix(history, current, b))
}

fn combo_matches(actual: KeyCombo, target: &KeyCombo) -> bool {
    let code_matches = match (actual.code, target.code) {
        (KeyCode::Char(c1), KeyCode::Char(c2)) => c1.eq_ignore_ascii_case(&c2),
        (KeyCode::BackTab, KeyCode::Tab) | (KeyCode::Tab, KeyCode::BackTab) => true,
        (a, b) => a == b,
    };
    if !code_matches {
        return false;
    }
    let mut actual_mods = actual.modifiers;
    if actual.code == KeyCode::BackTab {
        actual_mods.insert(KeyModifiers::SHIFT);
    }
    let mut expected_mods = target.modifiers;
    if let KeyCode::Char(c) = actual.code {
        if c.is_ascii_uppercase() && actual_mods.contains(KeyModifiers::SHIFT) {
            actual_mods.remove(KeyModifiers::SHIFT);
            expected_mods.remove(KeyModifiers::SHIFT);
        }
    }
    actual_mods == expected_mods
}

pub fn is_plain_text_input(code: KeyCode, modifiers: KeyModifiers) -> bool {
    if modifiers.contains(KeyModifiers::CONTROL) || modifiers.contains(KeyModifiers::ALT) {
        return false;
    }
    matches!(code, KeyCode::Char(_))
}

pub fn key_to_pty_bytes(code: KeyCode, modifiers: KeyModifiers) -> Option<Vec<u8>> {
    if modifiers.contains(KeyModifiers::CONTROL) {
        if let KeyCode::Char(c) = code {
            let lower = c.to_ascii_lowercase();
            if lower.is_ascii_lowercase() {
                let ascii_val = (lower as u8) - b'a' + 1;
                return Some(vec![ascii_val]);
            }
        }
    }

    match code {
        KeyCode::Char(c) => {
            let mut buf = [0u8; 4];
            let s = c.encode_utf8(&mut buf);
            Some(s.as_bytes().to_vec())
        }
        KeyCode::Enter => Some(vec![b'\r']),
        KeyCode::Backspace => Some(vec![0x7f]),
        KeyCode::Tab => Some(vec![b'\t']),
        KeyCode::BackTab => Some(b"\x1b[Z".to_vec()),
        KeyCode::Esc => Some(vec![0x1b]),
        KeyCode::Up => Some(b"\x1b[A".to_vec()),
        KeyCode::Down => Some(b"\x1b[B".to_vec()),
        KeyCode::Right => Some(b"\x1b[C".to_vec()),
        KeyCode::Left => Some(b"\x1b[D".to_vec()),
        KeyCode::Home => Some(b"\x1b[H".to_vec()),
        KeyCode::End => Some(b"\x1b[F".to_vec()),
        KeyCode::PageUp => Some(b"\x1b[5~".to_vec()),
        KeyCode::PageDown => Some(b"\x1b[6~".to_vec()),
        KeyCode::Delete => Some(b"\x1b[3~".to_vec()),
        KeyCode::F(1) => Some(b"\x1bOP".to_vec()),
        KeyCode::F(2) => Some(b"\x1bOQ".to_vec()),
        KeyCode::F(3) => Some(b"\x1bOR".to_vec()),
        KeyCode::F(4) => Some(b"\x1bOS".to_vec()),
        KeyCode::F(5) => Some(b"\x1b[15~".to_vec()),
        KeyCode::F(6) => Some(b"\x1b[17~".to_vec()),
        KeyCode::F(7) => Some(b"\x1b[18~".to_vec()),
        KeyCode::F(8) => Some(b"\x1b[19~".to_vec()),
        KeyCode::F(9) => Some(b"\x1b[20~".to_vec()),
        KeyCode::F(10) => Some(b"\x1b[21~".to_vec()),
        KeyCode::F(11) => Some(b"\x1b[23~".to_vec()),
        KeyCode::F(12) => Some(b"\x1b[24~".to_vec()),
        _ => None,
    }
}

