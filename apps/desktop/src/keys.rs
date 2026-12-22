//! Turns Iced keyboard events into the engine's [`KeyPress`]es.
//!
//! The numeric keypad is read by physical key, so it works with Num Lock off
//! (Sibelius users rely on it). Digits on the main row are read by physical
//! key too, so Shift+3 is still a 3. Letters follow the keyboard layout.

use iced::keyboard::{self, Key, key::Code, key::Named, key::Physical};
use notare_engine::input::{KeyCode, KeyPress, Mods, PadKey};

/// The engine's key press for an Iced key event, if the key is one the key
/// maps use.
pub fn key_press(
    key: &Key,
    physical: &Physical,
    modifiers: keyboard::Modifiers,
) -> Option<KeyPress> {
    let mods = Mods {
        shift: modifiers.shift(),
        command: modifiers.command(),
        alt: modifiers.alt(),
    };
    if let Physical::Code(code) = physical {
        let pad = match code {
            Code::Numpad0 => Some(PadKey::Digit(0)),
            Code::Numpad1 => Some(PadKey::Digit(1)),
            Code::Numpad2 => Some(PadKey::Digit(2)),
            Code::Numpad3 => Some(PadKey::Digit(3)),
            Code::Numpad4 => Some(PadKey::Digit(4)),
            Code::Numpad5 => Some(PadKey::Digit(5)),
            Code::Numpad6 => Some(PadKey::Digit(6)),
            Code::Numpad7 => Some(PadKey::Digit(7)),
            Code::Numpad8 => Some(PadKey::Digit(8)),
            Code::Numpad9 => Some(PadKey::Digit(9)),
            Code::NumpadDecimal | Code::NumpadComma => Some(PadKey::Dot),
            Code::NumpadEnter => Some(PadKey::Enter),
            Code::NumpadAdd => Some(PadKey::Plus),
            Code::NumpadSubtract => Some(PadKey::Minus),
            Code::NumpadDivide => Some(PadKey::Slash),
            Code::NumpadMultiply => Some(PadKey::Star),
            // The Mac keypad's top row: Clear, =, /, *.
            Code::NumpadEqual => Some(PadKey::Equal),
            _ => None,
        };
        if let Some(pad) = pad {
            return Some(KeyPress::with(KeyCode::Pad(pad), mods));
        }
        let digit = match code {
            Code::Digit0 => Some(0),
            Code::Digit1 => Some(1),
            Code::Digit2 => Some(2),
            Code::Digit3 => Some(3),
            Code::Digit4 => Some(4),
            Code::Digit5 => Some(5),
            Code::Digit6 => Some(6),
            Code::Digit7 => Some(7),
            Code::Digit8 => Some(8),
            Code::Digit9 => Some(9),
            _ => None,
        };
        if let Some(d) = digit {
            return Some(KeyPress::with(KeyCode::Digit(d), mods));
        }
        // With Alt (Option on a Mac) the layout's character is a symbol
        // (Option+N types ˜), so letters are read by physical key.
        if mods.alt
            && let Some(letter) = physical_letter(*code)
        {
            return Some(KeyPress::with(KeyCode::Letter(letter), mods));
        }
        // The same for the punctuation the key maps use with Alt.
        if mods.alt {
            let symbol = match code {
                Code::Equal => Some('='),
                Code::Minus => Some('-'),
                Code::Slash => Some('/'),
                Code::Backquote => Some('`'),
                Code::Period => Some('.'),
                Code::Comma => Some(','),
                Code::Semicolon => Some(';'),
                Code::BracketLeft => Some('['),
                Code::BracketRight => Some(']'),
                _ => None,
            };
            if let Some(ch) = symbol {
                return Some(KeyPress::with(KeyCode::Symbol(ch), mods));
            }
        }
    }
    let code = match key {
        Key::Named(named) => match named {
            Named::ArrowUp => KeyCode::Up,
            Named::ArrowDown => KeyCode::Down,
            Named::ArrowLeft => KeyCode::Left,
            Named::ArrowRight => KeyCode::Right,
            Named::PageUp => KeyCode::PageUp,
            Named::PageDown => KeyCode::PageDown,
            Named::Home => KeyCode::Home,
            Named::End => KeyCode::End,
            Named::Enter => KeyCode::Enter,
            Named::Escape => KeyCode::Escape,
            Named::Delete => KeyCode::Delete,
            Named::Backspace => KeyCode::Backspace,
            Named::Tab => KeyCode::Tab,
            Named::Space => KeyCode::Space,
            Named::F1 => KeyCode::F(1),
            Named::F2 => KeyCode::F(2),
            Named::F3 => KeyCode::F(3),
            Named::F4 => KeyCode::F(4),
            Named::F5 => KeyCode::F(5),
            Named::F6 => KeyCode::F(6),
            Named::F7 => KeyCode::F(7),
            Named::F8 => KeyCode::F(8),
            Named::F9 => KeyCode::F(9),
            Named::F10 => KeyCode::F(10),
            Named::F11 => KeyCode::F(11),
            Named::F12 => KeyCode::F(12),
            _ => return None,
        },
        Key::Character(c) => {
            let ch = c.chars().next()?;
            if ch.is_ascii_alphabetic() {
                KeyCode::Letter(ch.to_ascii_lowercase())
            } else {
                KeyCode::Symbol(ch)
            }
        }
        Key::Unidentified => return None,
    };
    Some(KeyPress::with(code, mods))
}

