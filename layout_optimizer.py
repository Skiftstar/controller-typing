#!/usr/bin/env python3

"""
Takes the stats produced by analyzer.py and searches for a good assignment
of characters to (direction, button) slots on the base (unmodified) layer:
8 directions around the left stick x 4 face buttons per direction = 32 slots.

The base-layer character set is fixed by design, not by raw frequency:
all 26 letters always get a slot (so no letter ever requires holding L2),
and the remaining slots are filled by the most frequent symbols. Everything
else (rarer symbols, digits) lives on the L2 / R2+L2 layers, handled
separately.

The objective approximates physical cost: two characters that are typed
back-to-back are cheap if they share a group (same stick position, just a
different face button) and increasingly expensive the further apart their
groups are on the compass (a full flick to the opposite direction is the
worst case). This is a Quadratic Assignment Problem, solved here with
simulated annealing since exact solving is infeasible at this size.
"""

import csv
import json
import random
import argparse
from pathlib import Path
from collections import Counter


###############################################################################
# CSV decoding (must mirror analyzer.py's char_repr exactly)
###############################################################################

def char_unrepr(s):
    return "\\" if s == "\\\\" else s


def load_rows(path):
    with open(path, newline="", encoding="utf-8") as f:
        return list(csv.DictReader(f))


###############################################################################
# Loading stats
###############################################################################

def load_letters(analysis_dir):
    rows = load_rows(analysis_dir / "letters.csv")
    return {char_unrepr(r["letter"]): int(r["count"]) for r in rows}


def load_symbols(analysis_dir):
    rows = load_rows(analysis_dir / "symbols.csv")
    freq = {char_unrepr(r["symbol"]): int(r["count"]) for r in rows}
    category = {char_unrepr(r["symbol"]): r["category"] for r in rows}
    return freq, category


def load_bigrams(analysis_dir):
    rows = load_rows(analysis_dir / "bigrams.csv")
    return Counter({
        (char_unrepr(r["first"]), char_unrepr(r["second"])): int(r["count"])
        for r in rows
    })


def load_trigrams(analysis_dir):
    rows = load_rows(analysis_dir / "trigrams.csv")
    return Counter({
        (char_unrepr(r["first"]), char_unrepr(r["second"]), char_unrepr(r["third"])): int(r["count"])
        for r in rows
    })


def load_skipgrams(analysis_dir):
    rows = load_rows(analysis_dir / "skipgrams.csv")
    by_skip = {}
    for r in rows:
        skip = int(r["skip"])
        by_skip.setdefault(skip, Counter())[
            (char_unrepr(r["first"]), char_unrepr(r["second"]))
        ] = int(r["count"])
    return by_skip


###############################################################################
# Character set selection
###############################################################################

def select_chars(letters_freq, symbols_freq, symbol_fill_count):

    letters = sorted(letters_freq)  # all 26, guaranteed slots

    top_symbols = [
        c for c, _ in sorted(symbols_freq.items(), key=lambda kv: -kv[1])
    ][:symbol_fill_count]

    chars = letters + top_symbols
    freq = {c: letters_freq[c] for c in letters}
    freq.update({c: symbols_freq[c] for c in top_symbols})

    return chars, freq, top_symbols


###############################################################################
# Pairwise "wants to be close" weights
###############################################################################

def build_pair_weights(chars, bigrams, trigrams, skipgrams, trigram_weight, skip_weights):

    chars_set = set(chars)
    pair_weight = Counter()

    def add(a, b, w):
        if a == b or a not in chars_set or b not in chars_set:
            return
        key = (a, b) if a < b else (b, a)
        pair_weight[key] += w

    for (a, b), count in bigrams.items():
        add(a, b, count)

    for (a, _mid, c), count in trigrams.items():
        add(a, c, trigram_weight * count)

    for skip, counter in skipgrams.items():
        w = skip_weights.get(skip, 0)
        if w <= 0:
            continue
        for (a, b), count in counter.items():
            add(a, b, w * count)

    return pair_weight


###############################################################################
# Slot geometry
###############################################################################

def build_slots(directions, buttons):
    return [(d, b) for d in range(len(directions)) for b in range(len(buttons))]


def ring_distance(d1, d2, n_directions):
    diff = abs(d1 - d2)
    return min(diff, n_directions - diff)


def build_slot_cost(slots, n_directions, same_group_cost, flick_base, flick_per_step):
    n = len(slots)
    cost = [[0.0] * n for _ in range(n)]
    for i in range(n):
        di, _bi = slots[i]
        for j in range(n):
            if i == j:
                continue
            dj, _bj = slots[j]
            if di == dj:
                cost[i][j] = same_group_cost
            else:
                cost[i][j] = flick_base + flick_per_step * ring_distance(di, dj, n_directions)
    return cost


