pub mod keymap_us;
pub mod null;

#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(target_os = "windows")]
pub mod windows;

pub use keymap_us::Keycode;

use crate::action::Modifier;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MouseButton {
    Left,
    Right,
}

/// Everything that actually touches the OS. Implemented once per platform
/// (`linux::UinputBackend`, `windows::SendInputBackend`) plus `null::NullBackend`
/// for --dry-run and tests.
pub trait OutputBackend {
    /// Types a literal character as-is (case already baked into the char).
    fn type_literal_char(&mut self, c: char);
    /// Presses+releases a control key with the given modifiers held for the tap.
    fn tap_key(&mut self, key: Keycode, mods: &[Modifier]);
    /// Holds or releases a modifier for as long as the caller wants (Meta/Alt).
    fn set_modifier(&mut self, m: Modifier, down: bool);
    fn mouse_move(&mut self, dx: i32, dy: i32);
    fn mouse_scroll(&mut self, dx: i32, dy: i32);
    fn mouse_button(&mut self, b: MouseButton, down: bool);
}
