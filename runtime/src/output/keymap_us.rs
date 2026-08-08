//! Platform-agnostic `Keycode` and the US-QWERTY char -> (Keycode, shift?)
//! table. Only the Linux (uinput) backend actually consults this table for
//! literal characters — Windows injects raw Unicode via `KEYEVENTF_UNICODE`
//! and sidesteps keyboard-layout dependence entirely. It's kept here rather
//! than inside linux.rs so its completeness is unit-testable on any dev
//! machine (this one included) without `#[cfg(target_os = "linux")]` gating
//! the tests.

use crate::action::ControlKey;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[allow(dead_code)] // not every letter/digit is necessarily hit by current layouts
pub enum Keycode {
    A, B, C, D, E, F, G, H, I, J, K, L, M,
    N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    Num0, Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9,
    Minus, Equal, LeftBrace, RightBrace, Backslash,
    Semicolon, Apostrophe, Grave, Comma, Dot, Slash,
    Space, Enter, Tab, Backspace,
}

fn letter_keycode(c: char) -> Option<Keycode> {
    use Keycode::*;
    Some(match c {
        'a' => A, 'b' => B, 'c' => C, 'd' => D, 'e' => E, 'f' => F, 'g' => G,
        'h' => H, 'i' => I, 'j' => J, 'k' => K, 'l' => L, 'm' => M, 'n' => N,
        'o' => O, 'p' => P, 'q' => Q, 'r' => R, 's' => S, 't' => T, 'u' => U,
        'v' => V, 'w' => W, 'x' => X, 'y' => Y, 'z' => Z,
        _ => return None,
    })
}

fn digit_keycode(c: char) -> Option<Keycode> {
    use Keycode::*;
    Some(match c {
        '0' => Num0, '1' => Num1, '2' => Num2, '3' => Num3, '4' => Num4,
        '5' => Num5, '6' => Num6, '7' => Num7, '8' => Num8, '9' => Num9,
        _ => return None,
    })
}

/// The 32 printable-ASCII symbol characters, standard US-QWERTY physical
/// position + whether Shift is held.
fn symbol_keycode(c: char) -> Option<(Keycode, bool)> {
    use Keycode::*;
    Some(match c {
        '!' => (Num1, true),
        '"' => (Apostrophe, true),
        '#' => (Num3, true),
        '$' => (Num4, true),
        '%' => (Num5, true),
        '&' => (Num7, true),
        '\'' => (Apostrophe, false),
        '(' => (Num9, true),
        ')' => (Num0, true),
        '*' => (Num8, true),
        '+' => (Equal, true),
        ',' => (Comma, false),
        '-' => (Minus, false),
        '.' => (Dot, false),
        '/' => (Slash, false),
        ':' => (Semicolon, true),
        ';' => (Semicolon, false),
        '<' => (Comma, true),
        '=' => (Equal, false),
        '>' => (Dot, true),
        '?' => (Slash, true),
        '@' => (Num2, true),
        '[' => (LeftBrace, false),
        '\\' => (Backslash, false),
        ']' => (RightBrace, false),
        '^' => (Num6, true),
        '_' => (Minus, true),
        '`' => (Grave, false),
        '{' => (LeftBrace, true),
        '|' => (Backslash, true),
        '}' => (RightBrace, true),
        '~' => (Grave, true),
        _ => return None,
    })
}

/// Resolves any character the layout tooling might emit to a
/// (Keycode, needs_shift) pair, assuming an active US-QWERTY layout.
pub fn lookup_char(c: char) -> Option<(Keycode, bool)> {
    if let Some(k) = letter_keycode(c.to_ascii_lowercase()) {
        return Some((k, c.is_ascii_uppercase()));
    }
    if let Some(k) = digit_keycode(c) {
        return Some((k, false));
    }
    symbol_keycode(c)
}

pub fn control_key_to_keycode(key: ControlKey) -> Keycode {
    match key {
        ControlKey::Space => Keycode::Space,
        ControlKey::Enter => Keycode::Enter,
        ControlKey::Tab => Keycode::Tab,
        ControlKey::Backspace => Keycode::Backspace,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_all_lowercase_and_uppercase_letters() {
        for c in 'a'..='z' {
            assert!(lookup_char(c).is_some(), "missing lowercase {c}");
            assert!(
                lookup_char(c.to_ascii_uppercase()).is_some(),
                "missing uppercase {c}"
            );
        }
    }

    #[test]
    fn uppercase_letters_need_shift_lowercase_dont() {
        assert!(!lookup_char('a').unwrap().1);
        assert!(lookup_char('A').unwrap().1);
    }

    #[test]
    fn covers_all_digits() {
        for c in '0'..='9' {
            assert!(lookup_char(c).is_some(), "missing digit {c}");
        }
    }

    #[test]
    fn covers_all_32_symbols() {
        let symbols = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";
        assert_eq!(symbols.chars().count(), 32);
        for c in symbols.chars() {
            assert!(lookup_char(c).is_some(), "missing symbol {c:?}");
        }
    }
}
