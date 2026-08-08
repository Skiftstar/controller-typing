#!/usr/bin/env python3

"""
Designs the number layer (held R2 + L2 together): 0-9, placed deterministically
rather than optimized from stats. Directions are walked in ease order (closest
to --easiest-direction first, ties broken by --directions list order), and each
direction is filled completely (one digit per button, in --button-order) before
moving to the next direction. 10 digits therefore span 3 directions: two full
(4 digits each) and one with the remaining 2.
"""

import csv
import json
import argparse
from pathlib import Path

from layout_optimizer import ring_distance


def directions_by_ease(directions, easiest_direction):
    if easiest_direction not in directions:
        raise SystemExit(f"--easiest-direction {easiest_direction!r} not in --directions {directions}")
    easiest_idx = directions.index(easiest_direction)
    n = len(directions)
    order = sorted(range(n), key=lambda i: (ring_distance(i, easiest_idx, n), i))
    return [directions[i] for i in order]


def build_number_layout(directions, easiest_direction, buttons):

    ring = directions_by_ease(directions, easiest_direction)

    placements = []  # (digit, direction, button)
    digit = 0

    for direction in ring:
        for button in buttons:
            if digit > 9:
                break
            placements.append((digit, direction, button))
            digit += 1
        if digit > 9:
            break

    return placements


def render_grid(directions, placements):

    by_slot = {(d, b): digit for digit, d, b in placements}

    def cell(name):
        entries = sorted((b, digit) for (d, b), digit in by_slot.items() if d == name)
        return " ".join(f"{digit}({b})" for b, digit in entries)

    by_name = {d: cell(d) for d in directions}
    w = max([len(v) for v in by_name.values()] + [4])

    def fmt(name):
        return f"[{by_name.get(name, ''):^{w}}]"

    nw, n, ne = directions[7], directions[0], directions[1]
    w_, e_ = directions[6], directions[2]
    sw, s, se = directions[5], directions[4], directions[3]

    lines = [
        f"  {fmt(nw)}  {fmt(n)}  {fmt(ne)}",
        f"  {fmt(w_)}  [{'CTR':^{w}}]  {fmt(e_)}",
        f"  {fmt(sw)}  {fmt(s)}  {fmt(se)}",
    ]
    return "\n".join(lines)


def write_layout_files(out_dir, placements):

    out_dir.mkdir(parents=True, exist_ok=True)

    layout = {}
    for digit, direction, button in placements:
        layout.setdefault(direction, []).append({"button": button, "digit": digit})

    with open(out_dir / "number_layout.json", "w", encoding="utf-8") as f:
        json.dump(layout, f, indent=2)

    with open(out_dir / "number_layout.csv", "w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f)
        writer.writerow(["digit", "direction", "button"])
        for digit, direction, button in sorted(placements):
            writer.writerow([digit, direction, button])


def main():

    parser = argparse.ArgumentParser(
        description="Design the R2+L2 number layer: directions filled in ease order, "
                     "4 digits per direction, in --button-order"
    )

    parser.add_argument("--directions", default="N,NE,E,SE,S,SW,W,NW",
                         help="Compass ring, in order (must match the other layout tools)")
    parser.add_argument("--easiest-direction", default="NE",
                         help="Direction filled first (default: NE, matching the other layers)")
    parser.add_argument("--button-order", default="Y,B,A,X",
                         help="Fill order of buttons within each direction (default: Y,B,A,X)")
    parser.add_argument("--out", default="layout")

    args = parser.parse_args()

    directions = args.directions.split(",")
    buttons = args.button_order.split(",")

    if len(directions) != 8:
        raise SystemExit("Number layer assumes exactly 8 directions.")

    placements = build_number_layout(directions, args.easiest_direction, buttons)

    ring = directions_by_ease(directions, args.easiest_direction)
    print(f"Direction fill order (easiest first): {' -> '.join(ring)}")
    print(f"Button fill order within a direction : {' -> '.join(buttons)}")
    print()
    print(render_grid(directions, placements))
    print()
    for digit, direction, button in placements:
        print(f"  {digit}: {direction} / {button}")

    out_dir = Path(args.out)
    write_layout_files(out_dir, placements)
    print()
    print(f"Output: {out_dir.resolve()}")


if __name__ == "__main__":
    main()
