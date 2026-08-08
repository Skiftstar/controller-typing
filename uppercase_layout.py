#!/usr/bin/env python3

"""
Designs the Uppercase layer (held R2): a pure derivation of the base layer,
not a fresh optimization. Every direction group is identical to the base
layer except letters are uppercased (symbols are caseless, so they pass
through unchanged); Center is identical except Enter becomes Shift+Enter.
"""

import csv
import json
import argparse
from pathlib import Path

from layout_optimizer import CENTER_ABBREV


def load_base_layout(layout_dir):
    path = layout_dir / "layout.csv"
    if not path.exists():
        raise SystemExit(f"{path} not found. Run layout_optimizer.py first.")
    with open(path, newline="", encoding="utf-8") as f:
        return list(csv.DictReader(f))


def build_uppercase_layout(base_rows, center_modify):

    layout = {}

    for r in base_rows:
        direction = r["direction"]
        char = r["character"]
        kind = r["kind"]

        if direction == "C":
            char = center_modify.get(char, char)
        elif kind == "letter":
            char = char.upper()
        # symbols pass through unchanged (caseless)

        freq = int(r["frequency"]) if r["frequency"] not in ("", None) else None

        layout.setdefault(direction, []).append({
            "button": r["button"],
            "char": char,
            "frequency": freq,
            "kind": kind,
            "category": r["category"] or None,
        })

    return layout


def render_grid(directions, layout):

    def cell(name):
        return " ".join(CENTER_ABBREV.get(e["char"], e["char"]) for e in layout.get(name, []))

    by_name = {d: cell(d) for d in list(directions) + ["C"]}
    w = max([len(v) for v in by_name.values()] + [4])

    def fmt(name):
        return f"[{by_name.get(name, ''):^{w}}]"

    nw, n, ne = directions[7], directions[0], directions[1]
    w_, e_ = directions[6], directions[2]
    sw, s, se = directions[5], directions[4], directions[3]

    lines = [
        f"  {fmt(nw)}  {fmt(n)}  {fmt(ne)}",
        f"  {fmt(w_)}  {fmt('C')}  {fmt(e_)}",
        f"  {fmt(sw)}  {fmt(s)}  {fmt(se)}",
    ]
    return "\n".join(lines)


def write_layout_files(out_dir, layout):

    out_dir.mkdir(parents=True, exist_ok=True)

    with open(out_dir / "uppercase_layout.json", "w", encoding="utf-8") as f:
        json.dump(layout, f, indent=2)

    with open(out_dir / "uppercase_layout.csv", "w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f)
        writer.writerow(["direction", "button", "character", "frequency", "kind", "category"])
        for direction, entries in layout.items():
            for e in entries:
                freq = e["frequency"] if e["frequency"] is not None else ""
                writer.writerow([direction, e["button"], e["char"], freq, e["kind"], e["category"] or ""])


def main():

    parser = argparse.ArgumentParser(description="Design the Uppercase (R2) layer as a mirror of the base layer")

    parser.add_argument("--layout-dir", default="layout", help="Where layout.csv (base layer) lives")
    parser.add_argument("--out", default="layout")
    parser.add_argument("--directions", default="N,NE,E,SE,S,SW,W,NW")

    parser.add_argument("--center-modify", default="Enter=Shift+Enter",
                         help="Comma-separated old=new overrides applied to the base layer's Center "
                              "actions for this layer (default: Enter=Shift+Enter)")

    args = parser.parse_args()

    directions = args.directions.split(",")
    center_modify = dict(pair.split("=", 1) for pair in args.center_modify.split(",") if pair)

    base_rows = load_base_layout(Path(args.layout_dir))
    layout = build_uppercase_layout(base_rows, center_modify)

    print("Uppercase layer mirrors the base layer; letters uppercased, symbols unchanged.")
    print()
    print(render_grid(directions, layout))
    print()
    for d in directions + ["C"]:
        entries = layout.get(d, [])
        listing = ", ".join(f"{e['button']}={e['char']}({e['frequency'] if e['frequency'] is not None else '-'})" for e in entries)
        print(f"  {d:>3}: {listing}")

    out_dir = Path(args.out)
    write_layout_files(out_dir, layout)
    print()
    print(f"Output: {out_dir.resolve()}")


if __name__ == "__main__":
    main()
