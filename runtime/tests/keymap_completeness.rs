//! Loads the *actual* `layout/*.json` files from the repo (not fixtures)
//! and asserts every literal character they contain resolves in
//! `keymap_us.rs`. A living regression test: if the Python tooling is
//! rerun and changes the character set, this fails loudly here instead of
//! the daemon silently skipping a character (with a warning) at runtime.

use std::collections::HashSet;
use std::path::PathBuf;

use controller_typing_runtime::action::Action;
use controller_typing_runtime::layout::{LayoutLayer, LayoutSet};
use controller_typing_runtime::output::keymap_us::lookup_char;

fn repo_layout_dir() -> PathBuf {
    // runtime/ lives at the repo root alongside layout/.
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../layout")
}

fn collect_chars(layer: &LayoutLayer, out: &mut HashSet<char>) {
    for entries in layer.directions.values() {
        for action in entries.values() {
            if let Action::Char(c) = action {
                out.insert(*c);
            }
        }
    }
    for action in layer.center.values() {
        if let Action::Char(c) = action {
            out.insert(*c);
        }
    }
}

#[test]
fn every_character_in_the_real_layout_files_has_a_us_qwerty_mapping() {
    let layout_dir = repo_layout_dir();
    assert!(
        layout_dir.join("layout.json").exists(),
        "expected {:?} to exist — run the Python layout tooling first",
        layout_dir
    );

    let set = LayoutSet::load(&layout_dir).expect("failed to load real layout/*.json");

    let mut chars = HashSet::new();
    collect_chars(&set.base, &mut chars);
    collect_chars(&set.symbol, &mut chars);
    collect_chars(&set.uppercase, &mut chars);
    collect_chars(&set.numbers, &mut chars);

    assert!(!chars.is_empty(), "collected zero characters — loader or fixture problem");

    let missing: Vec<char> = chars.iter().copied().filter(|c| lookup_char(*c).is_none()).collect();

    assert!(
        missing.is_empty(),
        "keymap_us.rs is missing a mapping for: {missing:?} (found in the real layout/*.json)"
    );
}
