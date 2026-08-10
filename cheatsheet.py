#!/usr/bin/env python3

"""
Generates a single self-contained HTML cheatsheet from layout/*.json and
runtime/bindings.example.json: a quick-glance reference for all 4 typing
layers plus the physical control bindings. No external requests, no build
step — open the file directly, or publish it as an Artifact.
"""

import json
import html
import argparse
from pathlib import Path


###############################################################################
# Data loading
###############################################################################

CONTROL_ABBREV = {
    "Space": "Spc",
    "Backspace": "Bks",
    "Enter": "Ent",
    "Tab": "Tab",
    "Ctrl+Backspace": "C+Bk",
    "Shift+Enter": "S+En",
}

DIRECTIONS = ["NW", "N", "NE", "W", "C", "E", "SW", "S", "SE"]

LAYER_FILES = {
    "base": "layout.json",
    "symbol": "symbol_layout.json",
    "uppercase": "uppercase_layout.json",
    "numbers": "number_layout.json",
}

LAYER_META = {
    "base": ("Base", "No modifier held", "accent-base"),
    "symbol": ("Symbol", "Hold Symbol Layer button", "accent-symbol"),
    "uppercase": ("Uppercase", "Hold Uppercase Layer button", "accent-uppercase"),
    "numbers": ("Numbers", "Hold both layer buttons together", "accent-numbers"),
}


def load_layer(layout_dir: Path, filename: str):
    """Returns {direction: {button: display_label}}, direction in DIRECTIONS."""
    data = json.loads((layout_dir / filename).read_text(encoding="utf-8"))
    layer = {d: {} for d in DIRECTIONS}

    for direction, entries in data.items():
        key = "C" if direction == "C" else direction
        if key not in layer:
            continue
        for entry in entries:
            button = entry["button"]
            if "digit" in entry:
                label, is_control = str(entry["digit"]), False
            else:
                char = entry["char"]
                if char in CONTROL_ABBREV:
                    label, is_control = CONTROL_ABBREV[char], True
                else:
                    label, is_control = char, False
            layer[key][button] = (label, is_control)

    return layer


###############################################################################
# HTML rendering
###############################################################################

def esc(s: str) -> str:
    return html.escape(s, quote=True)


def render_keycap(button, cell):
    """One button's keycap within a diamond mini-grid, or an empty slot."""
    if button not in cell:
        return f'<div class="keycap keycap-empty" style="grid-area:{button.lower()}"></div>'
    label, is_control = cell[button]
    cls = "keycap keycap-control" if is_control else "keycap"
    return (
        f'<div class="{cls}" style="grid-area:{button.lower()}">'
        f'<span class="keycap-glyph">{esc(label)}</span>'
        f'<span class="keycap-btn">{button}</span>'
        f"</div>"
    )


def render_diamond(cell):
    keys = "".join(render_keycap(b, cell) for b in ("Y", "B", "A", "X"))
    return f'<div class="diamond">{keys}</div>'


def render_direction_cell(direction, cell, empty_ok=False):
    if not cell and empty_ok:
        return f'<div class="dir-cell dir-cell-unused"><span class="dir-label">{direction}</span></div>'
    return (
        f'<div class="dir-cell">'
        f'<span class="dir-label">{direction}</span>'
        f"{render_diamond(cell)}"
        f"</div>"
    )


def render_layer_card(layer_key, layer_data):
    title, subtitle, accent_class = LAYER_META[layer_key]
    center_used = bool(layer_data["C"])

    cells = []
    for d in ["NW", "N", "NE", "W", "C", "E", "SW", "S", "SE"]:
        if d == "C":
            if center_used:
                cells.append(
                    f'<div class="dir-cell dir-cell-center">'
                    f'<span class="dir-label">CENTER</span>'
                    f"{render_diamond(layer_data['C'])}"
                    f"</div>"
                )
            else:
                cells.append(
                    '<div class="dir-cell dir-cell-center dir-cell-unused">'
                    '<span class="dir-label">CENTER</span></div>'
                )
        else:
            cells.append(render_direction_cell(d, layer_data[d], empty_ok=True))

    return f"""
    <section class="layer-card {accent_class}">
      <header class="layer-head">
        <h2>{esc(title)}</h2>
        <p>{esc(subtitle)}</p>
      </header>
      <div class="compass">{''.join(cells)}</div>
    </section>"""


