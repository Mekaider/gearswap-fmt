//! Structural round-trip safety: prove the formatter never loses, adds, or alters
//! gear. We build an order-independent, quote-insensitive model of every gear set
//! and compare the multiset before vs after formatting.
//!
//! * Slot keys are compared order-independently (we reorder them on purpose).
//! * Item names / augments are compared by their *decoded* string value, so
//!   StyLua's quote-style changes (`'x'` -> `"x"`, `'\''` -> `"'"`) don't matter.
//! * Augment arrays are compared in order (we deliberately preserve their order).

use full_moon::ast::{Ast, Expression, Field, TableConstructor};
use full_moon::node::Node;
use full_moon::tokenizer::TokenType;
use full_moon::visitors::Visitor;

use crate::discriminator::{is_gear_set, slot_of_field};
use crate::item_entry::is_item_entry;
use crate::slots::SlotId;

/// A canonical, sorted multiset of gear-set models for `ast`.
pub fn gear_models(ast: &Ast) -> Vec<String> {
    let mut c = Collector { models: Vec::new() };
    c.visit_ast(ast);
    c.models.sort();
    c.models
}

struct Collector {
    models: Vec<String>,
}

impl Visitor for Collector {
    fn visit_table_constructor(&mut self, tc: &TableConstructor) {
        if is_gear_set(tc) {
            self.models.push(model_of_set(tc));
        } else if is_item_entry(tc) {
            // The formatter reorders item-entry keys wherever they appear (a slot
            // value, a `gear.*` definition, or any name/augments/bag/priority table).
            // Model them too — order-independent on keys — so that reorder is verified
            // not to lose or alter data, not just argued safe by the hash-key rule.
            self.models.push(format!("item:{}", normalize_table(tc)));
        }
    }
}

/// Canonical model of a gear set: `{slot=value,...}` sorted by slot (so field
/// order is irrelevant).
fn model_of_set(tc: &TableConstructor) -> String {
    let mut entries: Vec<(SlotId, String)> = Vec::new();
    for field in tc.fields().iter() {
        let slot = slot_of_field(field).expect("gear set guaranteed by caller");
        let value = field_value(field).map(normalize_value).unwrap_or_default();
        entries.push((slot, value));
    }
    entries.sort();
    let parts: Vec<String> = entries.iter().map(|(s, v)| format!("{s}={v}")).collect();
    format!("{{{}}}", parts.join(","))
}

fn field_value(field: &Field) -> Option<&Expression> {
    match field {
        Field::NameKey { value, .. } => Some(value),
        Field::ExpressionKey { value, .. } => Some(value),
        _ => None,
    }
}

/// Normalize a slot value to a canonical, quote-insensitive string.
fn normalize_value(expr: &Expression) -> String {
    match expr {
        Expression::String(tok) => match tok.token().token_type() {
            TokenType::StringLiteral { literal, .. } => format!("s:{}", decode_lua_string(literal.as_str())),
            _ => format!("e:{}", token_concat(expr)),
        },
        Expression::TableConstructor(tc) => format!("t:{}", normalize_table(tc)),
        other => format!("e:{}", token_concat(other)),
    }
}

/// Normalize a nested table (item entry or augment array). Keyed fields (name,
/// bag, priority, ...) are order-independent; positional fields (augments) keep
/// their order.
fn normalize_table(tc: &TableConstructor) -> String {
    let mut keyed: Vec<String> = Vec::new();
    let mut positional: Vec<String> = Vec::new();
    for field in tc.fields().iter() {
        match field {
            Field::NameKey { key, value, .. } => {
                keyed.push(format!("{}={}", key.token(), normalize_value(value)));
            }
            Field::ExpressionKey { key, value, .. } => {
                keyed.push(format!("{}={}", expr_key_text(key), normalize_value(value)));
            }
            Field::NoKey(value) => positional.push(normalize_value(value)),
            _ => {}
        }
    }
    keyed.sort();
    format!("[{}|{}]", keyed.join(","), positional.join(","))
}

/// Text of a bracket key like `['Carbuncle']`, decoded if it's a string literal.
fn expr_key_text(key: &Expression) -> String {
    if let Expression::String(tok) = key {
        if let TokenType::StringLiteral { literal, .. } = tok.token().token_type() {
            return decode_lua_string(literal.as_str());
        }
    }
    token_concat(key)
}

/// Concatenate a node's token texts, ignoring trivia (whitespace/comments).
fn token_concat<N: Node>(node: &N) -> String {
    node.tokens().map(|t| t.token().to_string()).collect()
}

/// Decode the quote-style-dependent escapes in a Lua string literal body so that
/// `Wind\'s` (single-quoted) and `Wind's` (double-quoted) compare equal.
///
/// This intentionally only needs to be correct enough to neutralize the escapes
/// StyLua actually rewrites (the quote characters and backslash). It collapses
/// other `\x` escapes to `x`, which could in principle alias two distinct Lua
/// strings in the model — harmless because StyLua never rewrites those escapes,
/// so an aliased pair is identical on both sides of the comparison. If StyLua ever
/// starts touching them, this would need real Lua-escape decoding.
fn decode_lua_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                // \\ \' \" and anything else collapse to the following char.
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn models(src: &str) -> Vec<String> {
        gear_models(&full_moon::parse(src).expect("parse"))
    }

    #[test]
    fn reordering_does_not_change_model() {
        let a = models(r#"sets.x = { feet = "F", head = "H", ammo = "A" }"#);
        let b = models(r#"sets.x = { ammo = "A", head = "H", feet = "F" }"#);
        assert_eq!(a, b);
    }

    #[test]
    fn quote_style_does_not_change_model() {
        let a = models(r#"sets.x = { neck = 'Wind\'s Gorget', back = "Plain" }"#);
        let b = models(r#"sets.x = { neck = "Wind's Gorget", back = 'Plain' }"#);
        assert_eq!(a, b);
    }

    #[test]
    fn augment_order_is_significant_in_model() {
        let a = models(r#"sets.x = { head = { name = "N", augments = {'a','b'} } }"#);
        let b = models(r#"sets.x = { head = { name = "N", augments = {'b','a'} } }"#);
        assert_ne!(a, b, "augment order must be detectable");
    }

    #[test]
    fn dropped_gear_changes_model() {
        let a = models(r#"sets.x = { head = "H", body = "B" }"#);
        let b = models(r#"sets.x = { head = "H" }"#);
        assert_ne!(a, b);
    }

    #[test]
    fn item_entry_key_order_irrelevant() {
        let a = models(r#"sets.x = { left_ring = { name = "R", bag = "wardrobe2" } }"#);
        let b = models(r#"sets.x = { left_ring = { bag = "wardrobe2", name = "R" } }"#);
        assert_eq!(a, b);
    }
}
