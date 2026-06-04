//! Gear-set classification — the correctness gate.
//!
//! Many table literals in GearSwap files are NOT gear sets (`S{...}` set-objects,
//! `pacts.curaga = {['Carbuncle']='…'}`, augment string-lists, item-entry values,
//! metatables). Reordering a non-set is the dangerous failure mode, so the rule is
//! deliberately conservative:
//!
//! > A table is a gear set **iff** it is non-empty AND every field is a `NameKey`
//! > or a **string-literal** `ExpressionKey` whose name resolves to a slot.
//!
//! Restricting to identifier / string-literal keys also makes reordering provably
//! side-effect-free: no key expression can be evaluated out of order.

use full_moon::ast::{Expression, Field, TableConstructor};
use full_moon::tokenizer::TokenType;

use crate::slots::{resolve, SlotId};

/// The slot a field is keyed to, if it is a slot-keyed field. Returns `None` for
/// `NoKey` fields, non-literal expression keys, and keys that aren't slots — any
/// of which disqualifies the enclosing table from being a gear set.
pub fn slot_of_field(field: &Field) -> Option<SlotId> {
    match field {
        Field::NameKey { key, .. } => {
            // `name = value`: the key token is always an identifier.
            if let TokenType::Identifier { identifier } = key.token().token_type() {
                resolve(identifier.as_str())
            } else {
                None
            }
        }
        Field::ExpressionKey { key, .. } => string_literal_content(key).and_then(resolve),
        // NoKey (array element), cfxlua SetConstructor, and any future variant.
        _ => None,
    }
}

/// If `expr` is a plain string literal, return its content (without quotes).
fn string_literal_content(expr: &Expression) -> Option<&str> {
    if let Expression::String(tok) = expr {
        if let TokenType::StringLiteral { literal, .. } = tok.token().token_type() {
            return Some(literal.as_str());
        }
    }
    None
}

/// True iff `tc` is a gear set: non-empty and every field is slot-keyed.
pub fn is_gear_set(tc: &TableConstructor) -> bool {
    let mut any = false;
    for field in tc.fields().iter() {
        any = true;
        if slot_of_field(field).is_none() {
            return false;
        }
    }
    any
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(src: &str) -> TableConstructor {
        // Parse `x = <src>` and pull the table constructor out of the RHS.
        let ast = full_moon::parse(&format!("x = {src}")).expect("parse");
        for stmt in ast.nodes().stmts() {
            if let full_moon::ast::Stmt::Assignment(a) = stmt {
                if let Some(Expression::TableConstructor(tc)) = a.expressions().iter().next() {
                    return tc.clone();
                }
            }
        }
        panic!("no table constructor found in {src}");
    }

    #[test]
    fn plain_gear_set_is_a_set() {
        assert!(is_gear_set(&table(
            r#"{ head = "Helm", body = "Plate", left_ring = "Ring" }"#
        )));
    }

    #[test]
    fn weapon_set_with_aliases_is_a_set() {
        assert!(is_gear_set(&table(
            r#"{ main = "Naegling", sub = "Gleti's Knife", ranged = "Ataktos" }"#
        )));
        assert!(is_gear_set(&table(r#"{ ear1 = "X", ring2 = "Y" }"#)));
    }

    #[test]
    fn bracket_string_slot_keys_are_a_set() {
        assert!(is_gear_set(&table(r#"{ ["head"] = "Helm" }"#)));
    }

    #[test]
    fn empty_table_is_not_a_set() {
        assert!(!is_gear_set(&table("{}")));
        assert!(!is_gear_set(&table("{ }")));
    }

    #[test]
    fn item_entry_is_not_a_set() {
        // The VALUE inside a set: keys name/augments/bag/priority don't resolve.
        assert!(!is_gear_set(&table(
            r#"{ name = "X", augments = {'Path: A'}, bag = "wardrobe3", priority = 1 }"#
        )));
    }

    #[test]
    fn pacts_lookup_is_not_a_set() {
        assert!(!is_gear_set(&table(
            r#"{ ['Carbuncle'] = 'Healing Ruby', ['Garuda'] = 'Whispering Wind' }"#
        )));
    }

    #[test]
    fn array_table_is_not_a_set() {
        assert!(!is_gear_set(&table(r#"{ "Warp Ring", "Capacity Ring" }"#)));
    }

    #[test]
    fn mixed_set_and_nonslot_key_is_not_a_set() {
        assert!(!is_gear_set(&table(r#"{ head = "Helm", potato = "Spud" }"#)));
    }

    #[test]
    fn non_literal_expression_key_is_not_a_set() {
        assert!(!is_gear_set(&table(r#"{ [some_var] = "X" }"#)));
    }
}