def build_direction_ease(directions, n_directions, easiest_direction, ease_weight):
    # Ease is modeled as ring-distance from the easiest direction (0 = easiest).
    # On an 8-direction ring this automatically makes the opposite direction
    # the hardest, with the two directions adjacent to "easiest" tied for
    # second-easiest, etc. — matching "NE easiest, SW hardest, N<S, E<W" with
    # a single parameter instead of hand-tuning all 8.
    try:
        easiest_idx = directions.index(easiest_direction)
    except ValueError:
        raise SystemExit(f"--easiest-direction {easiest_direction!r} not in --directions {directions}")

    return [ease_weight * ring_distance(d, easiest_idx, n_directions) for d in range(n_directions)]


###############################################################################
# Simulated annealing
###############################################################################

def build_adjacency(chars, pair_weight):
    index = {c: i for i, c in enumerate(chars)}
    adj = [[] for _ in chars]
    for (a, b), w in pair_weight.items():
        ia, ib = index[a], index[b]
        adj[ia].append((ib, w))
        adj[ib].append((ia, w))
    return adj


def pairwise_cost(pos, adj, slot_cost):
    total = 0.0
    for a, neighbors in enumerate(adj):
        for b, w in neighbors:
            if b > a:
                total += w * slot_cost[pos[a]][pos[b]]
    return total


def unary_cost(pos, freq, dir_of_slot, ease_per_dir):
    return sum(f * ease_per_dir[dir_of_slot[s]] for f, s in zip(freq, pos))


def total_cost(pos, adj, slot_cost, freq, dir_of_slot, ease_per_dir):
    return pairwise_cost(pos, adj, slot_cost) + unary_cost(pos, freq, dir_of_slot, ease_per_dir)


def swap_delta(pos, adj, slot_cost, freq, dir_of_slot, ease_per_dir, i, j):
    pi, pj = pos[i], pos[j]
    delta = 0.0
    for b, w in adj[i]:
        if b == j:
            continue
        delta += w * (slot_cost[pj][pos[b]] - slot_cost[pi][pos[b]])
    for b, w in adj[j]:
        if b == i:
            continue
        delta += w * (slot_cost[pi][pos[b]] - slot_cost[pj][pos[b]])

    delta += freq[i] * (ease_per_dir[dir_of_slot[pj]] - ease_per_dir[dir_of_slot[pi]])
    delta += freq[j] * (ease_per_dir[dir_of_slot[pi]] - ease_per_dir[dir_of_slot[pj]])

    return delta


def estimate_temperatures(pos, adj, slot_cost, freq, dir_of_slot, ease_per_dir, rng, samples=300):
    deltas = []
    n = len(pos)
    for _ in range(samples):
        i, j = rng.sample(range(n), 2)
        deltas.append(abs(swap_delta(pos, adj, slot_cost, freq, dir_of_slot, ease_per_dir, i, j)))
    avg = sum(deltas) / len(deltas) if deltas else 1.0
    avg = avg or 1.0
    return avg * 6.0, max(avg * 0.02, 1e-6)


def anneal(chars, adj, slot_cost, freq, dir_of_slot, ease_per_dir, iterations, seed):

    n = len(chars)
    rng = random.Random(seed)

    pos = list(range(n))
    rng.shuffle(pos)

    initial_temp, final_temp = estimate_temperatures(pos, adj, slot_cost, freq, dir_of_slot, ease_per_dir, rng)

    best_pos = pos[:]
    best_cost = total_cost(pos, adj, slot_cost, freq, dir_of_slot, ease_per_dir)
    current_cost = best_cost

    for it in range(iterations):

        t = it / max(iterations - 1, 1)
        temp = initial_temp * ((final_temp / initial_temp) ** t)

        i, j = rng.sample(range(n), 2)
        delta = swap_delta(pos, adj, slot_cost, freq, dir_of_slot, ease_per_dir, i, j)

        if delta <= 0 or rng.random() < pow(2.718281828, -delta / temp):
            pos[i], pos[j] = pos[j], pos[i]
            current_cost += delta

            if current_cost < best_cost:
                best_cost = current_cost
                best_pos = pos[:]

    return best_pos, best_cost


###############################################################################
# Reporting
###############################################################################

# Grid-rendering abbreviations for the non-typing Center actions, so a long
# label like "Ctrl+Backspace" doesn't blow out the whole grid's column width.
# Full labels are always used in the per-direction listing and JSON/CSV.
CENTER_ABBREV = {
    "Space": "Spc",
    "Backspace": "Bks",
    "Enter": "Ent",
    "Tab": "Tab",
    "Ctrl+Backspace": "CBk",
    "Shift+Enter": "SEn",
}


