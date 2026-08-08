#!/usr/bin/env python3

from pathlib import Path
from collections import Counter
import csv
import argparse


###############################################################################
# Configuration
###############################################################################

# Printable ASCII characters
VALID_CHARS = [chr(i) for i in range(32, 127)]
VALID_SET = set(VALID_CHARS)


# Ignore directories
IGNORE_DIRS = {
    ".git",
    ".idea",
    "public",
    "assets",
    ".github",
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
}


# Skip very large files (usually generated/bundled files)
MAX_FILE_SIZE = 2 * 1024 * 1024  # 2 MB


###############################################################################
# Counters
###############################################################################

char_freq = Counter()
bigram_freq = Counter()
trigram_freq = Counter()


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

        # Ignore extensions
        if path.suffix.lower() in IGNORE_EXTENSIONS:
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

def process(text):

    # Keep only characters useful for typing analysis
    chars = [
        c
        for c in text
        if c in VALID_SET
    ]

    char_freq.update(chars)

    for a, b in zip(chars, chars[1:]):
        bigram_freq[(a, b)] += 1

    for a, b, c in zip(chars, chars[1:], chars[2:]):
        trigram_freq[(a, b, c)] += 1


###############################################################################
# CSV writers
###############################################################################

def write_char_csv(path):

    total = sum(char_freq.values())

    with open(
        path,
        "w",
        newline="",
        encoding="utf-8"
    ) as f:

        writer = csv.writer(f)

        writer.writerow([
            "character",
            "count",
            "percentage"
        ])

        for char, count in char_freq.most_common():

            writer.writerow([
                repr(char)[1:-1],
                count,
                round(count / total, 6)
            ])


def write_bigram_csv(path):

    with open(
        path,
        "w",
        newline="",
        encoding="utf-8"
    ) as f:

        writer = csv.writer(f)

        writer.writerow([
            "first",
            "second",
            "count"
        ])

        for (a, b), count in bigram_freq.most_common():

            writer.writerow([
                repr(a)[1:-1],
                repr(b)[1:-1],
                count
            ])


def write_trigram_csv(path):

    with open(
        path,
        "w",
        newline="",
        encoding="utf-8"
    ) as f:

        writer = csv.writer(f)

        writer.writerow([
            "first",
            "second",
            "third",
            "count"
        ])

        for (a, b, c), count in trigram_freq.most_common():

            writer.writerow([
                repr(a)[1:-1],
                repr(b)[1:-1],
                repr(c)[1:-1],
                count
            ])


###############################################################################
# Main
###############################################################################

def main():

    parser = argparse.ArgumentParser(
        description="Analyze a source/text corpus for controller keyboard optimization"
    )

    parser.add_argument(
        "folder",
        help="Folder containing source code and text files"
    )

    parser.add_argument(
        "--out",
        default="analysis",
        help="Output directory"
    )

    args = parser.parse_args()

    root = Path(args.folder)

    if not root.exists():
        print("Folder does not exist.")
        return


    files = list(iter_files(root))

    print(f"Processing {len(files)} files...")


    for file in files:

        text = read_text(file)

        if text:
            process(text)


    output = Path(args.out)
    output.mkdir(
        parents=True,
        exist_ok=True
    )


    write_char_csv(
        output / "characters.csv"
    )

    write_bigram_csv(
        output / "bigrams.csv"
    )

    write_trigram_csv(
        output / "trigrams.csv"
    )


    print()
    print("Analysis complete.")
    print(f"Characters : {len(char_freq)}")
    print(f"Bigrams    : {len(bigram_freq)}")
    print(f"Trigrams   : {len(trigram_freq)}")
    print(f"Output     : {output.resolve()}")


if __name__ == "__main__":
    main()
