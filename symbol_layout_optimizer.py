#!/usr/bin/env python3

"""
Designs the L2 (symbol) layer: every printable symbol that did NOT make it
onto the base layer (see layout_optimizer.py / layout/layout.csv), grouped
by function as originally intended (brackets together, arithmetic together,
etc.) rather than re-clustered by typing statistics like the letters were.

What IS data-driven here is which compass direction each functional group
gets: that's chosen by brute-forcing all 8! placements (cheap enough to
solve exactly) to minimize the same kind of cost as the letter layer —
inter-group bigram adjacency (do brackets tend to follow arithmetic
symbols in real code?) plus a direction-ease term pulling the
highest-frequency group toward the easiest direction.

Within a group, the up-to-4 remaining members are assigned to face buttons
by individual frequency, busiest first.
"""

import csv
import json
import argparse
from pathlib import Path
from itertools import permutations

from layout_optimizer import (
    load_symbols,
    load_bigrams,
    ring_distance,
    build_direction_ease,
    CENTER_ABBREV,
)


###############################################################################
# Functional groups — every one of the 32 printable symbol characters,
# partitioned by function. Fixed by design (this is what "grouped by
# function" means), not derived from corpus stats. Edit directly if you
# disagree with a category. Sized so each group is <=4 *before* any
# base-layer exclusion, and there are exactly 8 groups for 8 directions.
###############################################################################

SYMBOL_LAYER_GROUPS = {
    "brackets": ["(", ")", "[", "]", "{", "}"],
    "arithmetic": ["+", "-", "*", "/", "%"],
    "logical_bitwise": ["&", "|", "^", "~"],
    "comparison": ["<", ">", "=", "!"],
    "punctuation": [".", ",", ";", ":", "?"],
    "quotes": ["'", '"', "`"],
    "misc": ["_", "\\"],
    "special": ["@", "#", "$"],
}


###############################################################################
# Loading
###############################################################################

def load_base_layer(layout_dir):
    path = layout_dir / "layout.csv"
    if not path.exists():
        raise SystemExit(
            f"{path} not found. Run layout_optimizer.py first — the symbol "
            f"layer needs to know which symbols (and Center actions) the base layer already claimed."
        )
    with open(path, newline="", encoding="utf-8") as f:
        rows = list(csv.DictReader(f))  # layout.csv uses plain CSV quoting, no char_repr scheme
    return rows


def build_symbol_center_group(base_rows, modify):
    # Mirrors the base layer's Center group (same buttons, same actions),
    # except any action named in `modify` is swapped for its replacement.
    center = [(r["button"], r["character"]) for r in base_rows if r["direction"] == "C"]
    return [(button, modify.get(char, char), None) for button, char in center]


###############################################################################
# Group construction
###############################################################################

def build_groups(symbols_freq, excluded, max_per_group=4):

    groups = {}
    for name, members in SYMBOL_LAYER_GROUPS.items():
        remaining = [c for c in members if c not in excluded]
        if len(remaining) > max_per_group:
            raise SystemExit(
                f"Symbol group {name!r} has {len(remaining)} members after excluding the base "
                f"layer, but only {max_per_group} face buttons are available. "
                f"Either raise --symbol-fill-count in layout_optimizer.py or edit "
                f"SYMBOL_LAYER_GROUPS in this script."
            )
        if remaining:
            groups[name] = remaining

    unclassified = set(symbols_freq) - excluded - {c for m in SYMBOL_LAYER_GROUPS.values() for c in m}
    if unclassified:
        print(f"Warning: symbols with no functional group, skipped: {' '.join(sorted(unclassified))}")

    return groups


###############################################################################
# Direction assignment (exact, via brute force over 8! permutations)
###############################################################################

def build_group_transition_weights(groups, bigrams):

    names = list(groups.keys())
    weight = {}

    for i, a in enumerate(names):
        for b in names[i + 1:]:
            w = 0
            for c1 in groups[a]:
                for c2 in groups[b]:
                    w += bigrams.get((c1, c2), 0) + bigrams.get((c2, c1), 0)
            if w:
                weight[(a, b)] = w

    return weight


def solve_placement(groups, group_freq, transition_weight, directions, ease_per_dir):

    names = list(groups.keys())
    n = len(names)
    direction_slots = list(range(len(directions)))

    if n > len(directions):
        raise SystemExit(f"{n} functional groups but only {len(directions)} directions available.")

    best_assignment, best_cost = None, None

    for combo in permutations(direction_slots, n):
        dir_of = dict(zip(names, combo))

        cost = 0.0
        for (a, b), w in transition_weight.items():
            cost += w * ring_distance(dir_of[a], dir_of[b], len(directions))
        for name in names:
            cost += group_freq[name] * ease_per_dir[dir_of[name]]

        if best_cost is None or cost < best_cost:
            best_cost, best_assignment = cost, dir_of

    return best_assignment, best_cost


