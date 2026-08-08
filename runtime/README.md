# controller-typing-runtime

Reads a gamepad and types with it. Consumes the `layout/*.json` files
produced by the Python tooling at the repo root (`analyzer.py`,
`layout_optimizer.py`, `symbol_layout_optimizer.py`, `uppercase_layout.py`,
`number_layout.py`) and turns stick/button events into real keystrokes and
mouse input on Windows and Linux — including Wayland compositors (Hyprland,
GNOME, KDE), since the Linux backend goes through `/dev/uinput` rather than
X11-only tricks like XTest/xdotool.

## How it works

- **Left stick** picks one of 8 compass directions (a "group"); center
  (within the deadzone) is its own group.
- **A/B/X/Y** picks which of that group's up-to-4 entries fires. **The
  right stick does the same job** when Mouse Mode is off — flick it to a
  quadrant (mirroring the physical diamond: Up=Y, Right=B, Down=A, Left=X)
  as an alternate to pressing a face button.
- **Holding** the symbol-layer button alone activates the Symbol layer,
  the uppercase-layer button alone activates Uppercase, **both together**
  activates Numbers, neither held is the Base layer.
- **Meta, Alt, and Ctrl** are true held OS modifiers — down for exactly as
  long as their controller button is held, stacking with anything else
  typed meanwhile. Default bindings put all three on the D-pad (Up/Down/
  Left), leaving both triggers free for `direct_actions` instead.
- **`direct_actions`** bind a button straight to a fixed action, independent
  of stick position or layer — the defaults have RightTrigger always send
  Space and LeftTrigger always send Backspace, without needing to center
  the stick and press a face button. Same suspended-during-Mouse-Mode
  behavior as face buttons. Values are the same "Mod+Mod+Key" strings the
  layout files use (`"Space"`, `"Ctrl+C"`, ...), so anything
  `action::parse_control_string` understands works here.
- **Mouse Mode** is a toggle (press once to turn on, again to turn off).
  While on: right stick moves the cursor, left stick scrolls, two buttons
  click, two more send Ctrl+C/Ctrl+V, and typing is suspended (Meta/Alt/Ctrl
  and the toggle itself stay live).

All of this is configured in `bindings.json` (see `bindings.example.json`
for every field and its default) — copy it and edit, or run with no config
file at all and the built-in defaults apply.

## Building

```
cargo build --release
```

## Running

```
# from the repo root, so --layout-dir's default ("layout") resolves:
./runtime/target/release/controller-typing-runtime

# or point at things explicitly:
controller-typing-runtime --layout-dir /path/to/layout --config /path/to/bindings.json
```

Flags:
- `--config <path>` — bindings config (default `bindings.json`; missing file → built-in defaults + a warning, not an error)
- `--layout-dir <path>` — directory with `layout.json`/`symbol_layout.json`/`uppercase_layout.json`/`number_layout.json` (default `layout`)
- `--debug` — prints every resolved event (raw input → direction/layer/action). This is the calibration tool, see below.
- `--dry-run` — logs what would be injected instead of touching the real keyboard/mouse. Safe to run anywhere, no `/dev/uinput` access needed.

## Calibrating a new controller with `--debug`

Axis-sign and face-button-naming conventions were confirmed empirically
against a PS5 DualSense during development (see below), but gilrs
normalizes differently per platform/backend, so **confirm on your own setup
before relying on it**:

```
controller-typing-runtime --dry-run --debug
```

- Push the left stick straight up — the debug line should show
  `direction=Some(N)`. If it shows `S` instead, set `invert_left_stick_y`
  to the opposite of its default in `bindings.json`. Same idea for
  `invert_right_stick_y` (push the right stick up, expect the fixture's
  "up" quadrant, i.e. Y by default).
- Press each of your pad's 4 face buttons — the debug line's `button=`
  should show `A`/`B`/`X`/`Y` matching the physical positions you'd expect
  (bottom/right/left/top respectively, standard controller convention). If
  a different pad reports these positions differently, adjust
  `face_button_map`.

