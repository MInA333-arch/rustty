// SPDX-License-Identifier: GPL-3.0-only

use alacritty_terminal::term::TermMode;
use egui::{Key, Modifiers};

/// Encode a key event for the PTY. Printable keys without Ctrl are left to
/// egui's `Event::Text`, which handles keyboard layouts and dead keys.
pub fn encode_key(key: Key, modifiers: Modifiers, mode: TermMode) -> Option<Vec<u8>> {
    let ctrl = modifiers.ctrl || modifiers.command;
    let alt = modifiers.alt;
    let shift = modifiers.shift;
    let _mods = modifier_code(modifiers);

    match key {
        Key::Enter => {
            if alt {
                Some(b"\x1b\r".to_vec())
            } else {
                Some(b"\r".to_vec())
            }
        }
        Key::Escape => {
            if alt {
                Some(b"\x1b\x1b".to_vec())
            } else {
                Some(b"\x1b".to_vec())
            }
        }
        Key::Tab => {
            if shift {
                Some(b"\x1b[Z".to_vec())
            } else if alt {
                Some(b"\x1b\t".to_vec())
            } else {
                Some(b"\t".to_vec())
            }
        }
        Key::Backspace => {
            if alt {
                Some(b"\x1b\x7f".to_vec())
            } else if ctrl {
                Some(vec![0x08])
            } else {
                Some(vec![0x7f])
            }
        }
        Key::Space => {
            if ctrl {
                Some(vec![0])
            } else if alt {
                Some(b"\x1b ".to_vec())
            } else {
                None
            }
        }
        Key::ArrowUp => Some(cursor_key(b'A', mode, modifiers)),
        Key::ArrowDown => Some(cursor_key(b'B', mode, modifiers)),
        Key::ArrowRight => Some(cursor_key(b'C', mode, modifiers)),
        Key::ArrowLeft => Some(cursor_key(b'D', mode, modifiers)),
        Key::Home => Some(cursor_key(b'H', mode, modifiers)),
        Key::End => Some(cursor_key(b'F', mode, modifiers)),
        Key::Insert => Some(tilde_key(2, modifiers)),
        Key::Delete => Some(tilde_key(3, modifiers)),
        Key::PageUp => Some(tilde_key(5, modifiers)),
        Key::PageDown => Some(tilde_key(6, modifiers)),
        Key::F1 => Some(function_key(1, b'P', modifiers)),
        Key::F2 => Some(function_key(2, b'Q', modifiers)),
        Key::F3 => Some(function_key(3, b'R', modifiers)),
        Key::F4 => Some(function_key(4, b'S', modifiers)),
        Key::F5 => Some(function_key(5, 0, modifiers)),
        Key::F6 => Some(function_key(6, 0, modifiers)),
        Key::F7 => Some(function_key(7, 0, modifiers)),
        Key::F8 => Some(function_key(8, 0, modifiers)),
        Key::F9 => Some(function_key(9, 0, modifiers)),
        Key::F10 => Some(function_key(10, 0, modifiers)),
        Key::F11 => Some(function_key(11, 0, modifiers)),
        Key::F12 => Some(function_key(12, 0, modifiers)),
        _ => {
            if ctrl {
                if let Some(byte) = control_byte(key) {
                    if alt {
                        return Some(vec![0x1b, byte]);
                    }
                    return Some(vec![byte]);
                }
            }
            None
        }
    }
}

/// Text events already carry the shifted/layout-specific character. Alt is
/// translated into an ESC prefix, which is what terminal applications expect.
pub fn encode_text(text: &str, modifiers: Modifiers) -> Option<Vec<u8>> {
    if text.is_empty() || modifiers.ctrl || modifiers.command {
        return None;
    }
    if modifiers.alt {
        let mut bytes = Vec::with_capacity(text.len() + 1);
        bytes.push(0x1b);
        bytes.extend_from_slice(text.as_bytes());
        Some(bytes)
    } else {
        Some(text.as_bytes().to_vec())
    }
}

pub fn modifier_code(modifiers: Modifiers) -> u8 {
    1 + u8::from(modifiers.shift) + 2 * u8::from(modifiers.alt) + 4 * u8::from(modifiers.ctrl)
}

