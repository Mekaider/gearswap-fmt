//! Tests that exercise the *risky* path the corpus barely triggers: actually
//! moving comment-bearing fields to new positions, end-to-end through
//! `format_source` -> StyLua -> `run_safety_checks`. Also proves the comment<->slot
//! binding invariant is not vacuous — that it catches a real misattachment.

use gearswap_fmt::{format_source, run_safety_checks, Settings};
use gearswap_fmt::verify::SafetyError;

/// A deliberately scrambled set carrying all four comment kinds at once.
const SCRAMBLED: &str = r#"function init_gear_sets()
    sets.engaged = {
        back = "Null Shawl",
        -- divider above feet
        feet = "Boots",
        right_ear = "Boii Earring +1", -- swap for accuracy
        ammo = "Coiste Bodhar",
        -- legs = "Tatena. Sune. +1",
    }
end
"#;

#[test]
fn reordering_comment_bearing_fields_is_safe_and_positioned() {
    let out = format_source(SCRAMBLED, &Settings::default()).expect("format");

    // The harness must confirm gear, comments, and comment<->slot bindings survived.
    run_safety_checks(SCRAMBLED, &out).expect("safety harness must pass");

    // Slots actually moved into game order: ammo, feet, right_ear, back.
    let pos = |s: &str| out.find(s).unwrap_or_else(|| panic!("missing {s} in:\n{out}"));
    assert!(pos("ammo") < pos("feet"), "not reordered:\n{out}");
    assert!(pos("feet") < pos("right_ear"));
    assert!(pos("right_ear") < pos("back"));

    // The divider comment rode with `feet` (sits on the line directly above it).
    let lines: Vec<&str> = out.lines().collect();
    let feet_line = lines.iter().position(|l| l.contains("feet =")).unwrap();
    assert!(
        lines[feet_line - 1].contains("-- divider above feet"),
        "divider didn't move with feet:\n{out}"
    );

    // The inline comment stayed on the right_ear line.
    let re_line = lines.iter().find(|l| l.contains("right_ear =")).unwrap();
    assert!(re_line.contains("-- swap for accuracy"), "inline comment detached:\n{out}");

    // The commented-out gear line stayed pinned at the bottom of the table.
    let legs_line = lines.iter().position(|l| l.contains("-- legs")).unwrap();
    let back_line = lines.iter().position(|l| l.contains("back =")).unwrap();
    assert!(legs_line > back_line, "commented-out gear didn't stay at bottom:\n{out}");
}

#[test]
fn binding_net_catches_misattachment() {
    // Same gear, same comment text, same multiset — but the comment is bound to a
    // different slot. Only the position-sensitive binding invariant can catch this.
    let bound_to_head = "sets.x = {\n    head = \"H\", -- c\n    feet = \"F\",\n}\n";
    let bound_to_feet = "sets.x = {\n    head = \"H\",\n    feet = \"F\", -- c\n}\n";

    let err = run_safety_checks(bound_to_head, bound_to_feet)
        .expect_err("a comment moved to a different slot must be rejected");
    assert!(
        matches!(err, SafetyError::BindingChanged(_)),
        "expected BindingChanged, got {err:?}"
    );
}

#[test]
fn binding_net_passes_when_comment_stays_put() {
    // Positive control: identical binding -> harness passes (the net isn't trigger-happy).
    let s = "sets.x = {\n    head = \"H\", -- c\n    feet = \"F\",\n}\n";
    run_safety_checks(s, s).expect("identical input/output must pass");
}
