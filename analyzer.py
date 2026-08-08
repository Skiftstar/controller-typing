#!/usr/bin/env python3

import re
import json
import argparse
from pathlib import Path
from collections import Counter


###############################################################################
# Configuration
###############################################################################

# Printable ASCII characters (space through tilde).
# Control characters (tab, newline, CR, backspace) are intentionally excluded:
# on the controller they are fixed to the Center group, so they don't compete
# for a spot in the directional groups.
VALID_CHARS = [chr(i) for i in range(32, 127)]
VALID_SET = set(VALID_CHARS)


# Ignore directories
IGNORE_DIRS = {
    ".git",
    ".idea",
    ".vscode",
    "__pycache__",
    "node_modules",
    "vendor",
    "build",
    "dist",
    "bin",
    "obj",
    "target",
    "coverage",
    ".next",
    ".turbo",
    ".cache",
    ".venv",
    "venv",
}


# Ignore specific filenames
IGNORE_FILES = {
    "package.json",
    "package-lock.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "bun.lockb",

    ".gitignore",
    ".gitattributes",

    "Cargo.lock",
    "composer.lock",
    "poetry.lock",

    "CMakeCache.txt",

    "Thumbs.db",
    ".DS_Store",

    ".env",
    ".env.example",
}


# Ignore file extensions
IGNORE_EXTENSIONS = {
    ".lock",

    ".map",
    ".min.js",
    ".min.css",

    ".png",
    ".jpg",
    ".jpeg",
    ".gif",
    ".ico",
    ".webp",
    ".svg",

    ".pdf",
    ".zip",
    ".tar",
    ".gz",
    ".7z",

    ".exe",
    ".dll",
    ".so",
    ".dylib",

    ".class",
    ".pyc",
    ".o",
    ".obj",

    ".woff",
    ".woff2",
    ".ttf",
    ".eot",

    ".mp3",
    ".mp4",
    ".wav",
}


# Skip very large files (usually generated/bundled files)
MAX_FILE_SIZE = 2 * 1024 * 1024  # 2 MB


# Symbol -> functional category, for grouping symbols on the L2 layer.
# Every non-alnum, non-space character in VALID_SET is assigned to exactly
# one category.
SYMBOL_CATEGORIES = {
    "(": "brackets", ")": "brackets",
    "[": "brackets", "]": "brackets",
    "{": "brackets", "}": "brackets",

    "<": "angle_brackets", ">": "angle_brackets",

    "+": "arithmetic", "-": "arithmetic",
    "*": "arithmetic", "/": "arithmetic", "%": "arithmetic",

    "=": "assignment_compare", "!": "assignment_compare",

    "&": "logical_bitwise", "|": "logical_bitwise",
    "^": "logical_bitwise", "~": "logical_bitwise",

    ".": "punctuation", ",": "punctuation",
    ";": "punctuation", ":": "punctuation", "?": "punctuation",

    "'": "quotes", '"': "quotes", "`": "quotes",

    "_": "underscore",

    "\\": "escape_path",

    "@": "special", "#": "special", "$": "special",
}


# Word tokens: identifier-like runs of letters/digits/underscore that start
# with a letter or underscore. Used for word-start / word-end statistics.
WORD_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


###############################################################################
# Stats container
###############################################################################

class Stats:

    def __init__(self, skip_distances):

        self.skip_distances = skip_distances

        # Whole-stream character stats
        self.char_freq_raw = Counter()      # case-sensitive, all printable chars
        self.char_freq_folded = Counter()   # letters case-folded to lowercase

        # Category breakdowns (case-folded where relevant)
        self.letter_freq = Counter()        # a-z
        self.letter_upper = Counter()       # a-z -> how often it appeared uppercase
        self.digit_freq = Counter()         # 0-9
        self.symbol_freq = Counter()        # non-alnum, non-space

        # N-grams over the full folded stream (letters + digits + symbols + space)
        self.bigram_freq = Counter()
        self.trigram_freq = Counter()

        # N-grams over the letters-only stream (everything else stripped out,
        # so these capture letter-to-letter transitions regardless of what's
        # in between in the source text)
        self.letter_bigram_freq = Counter()
        self.letter_trigram_freq = Counter()
        self.skipgram_freq = {n: Counter() for n in skip_distances}

        # Word boundaries
        self.word_start_freq = Counter()
        self.word_end_freq = Counter()

        self.files_processed = 0
        self.bytes_processed = 0


###############################################################################
# File handling
###############################################################################

def iter_files(root: Path):

    for path in root.rglob("*"):

        if not path.is_file():
            continue

        # Ignore directories
        if any(part in IGNORE_DIRS for part in path.parts):
            continue

        # Ignore exact filenames
        if path.name in IGNORE_FILES:
            continue

        # Ignore extensions (also catches compound suffixes like .min.js)
        suffixes = "".join(path.suffixes).lower()
        if path.suffix.lower() in IGNORE_EXTENSIONS or suffixes in IGNORE_EXTENSIONS:
            continue

        # Ignore huge files
        try:
            if path.stat().st_size > MAX_FILE_SIZE:
                continue
        except OSError:
            continue

        yield path


