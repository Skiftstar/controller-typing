//! Linux output backend: a virtual keyboard+mouse device via `/dev/uinput`.
//! Kernel-level, so it works under Xorg *and* every Wayland compositor
//! (including Hyprland) — it sits below the display server entirely, unlike
//! X11-only tricks (XTest/xdotool).
//!
//! Requires write access to `/dev/uinput` (see README for udev setup).
//!
//! Character injection assumes an active US-QWERTY layout on the OS (see
//! `keymap_us.rs` docs) — there is no robust layout-independent Unicode
//! injection path via uinput, unlike Windows' `KEYEVENTF_UNICODE`.

use anyhow::{Context, Result};
use uinput::event::controller::{Controller, Mouse};
use uinput::event::keyboard::{Key, Keyboard};
use uinput::event::relative::{Position, Relative, Wheel};

use crate::action::Modifier;

use super::keymap_us::{lookup_char, Keycode};
use super::{MouseButton, OutputBackend};

pub struct UinputBackend {
    device: uinput::Device,
}

fn keycode_to_uinput_key(k: Keycode) -> Key {
    match k {
        Keycode::A => Key::A, Keycode::B => Key::B, Keycode::C => Key::C, Keycode::D => Key::D,
        Keycode::E => Key::E, Keycode::F => Key::F, Keycode::G => Key::G, Keycode::H => Key::H,
        Keycode::I => Key::I, Keycode::J => Key::J, Keycode::K => Key::K, Keycode::L => Key::L,
        Keycode::M => Key::M, Keycode::N => Key::N, Keycode::O => Key::O, Keycode::P => Key::P,
        Keycode::Q => Key::Q, Keycode::R => Key::R, Keycode::S => Key::S, Keycode::T => Key::T,
        Keycode::U => Key::U, Keycode::V => Key::V, Keycode::W => Key::W, Keycode::X => Key::X,
        Keycode::Y => Key::Y, Keycode::Z => Key::Z,
        Keycode::Num0 => Key::_0, Keycode::Num1 => Key::_1, Keycode::Num2 => Key::_2,
        Keycode::Num3 => Key::_3, Keycode::Num4 => Key::_4, Keycode::Num5 => Key::_5,
        Keycode::Num6 => Key::_6, Keycode::Num7 => Key::_7, Keycode::Num8 => Key::_8,
        Keycode::Num9 => Key::_9,
        Keycode::Minus => Key::Minus,
        Keycode::Equal => Key::Equal,
        Keycode::LeftBrace => Key::LeftBrace,
        Keycode::RightBrace => Key::RightBrace,
        Keycode::Backslash => Key::BackSlash,
        Keycode::Semicolon => Key::SemiColon,
        Keycode::Apostrophe => Key::Apostrophe,
        Keycode::Grave => Key::Grave,
        Keycode::Comma => Key::Comma,
        Keycode::Dot => Key::Dot,
        Keycode::Slash => Key::Slash,
        Keycode::Space => Key::Space,
        Keycode::Enter => Key::Enter,
        Keycode::Tab => Key::Tab,
        Keycode::Backspace => Key::BackSpace,
    }
}

fn modifier_to_uinput_key(m: Modifier) -> Key {
    match m {
        Modifier::Shift => Key::LeftShift,
        Modifier::Ctrl => Key::LeftControl,
        Modifier::Alt => Key::LeftAlt,
        Modifier::Meta => Key::LeftMeta,
    }
}

/// All the keyboard keys the `uinput::Device` needs registered at creation
/// time to be able to emit them later. Every `Keycode` variant, plus the
/// four modifier keys (Shift is used transiently for symbols; Ctrl/Alt/Meta
/// are used both transiently for Ctrl+C/Ctrl+V and held for Meta/Alt).
fn all_registered_keys() -> Vec<Key> {
    use Keycode::*;
    let keycodes = [
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
        Num0, Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9,
        Minus, Equal, LeftBrace, RightBrace, Backslash,
        Semicolon, Apostrophe, Grave, Comma, Dot, Slash,
        Space, Enter, Tab, Backspace,
    ];

    let mut keys: Vec<Key> = keycodes.iter().map(|k| keycode_to_uinput_key(*k)).collect();
    keys.push(Key::LeftShift);
    keys.push(Key::LeftControl);
    keys.push(Key::LeftAlt);
    keys.push(Key::LeftMeta);
    keys
}