def render_grid(directions, groups):

    # directions assumed in ring order starting at N: N,NE,E,SE,S,SW,W,NW
    def cell(name):
        chars = " ".join(CENTER_ABBREV.get(c, c) for _b, c, _f in groups.get(name, []))
        return chars if chars else ""

    by_name = {d: cell(d) for d in list(directions) + ["C"]}
    w = max(len(v) for v in by_name.values()) if by_name else 1
    w = max(w, 4)

    def fmt(name):
        return f"[{by_name.get(name, ''):^{w}}]"

    nw, n, ne = directions[7], directions[0], directions[1]
    w_, e_ = directions[6], directions[2]
    sw, s, se = directions[5], directions[4], directions[3]

    lines = []
    lines.append(f"  {fmt(nw)}  {fmt(n)}  {fmt(ne)}")
    lines.append(f"  {fmt(w_)}  {fmt('C')}  {fmt(e_)}")
    lines.append(f"  {fmt(sw)}  {fmt(s)}  {fmt(se)}")
    return "\n".join(lines)


def build_report(chars, pos, slots, directions, buttons, freq, symbol_category):

    groups = {d: [] for d in directions}

    for idx, c in enumerate(chars):
        d_idx, b_idx = slots[pos[idx]]
        groups[directions[d_idx]].append((buttons[b_idx], c, freq[c]))

    for d in groups:
        groups[d].sort(key=lambda t: -t[2])

    return groups


def build_center_group(center_order, center_buttons):
    # Center is fixed by design, not searched by the annealer: it always
    # holds the 4 non-typing actions, in a caller-supplied priority order
    # mapped onto a caller-supplied button-ease order.
    return list(zip(center_buttons, center_order, [None] * len(center_order)))