def render_controls(bindings):
    btns = bindings["buttons"]
    direct_actions = bindings.get("direct_actions", {})

    def row(label, value, note=""):
        note_html = f'<span class="ctrl-note">{esc(note)}</span>' if note else ""
        return (
            f'<div class="ctrl-row"><span class="ctrl-label">{esc(label)}</span>'
            f'<span class="ctrl-value">{esc(value)}</span>{note_html}</div>'
        )

    layers_html = (
        row("Symbol Layer", btns["symbol_layer"], "hold")
        + row("Uppercase Layer", btns["uppercase_layer"], "hold")
        + row("Numbers", "both above", "hold together")
        + row("Meta", btns["meta"], "hold")
        + row("Alt", btns["alt"], "hold")
        + row("Ctrl", btns["ctrl"], "hold")
    )

    mouse_html = (
        row("Toggle Mouse Mode", btns["mouse_mode_toggle"], "press")
        + row("Cursor", "Right Stick")
        + row("Scroll", "Left Stick")
        + row("Left Click", btns["mouse_left_click"])
        + row("Right Click", btns["mouse_right_click"])
        + row("Copy (Ctrl+C)", btns["mouse_copy"])
        + row("Paste (Ctrl+V)", btns["mouse_paste"])
    )

    # Buttons bound straight to a fixed action regardless of stick/layer
    # (e.g. a dedicated Backspace button) — reflects whatever's actually in
    # bindings.json rather than hardcoding the two current defaults, so this
    # stays accurate if more get added later.
    direct_html = "".join(
        row(action, button, "press") for button, action in direct_actions.items()
    ) or '<p class="ctrl-empty">None configured</p>'

    return f"""
    <section class="controls">
      <div class="controls-group">
        <h3>Layers &amp; Modifiers</h3>
        {layers_html}
      </div>
      <div class="controls-group">
        <h3>Direct Actions</h3>
        {direct_html}
      </div>
      <div class="controls-group">
        <h3>Mouse Mode</h3>
        {mouse_html}
      </div>
    </section>"""


###############################################################################
# Page template
###############################################################################

