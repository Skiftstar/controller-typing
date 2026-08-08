//! Exercises `ControllerState` end-to-end with synthetic `InputEvent`
//! sequences against `NullBackend`, without gilrs or a real device.

use gilrs::Button;

use controller_typing_runtime::action::Action;
use controller_typing_runtime::config::BindingsConfig;
use controller_typing_runtime::input::state::ControllerState;
use controller_typing_runtime::input::{InputEvent, StickSide};
use controller_typing_runtime::layout::{LayoutLayer, LayoutSet};
use controller_typing_runtime::output::null::NullBackend;

use controller_typing_runtime::action::{Direction, FaceButton};

fn fixture_layout() -> LayoutSet {
    let mut base = LayoutLayer::default();
    base.directions
        .entry(Direction::N)
        .or_default()
        .insert(FaceButton::A, Action::Char('a'));
    base.directions
        .entry(Direction::N)
        .or_default()
        .insert(FaceButton::Y, Action::Char('y'));

    let mut symbol = LayoutLayer::default();
    symbol
        .directions
        .entry(Direction::N)
        .or_default()
        .insert(FaceButton::A, Action::Char('#'));

    let mut uppercase = LayoutLayer::default();
    uppercase
        .directions
        .entry(Direction::N)
        .or_default()
        .insert(FaceButton::A, Action::Char('A'));

    let mut numbers = LayoutLayer::default();
    numbers
        .directions
        .entry(Direction::N)
        .or_default()
        .insert(FaceButton::A, Action::Char('5'));

    LayoutSet { base, symbol, uppercase, numbers }
}

fn state() -> ControllerState {
    ControllerState::new(BindingsConfig::default(), fixture_layout()).unwrap()
}

/// Push the left stick to "up" in gilrs's actual reported convention
/// (x=0, y=+1 — confirmed live against the real pad; BindingsConfig's
/// default invert_left_stick_y corrects this internally) so a face-button
/// press resolves to Direction::N in the fixture layout.
fn point_left_stick_up(s: &mut ControllerState, backend: &mut NullBackend) {
    s.handle_event(
        InputEvent::AxisMoved { side: StickSide::Left, x: 0.0, y: 1.0 },
        backend,
    );
}

#[test]
fn layer_resolution_all_four_combinations() {
    let mut s = state();
    let mut backend = NullBackend::new();
    point_left_stick_up(&mut s, &mut backend);

    // Base: neither layer button held.
    s.handle_event(InputEvent::ButtonDown(Button::South), &mut backend);
    assert!(backend.events.last().unwrap().contains("'a'"));
    s.handle_event(InputEvent::ButtonUp(Button::South), &mut backend);

    // Symbol: L2-equivalent held alone.
    s.handle_event(InputEvent::ButtonDown(Button::LeftTrigger2), &mut backend);
    s.handle_event(InputEvent::ButtonDown(Button::South), &mut backend);
    assert!(backend.events.last().unwrap().contains('#'));
    s.handle_event(InputEvent::ButtonUp(Button::South), &mut backend);

    // Numbers: both L2- and R2-equivalent held together.
    s.handle_event(InputEvent::ButtonDown(Button::RightTrigger2), &mut backend);
    s.handle_event(InputEvent::ButtonDown(Button::South), &mut backend);
    assert!(backend.events.last().unwrap().contains('5'));
    s.handle_event(InputEvent::ButtonUp(Button::South), &mut backend);
    s.handle_event(InputEvent::ButtonUp(Button::LeftTrigger2), &mut backend);

    // Uppercase: R2-equivalent held alone (L2 already released above).
    s.handle_event(InputEvent::ButtonDown(Button::South), &mut backend);
    assert!(backend.events.last().unwrap().contains('A'));
}

