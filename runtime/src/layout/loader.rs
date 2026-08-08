//! Parses the four `layout/*.json` files produced by the Python tooling and
//! normalizes them into one shared `LayoutLayer` shape, despite their
//! inconsistent per-file schemas.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use crate::action::{Action, Direction, FaceButton, parse_control_string};

#[derive(Debug, Default, Clone)]
pub struct LayoutLayer {
    pub directions: HashMap<Direction, HashMap<FaceButton, Action>>,
    pub center: HashMap<FaceButton, Action>,
}

impl LayoutLayer {
    /// Looks up the action for a resolved stick direction (`None` = center)
    /// and a face button. Absent (direction, button) combinations are a
    /// documented no-op, not an error — several real layout files have
    /// gaps (see loader tests).
    pub fn get(&self, direction: Option<Direction>, button: FaceButton) -> Option<&Action> {
        match direction {
            None => self.center.get(&button),
            Some(d) => self.directions.get(&d).and_then(|m| m.get(&button)),
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct LayoutSet {
    pub base: LayoutLayer,
    pub symbol: LayoutLayer,
    pub uppercase: LayoutLayer,
    pub numbers: LayoutLayer,
}

impl LayoutSet {
    pub fn load(layout_dir: &Path) -> Result<LayoutSet> {
        Ok(LayoutSet {
            base: load_char_layer(&layout_dir.join("layout.json"))?,
            symbol: load_char_layer(&layout_dir.join("symbol_layout.json"))?,
            uppercase: load_char_layer(&layout_dir.join("uppercase_layout.json"))?,
            numbers: load_number_layer(&layout_dir.join("number_layout.json"))?,
        })
    }
}

// --- Raw per-file shapes -----------------------------------------------
//
// layout.json / uppercase_layout.json entries carry "kind"/"category";
// symbol_layout.json carries "group" instead; number_layout.json carries
// "digit" instead of "char" at all. None of that metadata is needed at
// runtime — we normalize by *direction identity* ("C" = control actions,
// everything else = literal characters) rather than by these inconsistent
// fields, so one deserialization shape covers the three character-based
// files and only `char` is actually read out of it.

#[derive(Deserialize)]
struct CharEntry {
    button: String,
    char: String,
}

#[derive(Deserialize)]
struct DigitEntry {
    button: String,
    digit: u32,
}

type RawLayer<E> = HashMap<String, Vec<E>>;

fn parse_button(raw: &str, file: &Path) -> Result<FaceButton> {
    FaceButton::from_str_label(raw)
        .with_context(|| format!("{}: unrecognized button label {raw:?}", file.display()))
}

fn load_char_layer(path: &Path) -> Result<LayoutLayer> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let raw: RawLayer<CharEntry> =
        serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;

    let mut layer = LayoutLayer::default();

    for (direction_label, entries) in raw {
        for entry in entries {
            let button = parse_button(&entry.button, path)?;

            if direction_label == "C" {
                let action = parse_control_string(&entry.char).with_context(|| {
                    format!(
                        "{}: Center entry {:?} is not a recognized control action",
                        path.display(),
                        entry.char
                    )
                })?;
                layer.center.insert(button, action);
            } else {
                let direction = Direction::from_str_label(&direction_label).with_context(|| {
                    format!(
                        "{}: unrecognized direction {direction_label:?}",
                        path.display()
                    )
                })?;

                let mut chars = entry.char.chars();
                let c = chars.next().with_context(|| {
                    format!("{}: empty char field for a non-Center entry", path.display())
                })?;
                if chars.next().is_some() {
                    bail!(
                        "{}: non-Center char field {:?} has more than one character",
                        path.display(),
                        entry.char
                    );
                }

                layer
                    .directions
                    .entry(direction)
                    .or_default()
                    .insert(button, Action::Char(c));
            }
        }
    }

    Ok(layer)
}

fn load_number_layer(path: &Path) -> Result<LayoutLayer> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let raw: RawLayer<DigitEntry> =
        serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;

    let mut layer = LayoutLayer::default();

    for (direction_label, entries) in raw {
        // number_layout.json never has a "C" key (numbers only use
        // directions), but tolerate one gracefully rather than assume.
        for entry in entries {
            let button = parse_button(&entry.button, path)?;
            let c = char::from_digit(entry.digit, 10).with_context(|| {
                format!("{}: digit {} is not 0-9", path.display(), entry.digit)
            })?;

            if direction_label == "C" {
                layer.center.insert(button, Action::Char(c));
            } else {
                let direction = Direction::from_str_label(&direction_label).with_context(|| {
                    format!(
                        "{}: unrecognized direction {direction_label:?}",
                        path.display()
                    )
                })?;
                layer
                    .directions
                    .entry(direction)
                    .or_default()
                    .insert(button, Action::Char(c));
            }
        }
    }

    Ok(layer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn write_temp(json: &str) -> NamedTempFile {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(json.as_bytes()).unwrap();
        f
    }

    #[test]
    fn loads_base_layer_style_with_kind_category() {
        let f = write_temp(
            r#"{"N": [{"button":"A","char":"a","frequency":1,"kind":"letter","category":null}],
                "C": [{"button":"Y","char":"Space","frequency":null,"kind":"control","category":null}]}"#,
        );
        let layer = load_char_layer(f.path()).unwrap();
        assert_eq!(
            layer.directions[&Direction::N][&FaceButton::A],
            Action::Char('a')
        );
        assert_eq!(
            layer.center[&FaceButton::Y],
            Action::Control(crate::action::ControlKey::Space, vec![])
        );
    }

    #[test]
    fn loads_symbol_layer_style_with_group_and_ctrl_backspace() {
        let f = write_temp(
            r#"{"N": [{"button":"A","char":",","frequency":1,"group":"punctuation"}],
                "C": [{"button":"B","char":"Ctrl+Backspace","frequency":null,"group":null}]}"#,
        );
        let layer = load_char_layer(f.path()).unwrap();
        assert_eq!(
            layer.directions[&Direction::N][&FaceButton::A],
            Action::Char(',')
        );
        assert_eq!(
            layer.center[&FaceButton::B],
            Action::Control(
                crate::action::ControlKey::Backspace,
                vec![crate::action::Modifier::Ctrl]
            )
        );
    }

