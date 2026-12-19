//! Gate: a new `CLANCY_*` name in code must be registered.
//!
//! Registered means documented in `docs/*.md`, `README.md` or `NOTICE`,
//! or listed deliberately in `docs/environment-variables-internal.txt`
//! (internal and diagnostic switches). An undocumented toggle is a
//! toggle nobody measures; this test stops the list growing without
//! registration. It does not demand documenting the frozen internal
//! list -- that is its own round.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    // crates/clancy-core -> the repository root.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("crate sits two levels below the root")
        .to_path_buf()
}

/// Every `CLANCY_[A-Z0-9_]+` or `MIXED_[A-Z0-9_]+` token in `text`.
fn names_in(text: &str, out: &mut BTreeSet<String>) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i + 7 < bytes.len() {
        let prefix = if &bytes[i..i + 7] == b"CLANCY_" {
            7
        } else if i + 6 < bytes.len() && &bytes[i..i + 6] == b"MIXED_" {
            6
        } else {
            0
        };
        if prefix > 0 {
            let start = i;
            i += prefix;
            while i < bytes.len() && (bytes[i].is_ascii_uppercase() || bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                i += 1;
            }
            // A trailing underscore is punctuation, not part of the name.
            let mut end = i;
            while end > start + prefix && bytes[end - 1] == b'_' {
                end -= 1;
            }
            if end > start + prefix {
                out.insert(text[start..end].to_owned());
            }
        } else {
            i += 1;
        }
    }
}

fn collect(dir: &Path, ext: &str, out: &mut BTreeSet<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "target") {
                collect(&path, ext, out);
            }
        } else if path.extension().is_some_and(|e| e == ext) {
            if let Ok(text) = std::fs::read_to_string(&path) {
                names_in(&text, out);
            }
        }
    }
}

#[test]
fn every_clancy_name_in_code_is_documented_or_listed_internal() {
    let root = root();
    let mut in_code = BTreeSet::new();
    collect(&root.join("crates"), "rs", &mut in_code);
    collect(&root.join("apps"), "rs", &mut in_code);
    assert!(in_code.len() > 100, "scan found only {} names; the tree moved?", in_code.len());

    let mut registered = BTreeSet::new();
    collect(&root.join("docs"), "md", &mut registered);
    for file in ["README.md", "NOTICE"] {
        if let Ok(text) = std::fs::read_to_string(root.join(file)) {
            names_in(&text, &mut registered);
        }
    }
    let internal = std::fs::read_to_string(root.join("docs/environment-variables-internal.txt"))
        .expect("docs/environment-variables-internal.txt exists");
    for line in internal.lines() {
        let line = line.trim();
        if !line.is_empty() && !line.starts_with('#') {
            registered.insert(line.to_owned());
        }
    }

    // Code spells switches MIXED_* now too (the launcher writes that
    // spelling, mirrored to CLANCY_X at the start): judge both
    // spellings by the CLANCY_X name.
    let in_code: BTreeSet<String> = in_code
        .into_iter()
        .map(|n| match n.strip_prefix("MIXED_") {
            Some(rest) => format!("CLANCY_{rest}"),
            None => n,
        })
        .collect();
    // Docs spell switches MIXED_* now; a documented MIXED_X registers
    // the CLANCY_X read site (the old spelling is the fallback).
    let registered: BTreeSet<String> = registered
        .into_iter()
        .map(|n| match n.strip_prefix("MIXED_") {
            Some(rest) => format!("CLANCY_{rest}"),
            None => n,
        })
        .collect();
    let unregistered: Vec<_> = in_code.difference(&registered).collect();
    assert!(
        unregistered.is_empty(),
        "new CLANCY_* names without registration: {unregistered:?}\n\
         Document each in docs/environment-variables.md, or add it to \
         docs/environment-variables-internal.txt if it is internal/diagnostic."
    );
}
