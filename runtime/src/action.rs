//! Shared vocabulary used across layout loading, the controller state
//! machine, and the output backends. No gilrs/uinput/windows types here.

use std::fmt;

use serde::Deserialize;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Direction {
    N,
    NE,
    E,
    SE,
    S,
    SW,
    W,
    NW,
}

impl Direction {
    /// Ring order, matching the compass layout used throughout the Python
    /// tooling and this daemon. Index is what direction.rs's bucketing math
    /// operates on.
    pub const RING: [Direction; 8] = [
        Direction::N,
        Direction::NE,
        Direction::E,
        Direction::SE,
        Direction::S,
        Direction::SW,
        Direction::W,
        Direction::NW,
    ];

    pub fn from_str_label(s: &str) -> Option<Direction> {
        Some(match s {
            "N" => Direction::N,
            "NE" => Direction::NE,
            "E" => Direction::E,
            "SE" => Direction::SE,
            "S" => Direction::S,
            "SW" => Direction::SW,
            "W" => Direction::W,
            "NW" => Direction::NW,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Deserialize)]
pub enum FaceButton {
    A,
    B,
    X,
    Y,
}

impl FaceButton {
    pub fn from_str_label(s: &str) -> Option<FaceButton> {
        Some(match s {
            "A" => FaceButton::A,
            "B" => FaceButton::B,
            "X" => FaceButton::X,
            "Y" => FaceButton::Y,
            _ => return None,
        })
    }
}

impl fmt::Display for FaceButton {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            FaceButton::A => "A",
            FaceButton::B => "B",
            FaceButton::X => "X",
            FaceButton::Y => "Y",
        };
        write!(f, "{s}")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Modifier {
    Shift,
    Ctrl,
    Alt,
    Meta,
}

impl Modifier {
    fn from_str_label(s: &str) -> Option<Modifier> {
        Some(match s {
            "Shift" => Modifier::Shift,
            "Ctrl" => Modifier::Ctrl,
            "Alt" => Modifier::Alt,
            "Meta" => Modifier::Meta,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ControlKey {
    Space,
    Backspace,
    Enter,
    Tab,
}

impl ControlKey {
    fn from_str_label(s: &str) -> Option<ControlKey> {
        Some(match s {
            "Space" => ControlKey::Space,
            "Backspace" => ControlKey::Backspace,
            "Enter" => ControlKey::Enter,
            "Tab" => ControlKey::Tab,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Type this literal character as-is (case is already baked in by the
    /// layout files, e.g. the uppercase layer already has 'A' not 'a').
    Char(char),
    /// A control/modifier action, e.g. plain Enter, or "Ctrl+Backspace".
    Control(ControlKey, Vec<Modifier>),
}

/// Parses any "Mod+Mod+...+Key" control string produced by the layout
/// tooling ("Space", "Ctrl+Backspace", "Shift+Enter", ...) into an Action.
/// Generic over modifier count so future combos need no code changes here.
pub fn parse_control_string(s: &str) -> Option<Action> {
    let mut parts: Vec<&str> = s.split('+').collect();
    let base = parts.pop()?;
    let key = ControlKey::from_str_label(base)?;

    let mut mods = Vec::with_capacity(parts.len());
    for m in parts {
        mods.push(Modifier::from_str_label(m)?);
    }

    Some(Action::Control(key, mods))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_control_key() {
        assert_eq!(
            parse_control_string("Space"),
            Some(Action::Control(ControlKey::Space, vec![]))
        );
    }

    #[test]
    fn parses_single_modifier_combo() {
        assert_eq!(
            parse_control_string("Ctrl+Backspace"),
            Some(Action::Control(ControlKey::Backspace, vec![Modifier::Ctrl]))
        );
        assert_eq!(
            parse_control_string("Shift+Enter"),
            Some(Action::Control(ControlKey::Enter, vec![Modifier::Shift]))
        );
    }

    #[test]
    fn parses_multi_modifier_combo() {
        assert_eq!(
            parse_control_string("Ctrl+Alt+Tab"),
            Some(Action::Control(
                ControlKey::Tab,
                vec![Modifier::Ctrl, Modifier::Alt]
            ))
        );
    }

    #[test]
    fn rejects_unknown_base_key() {
        assert_eq!(parse_control_string("Ctrl+Whatever"), None);
    }

    #[test]
    fn rejects_unknown_modifier() {
        assert_eq!(parse_control_string("Whatever+Enter"), None);
    }
}