def read_text(path: Path):

    try:
        return path.read_text(
            encoding="utf-8",
            errors="ignore"
        )

    except Exception:
        return ""


###############################################################################
# Corpus analysis
###############################################################################

def process(text, stats: Stats):

    # Keep only characters useful for typing analysis
    raw_chars = [c for c in text if c in VALID_SET]

    if not raw_chars:
        return

    stats.bytes_processed += len(raw_chars)

    # Case-folded stream: same length/order as raw_chars, letters lowercased.
    # This is what actually matters for group placement, since case is
    # applied via the R2 modifier rather than a distinct physical position.
    folded_chars = [
        c.lower() if c.isalpha() else c
        for c in raw_chars
    ]

    stats.char_freq_raw.update(raw_chars)
    stats.char_freq_folded.update(folded_chars)

    # Per-category single character stats
    for c in raw_chars:

        if c.isalpha():
            lc = c.lower()
            stats.letter_freq[lc] += 1
            if c.isupper():
                stats.letter_upper[lc] += 1

        elif c.isdigit():
            stats.digit_freq[c] += 1

        elif c == " ":
            pass  # already fixed to the Center group, not tracked further

        else:
            stats.symbol_freq[c] += 1

    # Whole-stream n-grams (what physically follows what, keypress by keypress)
    for a, b in zip(folded_chars, folded_chars[1:]):
        stats.bigram_freq[(a, b)] += 1

    for a, b, c in zip(folded_chars, folded_chars[1:], folded_chars[2:]):
        stats.trigram_freq[(a, b, c)] += 1

    # Letters-only stream (digits/symbols/space stripped out) for pure
    # letter-to-letter adjacency, used to drive the letter grouping itself.
    letters_only = [c for c in folded_chars if c.isalpha()]

    for a, b in zip(letters_only, letters_only[1:]):
        stats.letter_bigram_freq[(a, b)] += 1

    for a, b, c in zip(letters_only, letters_only[1:], letters_only[2:]):
        stats.letter_trigram_freq[(a, b, c)] += 1

    for n in stats.skip_distances:
        step = n + 1
        counter = stats.skipgram_freq[n]
        for a, b in zip(letters_only, letters_only[step:]):
            counter[(a, b)] += 1

    # Word starts / ends
    for match in WORD_RE.finditer(text):
        word = match.group()
        stats.word_start_freq[word[0].lower()] += 1
        stats.word_end_freq[word[-1].lower()] += 1


###############################################################################
# CSV writers
###############################################################################

def char_repr(c):
    # Minimal, unambiguous, reversible encoding for CSV output. The only
    # character in VALID_SET that needs escaping is the backslash itself
    # (to avoid colliding with the escape marker); every other character
    # is already printable ASCII and CSV quoting handles delimiters/quotes.
    # NOTE: Python's repr() is NOT safe here — repr("'") picks double quotes
    # and strips to an unescaped "'", which desyncs a naive "'" + s + "'"
    # round-trip. Keep char_repr / char_unrepr in sync with any consumer.
    return "\\\\" if c == "\\" else c


def write_single_csv(path, counter, key_label, extra_header=None, extra_fn=None, total=None):

    total = total if total is not None else sum(counter.values())

    with open(path, "w", newline="", encoding="utf-8") as f:

        import csv
        writer = csv.writer(f)

        header = [key_label, "count", "percentage"]
        if extra_header:
            header += extra_header
        writer.writerow(header)

        for key, count in counter.most_common():

            row = [
                char_repr(key),
                count,
                round(count / total, 6) if total else 0,
            ]

            if extra_fn:
                row += extra_fn(key, count)

            writer.writerow(row)


def write_ngram_csv(path, counter, columns):

    import csv

    with open(path, "w", newline="", encoding="utf-8") as f:

        writer = csv.writer(f)
        writer.writerow(list(columns) + ["count"])

        for key, count in counter.most_common():
            writer.writerow([char_repr(c) for c in key] + [count])


def write_skipgrams_csv(path, skipgram_counters):

    import csv

    with open(path, "w", newline="", encoding="utf-8") as f:

        writer = csv.writer(f)
        writer.writerow(["skip", "first", "second", "count"])

        for skip in sorted(skipgram_counters):
            for (a, b), count in skipgram_counters[skip].most_common():
                writer.writerow([skip, char_repr(a), char_repr(b), count])


def write_symbol_categories_csv(path, symbol_freq):

    import csv

    category_totals = Counter()
    for c, count in symbol_freq.items():
        category_totals[SYMBOL_CATEGORIES.get(c, "other")] += count

    total = sum(category_totals.values())

    with open(path, "w", newline="", encoding="utf-8") as f:

        writer = csv.writer(f)
        writer.writerow(["category", "count", "percentage", "members"])

        members_by_category = {}
        for c, count in symbol_freq.most_common():
            cat = SYMBOL_CATEGORIES.get(c, "other")
            members_by_category.setdefault(cat, []).append(char_repr(c))

        for cat, count in category_totals.most_common():
            writer.writerow([
                cat,
                count,
                round(count / total, 6) if total else 0,
                " ".join(members_by_category.get(cat, [])),
            ])


