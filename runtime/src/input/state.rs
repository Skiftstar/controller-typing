//! The controller state machine: layer resolution, the Mouse Mode latch,
//! Meta/Alt holds, and dispatch to an `OutputBackend`. No gilrs/uinput/
//! windows types in any signature here — takes our own `InputEvent` and
//! drives `&mut dyn OutputBackend`, so it's fully testable with synthetic
//! events and `NullBackend`.

use std::collections::HashMap;

use anyhow::Result;
use gilrs::Button;

use crate::action::{Action, FaceButton, Modifier};
use crate::config::BindingsConfig;
use crate::layout::{LayoutLayer, LayoutSet};
use crate::output::keymap_us::control_key_to_keycode;
use crate::output::{MouseButton, OutputBackend};

use super::direction::{QuadrantMap, bucket_direction, bucket_quadrant};
use super::{InputEvent, StickSide};

pub struct ControllerState {
    config: BindingsConfig,
    layout: LayoutSet,
    /// Resolved once at construction from `config.direct_actions` (button ->
    /// fixed action, e.g. a dedicated Space button), so no re-parsing
    /// happens on every button press.
    direct_actions: HashMap<Button, Action>,

    left_stick: (f32, f32),
    right_stick: (f32, f32),

    symbol_held: bool,
    uppercase_held: bool,
    mouse_mode: bool,
    meta_held: bool,
    alt_held: bool,
    ctrl_held: bool,

    /// Fractional carry so slow stick deflection still produces motion.
    mouse_accum: (f32, f32),
    scroll_accum: (f32, f32),

    /// Right-stick quadrant last fired, so holding the stick in a quadrant
    /// doesn't refire and returning to center re-arms it.
    last_rs_quadrant: Option<FaceButton>,

    /// One-line summary of the last thing that happened, for --debug.
    last_debug_line: Option<String>,
}

fn apply_deadzone(v: (f32, f32), deadzone: f32) -> (f32, f32) {
    let magnitude = (v.0 * v.0 + v.1 * v.1).sqrt();
    if magnitude < deadzone { (0.0, 0.0) } else { v }
}

impl ControllerState {
    /// Fails if `config.direct_actions` contains an unparseable button name
    /// or action string — `BindingsConfig::validate()` already checks this
    /// at load time, but this stays fallible so a `BindingsConfig`
    /// constructed any other way (tests, future callers) can't silently
    /// drop a bad entry.
    pub fn new(config: BindingsConfig, layout: LayoutSet) -> Result<Self> {
        let direct_actions = config.resolved_direct_actions()?;
        Ok(ControllerState {
            config,
            layout,
            direct_actions,
            left_stick: (0.0, 0.0),
            right_stick: (0.0, 0.0),
            symbol_held: false,
            uppercase_held: false,
            mouse_mode: false,
            meta_held: false,
            alt_held: false,
            ctrl_held: false,
            mouse_accum: (0.0, 0.0),
            scroll_accum: (0.0, 0.0),
            last_rs_quadrant: None,
            last_debug_line: None,
        })
    }

    pub fn mouse_mode(&self) -> bool {
        self.mouse_mode
    }

    pub fn last_debug_line(&self) -> Option<&str> {
        self.last_debug_line.as_deref()
    }

    pub fn handle_event(&mut self, event: InputEvent, backend: &mut dyn OutputBackend) {
        match event {
            InputEvent::AxisMoved { side: StickSide::Left, x, y } => {
                self.left_stick = (x, y);
            }
            InputEvent::AxisMoved { side: StickSide::Right, x, y } => {
                self.right_stick = (x, y);
                if !self.mouse_mode {
                    self.handle_right_stick_selector(backend);
                }
            }
            InputEvent::ButtonDown(b) => self.handle_button_down(b, backend),
            InputEvent::ButtonUp(b) => self.handle_button_up(b, backend),
        }
    }

    /// Continuous per-tick integration for Mouse Mode's analog jobs (cursor
    /// move from the right stick, scroll from the left stick). No-op
    /// outside Mouse Mode — typing only reacts to discrete events.
    pub fn tick(&mut self, dt: f32, backend: &mut dyn OutputBackend) {
        if !self.mouse_mode {
            return;
        }

        let (rx, ry) = self.right_stick;
        let ry = if self.config.invert_right_stick_y { -ry } else { ry };
        let (rx, ry) = apply_deadzone((rx, ry), self.config.mouse_deadzone);

        self.mouse_accum.0 += rx * self.config.mouse_sensitivity * dt;
        self.mouse_accum.1 += ry * self.config.mouse_sensitivity * dt;
        let dx = self.mouse_accum.0.trunc();
        let dy = self.mouse_accum.1.trunc();
        self.mouse_accum.0 -= dx;
        self.mouse_accum.1 -= dy;
        if dx != 0.0 || dy != 0.0 {
            backend.mouse_move(dx as i32, dy as i32);
        }

        let (lx, ly) = self.left_stick;
        let ly = if self.config.invert_left_stick_y { -ly } else { ly };
        let (lx, ly) = apply_deadzone((lx, ly), self.config.mouse_deadzone);

        self.scroll_accum.0 += lx * self.config.scroll_sensitivity * dt;
        self.scroll_accum.1 += ly * self.config.scroll_sensitivity * dt;
        let sx = self.scroll_accum.0.trunc();
        let sy = self.scroll_accum.1.trunc();
        self.scroll_accum.0 -= sx;
        self.scroll_accum.1 -= sy;
        if sx != 0.0 || sy != 0.0 {
            backend.mouse_scroll(sx as i32, sy as i32);
        }
    }

