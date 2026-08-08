//! Loads and validates `bindings.json`: which physical controller buttons
//! do what. Separate from `layout/*.json` (which characters live where).

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use gilrs::Button;
use serde::Deserialize;

use crate::action::{Action, FaceButton, parse_control_string};

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct BindingsConfig {
    pub typing_deadzone: f32,
    pub mouse_deadzone: f32,
    pub invert_left_stick_y: bool,
    pub invert_right_stick_y: bool,
    pub mouse_sensitivity: f32,
    pub scroll_sensitivity: f32,
    pub tick_rate_hz: u32,
    pub buttons: ButtonsConfig,
    pub face_button_map: FaceButtonMap,
    pub right_stick_button_map: RightStickButtonMap,
    /// Buttons that fire a fixed action directly (e.g. a dedicated Space
    /// button), independent of stick position/layer. Keys are gilrs Button
    /// names, values are the same "Mod+Mod+Key" control strings the layout
    /// files use (parsed by `action::parse_control_string`). Only live
    /// outside Mouse Mode, same as face buttons — see `resolved_direct_actions()`.
    pub direct_actions: HashMap<String, String>,
}

impl Default for BindingsConfig {
    fn default() -> Self {
        BindingsConfig {
            typing_deadzone: 0.25,
            mouse_deadzone: 0.15,
            // Confirmed empirically (see README): gilrs normalizes axis
            // sign to +Y=up itself, the opposite of the raw evdev
            // convention direction.rs's math assumes internally — so both
            // sticks need the flip applied by default.
            invert_left_stick_y: true,
            invert_right_stick_y: true,
            mouse_sensitivity: 900.0,
            scroll_sensitivity: 6.0,
            tick_rate_hz: 125,
            buttons: ButtonsConfig::default(),
            face_button_map: FaceButtonMap::default(),
            right_stick_button_map: RightStickButtonMap::default(),
            direct_actions: HashMap::from([
                ("RightTrigger".to_string(), "Space".to_string()),
                ("LeftTrigger".to_string(), "Backspace".to_string()),
            ]),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ButtonsConfig {
    pub symbol_layer: Button,
    pub uppercase_layer: Button,
    pub meta: Button,
    pub alt: Button,
    pub ctrl: Button,
    pub mouse_mode_toggle: Button,
    pub mouse_left_click: Button,
    pub mouse_right_click: Button,
    pub mouse_copy: Button,
    pub mouse_paste: Button,
}

impl Default for ButtonsConfig {
    fn default() -> Self {
        ButtonsConfig {
            symbol_layer: Button::LeftTrigger2,
            uppercase_layer: Button::RightTrigger2,
            // Meta/Alt/Ctrl live on the D-pad now — both triggers went to
            // direct_actions (RightTrigger=Space, LeftTrigger=Backspace).
            meta: Button::DPadUp,
            alt: Button::DPadDown,
            ctrl: Button::DPadLeft,
            mouse_mode_toggle: Button::LeftThumb,
            // Intentionally double-booked with the layer buttons: typing
            // and Mouse Mode are mutually exclusive by construction (see
            // validate()), so reusing L2/R2 here is safe.
            mouse_left_click: Button::LeftTrigger2,
            mouse_right_click: Button::RightTrigger2,
            mouse_copy: Button::Start,
            // Back on Select now that Alt no longer lives there.
            mouse_paste: Button::Select,
        }
    }
}

/// Maps gilrs's positional button names to our layout files' A/B/X/Y labels.
/// Confirmed against the user's DualSense at the raw evdev level: Cross
/// (South) / Circle (East) / Triangle (North) map by position, and Square
/// (West) follows by elimination — see the plan's "Confirmed hardware
/// facts". Standard for Xbox-layout pads too.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct FaceButtonMap {
    pub south: FaceButton,
    pub east: FaceButton,
    pub west: FaceButton,
    pub north: FaceButton,
}

impl Default for FaceButtonMap {
    fn default() -> Self {
        FaceButtonMap {
            south: FaceButton::A,
            east: FaceButton::B,
            west: FaceButton::X,
            north: FaceButton::Y,
        }
    }
}

/// Right-stick quadrant -> face-button-equivalent, mirroring the physical
/// A/B/X/Y diamond: Up=Y, Right=B, Down=A, Left=X.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct RightStickButtonMap {
    pub up: FaceButton,
    pub right: FaceButton,
    pub down: FaceButton,
    pub left: FaceButton,
}

impl Default for RightStickButtonMap {
    fn default() -> Self {
        RightStickButtonMap {
            up: FaceButton::Y,
            right: FaceButton::B,
            down: FaceButton::A,
            left: FaceButton::X,
        }
    }
}

impl BindingsConfig {
    /// Loads from `path`, falling back to defaults with a warning if the
    /// file doesn't exist (friendlier first run).
    pub fn load(path: &Path) -> Result<BindingsConfig> {
        let config = if path.exists() {
            let text = fs::read_to_string(path)?;
            serde_json::from_str(&text)?
        } else {
            log::warn!(
                "{} not found, using built-in defaults",
                path.display()
            );
            BindingsConfig::default()
        };

        config.validate()?;
        Ok(config)
    }