impl UinputBackend {
    pub fn new() -> Result<Self> {
        let mut builder = uinput::default()
            .context("opening /dev/uinput (see README for permission setup)")?
            .name("controller-typing")
            .context("setting virtual device name")?;

        for key in all_registered_keys() {
            builder = builder
                .event(Keyboard::Key(key))
                .with_context(|| format!("registering key {key:?}"))?;
        }

        builder = builder
            .event(Controller::Mouse(Mouse::Left))
            .context("registering mouse left button")?
            .event(Controller::Mouse(Mouse::Right))
            .context("registering mouse right button")?
            .event(Relative::Position(Position::X))
            .context("registering relative X")?
            .event(Relative::Position(Position::Y))
            .context("registering relative Y")?
            .event(Relative::Wheel(Wheel::Vertical))
            .context("registering vertical wheel")?
            .event(Relative::Wheel(Wheel::Horizontal))
            .context("registering horizontal wheel")?;

        let device = builder.create().context("creating uinput virtual device")?;

        Ok(UinputBackend { device })
    }

    fn press(&mut self, key: Key) {
        if let Err(e) = self.device.press(&key) {
            log::warn!("uinput press({key:?}) failed: {e}");
        }
    }

    fn release(&mut self, key: Key) {
        if let Err(e) = self.device.release(&key) {
            log::warn!("uinput release({key:?}) failed: {e}");
        }
    }

    fn sync(&mut self) {
        if let Err(e) = self.device.synchronize() {
            log::warn!("uinput synchronize failed: {e}");
        }
    }
}

impl OutputBackend for UinputBackend {
    fn type_literal_char(&mut self, c: char) {
        let Some((keycode, shift)) = lookup_char(c) else {
            log::warn!("no US-QWERTY mapping for character {c:?}, skipping");
            return;
        };
        let key = keycode_to_uinput_key(keycode);

        if shift {
            self.press(Key::LeftShift);
        }
        self.press(key);
        self.release(key);
        if shift {
            self.release(Key::LeftShift);
        }
        self.sync();
    }

    fn tap_key(&mut self, key: Keycode, mods: &[Modifier]) {
        let uinput_key = keycode_to_uinput_key(key);
        let mod_keys: Vec<Key> = mods.iter().map(|m| modifier_to_uinput_key(*m)).collect();

        for k in &mod_keys {
            self.press(*k);
        }
        self.press(uinput_key);
        self.release(uinput_key);
        for k in mod_keys.iter().rev() {
            self.release(*k);
        }
        self.sync();
    }

    fn set_modifier(&mut self, m: Modifier, down: bool) {
        let key = modifier_to_uinput_key(m);
        if down {
            self.press(key);
        } else {
            self.release(key);
        }
        self.sync();
    }

    fn mouse_move(&mut self, dx: i32, dy: i32) {
        if dx != 0
            && let Err(e) = self.device.position(&Position::X, dx) {
                log::warn!("uinput mouse_move X failed: {e}");
            }
        if dy != 0
            && let Err(e) = self.device.position(&Position::Y, dy) {
                log::warn!("uinput mouse_move Y failed: {e}");
            }
        self.sync();
    }

    fn mouse_scroll(&mut self, dx: i32, dy: i32) {
        if dx != 0
            && let Err(e) = self.device.position(&Wheel::Horizontal, dx) {
                log::warn!("uinput scroll horizontal failed: {e}");
            }
        if dy != 0
            && let Err(e) = self.device.position(&Wheel::Vertical, dy) {
                log::warn!("uinput scroll vertical failed: {e}");
            }
        self.sync();
    }

    fn mouse_button(&mut self, b: MouseButton, down: bool) {
        // Only the outer `Controller` enum implements Press/Release, not
        // `Mouse` directly, so it must be wrapped here.
        let btn = Controller::Mouse(match b {
            MouseButton::Left => Mouse::Left,
            MouseButton::Right => Mouse::Right,
        });
        let result = if down {
            self.device.press(&btn)
        } else {
            self.device.release(&btn)
        };
        if let Err(e) = result {
            log::warn!("uinput mouse_button({b:?}, {down}) failed: {e}");
        }
        self.sync();
    }
}