PAGE_TEMPLATE = """<title>Controller Typing Cheatsheet</title>
<style>
:root {{
  --bg: #10131a;
  --surface: #181c27;
  --surface-2: #1f2431;
  --border: #2a2f3d;
  --fg: #e8ecf4;
  --muted: #8891a6;
  --faint: #4a5165;

  --accent-base: #4fc3d9;
  --accent-symbol: #d99a3b;
  --accent-uppercase: #a878e0;
  --accent-numbers: #4fd18a;
}}

:root[data-theme="light"] {{
  --bg: #f4f6fa;
  --surface: #ffffff;
  --surface-2: #eceff5;
  --border: #d7dce6;
  --fg: #1a1e29;
  --muted: #5b6478;
  --faint: #aab2c4;

  --accent-base: #0f8fa3;
  --accent-symbol: #a6721f;
  --accent-uppercase: #7c4fc9;
  --accent-numbers: #1f9c5a;
}}

@media (prefers-color-scheme: light) {{
  :root:not([data-theme="dark"]) {{
    --bg: #f4f6fa;
    --surface: #ffffff;
    --surface-2: #eceff5;
    --border: #d7dce6;
    --fg: #1a1e29;
    --muted: #5b6478;
    --faint: #aab2c4;

    --accent-base: #0f8fa3;
    --accent-symbol: #a6721f;
    --accent-uppercase: #7c4fc9;
    --accent-numbers: #1f9c5a;
  }}
}}

* {{ box-sizing: border-box; }}

body {{
  margin: 0;
  background: var(--bg);
  color: var(--fg);
  font-family: -apple-system, "Segoe UI", "SF Pro Text", Roboto, "Helvetica Neue", Arial, sans-serif;
  line-height: 1.45;
  padding: 2.5rem 1.5rem 4rem;
}}

.page {{
  max-width: 68rem;
  margin: 0 auto;
}}

.masthead {{
  margin-bottom: 2.5rem;
}}

.masthead .eyebrow {{
  font-family: "Courier New", Courier, monospace;
  font-size: 0.78rem;
  letter-spacing: 0.12em;
  text-transform: uppercase;
  color: var(--muted);
}}

.masthead h1 {{
  font-family: "Courier New", Courier, monospace;
  font-size: clamp(1.8rem, 4vw, 2.6rem);
  font-weight: 700;
  margin: 0.3rem 0 0.6rem;
  text-wrap: balance;
  letter-spacing: -0.01em;
}}

.masthead p {{
  color: var(--muted);
  max-width: 42rem;
  margin: 0;
}}

.legend {{
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem 1.5rem;
  margin-top: 1.2rem;
  font-size: 0.85rem;
  color: var(--muted);
}}

.legend b {{ color: var(--fg); }}

.layers {{
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 1.25rem;
}}

@media (max-width: 52rem) {{
  .layers {{ grid-template-columns: 1fr; }}
}}

.layer-card {{
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 10px;
  padding: 1.25rem 1.25rem 1.5rem;
  border-top: 3px solid var(--card-accent);
}}

.layer-card.accent-base {{ --card-accent: var(--accent-base); }}
.layer-card.accent-symbol {{ --card-accent: var(--accent-symbol); }}
.layer-card.accent-uppercase {{ --card-accent: var(--accent-uppercase); }}
.layer-card.accent-numbers {{ --card-accent: var(--accent-numbers); }}

.layer-head {{ margin-bottom: 1rem; }}

.layer-head h2 {{
  font-size: 1.05rem;
  margin: 0;
  color: var(--card-accent);
  letter-spacing: 0.01em;
}}

.layer-head p {{
  margin: 0.15rem 0 0;
  font-size: 0.8rem;
  color: var(--muted);
}}

.compass {{
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 0.5rem;
}}

.dir-cell {{
  background: var(--surface-2);
  border: 1px solid var(--border);
  border-radius: 8px;
  padding: 0.5rem;
  min-height: 6.4rem;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 0.3rem;
}}

.dir-cell-center {{
  background: color-mix(in srgb, var(--card-accent) 10%, var(--surface-2));
}}

.dir-cell-unused {{
  opacity: 0.35;
  justify-content: center;
  min-height: 6.4rem;
}}

.dir-label {{
  font-family: "Courier New", Courier, monospace;
  font-size: 0.65rem;
  letter-spacing: 0.1em;
  color: var(--muted);
}}

.diamond {{
  width: 5.2rem;
  height: 5.2rem;
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  grid-template-rows: repeat(3, 1fr);
  grid-template-areas:
    ".  y  ."
    "x  .  b"
    ".  a  .";
  gap: 2px;
}}

.keycap {{
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 5px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  line-height: 1;
  position: relative;
}}

.keycap-glyph {{
  font-family: "Courier New", Courier, monospace;
  font-size: 1.05rem;
  font-weight: 700;
}}

.keycap-control .keycap-glyph {{
  font-size: 0.62rem;
  font-weight: 700;
  letter-spacing: 0.02em;
}}

.keycap-btn {{
  position: absolute;
  bottom: 1px;
  right: 3px;
  font-family: "Courier New", Courier, monospace;
  font-size: 0.55rem;
  color: var(--faint);
}}

.keycap-empty {{
  background: transparent;
  border: 1px dashed var(--border);
  opacity: 0.4;
}}

.controls {{
  margin-top: 2.5rem;
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 1.25rem;
}}

@media (max-width: 60rem) {{
  .controls {{ grid-template-columns: repeat(2, 1fr); }}
}}

@media (max-width: 40rem) {{
  .controls {{ grid-template-columns: 1fr; }}
}}

.controls-group {{
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 10px;
  padding: 1.25rem 1.4rem;
}}

.controls-group h3 {{
  margin: 0 0 0.8rem;
  font-size: 0.95rem;
  letter-spacing: 0.02em;
}}

.ctrl-row {{
  display: flex;
  align-items: baseline;
  gap: 0.6rem;
  padding: 0.4rem 0;
  border-top: 1px solid var(--border);
  font-size: 0.88rem;
}}

.ctrl-row:first-of-type {{ border-top: none; }}

.ctrl-label {{
  flex: 1;
  color: var(--fg);
}}

.ctrl-value {{
  font-family: "Courier New", Courier, monospace;
  font-size: 0.8rem;
  background: var(--surface-2);
  border: 1px solid var(--border);
  border-radius: 4px;
  padding: 0.1rem 0.4rem;
}}

.ctrl-note {{
  color: var(--muted);
  font-size: 0.75rem;
  white-space: nowrap;
}}

.ctrl-empty {{
  color: var(--muted);
  font-size: 0.85rem;
  margin: 0;
}}

footer {{
  margin-top: 2.5rem;
  color: var(--faint);
  font-size: 0.78rem;
  text-align: center;
}}
</style>

<div class="page">
  <div class="masthead">
    <div class="eyebrow">controller-typing &middot; reference</div>
    <h1>Cheatsheet</h1>
    <p>Left stick (or right stick, mirroring the same diamond) picks a direction; a face button picks
      which of its up-to-4 entries fires. Hold the layer buttons to switch what's mapped.</p>
    <div class="legend">
      <span><b>Y</b> top &middot; <b>B</b> right &middot; <b>A</b> bottom &middot; <b>X</b> left</span>
      <span>Dashed keycap = unused slot</span>
    </div>
  </div>

  <div class="layers">
    {layer_cards}
  </div>

  {controls}

  <footer>Generated by cheatsheet.py from layout/*.json and bindings.example.json</footer>
</div>
"""


###############################################################################
# Main
###############################################################################

def main():
    parser = argparse.ArgumentParser(description="Generate the controller-typing HTML cheatsheet")
    parser.add_argument("--layout-dir", default="layout")
    parser.add_argument("--bindings", default="runtime/bindings.example.json")
    parser.add_argument("--out", default="cheatsheet.html")
    args = parser.parse_args()

    layout_dir = Path(args.layout_dir)
    layers = {key: load_layer(layout_dir, fname) for key, fname in LAYER_FILES.items()}
    bindings = json.loads(Path(args.bindings).read_text(encoding="utf-8"))

    layer_cards = "".join(render_layer_card(key, layers[key]) for key in LAYER_FILES)
    controls_html = render_controls(bindings)

    html_out = PAGE_TEMPLATE.format(layer_cards=layer_cards, controls=controls_html)

    out_path = Path(args.out)
    out_path.write_text(html_out, encoding="utf-8")
    print(f"Wrote {out_path.resolve()}")


if __name__ == "__main__":
    main()