#[test]
fn mouse_mode_toggle_latches_on_press_not_release() {
    let mut s = state();
    let mut backend = NullBackend::new();

    assert!(!s.mouse_mode());
    s.handle_event(InputEvent::ButtonDown(Button::LeftThumb), &mut backend);
    assert!(s.mouse_mode(), "press should toggle on");

    s.handle_event(InputEvent::ButtonUp(Button::LeftThumb), &mut backend);
    assert!(s.mouse_mode(), "release must not toggle it back off");

    s.handle_event(InputEvent::ButtonDown(Button::LeftThumb), &mut backend);
    assert!(!s.mouse_mode(), "a second distinct press toggles off again");
}

#[test]
fn meta_alt_ctrl_are_true_held_modifiers() {
    let mut s = state();
    let mut backend = NullBackend::new();

    // Default bindings: Meta/Alt/Ctrl live on the D-pad.
    s.handle_event(InputEvent::ButtonDown(Button::DPadUp), &mut backend);
    assert_eq!(backend.events.last().unwrap(), "set_modifier(Meta, true)");

    s.handle_event(InputEvent::ButtonUp(Button::DPadUp), &mut backend);
    assert_eq!(backend.events.last().unwrap(), "set_modifier(Meta, false)");

    s.handle_event(InputEvent::ButtonDown(Button::DPadDown), &mut backend);
    assert_eq!(backend.events.last().unwrap(), "set_modifier(Alt, true)");

    s.handle_event(InputEvent::ButtonUp(Button::DPadDown), &mut backend);
    assert_eq!(backend.events.last().unwrap(), "set_modifier(Alt, false)");

    s.handle_event(InputEvent::ButtonDown(Button::DPadLeft), &mut backend);
    assert_eq!(backend.events.last().unwrap(), "set_modifier(Ctrl, true)");

    s.handle_event(InputEvent::ButtonUp(Button::DPadLeft), &mut backend);
    assert_eq!(backend.events.last().unwrap(), "set_modifier(Ctrl, false)");
}

#[test]
fn typing_suspended_during_mouse_mode_but_meta_alt_toggle_stay_live() {
    let mut s = state();
    let mut backend = NullBackend::new();
    point_left_stick_up(&mut s, &mut backend);

    s.handle_event(InputEvent::ButtonDown(Button::LeftThumb), &mut backend);
    assert!(s.mouse_mode());

    let before = backend.events.len();
    s.handle_event(InputEvent::ButtonDown(Button::South), &mut backend);
    assert_eq!(backend.events.len(), before, "face button must be a no-op in Mouse Mode");

    // Meta/Alt still work.
    s.handle_event(InputEvent::ButtonDown(Button::DPadUp), &mut backend);
    assert_eq!(backend.events.last().unwrap(), "set_modifier(Meta, true)");

    // The toggle itself still works, turning Mouse Mode back off.
    s.handle_event(InputEvent::ButtonDown(Button::LeftThumb), &mut backend);
    assert!(!s.mouse_mode());
}

#[test]
fn mouse_mode_click_and_copy_paste_bindings() {
    let mut s = state();
    let mut backend = NullBackend::new();

    s.handle_event(InputEvent::ButtonDown(Button::LeftThumb), &mut backend);

    // Default bindings: mouse_left_click reuses LeftTrigger2.
    s.handle_event(InputEvent::ButtonDown(Button::LeftTrigger2), &mut backend);
    assert_eq!(backend.events.last().unwrap(), "mouse_button(Left, true)");
    s.handle_event(InputEvent::ButtonUp(Button::LeftTrigger2), &mut backend);
    assert_eq!(backend.events.last().unwrap(), "mouse_button(Left, false)");

    // Default bindings: mouse_copy = Start -> Ctrl+C.
    s.handle_event(InputEvent::ButtonDown(Button::Start), &mut backend);
    assert_eq!(backend.events.last().unwrap(), "tap_key(C, [Ctrl])");

    // Default bindings: mouse_paste = Select -> Ctrl+V.
    s.handle_event(InputEvent::ButtonDown(Button::Select), &mut backend);
    assert_eq!(backend.events.last().unwrap(), "tap_key(V, [Ctrl])");
}

