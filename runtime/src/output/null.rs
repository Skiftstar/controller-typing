//! Logs instead of injecting. Backs `--dry-run` and every unit test that
//! needs an `OutputBackend` without touching the real OS.

use log::info;

use crate::action::Modifier;

use super::{Keycode, MouseButton, OutputBackend};

#[derive(Default)]
pub struct NullBackend {
    /// Recorded calls, for tests that want to assert on what fired rather
    /// than just parsing log output.
    pub events: Vec<String>,
}

impl NullBackend {
    pub fn new() -> Self {
        Self::default()
    }
}

impl OutputBackend for NullBackend {
    fn type_literal_char(&mut self, c: char) {
        let msg = format!("type_literal_char({c:?})");
        info!("{msg}");
        self.events.push(msg);
    }

    fn tap_key(&mut self, key: Keycode, mods: &[Modifier]) {
        let msg = format!("tap_key({key:?}, {mods:?})");
        info!("{msg}");
        self.events.push(msg);
    }

    fn set_modifier(&mut self, m: Modifier, down: bool) {
        let msg = format!("set_modifier({m:?}, {down})");
        info!("{msg}");
        self.events.push(msg);
    }

    fn mouse_move(&mut self, dx: i32, dy: i32) {
        let msg = format!("mouse_move({dx}, {dy})");
        info!("{msg}");
        self.events.push(msg);
    }

    fn mouse_scroll(&mut self, dx: i32, dy: i32) {
        let msg = format!("mouse_scroll({dx}, {dy})");
        info!("{msg}");
        self.events.push(msg);
    }

    fn mouse_button(&mut self, b: MouseButton, down: bool) {
        let msg = format!("mouse_button({b:?}, {down})");
        info!("{msg}");
        self.events.push(msg);
    }
}
