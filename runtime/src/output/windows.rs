//! Windows output backend via `SendInput`. Literal characters are injected
//! with `KEYEVENTF_UNICODE`, which sends the raw Unicode codepoint directly
//! and bypasses keyboard-layout dependence entirely — so, unlike the Linux
//! backend, this one does NOT need the US-QWERTY `keymap_us.rs` table for
//! `type_literal_char`. Control keys and modifiers use real virtual-key
//! codes, since those aren't "characters" a layout could remap.
//!
//! Known limitation (see README): `SendInput` cannot inject into a window
//! running at a higher UIPI integrity level than this process (e.g. a
//! UAC-elevated app while this daemon runs unelevated). No code-level fix;
//! running the daemon elevated too has its own downsides and isn't done
//! here.

use anyhow::Result;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
    MOUSE_EVENT_FLAGS, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT,
    SendInput, VIRTUAL_KEY, VK_0, VK_1, VK_2, VK_3, VK_4, VK_5, VK_6, VK_7, VK_8, VK_9, VK_A,
    VK_B, VK_BACK, VK_C, VK_D, VK_E, VK_F, VK_G, VK_H, VK_I, VK_J, VK_K, VK_L, VK_LCONTROL,
    VK_LMENU, VK_LSHIFT, VK_LWIN, VK_M, VK_N, VK_O, VK_OEM_1, VK_OEM_2, VK_OEM_3, VK_OEM_4,
    VK_OEM_5, VK_OEM_6, VK_OEM_7, VK_OEM_COMMA, VK_OEM_MINUS, VK_OEM_PERIOD, VK_OEM_PLUS, VK_P,
    VK_Q, VK_R, VK_RETURN, VK_S, VK_SPACE, VK_T, VK_TAB, VK_U, VK_V, VK_W, VK_X, VK_Y, VK_Z,
};

use crate::action::Modifier;

use super::keymap_us::Keycode;
use super::{MouseButton, OutputBackend};

// WHEEL_DELTA lives in Win32_UI_WindowsAndMessaging, which we don't
// otherwise need — not worth an extra feature just for one constant.
const WHEEL_DELTA: i32 = 120;

fn keycode_to_vk(k: Keycode) -> VIRTUAL_KEY {
    match k {
        Keycode::A => VK_A, Keycode::B => VK_B, Keycode::C => VK_C, Keycode::D => VK_D,
        Keycode::E => VK_E, Keycode::F => VK_F, Keycode::G => VK_G, Keycode::H => VK_H,
        Keycode::I => VK_I, Keycode::J => VK_J, Keycode::K => VK_K, Keycode::L => VK_L,
        Keycode::M => VK_M, Keycode::N => VK_N, Keycode::O => VK_O, Keycode::P => VK_P,
        Keycode::Q => VK_Q, Keycode::R => VK_R, Keycode::S => VK_S, Keycode::T => VK_T,
        Keycode::U => VK_U, Keycode::V => VK_V, Keycode::W => VK_W, Keycode::X => VK_X,
        Keycode::Y => VK_Y, Keycode::Z => VK_Z,
        Keycode::Num0 => VK_0, Keycode::Num1 => VK_1, Keycode::Num2 => VK_2,
        Keycode::Num3 => VK_3, Keycode::Num4 => VK_4, Keycode::Num5 => VK_5,
        Keycode::Num6 => VK_6, Keycode::Num7 => VK_7, Keycode::Num8 => VK_8,
        Keycode::Num9 => VK_9,
        Keycode::Minus => VK_OEM_MINUS,
        Keycode::Equal => VK_OEM_PLUS,
        Keycode::LeftBrace => VK_OEM_4,
        Keycode::RightBrace => VK_OEM_6,
        Keycode::Backslash => VK_OEM_5,
        Keycode::Semicolon => VK_OEM_1,
        Keycode::Apostrophe => VK_OEM_7,
        Keycode::Grave => VK_OEM_3,
        Keycode::Comma => VK_OEM_COMMA,
        Keycode::Dot => VK_OEM_PERIOD,
        Keycode::Slash => VK_OEM_2,
        Keycode::Space => VK_SPACE,
        Keycode::Enter => VK_RETURN,
        Keycode::Tab => VK_TAB,
        Keycode::Backspace => VK_BACK,
    }
}

