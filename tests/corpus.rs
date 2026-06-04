//! Integration test over a corpus of GearSwap files.
//!
//! For every `.lua` file it asserts:
//!   * it parses and formats without error,
//!   * the safety harness (gear data + comment multiset + comment<->slot binding)
//!     passes comparing original to formatted,
//!   * formatting is idempotent.
//!
//! By default it runs against the bundled fixtures in `tests/fixtures/`. Set
//! `GEARSWAP_FMT_CORPUS` to a directory of real GearSwap files to run the same
//! checks over a larger, real-world corpus instead.

use std::path::{Path, PathBuf};

use gearswap_fmt::{format_source, run_safety_checks, Settings};

fn corpus_dir() -> Option<PathBuf> {
    let p = std::env::var("GEARSWAP_FMT_CORPUS")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"));
    p.is_dir().then_some(p)
}

fn lua_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            lua_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "lua") {
            out.push(path);
        }
    }
}

#[test]
fn corpus_formats_safely_and_idempotently() {
    let Some(dir) = corpus_dir() else {
        eprintln!("skipping corpus test: corpus dir not found (set GEARSWAP_FMT_CORPUS)");
        return;
    };

    let mut files = Vec::new();
    lua_files(&dir, &mut files);
    files.sort();
    assert!(!files.is_empty(), "no .lua files under {}", dir.display());

    let settings = Settings::default();
    let mut failures: Vec<String> = Vec::new();
    let mut checked = 0usize;

    for file in &files {
        let rel = file.strip_prefix(&dir).unwrap_or(file).display();
        let src = match std::fs::read_to_string(file) {
            Ok(s) => s,
            Err(e) => {
                failures.push(format!("{rel}: read error: {e}"));
                continue;
            }
        };

        let formatted = match format_source(&src, &settings) {
            Ok(out) => out,
            Err(e) => {
                failures.push(format!("{rel}: format error: {e}"));
                continue;
            }
        };

        if let Err(e) = run_safety_checks(&src, &formatted) {
            failures.push(format!("{rel}: SAFETY: {e}"));
            continue;
        }

        match format_source(&formatted, &settings) {
            Ok(twice) if twice != formatted => {
                failures.push(format!("{rel}: not idempotent"));
                continue;
            }
            Err(e) => {
                failures.push(format!("{rel}: reformat error: {e}"));
                continue;
            }
            _ => {}
        }

        checked += 1;
    }

    if !failures.is_empty() {
        panic!(
            "{} of {} corpus files failed:\n{}",
            failures.len(),
            files.len(),
            failures.join("\n")
        );
    }
    eprintln!("corpus OK: {checked} files formatted safely and idempotently");
}
