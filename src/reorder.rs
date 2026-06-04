//! Field reordering — the headline transform.
//!
//! Reorders a gear-set table's fields into canonical slot order. Each field moves
//! as a whole `Pair` (field + its trailing comma), so the comments attached to it
//! travel with it:
//!   * a full-line comment above a field  -> leading trivia of the field's key
//!   * an inline comment after a field     -> trailing trivia of its comma
//!   * a commented-out block before `}`     -> leading trivia of the close brace
//!     (part of `braces()`, which we never touch — it stays at the bottom)
//!
//! Comma handling: every output pair is `Pair::Punctuated`. A field that was the
//! original `End` pair (no comma) gets a freshly synthesized comma. This is safe
//! even when that field carried a trailing inline comment: full_moon keeps the
//! newline in the value's trailing trivia, so the synthesized comma lands on the
//! next line (`feet = "Boots" -- note\n,`), which StyLua then repairs to
//! `feet = "Boots", -- note`. StyLua also canonicalizes the trailing comma on the
//! final field, so always-`Punctuated` is idempotent.

use full_moon::ast::punctuated::{Pair, Punctuated};
use full_moon::ast::{Field, TableConstructor};
use full_moon::tokenizer::TokenReference;

use crate::discriminator::slot_of_field;
use crate::slots::SlotOrder;

/// Reorder `tc`'s fields into canonical slot order. Caller must guarantee
/// `is_gear_set(&tc)`; every field is expected to be slot-keyed.
pub fn reorder_fields(tc: TableConstructor, order: SlotOrder) -> TableConstructor {
    reorder_by(tc, |field| {
        let slot = slot_of_field(field).expect("reorder_fields called on a non-gear-set table");
        order.rank(slot)
    })
}

/// Stable-reorder a table's fields by `rank` (lower first), moving each field as a
/// whole `Pair` so its comments travel with it. Every output pair is `Punctuated`;
/// StyLua canonicalizes the trailing comma. The `braces` (and the commented-out
/// block that hangs off the closing brace) are preserved untouched.
pub fn reorder_by(tc: TableConstructor, rank: impl Fn(&Field) -> usize) -> TableConstructor {
    let mut pairs: Vec<Pair<Field>> = tc.fields().to_owned().into_pairs().collect();

    // Stable sort: equal ranks keep their original relative order, and so do the
    // comments attached to them.
    pairs.sort_by_key(|pair| rank(pair.value()));

    let mut out: Punctuated<Field> = Punctuated::new();
    for pair in pairs {
        let (field, punctuation) = pair.into_tuple();
        let comma = punctuation
            .unwrap_or_else(|| TokenReference::symbol(",").expect("`,` is a valid symbol"));
        out.push(Pair::Punctuated(field, comma));
    }

    tc.with_fields(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use full_moon::ast::{Expression, Stmt};

    fn table(src: &str) -> TableConstructor {
        let ast = full_moon::parse(&format!("x = {src}")).expect("parse");
        for stmt in ast.nodes().stmts() {
            if let Stmt::Assignment(a) = stmt {
                if let Some(Expression::TableConstructor(tc)) = a.expressions().iter().next() {
                    return tc.clone();
                }
            }
        }
        panic!("no table in {src}");
    }

    /// The order in which slot keys appear in the printed table.
    fn key_order(tc: &TableConstructor) -> Vec<String> {
        tc.fields()
            .iter()
            .filter_map(|f| match f {
                Field::NameKey { key, .. } => Some(key.token().to_string()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn sorts_into_game_order() {
        let tc = table(r#"{ feet = "F", head = "H", body = "B", ammo = "A" }"#);
        let out = reorder_fields(tc, SlotOrder::Game);
        assert_eq!(key_order(&out), vec!["ammo", "head", "body", "feet"]);
    }

    #[test]
    fn already_sorted_is_unchanged_order() {
        let tc = table(r#"{ main = "M", sub = "S", head = "H" }"#);
        let out = reorder_fields(tc, SlotOrder::Game);
        assert_eq!(key_order(&out), vec!["main", "sub", "head"]);
    }

    #[test]
    fn preserves_full_line_comment_above_field() {
        let tc = table("{\n    feet = \"F\",\n    -- note above head\n    head = \"H\",\n}");
        let out = reorder_fields(tc, SlotOrder::Game);
        let printed = out.to_string();
        // head now precedes feet, and its comment rode along with it.
        assert!(printed.contains("-- note above head"), "comment dropped: {printed}");
        let head_pos = printed.find("head").unwrap();
        let feet_pos = printed.find("feet").unwrap();
        assert!(head_pos < feet_pos, "head should sort before feet: {printed}");
        let note_pos = printed.find("-- note above head").unwrap();
        assert!(note_pos < head_pos, "note should stay directly above head: {printed}");
    }

    #[test]
    fn preserves_inline_comment_on_comma() {
        let tc = table("{\n    feet = \"F\", -- inline on feet\n    head = \"H\",\n}");
        let out = reorder_fields(tc, SlotOrder::Game);
        let printed = out.to_string();
        assert!(printed.contains("-- inline on feet"), "comment dropped: {printed}");
        // The comment must still sit on the same line as feet, after it.
        let feet_line = printed
            .lines()
            .find(|l| l.contains("feet"))
            .unwrap();
        assert!(feet_line.contains("-- inline on feet"), "comment detached: {printed}");
    }

    #[test]
    fn paperdoll_order() {
        let tc = table(r#"{ feet = "F", head = "H", neck = "N", body = "B" }"#);
        let out = reorder_fields(tc, SlotOrder::Paperdoll);
        // paperdoll: head, neck, body, feet
        assert_eq!(key_order(&out), vec!["head", "neck", "body", "feet"]);
    }
}
