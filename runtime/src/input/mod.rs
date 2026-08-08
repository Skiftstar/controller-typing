pub mod direction;
pub mod gamepad;
pub mod state;

use gilrs::Button;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StickSide {
    Left,
    Right,
}

/// gilrs-independent input event, used by the state machine so it never
/// needs to know gilrs exists. `gamepad.rs` is the only file that
/// translates real gilrs events into these.
#[derive(Clone, Copy, Debug)]
pub enum InputEvent {
    ButtonDown(Button),
    ButtonUp(Button),
    AxisMoved { side: StickSide, x: f32, y: f32 },
}