fn modifier_to_vk(m: Modifier) -> VIRTUAL_KEY {
    match m {
        Modifier::Shift => VK_LSHIFT,
        Modifier::Ctrl => VK_LCONTROL,
        Modifier::Alt => VK_LMENU,
        Modifier::Meta => VK_LWIN,
    }
}

fn key_input(vk: VIRTUAL_KEY, key_up: bool) -> INPUT {
    let flags = if key_up { KEYEVENTF_KEYUP } else { Default::default() };
    let mut input = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0::default() };
    input.Anonymous.ki = KEYBDINPUT {
        wVk: vk,
        wScan: 0,
        dwFlags: flags,
        time: 0,
        dwExtraInfo: 0,
    };
    input
}

/// A Unicode character input, bypassing keyboard-layout dependence.
fn unicode_input(c: char, key_up: bool) -> INPUT {
    let mut flags = KEYEVENTF_UNICODE;
    if key_up {
        flags |= KEYEVENTF_KEYUP;
    }
    let mut input = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0::default() };
    input.Anonymous.ki = KEYBDINPUT {
        wVk: VIRTUAL_KEY(0),
        wScan: c as u16,
        dwFlags: flags,
        time: 0,
        dwExtraInfo: 0,
    };
    input
}

fn mouse_input(dx: i32, dy: i32, mouse_data: u32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    let mut input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0::default() };
    input.Anonymous.mi = MOUSEINPUT {
        dx,
        dy,
        mouseData: mouse_data,
        dwFlags: flags,
        time: 0,
        dwExtraInfo: 0,
    };
    input
}

fn send(inputs: &[INPUT]) {
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        log::warn!("SendInput only accepted {sent}/{} events", inputs.len());
    }
}

pub struct SendInputBackend;

impl SendInputBackend {
    pub fn new() -> Result<Self> {
        Ok(SendInputBackend)
    }
}

impl OutputBackend for SendInputBackend {
    fn type_literal_char(&mut self, c: char) {
        send(&[unicode_input(c, false), unicode_input(c, true)]);
    }

    fn tap_key(&mut self, key: Keycode, mods: &[Modifier]) {
        let vk = keycode_to_vk(key);
        let mod_vks: Vec<VIRTUAL_KEY> = mods.iter().map(|m| modifier_to_vk(*m)).collect();

        let mut inputs = Vec::with_capacity(mod_vks.len() * 2 + 2);
        for m in &mod_vks {
            inputs.push(key_input(*m, false));
        }
        inputs.push(key_input(vk, false));
        inputs.push(key_input(vk, true));
        for m in mod_vks.iter().rev() {
            inputs.push(key_input(*m, true));
        }

        send(&inputs);
    }

    fn set_modifier(&mut self, m: Modifier, down: bool) {
        send(&[key_input(modifier_to_vk(m), !down)]);
    }

    fn mouse_move(&mut self, dx: i32, dy: i32) {
        if dx == 0 && dy == 0 {
            return;
        }
        send(&[mouse_input(dx, dy, 0, MOUSEEVENTF_MOVE)]);
    }

    fn mouse_scroll(&mut self, dx: i32, dy: i32) {
        let mut inputs = Vec::new();
        if dy != 0 {
            inputs.push(mouse_input(0, 0, (dy * WHEEL_DELTA) as u32, MOUSEEVENTF_WHEEL));
        }
        if dx != 0 {
            inputs.push(mouse_input(0, 0, (dx * WHEEL_DELTA) as u32, MOUSEEVENTF_HWHEEL));
        }
        if !inputs.is_empty() {
            send(&inputs);
        }
    }

    fn mouse_button(&mut self, b: MouseButton, down: bool) {
        let flags = match (b, down) {
            (MouseButton::Left, true) => MOUSEEVENTF_LEFTDOWN,
            (MouseButton::Left, false) => MOUSEEVENTF_LEFTUP,
            (MouseButton::Right, true) => MOUSEEVENTF_RIGHTDOWN,
            (MouseButton::Right, false) => MOUSEEVENTF_RIGHTUP,
        };
        send(&[mouse_input(0, 0, 0, flags)]);
    }
}