def write_layout_files(out_dir, groups, symbol_category):

    out_dir.mkdir(parents=True, exist_ok=True)

    layout = {}
    for direction, entries in groups.items():
        layout[direction] = [
            {
                "button": button,
                "char": char,
                "frequency": freq,
                "kind": "control" if direction == "C" else ("symbol" if char in symbol_category else "letter"),
                "category": None if direction == "C" else symbol_category.get(char),
            }
            for button, char, freq in entries
        ]

    with open(out_dir / "layout.json", "w", encoding="utf-8") as f:
        json.dump(layout, f, indent=2)

    with open(out_dir / "layout.csv", "w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f)
        writer.writerow(["direction", "button", "character", "frequency", "kind", "category"])
        for direction, entries in layout.items():
            for e in entries:
                freq = e["frequency"] if e["frequency"] is not None else ""
                writer.writerow([direction, e["button"], e["char"], freq, e["kind"], e["category"] or ""])


###############################################################################
# Main
###############################################################################

def main():

    parser = argparse.ArgumentParser(
        description="Search for a controller letter/symbol grouping using simulated annealing"
    )

    parser.add_argument("--analysis-dir", default="analysis", help="Directory produced by analyzer.py")
    parser.add_argument("--out", default="layout", help="Output directory")

    parser.add_argument("--symbol-fill-count", type=int, default=6,
                         help="How many top symbols fill the leftover base-layer slots (default: 6)")

    parser.add_argument("--directions", default="N,NE,E,SE,S,SW,W,NW",
                         help="Comma-separated compass ring, in order")
    parser.add_argument("--buttons", default="A,B,X,Y",
                         help="Comma-separated face button labels per group")

    parser.add_argument("--trigram-weight", type=float, default=0.3)
    parser.add_argument("--skip1-weight", type=float, default=0.15)
    parser.add_argument("--skip2-weight", type=float, default=0.05)

    parser.add_argument("--same-group-cost", type=float, default=0.0)
    parser.add_argument("--flick-base", type=float, default=1.0)
    parser.add_argument("--flick-per-step", type=float, default=1.0)

    parser.add_argument("--easiest-direction", default="NE",
                         help="Compass direction the highest-frequency cluster should be pulled toward "
                              "(default: NE). Ease scales with ring-distance from this direction, so on an "
                              "8-way ring the opposite direction becomes the hardest automatically.")
    parser.add_argument("--ease-weight", type=float, default=0.4,
                         help="How strongly per-character frequency is pulled toward the easiest direction, "
                              "relative to the bigram/trigram/skipgram clustering cost (default: 0.4). "
                              "0 disables direction-ease entirely.")

    parser.add_argument("--iterations", type=int, default=300_000)
    parser.add_argument("--restarts", type=int, default=6)
    parser.add_argument("--seed", type=int, default=42)

    parser.add_argument("--center-order", default="Space,Backspace,Enter,Tab",
                         help="Priority order of the 4 fixed Center actions (default: "
                              "Space,Backspace,Enter,Tab)")
    parser.add_argument("--center-button-order", default="Y,B,A,X",
                         help="Button-ease order Center actions are mapped onto, in "
                              "--center-order sequence (default: Y,B,A,X)")

    args = parser.parse_args()

    analysis_dir = Path(args.analysis_dir)
    directions = args.directions.split(",")
    buttons = args.buttons.split(",")

    letters_freq = load_letters(analysis_dir)
    symbols_freq, symbol_category = load_symbols(analysis_dir)
    bigrams = load_bigrams(analysis_dir)
    trigrams = load_trigrams(analysis_dir)
    skipgrams = load_skipgrams(analysis_dir)

    chars, freq, chosen_symbols = select_chars(letters_freq, symbols_freq, args.symbol_fill_count)

    slots = build_slots(directions, buttons)

    if len(chars) != len(slots):
        raise SystemExit(
            f"Character count ({len(chars)}) != slot count ({len(slots)}). "
            f"Adjust --symbol-fill-count, --directions, or --buttons so they match "
            f"(currently {len(letters_freq)} letters + {args.symbol_fill_count} symbols "
            f"vs {len(directions)}x{len(buttons)} slots)."
        )

    skip_weights = {1: args.skip1_weight, 2: args.skip2_weight}

    pair_weight = build_pair_weights(chars, bigrams, trigrams, skipgrams, args.trigram_weight, skip_weights)
    adj = build_adjacency(chars, pair_weight)
    slot_cost = build_slot_cost(slots, len(directions), args.same_group_cost, args.flick_base, args.flick_per_step)

    freq_list = [freq[c] for c in chars]
    dir_of_slot = [d for d, _b in slots]
    ease_per_dir = build_direction_ease(directions, len(directions), args.easiest_direction, args.ease_weight)

    print(f"Characters : {len(chars)}  ({len(letters_freq)} letters + {len(chosen_symbols)} symbols: {' '.join(chosen_symbols)})")
    print(f"Slots      : {len(slots)}  ({len(directions)} directions x {len(buttons)} buttons)")
    print(f"Ease ring  : easiest={args.easiest_direction}  " +
          "  ".join(f"{d}={ease_per_dir[i]:.2f}" for i, d in enumerate(directions)))
    print(f"Running simulated annealing: {args.restarts} restarts x {args.iterations} iterations...")
    print()

    best_pos, best_cost = None, None

    for r in range(args.restarts):
        pos, cost = anneal(chars, adj, slot_cost, freq_list, dir_of_slot, ease_per_dir, args.iterations, seed=args.seed + r)
        print(f"  restart {r + 1}/{args.restarts}: cost = {cost:.1f}")
        if best_cost is None or cost < best_cost:
            best_pos, best_cost = pos, cost

    # Baseline for comparison: average cost of random assignments
    rng = random.Random(args.seed)
    n = len(chars)
    random_costs = []
    for _ in range(50):
        p = list(range(n))
        rng.shuffle(p)
        random_costs.append(total_cost(p, adj, slot_cost, freq_list, dir_of_slot, ease_per_dir))
    baseline = sum(random_costs) / len(random_costs)

    best_pairwise = pairwise_cost(best_pos, adj, slot_cost)
    best_unary = unary_cost(best_pos, freq_list, dir_of_slot, ease_per_dir)

    print()
    print(f"Best cost      : {best_cost:.1f}  (clustering: {best_pairwise:.1f}, direction-ease: {best_unary:.1f})")
    print(f"Random baseline: {baseline:.1f}  (avg of 50 random layouts)")
    if baseline:
        print(f"Improvement    : {(1 - best_cost / baseline) * 100:.1f}%")

    groups = build_report(chars, best_pos, slots, directions, buttons, freq, symbol_category)
    groups["C"] = build_center_group(args.center_order.split(","), args.center_button_order.split(","))

    print()
    print(render_grid(directions, groups))
    print()
    for d in directions + ["C"]:
        entries = ", ".join(f"{b}={c}({f if f is not None else '-'})" for b, c, f in groups[d])
        print(f"  {d:>3}: {entries}")

    out_dir = Path(args.out)
    write_layout_files(out_dir, groups, symbol_category)
    print()
    print(f"Output: {out_dir.resolve()}")


if __name__ == "__main__":
    main()