###############################################################################
# Reporting
###############################################################################

def render_grid(directions, groups_by_direction):

    def cell(name):
        return " ".join(CENTER_ABBREV.get(c, c) for _b, c, _f in groups_by_direction.get(name, []))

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


def write_layout_files(out_dir, groups_by_direction, group_names_by_dir):

    out_dir.mkdir(parents=True, exist_ok=True)

    layout = {}
    for direction, entries in groups_by_direction.items():
        layout[direction] = [
            {"button": b, "char": c, "frequency": f, "group": group_names_by_dir.get(direction)}
            for b, c, f in entries
        ]

    with open(out_dir / "symbol_layout.json", "w", encoding="utf-8") as f:
        json.dump(layout, f, indent=2)

    with open(out_dir / "symbol_layout.csv", "w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f)
        writer.writerow(["direction", "button", "character", "frequency", "group"])
        for direction, entries in layout.items():
            for e in entries:
                freq = e["frequency"] if e["frequency"] is not None else ""
                writer.writerow([direction, e["button"], e["char"], freq, e["group"] or ""])


###############################################################################
# Main
###############################################################################

def main():

    parser = argparse.ArgumentParser(description="Design the L2 symbol layer")

    parser.add_argument("--analysis-dir", default="analysis")
    parser.add_argument("--layout-dir", default="layout", help="Where layout.csv (base layer) lives")
    parser.add_argument("--out", default="layout")

    parser.add_argument("--directions", default="N,NE,E,SE,S,SW,W,NW")
    parser.add_argument("--buttons", default="A,B,X,Y")

    parser.add_argument("--easiest-direction", default="NE")
    parser.add_argument("--ease-weight", type=float, default=0.4)

    parser.add_argument("--center-modify", default="Backspace=Ctrl+Backspace",
                         help="Comma-separated old=new overrides applied to the base layer's Center "
                              "actions for this layer (default: Backspace=Ctrl+Backspace, i.e. delete word)")

    args = parser.parse_args()

    analysis_dir = Path(args.analysis_dir)
    layout_dir = Path(args.layout_dir)
    directions = args.directions.split(",")
    buttons = args.buttons.split(",")

    symbols_freq, _category = load_symbols(analysis_dir)
    bigrams = load_bigrams(analysis_dir)
    base_rows = load_base_layer(layout_dir)
    excluded = {r["character"] for r in base_rows if r["kind"] == "symbol"}
    center_modify = dict(pair.split("=", 1) for pair in args.center_modify.split(",") if pair)

    groups = build_groups(symbols_freq, excluded)
    group_freq = {name: sum(symbols_freq[c] for c in members) for name, members in groups.items()}
    transition_weight = build_group_transition_weights(groups, bigrams)

    ease_per_dir = build_direction_ease(directions, len(directions), args.easiest_direction, args.ease_weight)

    print(f"Base layer already claims: {' '.join(sorted(excluded)) or '(none)'}")
    print(f"Functional groups ({len(groups)}):")
    for name, members in groups.items():
        print(f"  {name:<16} {' '.join(members)}  (freq={group_freq[name]})")
    print()

    dir_of, cost = solve_placement(groups, group_freq, transition_weight, directions, ease_per_dir)

    print(f"Best placement cost: {cost:.1f}  (exact, brute-forced over {len(groups)}! permutations)")
    print()

    groups_by_direction = {d: [] for d in directions}
    group_names_by_dir = {}

    for name, members in groups.items():
        direction = directions[dir_of[name]]
        group_names_by_dir[direction] = name
        ranked = sorted(members, key=lambda c: -symbols_freq[c])
        for button, char in zip(buttons, ranked):
            groups_by_direction[direction].append((button, char, symbols_freq[char]))

    groups_by_direction["C"] = build_symbol_center_group(base_rows, center_modify)
    group_names_by_dir["C"] = "center"

    print(render_grid(directions, groups_by_direction))
    print()
    for d in directions + ["C"]:
        entries = groups_by_direction[d]
        if not entries:
            print(f"  {d:>3}: (unused)")
            continue
        label = group_names_by_dir.get(d, "")
        listing = ", ".join(f"{b}={c}({f if f is not None else '-'})" for b, c, f in entries)
        print(f"  {d:>3} [{label}]: {listing}")

    out_dir = Path(args.out)
    write_layout_files(out_dir, groups_by_direction, group_names_by_dir)
    print()
    print(f"Output: {out_dir.resolve()}")


if __name__ == "__main__":
    main()
