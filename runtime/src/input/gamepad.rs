//! The only file that touches gilrs types. Translates real gilrs events
//! into our own gilrs-independent `InputEvent`, so the rest of the input
//! pipeline (direction.rs, state.rs) never needs to know gilrs exists.

use anyhow::{Result, anyhow};
use gilrs::{Axis, EventType, Gilrs};

use super::{InputEvent, StickSide};

pub struct Gamepad {
    gilrs: Gilrs,
}

fn stick_side_for(axis: Axis) -> Option<StickSide> {
    match axis {
        Axis::LeftStickX | Axis::LeftStickY => Some(StickSide::Left),
        Axis::RightStickX | Axis::RightStickY => Some(StickSide::Right),
        _ => None,
    }
}

impl Gamepad {
    pub fn new() -> Result<Self> {
        let gilrs = Gilrs::new().map_err(|e| anyhow!("gilrs init failed: {e}"))?;
        Ok(Gamepad { gilrs })
    }

    /// Drains every currently-pending gilrs event, translated to our
    /// `InputEvent`. Axis events are re-read as a combined (x, y) pair
    /// (gilrs reports each axis of a stick separately) rather than tracked
    /// manually, since `Gamepad::value()` always reflects the latest state.
    pub fn poll(&mut self) -> Vec<InputEvent> {
        let mut out = Vec::new();

        while let Some(event) = self.gilrs.next_event() {
            match event.event {
                EventType::ButtonPressed(button, _) => out.push(InputEvent::ButtonDown(button)),
                EventType::ButtonReleased(button, _) => out.push(InputEvent::ButtonUp(button)),
                EventType::AxisChanged(axis, _, _) => {
                    if let Some(side) = stick_side_for(axis) {
                        let gamepad = self.gilrs.gamepad(event.id);
                        let (x_axis, y_axis) = match side {
                            StickSide::Left => (Axis::LeftStickX, Axis::LeftStickY),
                            StickSide::Right => (Axis::RightStickX, Axis::RightStickY),
                        };
                        out.push(InputEvent::AxisMoved {
                            side,
                            x: gamepad.value(x_axis),
                            y: gamepad.value(y_axis),
                        });
                    }
                }
                _ => {}
            }
        }

        out
    }
}