/// Dorico types a note in the octave below with Ctrl+Alt and its letter; on a
/// Mac, with Control alone.
pub fn mac_octave_below(physical: &Physical, modifiers: keyboard::Modifiers) -> Option<KeyPress> {
    if !cfg!(target_os = "macos") || modifiers != keyboard::Modifiers::CTRL {
        return None;
    }
    let Physical::Code(code) = physical else {
        return None;
    };
    let letter = physical_letter(*code).filter(|l| ('a'..='g').contains(l))?;
    let mods = Mods {
        command: true,
        alt: true,
        ..Default::default()
    };
    Some(KeyPress::with(KeyCode::Letter(letter), mods))
}

/// The letter on a physical key (US positions).
fn physical_letter(code: Code) -> Option<char> {
    let letters = [
        (Code::KeyA, 'a'),
        (Code::KeyB, 'b'),
        (Code::KeyC, 'c'),
        (Code::KeyD, 'd'),
        (Code::KeyE, 'e'),
        (Code::KeyF, 'f'),
        (Code::KeyG, 'g'),
        (Code::KeyH, 'h'),
        (Code::KeyI, 'i'),
        (Code::KeyJ, 'j'),
        (Code::KeyK, 'k'),
        (Code::KeyL, 'l'),
        (Code::KeyM, 'm'),
        (Code::KeyN, 'n'),
        (Code::KeyO, 'o'),
        (Code::KeyP, 'p'),
        (Code::KeyQ, 'q'),
        (Code::KeyR, 'r'),
        (Code::KeyS, 's'),
        (Code::KeyT, 't'),
        (Code::KeyU, 'u'),
        (Code::KeyV, 'v'),
        (Code::KeyW, 'w'),
        (Code::KeyX, 'x'),
        (Code::KeyY, 'y'),
        (Code::KeyZ, 'z'),
    ];
    letters.iter().find(|(c, _)| *c == code).map(|(_, l)| *l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keypad_digits_and_letters() {
        let none = keyboard::Modifiers::empty();
        let k = key_press(
            &Key::Named(Named::End),
            &Physical::Code(Code::Numpad1),
            none,
        );
        assert_eq!(k.unwrap().code, KeyCode::Pad(PadKey::Digit(1)));
        let k = key_press(
            &Key::Character("E".into()),
            &Physical::Code(Code::KeyE),
            keyboard::Modifiers::SHIFT,
        )
        .unwrap();
        assert_eq!(k.code, KeyCode::Letter('e'));
        assert!(k.mods.shift);
        let k = key_press(
            &Key::Character("#".into()),
            &Physical::Code(Code::Digit3),
            keyboard::Modifiers::SHIFT,
        );
        assert_eq!(k.unwrap().code, KeyCode::Digit(3));
        // Option+N on a Mac types a tilde; it is still Ctrl+Alt+N.
        let k = key_press(
            &Key::Character("˜".into()),
            &Physical::Code(Code::KeyN),
            keyboard::Modifiers::ALT | keyboard::Modifiers::COMMAND,
        )
        .unwrap();
        assert_eq!(k.code, KeyCode::Letter('n'));
        let k = key_press(
            &Key::Character("=".into()),
            &Physical::Code(Code::NumpadEqual),
            keyboard::Modifiers::empty(),
        );
        assert_eq!(k.unwrap().code, KeyCode::Pad(PadKey::Equal));
        // Dorico's Space moves the caret, and Alt+[ is read by its place.
        let k = key_press(
            &Key::Named(Named::Space),
            &Physical::Code(Code::Space),
            keyboard::Modifiers::empty(),
        );
        assert_eq!(k.unwrap().code, KeyCode::Space);
        let k = key_press(
            &Key::Character("“".into()),
            &Physical::Code(Code::BracketLeft),
            keyboard::Modifiers::ALT,
        );
        assert_eq!(k.unwrap().code, KeyCode::Symbol('['));
    }
}