def write_base_layer_candidates_csv(path, letter_freq, symbol_freq):

    import csv

    combined = Counter()
    combined.update(letter_freq)
    combined.update(symbol_freq)

    total = sum(combined.values())

    with open(path, "w", newline="", encoding="utf-8") as f:

        writer = csv.writer(f)
        writer.writerow(["character", "kind", "count", "percentage"])

        for c, count in combined.most_common():
            kind = "letter" if c.isalpha() else "symbol"
            writer.writerow([
                char_repr(c),
                kind,
                count,
                round(count / total, 6) if total else 0,
            ])


###############################################################################
# Main
###############################################################################

def main():

    parser = argparse.ArgumentParser(
        description="Analyze a source/text corpus for controller keyboard optimization"
    )

    parser.add_argument(
        "folders",
        nargs="+",
        help="Folder(s) containing source code and text files"
    )

    parser.add_argument(
        "--out",
        default="analysis",
        help="Output directory"
    )

    parser.add_argument(
        "--skip-distances",
        default="1,2",
        help="Comma-separated skipgram distances, e.g. '1,2' (default: 1,2)"
    )

    args = parser.parse_args()

    skip_distances = [int(s) for s in args.skip_distances.split(",") if s.strip()]
    stats = Stats(skip_distances)

    all_files = []

    for folder in args.folders:

        root = Path(folder)

        if not root.exists():
            print(f"Folder does not exist: {folder}")
            continue

        all_files.extend(iter_files(root))

    print(f"Processing {len(all_files)} files...")

    for file in all_files:

        text = read_text(file)

        if text:
            process(text, stats)
            stats.files_processed += 1

    output = Path(args.out)
    output.mkdir(parents=True, exist_ok=True)

    # Whole-stream character stats
    write_single_csv(output / "characters_raw.csv", stats.char_freq_raw, "character")
    write_single_csv(output / "characters_folded.csv", stats.char_freq_folded, "character")

    # Category breakdowns
    write_single_csv(
        output / "letters.csv",
        stats.letter_freq,
        "letter",
        extra_header=["uppercase_count", "uppercase_ratio"],
        extra_fn=lambda key, count: [
            stats.letter_upper[key],
            round(stats.letter_upper[key] / count, 6) if count else 0,
        ],
    )
    write_single_csv(output / "digits.csv", stats.digit_freq, "digit")
    write_single_csv(
        output / "symbols.csv",
        stats.symbol_freq,
        "symbol",
        extra_header=["category"],
        extra_fn=lambda key, count: [SYMBOL_CATEGORIES.get(key, "other")],
    )
    write_symbol_categories_csv(output / "symbol_categories.csv", stats.symbol_freq)
    write_base_layer_candidates_csv(output / "base_layer_candidates.csv", stats.letter_freq, stats.symbol_freq)

    # Whole-stream n-grams
    write_ngram_csv(output / "bigrams.csv", stats.bigram_freq, ["first", "second"])
    write_ngram_csv(output / "trigrams.csv", stats.trigram_freq, ["first", "second", "third"])

    # Letters-only n-grams
    write_ngram_csv(output / "letter_bigrams.csv", stats.letter_bigram_freq, ["first", "second"])
    write_ngram_csv(output / "letter_trigrams.csv", stats.letter_trigram_freq, ["first", "second", "third"])
    write_skipgrams_csv(output / "skipgrams.csv", stats.skipgram_freq)

    # Word boundaries
    write_single_csv(output / "word_starts.csv", stats.word_start_freq, "character")
    write_single_csv(output / "word_ends.csv", stats.word_end_freq, "character")

    # Summary
    summary = {
        "files_processed": stats.files_processed,
        "characters_processed": stats.bytes_processed,
        "unique_characters": len(stats.char_freq_raw),
        "letters_total": sum(stats.letter_freq.values()),
        "digits_total": sum(stats.digit_freq.values()),
        "symbols_total": sum(stats.symbol_freq.values()),
        "uppercase_letters_total": sum(stats.letter_upper.values()),
        "uppercase_ratio": (
            round(sum(stats.letter_upper.values()) / sum(stats.letter_freq.values()), 6)
            if sum(stats.letter_freq.values()) else 0
        ),
        "skip_distances": skip_distances,
    }

    with open(output / "summary.json", "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=2)

    print()
    print("Analysis complete.")
    print(f"Files      : {stats.files_processed}")
    print(f"Characters : {stats.bytes_processed}")
    print(f"Letters    : {summary['letters_total']} ({summary['uppercase_ratio']:.2%} uppercase)")
    print(f"Digits     : {summary['digits_total']}")
    print(f"Symbols    : {summary['symbols_total']}")
    print(f"Bigrams    : {len(stats.bigram_freq)}")
    print(f"Trigrams   : {len(stats.trigram_freq)}")
    print(f"Output     : {output.resolve()}")


if __name__ == "__main__":
    main()