fn cursor_key(letter: u8, mode: TermMode, modifiers: Modifiers) -> Vec<u8> {
    if modifier_code(modifiers) > 1 {
        format!("\x1b[1;{}{}", modifier_code(modifiers), letter as char).into_bytes()
    } else if mode.contains(TermMode::APP_CURSOR) {
        vec![0x1b, b'O', letter]
    } else {
        vec![0x1b, b'[', letter]
    }
}

fn tilde_key(number: u8, modifiers: Modifiers) -> Vec<u8> {
    if modifier_code(modifiers) > 1 {
        format!("\x1b[{};{}~", number, modifier_code(modifiers)).into_bytes()
    } else {
        format!("\x1b[{}~", number).into_bytes()
    }
}

fn function_key(number: u8, letter: u8, modifiers: Modifiers) -> Vec<u8> {
    if number <= 4 {
        if modifier_code(modifiers) > 1 {
            format!("\x1b[1;{}{}", modifier_code(modifiers), letter as char).into_bytes()
        } else {
            vec![0x1b, b'O', letter]
        }
    } else {
        let code = match number {
            5 => 15,
            6 => 17,
            7 => 18,
            8 => 19,
            9 => 20,
            10 => 21,
            11 => 23,
            12 => 24,
            _ => 15,
        };
        if modifier_code(modifiers) > 1 {
            format!("\x1b[{};{}~", code, modifier_code(modifiers)).into_bytes()
        } else {
            format!("\x1b[{}~", code).into_bytes()
        }
    }
}

fn control_byte(key: Key) -> Option<u8> {
    Some(match key {
        Key::A => 0x01,
        Key::B => 0x02,
        Key::C => 0x03,
        Key::D => 0x04,
        Key::E => 0x05,
        Key::F => 0x06,
        Key::G => 0x07,
        Key::H => 0x08,
        Key::I => 0x09,
        Key::J => 0x0a,
        Key::K => 0x0b,
        Key::L => 0x0c,
        Key::M => 0x0d,
        Key::N => 0x0e,
        Key::O => 0x0f,
        Key::P => 0x10,
        Key::Q => 0x11,
        Key::R => 0x12,
        Key::S => 0x13,
        Key::T => 0x14,
        Key::U => 0x15,
        Key::V => 0x16,
        Key::W => 0x17,
        Key::X => 0x18,
        Key::Y => 0x19,
        Key::Z => 0x1a,
        Key::Num2 => 0x00,
        Key::Num6 => 0x1e,
        Key::Num0 => 0x00,
        Key::OpenBracket => 0x1b,
        Key::CloseBracket => 0x1d,
        Key::Backslash => 0x1c,
        Key::Minus => 0x1f,
        Key::Slash => 0x1f,
        Key::Backtick => 0x00,
        _ => return None,
    })
}

pub fn paste_sequence(text: &str, mode: TermMode) -> Vec<u8> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if mode.contains(TermMode::BRACKETED_PASTE) {
        let mut bytes = Vec::with_capacity(text.len() + 12);
        bytes.extend_from_slice(b"\x1b[200~");
        bytes.extend_from_slice(text.as_bytes());
        bytes.extend_from_slice(b"\x1b[201~");
        bytes
    } else {
        text.into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_and_control_keys() {
        let none = Modifiers::NONE;
        assert_eq!(
            encode_key(Key::Enter, none, TermMode::empty()),
            Some(b"\r".to_vec())
        );
        assert_eq!(
            encode_key(Key::C, Modifiers::CTRL, TermMode::empty()),
            Some(vec![0x03])
        );
    }

    #[test]
    fn cursor_keys_respect_application_mode() {
        let none = Modifiers::NONE;
        assert_eq!(
            encode_key(Key::ArrowUp, none, TermMode::empty()),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            encode_key(Key::ArrowDown, none, TermMode::APP_CURSOR),
            Some(b"\x1bOB".to_vec())
        );
    }

    #[test]
    fn text_and_paste_encoding() {
        assert_eq!(encode_text("a", Modifiers::NONE), Some(b"a".to_vec()));
        assert_eq!(encode_text("a", Modifiers::ALT), Some(b"\x1ba".to_vec()));
        assert_eq!(encode_text("a", Modifiers::CTRL), None);

        let bracketed = TermMode::BRACKETED_PASTE;
        assert_eq!(
            paste_sequence("a\r\nb", bracketed),
            b"\x1b[200~a\nb\x1b[201~".to_vec()
        );
        assert_eq!(
            paste_sequence("a\r\nb", TermMode::empty()),
            b"a\nb".to_vec()
        );
    }
}
