# controller-typing

Type with a game controller. The left stick picks one of 8 compass directions
(plus center) — a "group" of up to 4 characters — and a face button picks
which one fires. Held buttons switch layers (symbols, uppercase, numbers) and
toggle a mouse mode. The actual character groupings aren't guessed: they're
computed from letter/bigram/trigram frequency across your own codebases, so
the layout matches how you actually type.

Two halves:
- **Python tooling** (repo root) — analyzes a text corpus and designs the
  layout: which characters go on which stick direction + button.
- **`runtime/`** — a Rust daemon that reads a physical controller and
  actually types with the layout the tooling designed, on Windows and Linux
  (including Wayland). See [`runtime/README.md`](runtime/README.md) for
  building, running, controller calibration, and known limitations — this
  file covers the project as a whole and the Python pipeline that feeds it.

## How typing works

- **Left stick**: 8 compass directions + center (deadzone), each holding up
  to 4 characters.
- **A/B/X/Y** picks which of the 4 fires. The **right stick does the same
  job** as an alternate — flick it to a quadrant mirroring the physical
  diamond (Up=Y, Right=B, Down=A, Left=X).
- **Layers**, activated by holding a button: Symbol, Uppercase, or both
  together for Numbers. Base layer (nothing held) is letters + the most
  common punctuation.
- **Meta/Alt/Ctrl** are true held OS modifiers; a few buttons can also be
  bound straight to a fixed action (e.g. a dedicated Backspace button)
  independent of stick position.
- **Mouse Mode** is a toggle: right stick moves the cursor, left stick
  scrolls, click/copy/paste get their own buttons, typing is suspended.

All of this is configurable per-button in `runtime/bindings.json` — the
layout tooling below decides *what's on the stick*, bindings decide *which
physical button does what*.

## Project layout

```
analyzer.py                    analyzes a corpus for char/bigram/trigram/etc. frequency
layout_optimizer.py            designs the base layer (letters + top symbols)
symbol_layout_optimizer.py     designs the L2 symbol layer from what's left over
uppercase_layout.py            derives the R2 uppercase layer from the base layer
number_layout.py               designs the R2+L2 number layer (deterministic)
cheatsheet.py                  renders layout/*.json into an HTML reference

layout/                        generated: the 4 layer JSON/CSV files (git-ignored)
analysis/                      generated: corpus statistics (git-ignored)
data/                          your own codebases to analyze (git-ignored, bring your own)

runtime/                       the Rust daemon — see runtime/README.md
```

## Quickstart

```sh
# 1. Point analyzer.py at some codebases (your own, or anything representative
#    of what you'll actually type) and gather corpus statistics.
python3 analyzer.py data --out analysis

# 2. Design each layer, each consuming the previous stage's output.
python3 layout_optimizer.py --analysis-dir analysis --out layout
python3 symbol_layout_optimizer.py --analysis-dir analysis --layout-dir layout --out layout
python3 uppercase_layout.py --layout-dir layout --out layout
python3 number_layout.py --out layout

# 3. Optional: a visual reference for what ended up where.
python3 cheatsheet.py --layout-dir layout --out cheatsheet.html

# 4. Build and run the daemon (see runtime/README.md for controller setup,
#    /dev/uinput permissions on Linux, and bindings.json).
cd runtime
cargo build --release
cp bindings.example.json bindings.json   # optional, defaults work out of the box
./target/release/controller-typing-runtime
```

Each stage is independently rerunnable — tweak `layout_optimizer.py`'s
weights and rerun just that stage plus whatever depends on it, no need to
redo the corpus analysis.

## Status

Built and verified end-to-end against a PS5 DualSense (USB-C) on Linux/
Hyprland, including axis-sign and face-button conventions confirmed at the
raw evdev level — see `runtime/README.md`'s calibration section for what
that means for a different pad. The Windows backend is written against the
real `windows` crate API but hasn't been exercised on an actual Windows
machine.
