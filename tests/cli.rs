//! End-to-end CLI tests, driving the built binary.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_gearswap-fmt")
}

/// A unique temp path for one test (no external tempfile crate needed).
fn temp_path(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gsfmt-{}-{}", std::process::id(), tag));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("f.lua")
}

fn run_stdin(args: &[&str], input: &str) -> (i32, String) {
    let mut child = Command::new(bin())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap())
}

#[test]
fn stdin_formats_and_reorders() {
    let (code, out) = run_stdin(&["-"], "sets.x={feet=\"F\",ammo=\"A\"}\n");
    assert_eq!(code, 0);
    let ammo = out.find("ammo").unwrap();
    let feet = out.find("feet").unwrap();
    assert!(ammo < feet, "not reordered: {out}");
}

#[test]
fn check_unformatted_exits_1() {
    let (code, out) = run_stdin(&["--check", "-"], "sets.x={feet=\"F\",ammo=\"A\"}\n");
    assert_eq!(code, 1, "unformatted input should exit 1");
    assert!(out.is_empty(), "--check should not write output");
}

#[test]
fn check_formatted_exits_0() {
    let formatted = "sets.x = { ammo = \"A\", feet = \"F\" }\n";
    let (code, _) = run_stdin(&["--check", "-"], formatted);
    assert_eq!(code, 0, "already-formatted input should exit 0");
}

#[test]
fn parse_error_exits_2() {
    let (code, _) = run_stdin(&["-"], "sets.x = { this is not lua\n");
    assert_eq!(code, 2, "unparseable input should exit 2");
}

#[test]
fn in_place_formats_then_is_idempotent() {
    let path = temp_path("inplace");
    std::fs::write(&path, "sets.x={feet=\"F\",ammo=\"A\"}\n").unwrap();

    // First run: in place, exit 0, file changed.
    let status = Command::new(bin()).arg(&path).status().unwrap();
    assert_eq!(status.code(), Some(0));
    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.find("ammo").unwrap() < after.find("feet").unwrap());

    // Second run: --check sees nothing to do.
    let status = Command::new(bin()).args(["--check"]).arg(&path).status().unwrap();
    assert_eq!(status.code(), Some(0), "should be idempotent");

    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn unparseable_file_in_batch_is_preserved() {
    // A batch with one good and one unparseable file: the good one is formatted,
    // the bad one is left byte-for-byte untouched, and the run exits 2.
    let dir = std::env::temp_dir().join(format!("gsfmt-{}-batch", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let good = dir.join("good.lua");
    let bad = dir.join("bad.lua");
    std::fs::write(&good, "sets.x={feet=\"F\",ammo=\"A\"}\n").unwrap();
    let bad_src = "sets.x = { this is not valid lua\n";
    std::fs::write(&bad, bad_src).unwrap();

    let status = Command::new(bin()).arg(&dir).status().unwrap();
    assert_eq!(status.code(), Some(2), "a parse error in the batch should exit 2");

    // Bad file untouched; good file reordered.
    assert_eq!(std::fs::read_to_string(&bad).unwrap(), bad_src, "bad file must be preserved");
    let good_out = std::fs::read_to_string(&good).unwrap();
    assert!(good_out.find("ammo").unwrap() < good_out.find("feet").unwrap());

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn diff_shows_changes_and_does_not_write() {
    let path = temp_path("diff");
    let original = "sets.x={feet=\"F\",ammo=\"A\"}\n";
    std::fs::write(&path, original).unwrap();

    let out = Command::new(bin()).args(["--diff"]).arg(&path).output().unwrap();
    assert_eq!(out.status.code(), Some(1), "diff with changes exits 1");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("ammo"), "diff should mention reordered slot");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original, "--diff must not write");

    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}