    #[test]
    fn loads_number_layer_style_digit_only_no_center() {
        let f = write_temp(r#"{"NE": [{"button":"Y","digit":0},{"button":"B","digit":1}]}"#);
        let layer = load_number_layer(f.path()).unwrap();
        assert_eq!(
            layer.directions[&Direction::NE][&FaceButton::Y],
            Action::Char('0')
        );
        assert!(layer.center.is_empty());
    }

    #[test]
    fn tolerates_partial_direction_like_real_symbol_layout_s() {
        // Regression fixture for the real symbol_layout.json's "S" direction,
        // which only has A/B filled (X/Y absent) — must not panic or error.
        let f = write_temp(r#"{"S": [{"button":"A","char":"_","frequency":1,"group":"misc"}]}"#);
        let layer = load_char_layer(f.path()).unwrap();
        assert_eq!(
            layer.get(Some(Direction::S), FaceButton::A),
            Some(&Action::Char('_'))
        );
        assert_eq!(layer.get(Some(Direction::S), FaceButton::X), None);
        assert_eq!(layer.get(Some(Direction::S), FaceButton::Y), None);
    }

    #[test]
    fn tolerates_missing_directions_like_real_number_layout() {
        // Regression fixture for number_layout.json only populating
        // NE/N/E and having no "C" at all.
        let f = write_temp(r#"{"NE": [{"button":"Y","digit":0}]}"#);
        let layer = load_number_layer(f.path()).unwrap();
        assert_eq!(layer.get(Some(Direction::SE), FaceButton::A), None);
        assert_eq!(layer.get(None, FaceButton::Y), None); // no Center at all
    }

    #[test]
    fn rejects_multi_char_field_on_non_center_direction() {
        let f = write_temp(r#"{"N": [{"button":"A","char":"ab","frequency":1,"group":null}]}"#);
        assert!(load_char_layer(f.path()).is_err());
    }

    #[test]
    fn rejects_unrecognized_control_string() {
        let f = write_temp(r#"{"C": [{"button":"A","char":"Nonsense","frequency":null,"group":null}]}"#);
        assert!(load_char_layer(f.path()).is_err());
    }
}