    /// Rejects collisions among the six roles that are simultaneously live
    /// regardless of mode (a collision there would make behavior
    /// ambiguous). Mouse-mode-only roles are validated distinct from each
    /// other but are explicitly allowed to collide with the layer buttons,
    /// since typing and Mouse Mode are mutually exclusive by construction.
    pub fn validate(&self) -> Result<()> {
        let always_live = [
            ("symbol_layer", self.buttons.symbol_layer),
            ("uppercase_layer", self.buttons.uppercase_layer),
            ("meta", self.buttons.meta),
            ("alt", self.buttons.alt),
            ("ctrl", self.buttons.ctrl),
            ("mouse_mode_toggle", self.buttons.mouse_mode_toggle),
        ];
        for i in 0..always_live.len() {
            for j in (i + 1)..always_live.len() {
                if always_live[i].1 == always_live[j].1 {
                    bail!(
                        "bindings.json: {:?} and {:?} both bound to {:?}, but both must be live at all times",
                        always_live[i].0,
                        always_live[j].0,
                        always_live[i].1
                    );
                }
            }
        }

        let mouse_only = [
            ("mouse_left_click", self.buttons.mouse_left_click),
            ("mouse_right_click", self.buttons.mouse_right_click),
            ("mouse_copy", self.buttons.mouse_copy),
            ("mouse_paste", self.buttons.mouse_paste),
        ];
        for i in 0..mouse_only.len() {
            for j in (i + 1)..mouse_only.len() {
                if mouse_only[i].1 == mouse_only[j].1 {
                    bail!(
                        "bindings.json: {:?} and {:?} both bound to {:?}",
                        mouse_only[i].0,
                        mouse_only[j].0,
                        mouse_only[i].1
                    );
                }
            }
        }

        // direct_actions buttons are dispatched in the same branch as
        // symbol_layer/uppercase_layer/face buttons (see state.rs), so
        // they're safe to double-book with mouse-only roles (mutually
        // exclusive by mode) but NOT with the five always-live roles
        // (those are checked first and would make the action unreachable),
        // nor with South/East/West/North (reserved for face-button
        // dispatch — those identities aren't remappable, only what A/B/X/Y
        // labels they resolve to via face_button_map).
        for (name, action_str) in &self.direct_actions {
            let button = parse_button_name(name)
                .with_context(|| format!("bindings.json: direct_actions has an unrecognized button {name:?}"))?;
            parse_control_string(action_str).with_context(|| {
                format!("bindings.json: direct_actions[{name:?}] = {action_str:?} is not a recognized action")
            })?;

            if matches!(button, Button::South | Button::East | Button::West | Button::North) {
                bail!(
                    "bindings.json: direct_actions[{name:?}] is reserved for face-button dispatch, pick another button"
                );
            }
            for (role_name, role_button) in &always_live {
                if *role_button == button {
                    bail!(
                        "bindings.json: direct_actions[{name:?}] collides with {role_name:?}, which is always live and would shadow it"
                    );
                }
            }
        }

        Ok(())
    }