#[test]
fn direct_action_fires_space_on_right_trigger() {
    let mut s = state();
    let mut backend = NullBackend::new();

    // Default direct_actions: RightTrigger -> Space, independent of stick
    // position (left stick left at center here) and reachable with no
    // layer button held.
    s.handle_event(InputEvent::ButtonDown(Button::RightTrigger), &mut backend);
    assert_eq!(backend.events.last().unwrap(), "tap_key(Space, [])");
}

#[test]
fn direct_action_fires_backspace_on_left_trigger() {
    let mut s = state();
    let mut backend = NullBackend::new();

    // Default direct_actions: LeftTrigger -> Backspace.
    s.handle_event(InputEvent::ButtonDown(Button::LeftTrigger), &mut backend);
    assert_eq!(backend.events.last().unwrap(), "tap_key(Backspace, [])");
}

#[test]
fn direct_action_suspended_during_mouse_mode() {
    let mut s = state();
    let mut backend = NullBackend::new();

    s.handle_event(InputEvent::ButtonDown(Button::LeftThumb), &mut backend);
    assert!(s.mouse_mode());

    let before = backend.events.len();
    s.handle_event(InputEvent::ButtonDown(Button::RightTrigger), &mut backend);
    assert_eq!(backend.events.len(), before, "direct action must be a no-op in Mouse Mode");
}

#[test]
fn right_stick_quadrant_fires_like_equivalent_face_button() {
    let mut s = state();
    let mut backend = NullBackend::new();
    point_left_stick_up(&mut s, &mut backend);

    // Default right_stick_button_map: Up -> Y. Fixture has N/Y = 'y'.
    s.handle_event(
        InputEvent::AxisMoved { side: StickSide::Right, x: 0.0, y: 1.0 },
        &mut backend,
    );
    assert!(backend.events.last().unwrap().contains("'y'"));
}

#[test]
fn right_stick_does_not_refire_while_held_in_same_quadrant() {
    let mut s = state();
    let mut backend = NullBackend::new();
    point_left_stick_up(&mut s, &mut backend);

    s.handle_event(
        InputEvent::AxisMoved { side: StickSide::Right, x: 0.0, y: 1.0 },
        &mut backend,
    );
    let count_after_first = backend.events.len();

    // Small jitter, still well within the same "up" quadrant.
    s.handle_event(
        InputEvent::AxisMoved { side: StickSide::Right, x: 0.02, y: 0.98 },
        &mut backend,
    );
    assert_eq!(backend.events.len(), count_after_first, "must not refire while held");
}

#[test]
fn right_stick_rearms_after_returning_to_center() {
    let mut s = state();
    let mut backend = NullBackend::new();
    point_left_stick_up(&mut s, &mut backend);

    s.handle_event(
        InputEvent::AxisMoved { side: StickSide::Right, x: 0.0, y: 1.0 },
        &mut backend,
    );
    let count_after_first = backend.events.len();

    s.handle_event(
        InputEvent::AxisMoved { side: StickSide::Right, x: 0.0, y: 0.0 },
        &mut backend,
    );
    s.handle_event(
        InputEvent::AxisMoved { side: StickSide::Right, x: 0.0, y: 1.0 },
        &mut backend,
    );
    assert!(backend.events.len() > count_after_first, "must refire after re-centering");
}

#[test]
fn right_stick_has_no_typing_effect_during_mouse_mode() {
    let mut s = state();
    let mut backend = NullBackend::new();
    point_left_stick_up(&mut s, &mut backend);

    s.handle_event(InputEvent::ButtonDown(Button::LeftThumb), &mut backend);
    assert!(s.mouse_mode());

    let before = backend.events.len();
    s.handle_event(
        InputEvent::AxisMoved { side: StickSide::Right, x: 0.0, y: 1.0 },
        &mut backend,
    );
    // Only a mouse_move (from tick-independent axis update) would be
    // acceptable, but tick() is what emits mouse_move, not handle_event —
    // a bare AxisMoved with no tick() call must not type anything.
    assert!(
        backend.events[before..].iter().all(|e| !e.starts_with("type_literal_char")),
        "must not type during Mouse Mode: {:?}",
        &backend.events[before..]
    );
}
