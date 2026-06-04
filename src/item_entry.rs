//! Item-entry normalization: canonical key order within an item table, and
//! optional augment-array sorting.
//!
//! An item entry is a slot value like `{ name="X", augments={...}, bag="w3",
//! priority=1 }`. Its keys are hash keys, so reordering them into a canonical
//! order (`name, augments, bag, priority`) is semantics-preserving. We only touch
//! tables whose every key is a known item key, so a misclassification can at worst
//! reorder hash keys harmlessly.

use full_moon::ast::{Field, TableConstructor};
use full_moon::tokenizer::TokenType;

use crate::reorder::reorder_by;

/// Canonical rank of an item-entry key. `None` for any non-item key.
fn item_key_rank(name: &str) -> Option<usize> {
    match name {
        "name" => Some(0),
        "augments" => Some(1),
        "bag" => Some(2),
        "priority" => Some(3),
        _ => None,
    }
}

/// The item-key rank of a field, if it is a `NameKey` with a known item key.
fn field_item_rank(field: &Field) -> Option<usize> {
    if let Field::NameKey { key, .. } = field {
        if let TokenType::Identifier { identifier } = key.token().token_type() {
            return item_key_rank(identifier.as_str());
        }
    }
    None
}

/// True iff `tc` is an item-entry table: non-empty and every key is a known item
/// key (`name`/`augments`/`bag`/`priority`).
pub fn is_item_entry(tc: &TableConstructor) -> bool {
    let mut any = false;
    for field in tc.fields().iter() {
        any = true;
        if field_item_rank(field).is_none() {
            return false;
        }
    }
    any
}

/// Reorder an item entry's keys into canonical order. Caller guarantees
/// `is_item_entry(&tc)`.
pub fn normalize_item_entry(tc: TableConstructor) -> TableConstructor {
    reorder_by(tc, |field| field_item_rank(field).unwrap_or(usize::MAX))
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

    fn keys(tc: &TableConstructor) -> Vec<String> {
        tc.fields()
            .iter()
            .filter_map(|f| match f {
                Field::NameKey { key, .. } => Some(key.token().to_string()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn detects_item_entry() {
        assert!(is_item_entry(&table(r#"{ augments = {'a'}, name = "X", bag = "w3" }"#)));
        assert!(is_item_entry(&table(r#"{ name = "X" }"#)));
    }

    #[test]
    fn rejects_non_item_entry() {
        assert!(!is_item_entry(&table(r#"{ head = "H" }"#))); // slot keys
        assert!(!is_item_entry(&table(r#"{ name = "X", potato = 1 }"#))); // unknown key
        assert!(!is_item_entry(&table("{}")));
    }

    #[test]
    fn reorders_into_name_augments_bag_priority() {
        let tc = table(r#"{ bag = "w3", augments = {'a'}, name = "X", priority = 1 }"#);
        let out = normalize_item_entry(tc);
        assert_eq!(keys(&out), vec!["name", "augments", "bag", "priority"]);
    }
}
