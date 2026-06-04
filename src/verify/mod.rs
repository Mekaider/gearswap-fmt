//! Verification harness: prove a format run preserved meaning.
//!
//! Three independent invariants, all run over real files in the test suite and
//! available at runtime behind `--verify`:
//!   * gear data (structural, order-independent, quote-insensitive)
//!   * comment multiset (nothing dropped/duplicated)
//!   * comment<->slot binding (nothing misattached)

pub mod comments;
pub mod structural;

use std::collections::BTreeMap;

use full_moon::ast::Ast;

/// A way the formatted output failed to preserve the input's meaning.
#[derive(Debug, thiserror::Error)]
pub enum SafetyError {
    #[error("could not parse {which} for verification: {msg}")]
    Parse { which: &'static str, msg: String },
    #[error("gear data changed during formatting:\n{0}")]
    GearChanged(String),
    #[error("comments changed during formatting:\n{0}")]
    CommentsChanged(String),
    #[error("a comment was re-attached to a different slot:\n{0}")]
    BindingChanged(String),
}

/// Run all safety invariants comparing `input` to its formatted `output`.
pub fn run_safety_checks(input: &str, output: &str) -> Result<(), SafetyError> {
    let in_ast = parse(input, "input")?;
    let out_ast = parse(output, "output")?;

    let (im, om) = (
        structural::gear_models(&in_ast),
        structural::gear_models(&out_ast),
    );
    if im != om {
        return Err(SafetyError::GearChanged(diff_lists(&im, &om)));
    }

    let (ic, oc) = (
        comments::comment_multiset(&in_ast),
        comments::comment_multiset(&out_ast),
    );
    if ic != oc {
        return Err(SafetyError::CommentsChanged(diff_counts(
            ic.iter().map(|(k, v)| (k.clone(), *v)),
            oc.iter().map(|(k, v)| (k.clone(), *v)),
        )));
    }

    let (ib, ob) = (
        comments::comment_bindings(&in_ast),
        comments::comment_bindings(&out_ast),
    );
    if ib != ob {
        return Err(SafetyError::BindingChanged(diff_counts(
            ib.iter().map(|((s, t), v)| (format!("[{}] {t}", comments::slot_label(*s)), *v)),
            ob.iter().map(|((s, t), v)| (format!("[{}] {t}", comments::slot_label(*s)), *v)),
        )));
    }

    Ok(())
}

fn parse(src: &str, which: &'static str) -> Result<Ast, SafetyError> {
    full_moon::parse(src).map_err(|errs| SafetyError::Parse {
        which,
        msg: errs.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("; "),
    })
}

/// Up to a few lines describing how two sorted multisets-as-lists differ.
fn diff_lists(a: &[String], b: &[String]) -> String {
    let only_a: Vec<&String> = a.iter().filter(|x| !b.contains(x)).collect();
    let only_b: Vec<&String> = b.iter().filter(|x| !a.contains(x)).collect();
    let mut out = String::new();
    for x in only_a.iter().take(5) {
        out.push_str(&format!("  - input only: {x}\n"));
    }
    for x in only_b.iter().take(5) {
        out.push_str(&format!("  + output only: {x}\n"));
    }
    out
}

/// Up to a few lines describing how two count-maps differ.
fn diff_counts(
    a: impl Iterator<Item = (String, usize)>,
    b: impl Iterator<Item = (String, usize)>,
) -> String {
    let am: BTreeMap<String, usize> = a.collect();
    let bm: BTreeMap<String, usize> = b.collect();
    let mut out = String::new();
    let mut shown = 0;
    for (k, av) in &am {
        let bv = bm.get(k).copied().unwrap_or(0);
        if *av != bv && shown < 8 {
            out.push_str(&format!("  {k}: input x{av} -> output x{bv}\n"));
            shown += 1;
        }
    }
    for (k, bv) in &bm {
        if !am.contains_key(k) && shown < 8 {
            out.push_str(&format!("  {k}: input x0 -> output x{bv}\n"));
            shown += 1;
        }
    }
    out
}
