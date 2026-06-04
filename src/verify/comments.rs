//! Comment safety — two independent invariants:
//!
//! 1. **Multiset**: every comment that goes in comes out, exactly once. Catches
//!    dropped or duplicated comments.
//! 2. **Comment<->slot binding**: each comment stays attached to the same gear
//!    slot (or to the table itself). Catches *misattachment* — a comment carried
//!    to the wrong field when slots are reordered. This is a stable bug, so it is
//!    invisible to the multiset, to idempotency, and to the structural check; it
//!    needs its own net.

use std::collections::BTreeMap;

use full_moon::ast::{Ast, TableConstructor};
use full_moon::node::Node;
use full_moon::tokenizer::{Token, TokenType};
use full_moon::visitors::Visitor;

use crate::discriminator::{is_gear_set, slot_of_field};
use crate::slots::SlotId;

/// Multiset of every comment in the file, keyed by its text.
pub fn comment_multiset(ast: &Ast) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    let mut add = |tok: &full_moon::tokenizer::TokenReference| {
        for t in tok.leading_trivia().chain(tok.trailing_trivia()) {
            if let Some(text) = comment_text(t) {
                *counts.entry(text).or_insert(0) += 1;
            }
        }
    };
    for tokref in ast.nodes().tokens() {
        add(tokref);
    }
    add(ast.eof());
    counts
}

/// Sentinel for a comment that belongs to the table itself (banners, the
/// commented-out block before `}`) rather than to a specific slot.
const TABLE_LEVEL: u16 = u16::MAX;

/// Multiset of (slot, comment-text) bindings across every gear set in the file.
pub fn comment_bindings(ast: &Ast) -> BTreeMap<(u16, String), usize> {
    let mut v = BindingCollector { counts: BTreeMap::new() };
    v.visit_ast(ast);
    v.counts
}

struct BindingCollector {
    counts: BTreeMap<(u16, String), usize>,
}

impl BindingCollector {
    fn bind(&mut self, slot: u16, t: &Token) {
        if let Some(text) = comment_text(t) {
            *self.counts.entry((slot, text)).or_insert(0) += 1;
        }
    }
}

impl Visitor for BindingCollector {
    fn visit_table_constructor(&mut self, tc: &TableConstructor) {
        if !is_gear_set(tc) {
            return;
        }
        for pair in tc.fields().pairs() {
            let field = pair.value();
            let slot = slot_of_field(field).expect("gear set") as u16;
            // Comments above the field (key leading) and on the value (trailing,
            // e.g. an End-pair inline comment) both belong to this field.
            let (leading, trailing) = field_trivia(field);
            for t in leading.iter().chain(trailing.iter()) {
                self.bind(slot, t);
            }
            // An inline comment after the field lives on its comma.
            if let Some(comma) = pair.punctuation() {
                for t in comma.leading_trivia().chain(comma.trailing_trivia()) {
                    self.bind(slot, t);
                }
            }
        }
        // Table-level comments: anything hanging off the braces (notably the
        // commented-out gear block before `}`).
        let (open, close) = tc.braces().tokens();
        for t in open.trailing_trivia().chain(close.leading_trivia()).chain(close.trailing_trivia()) {
            self.bind(TABLE_LEVEL, t);
        }
    }
}

/// Leading and trailing trivia tokens of a field node.
fn field_trivia(field: &full_moon::ast::Field) -> (Vec<Token>, Vec<Token>) {
    use full_moon::node::Node;
    let (lead, trail) = field.surrounding_trivia();
    (
        lead.into_iter().cloned().collect(),
        trail.into_iter().cloned().collect(),
    )
}

fn comment_text(t: &Token) -> Option<String> {
    match t.token_type() {
        TokenType::SingleLineComment { .. } | TokenType::MultiLineComment { .. } => {
            // StyLua trims trailing whitespace inside comments, which is
            // semantically insignificant — normalize it away so it isn't flagged.
            Some(t.to_string().trim_end().to_string())
        }
        _ => None,
    }
}

/// Slot id for display in binding diffs.
pub fn slot_label(slot: u16) -> String {
    if slot == TABLE_LEVEL {
        "<table>".to_string()
    } else {
        crate::slots::canonical_name(slot as SlotId).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ast(src: &str) -> Ast {
        full_moon::parse(src).expect("parse")
    }

    #[test]
    fn multiset_counts_all_comments() {
        let m = comment_multiset(&ast(
            "-- a\nsets.x = { head = 'H', -- b\n} -- c\n",
        ));
        assert_eq!(m.get("-- a"), Some(&1));
        assert_eq!(m.get("-- b"), Some(&1));
        assert_eq!(m.get("-- c"), Some(&1));
    }

    #[test]
    fn binding_tracks_slot() {
        let b = comment_bindings(&ast("sets.x = {\n    head = 'H', -- on head\n    feet = 'F',\n}\n"));
        let head = crate::slots::resolve("head").unwrap() as u16;
        assert_eq!(b.get(&(head, "-- on head".to_string())), Some(&1));
    }

    #[test]
    fn commented_block_before_brace_is_table_level() {
        let b = comment_bindings(&ast("sets.x = {\n    head = 'H',\n    -- legs = 'L',\n}\n"));
        assert_eq!(b.get(&(TABLE_LEVEL, "-- legs = 'L',".to_string())), Some(&1));
    }
}