    fn right_stick_map(&self) -> QuadrantMap {
        let m = &self.config.right_stick_button_map;
        QuadrantMap { up: m.up, right: m.right, down: m.down, left: m.left }
    }

    fn face_button_for(&self, b: Button) -> Option<FaceButton> {
        let m = &self.config.face_button_map;
        match b {
            Button::South => Some(m.south),
            Button::East => Some(m.east),
            Button::West => Some(m.west),
            Button::North => Some(m.north),
            _ => None,
        }
    }

    fn handle_right_stick_selector(&mut self, backend: &mut dyn OutputBackend) {
        let quadrant = bucket_quadrant(
            self.right_stick.0,
            self.right_stick.1,
            self.config.typing_deadzone,
            self.config.invert_right_stick_y,
            &self.right_stick_map(),
        );

        if quadrant != self.last_rs_quadrant
            && let Some(fb) = quadrant {
                self.fire(fb, backend);
            }
        self.last_rs_quadrant = quadrant;
    }

    fn handle_button_down(&mut self, b: Button, backend: &mut dyn OutputBackend) {
        let btns = self.config.buttons.clone();

        if b == btns.mouse_mode_toggle {
            self.mouse_mode = !self.mouse_mode;
            self.last_debug_line = Some(format!("mouse_mode -> {}", self.mouse_mode));
            return;
        }
        if b == btns.meta {
            self.meta_held = true;
            backend.set_modifier(Modifier::Meta, true);
            return;
        }
        if b == btns.alt {
            self.alt_held = true;
            backend.set_modifier(Modifier::Alt, true);
            return;
        }
        if b == btns.ctrl {
            self.ctrl_held = true;
            backend.set_modifier(Modifier::Ctrl, true);
            return;
        }

        if self.mouse_mode {
            if b == btns.mouse_left_click {
                backend.mouse_button(MouseButton::Left, true);
            } else if b == btns.mouse_right_click {
                backend.mouse_button(MouseButton::Right, true);
            } else if b == btns.mouse_copy {
                backend.tap_key(crate::output::Keycode::C, &[Modifier::Ctrl]);
            } else if b == btns.mouse_paste {
                backend.tap_key(crate::output::Keycode::V, &[Modifier::Ctrl]);
            }
            return;
        }

        if b == btns.symbol_layer {
            self.symbol_held = true;
            return;
        }
        if b == btns.uppercase_layer {
            self.uppercase_held = true;
            return;
        }

        if let Some(action) = self.direct_actions.get(&b).cloned() {
            self.last_debug_line = Some(format!("direct_action button={b:?} -> {action:?}"));
            self.dispatch_action(action, backend);
            return;
        }

        if let Some(fb) = self.face_button_for(b) {
            self.fire(fb, backend);
        }
    }

    fn handle_button_up(&mut self, b: Button, backend: &mut dyn OutputBackend) {
        let btns = self.config.buttons.clone();

        if b == btns.meta {
            self.meta_held = false;
            backend.set_modifier(Modifier::Meta, false);
            return;
        }
        if b == btns.alt {
            self.alt_held = false;
            backend.set_modifier(Modifier::Alt, false);
            return;
        }
        if b == btns.ctrl {
            self.ctrl_held = false;
            backend.set_modifier(Modifier::Ctrl, false);
            return;
        }

        if self.mouse_mode {
            if b == btns.mouse_left_click {
                backend.mouse_button(MouseButton::Left, false);
            } else if b == btns.mouse_right_click {
                backend.mouse_button(MouseButton::Right, false);
            }
            return;
        }

        if b == btns.symbol_layer {
            self.symbol_held = false;
            return;
        }
        if b == btns.uppercase_layer {
            self.uppercase_held = false;
        }

        // Face button releases are a no-op: typing fires on the press edge
        // only, using the stick direction sampled at that instant.
    }

    fn active_layer(&self) -> &LayoutLayer {
        match (self.symbol_held, self.uppercase_held) {
            (true, true) => &self.layout.numbers,
            (true, false) => &self.layout.symbol,
            (false, true) => &self.layout.uppercase,
            (false, false) => &self.layout.base,
        }
    }

    fn active_layer_name(&self) -> &'static str {
        match (self.symbol_held, self.uppercase_held) {
            (true, true) => "numbers",
            (true, false) => "symbol",
            (false, true) => "uppercase",
            (false, false) => "base",
        }
    }

    /// Fires the action bound to the current left-stick direction (sampled
    /// now) + the given face button in whichever layer is currently active.
    /// Used by both a physical A/B/X/Y press and the right-stick alternate
    /// selector — one dispatch path, two trigger sources.
    fn fire(&mut self, fb: FaceButton, backend: &mut dyn OutputBackend) {
        let direction = bucket_direction(
            self.left_stick.0,
            self.left_stick.1,
            self.config.typing_deadzone,
            self.config.invert_left_stick_y,
        );

        let action = self.active_layer().get(direction, fb).cloned();

        self.last_debug_line = Some(format!(
            "layer={} direction={:?} button={} -> {:?}",
            self.active_layer_name(),
            direction,
            fb,
            action
        ));

        match action {
            Some(action) => self.dispatch_action(action, backend),
            None => {
                log::debug!(
                    "no mapping for layer={} direction={:?} button={}",
                    self.active_layer_name(),
                    direction,
                    fb
                );
            }
        }
    }

    /// The final "send this to the backend" step, shared by `fire()`
    /// (stick/layer-resolved actions) and direct_actions (fixed, no
    /// resolution needed).
    fn dispatch_action(&mut self, action: Action, backend: &mut dyn OutputBackend) {
        match action {
            Action::Char(c) => backend.type_literal_char(c),
            Action::Control(key, mods) => backend.tap_key(control_key_to_keycode(key), &mods),
        }
    }
}