    /// Parses `direct_actions` into ready-to-dispatch (Button, Action)
    /// pairs. Already validated by `validate()` at load time, but callers
    /// constructing a `BindingsConfig` directly (e.g. tests) should still
    /// handle the error.
    pub fn resolved_direct_actions(&self) -> Result<HashMap<Button, Action>> {
        let mut out = HashMap::with_capacity(self.direct_actions.len());
        for (name, action_str) in &self.direct_actions {
            let button = parse_button_name(name)
                .with_context(|| format!("direct_actions has an unrecognized button {name:?}"))?;
            let action = parse_control_string(action_str)
                .with_context(|| format!("direct_actions[{name:?}] = {action_str:?} is not a recognized action"))?;
            out.insert(button, action);
        }
        Ok(out)
    }
}

/// Parses a gilrs Button variant name (e.g. "RightTrigger"), the same
/// representation used everywhere else in this config, by routing through
/// gilrs's own Deserialize impl rather than hand-rolling a second parser.
fn parse_button_name(name: &str) -> Result<Button> {
    serde_json::from_value(serde_json::Value::String(name.to_string()))
        .with_context(|| format!("{name:?} is not a recognized gilrs button name"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_json_object_uses_all_defaults() {
        let config: BindingsConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(config.typing_deadzone, 0.25);
        assert_eq!(config.buttons.symbol_layer, Button::LeftTrigger2);
        assert!(config.validate().is_ok());
    }

    #[test]
    fn partial_json_fills_in_remaining_defaults() {
        let config: BindingsConfig =
            serde_json::from_str(r#"{"typing_deadzone": 0.4, "buttons": {"meta": "Start"}}"#)
                .unwrap();
        assert_eq!(config.typing_deadzone, 0.4);
        assert_eq!(config.buttons.meta, Button::Start);
        // Everything else in `buttons` still defaulted.
        assert_eq!(config.buttons.alt, Button::DPadDown);
    }

    #[test]
    fn rejects_collision_among_always_live_roles() {
        let config: BindingsConfig =
            serde_json::from_str(r#"{"buttons": {"meta": "LeftTrigger2"}}"#).unwrap();
        // meta now collides with the default symbol_layer (LeftTrigger2).
        assert!(config.validate().is_err());
    }

    #[test]
    fn rejects_collision_involving_ctrl() {
        let config: BindingsConfig =
            serde_json::from_str(r#"{"buttons": {"ctrl": "DPadUp"}}"#).unwrap();
        // ctrl now collides with the default meta (DPadUp).
        assert!(config.validate().is_err());
    }

    #[test]
    fn allows_mouse_click_reuse_of_layer_buttons() {
        // Default config already does this (mouse_left_click ==
        // symbol_layer == LeftTrigger2) and must validate cleanly.
        let config = BindingsConfig::default();
        assert!(config.validate().is_ok());
    }

    #[test]
    fn rejects_collision_among_mouse_only_roles() {
        let config: BindingsConfig =
            serde_json::from_str(r#"{"buttons": {"mouse_copy": "Select"}}"#).unwrap();
        // mouse_copy now collides with the default mouse_paste (Select).
        assert!(config.validate().is_err());
    }

    #[test]
    fn default_direct_actions_resolve_to_space_and_backspace() {
        let config = BindingsConfig::default();
        assert!(config.validate().is_ok());

        let resolved = config.resolved_direct_actions().unwrap();
        assert_eq!(
            resolved.get(&Button::RightTrigger),
            Some(&Action::Control(crate::action::ControlKey::Space, vec![]))
        );
        assert_eq!(
            resolved.get(&Button::LeftTrigger),
            Some(&Action::Control(crate::action::ControlKey::Backspace, vec![]))
        );
    }

    #[test]
    fn default_modifiers_live_on_the_dpad() {
        let config = BindingsConfig::default();
        assert!(config.validate().is_ok());
        assert_eq!(config.buttons.meta, Button::DPadUp);
        assert_eq!(config.buttons.alt, Button::DPadDown);
        assert_eq!(config.buttons.ctrl, Button::DPadLeft);
    }

    #[test]
    fn rejects_direct_action_on_an_always_live_button() {
        let config: BindingsConfig = serde_json::from_str(
            r#"{"direct_actions": {"LeftTrigger2": "Tab"}}"#, // collides with default symbol_layer
        )
        .unwrap();
        assert!(config.validate().is_err());
    }

    #[test]
    fn rejects_direct_action_on_a_reserved_face_button() {
        let config: BindingsConfig =
            serde_json::from_str(r#"{"direct_actions": {"South": "Tab"}}"#).unwrap();
        assert!(config.validate().is_err());
    }

    #[test]
    fn rejects_direct_action_with_unparseable_action_string() {
        let config: BindingsConfig =
            serde_json::from_str(r#"{"direct_actions": {"DPadUp": "Nonsense"}}"#).unwrap();
        assert!(config.validate().is_err());
    }

    #[test]
    fn direct_action_can_reuse_a_mouse_only_button() {
        // mutually exclusive by mode, same reasoning as mouse-click reuse
        // of the layer buttons.
        let config: BindingsConfig =
            serde_json::from_str(r#"{"direct_actions": {"Start": "Tab"}}"#).unwrap(); // Start == default mouse_copy
        assert!(config.validate().is_ok());
    }
}