### What's already confirmed (PS5 DualSense, USB-C)

Captured directly from the kernel evdev device during development:
- **Raw evdev**: pushing a stick up drives the raw axis to its *minimum*,
  down to its *maximum* — the classic joystick/screen convention.
- **gilrs does not pass that through unchanged**: live testing showed gilrs
  reports `y ≈ +1.0` for "up" (it normalizes to a `+Y=up` convention
  itself, the *opposite* sign of raw evdev). This is why
  `invert_left_stick_y`/`invert_right_stick_y` default to `true` — they
  correct gilrs's normalization back to what `direction.rs`'s internal math
  expects. Confirmed working end-to-end with this fix (`--debug` correctly
  shows `direction=Some(N)` for an "up" push, and the resulting keystroke
  matches the real `layout.json`).
- **Face buttons map by physical position**: Cross(bottom)→South,
  Circle(right)→East, Triangle(top)→North, Square(left)→West — standard
  for Xbox-layout pads too, and already gilrs's own abstraction, so
  `face_button_map`'s defaults (`South=A, East=B, West=X, North=Y`) should
  need no adjustment on most pads.

If your pad disagrees with any of this, the config fields above exist
specifically to correct it — nothing is hardcoded.

## Linux: `/dev/uinput` permission setup

The virtual keyboard/mouse device needs write access to `/dev/uinput`.

1. Confirm the kernel module is available: `lsmod | grep uinput`. If
   absent: `sudo modprobe uinput`, and persist it with
   `echo uinput | sudo tee /etc/modules-load.d/uinput.conf`.
2. Grant access via udev (preferred — no relogin needed). Create
   `/etc/udev/rules.d/99-controller-typing-uinput.rules`:
   ```
   KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"
   ```
   then `sudo udevadm control --reload-rules && sudo udevadm trigger`. The
   `uaccess` tag grants the currently logged-in graphical session access
   automatically via systemd-logind — the same pattern Steam Input and
   OpenTabletDriver use.
3. Fallback, if your system doesn't do udev/logind seat management: a
   classic group-based rule (`GROUP="input", MODE="0660"`) plus
   `sudo usermod -aG input $USER` and a full logout/login.
4. Verify: `ls -l /dev/uinput` should show group/ACL access for your user.

Running as root also works and skips all of this, but is discouraged for a
background input daemon.

## Known limitations

- **Windows `SendInput` can't inject into a UAC-elevated window** while
  this daemon runs unelevated (a Windows UIPI restriction). No code-level
  fix; running the daemon elevated too has its own downsides.
- **Linux character injection assumes an active US-QWERTY layout.** There's
  no robust layout-independent Unicode injection path via `/dev/uinput`
  (unlike Windows, which uses `KEYEVENTF_UNICODE` and has no such
  limitation). If your system's active layout isn't US-QWERTY, injected key
  codes will produce that layout's characters at those physical positions
  instead of the intended ones.
- **The `keymap_completeness` test is a living regression check**, not a
  guarantee for hypothetical future symbols: if the Python layout tooling
  is ever rerun and introduces a character outside the current 26
  letters + 32 symbols, `cargo test` will fail loudly rather than the
  daemon silently skipping it at runtime — extend `keymap_us.rs`'s table
  when that happens.

## Testing

```
cargo test
```

Everything except the real device/OS integration is automated: stick
bucketing math, layout-file parsing (including the two real gaps found in
the actual files — `symbol_layout.json`'s partial `S` direction and
`number_layout.json`'s missing directions/no `C`), the US-QWERTY keymap's
completeness against the real `layout/*.json`, and the full controller
state machine (layer resolution, Mouse Mode latching, Meta/Alt/Ctrl holds,
direct_actions, the right-stick alternate selector) via synthetic events against a
`NullBackend`. What can't be automated — `/dev/uinput` permissions, actual
key injection, the Windows `SendInput` path — needs a real session; see
`--dry-run --debug` above for exercising the rest safely.
