//! Post-StyLua pass: collapse gear-value tables onto a single line.
//!
//! StyLua wraps a table whose line exceeds the column width — which, for a gear
//! slot like `feet = { name = "...", augments = { ... } }`, scatters one slot
//! across six lines and ruins scannability. This pass runs *after* StyLua and
//! collapses item-entry tables (and the augment arrays nested in them) back onto
//! one line, leaving the surrounding gear set one-slot-per-line and all imperative
//! code at StyLua's normal width.
//!
//! Idempotency is preserved by the pipeline's fixed-point loop: StyLua re-wraps the
//! over-width line on the next pass, and we deterministically re-collapse it.
//!
//! Only comment-free tables are collapsed; a table containing a comment is left as
//! StyLua wrapped it (collapsing could misplace the comment).

use full_moon::ast::punctuated::{Pair, Punctuated};
use full_moon::ast::span::ContainedSpan;
use full_moon::ast::{Expression, Field, TableConstructor};
use full_moon::node::Node;
use full_moon::tokenizer::{Token, TokenReference, TokenType};
use full_moon::visitors::VisitorMut;
use full_moon::ShortString;

use crate::discriminator::is_gear_set;
use crate::item_entry::is_item_entry;

pub struct Inliner;

impl VisitorMut for Inliner {
    fn visit_table_constructor(&mut self, tc: TableConstructor) -> TableConstructor {
        // Item-entry tables are the gear values we want on one line. Their nested
        // augment arrays are collapsed recursively as part of the same operation,
        // so we never collapse a bare array on its own (a job list `{'WHM',...}`
        // must stay as written). Gear sets and comment-bearing tables are skipped.
        if !is_gear_set(&tc) && is_item_entry(&tc) && !has_comment(&tc) {
            inline_table(tc)
        } else {
            tc
        }
    }
}

/// Collapse a table (and any tables nested in its field values) onto one line.
fn inline_table(tc: TableConstructor) -> TableConstructor {
    let (open, close) = tc.braces().tokens();
    let new_braces = ContainedSpan::new(
        retrivia(open, leading(open), vec![space()]), // `{ ` (keep what precedes `{`)
        // ` }` — keep any newline that follows `}` (so a statement-level item-entry
        // table doesn't lose the line break before the next statement), but drop a
        // space-only trailing (StyLua parks one before an enclosing `}`, which would
        // otherwise double up against our ` }`).
        retrivia(close, vec![space()], keep_newlines(close)),
    );

    let pairs: Vec<Pair<Field>> = tc.fields().to_owned().into_pairs().collect();
    let last = pairs.len().saturating_sub(1);
    let mut out: Punctuated<Field> = Punctuated::new();
    for (i, pair) in pairs.into_iter().enumerate() {
        let (mut field, _) = pair.into_tuple();
        inline_nested_value(&mut field); // collapse e.g. the augments array
        normalize_field_edges(&mut field); // strip the field's outer whitespace
        if i == last {
            out.push(Pair::End(field)); // no trailing comma inline
        } else {
            out.push(Pair::Punctuated(field, comma_space()));
        }
    }

    tc.with_fields(out).with_braces(new_braces)
}

/// Recursively collapse a table-valued field (the `augments = { ... }` case).
fn inline_nested_value(field: &mut Field) {
    if let Field::NameKey { value, .. } = field {
        let inlined = match value {
            Expression::TableConstructor(t) => Some(inline_table(t.clone())),
            _ => None,
        };
        if let Some(t) = inlined {
            *value = Expression::TableConstructor(t);
        }
    }
}

/// Strip a field's *outer* whitespace so the only spacing comes from the structural
/// `{ `, `, `, ` }` we place. We keep the field's *internal* spacing (the ` = `),
/// which StyLua already got right. Clearing both edges (not just the leading
/// newline) avoids a double space before `}` when StyLua parked a space on the last
/// field's trailing trivia — the cause of a format/inline oscillation.
fn normalize_field_edges(field: &mut Field) {
    match field {
        Field::NameKey { key, value, .. } => {
            // Drop the leading newline; keep the key's trailing space before `=`.
            *key = retrivia(key, vec![], trailing(key));
            strip_value_trailing(value);
        }
        Field::NoKey(Expression::String(tok)) => *tok = retrivia(tok, vec![], vec![]),
        _ => {}
    }
}

/// Strip trailing whitespace from the last token of a field value (so there is no
/// stray space before the following comma or closing brace). Table values are
/// handled by the recursive inline; gear values are otherwise strings or numbers.
fn strip_value_trailing(value: &mut Expression) {
    match value {
        Expression::String(tok) => *tok = retrivia(tok, leading(tok), vec![]),
        Expression::Number(tok) => *tok = retrivia(tok, leading(tok), vec![]),
        _ => {}
    }
}

fn has_comment(tc: &TableConstructor) -> bool {
    tc.tokens().any(|t| {
        t.leading_trivia()
            .chain(t.trailing_trivia())
            .any(is_comment)
    })
}

fn is_comment(t: &Token) -> bool {
    matches!(
        t.token_type(),
        TokenType::SingleLineComment { .. } | TokenType::MultiLineComment { .. }
    )
}

fn leading(t: &TokenReference) -> Vec<Token> {
    t.leading_trivia().cloned().collect()
}
fn trailing(t: &TokenReference) -> Vec<Token> {
    t.trailing_trivia().cloned().collect()
}
/// Trailing trivia with space-only whitespace removed but newlines (and anything
/// non-whitespace) kept. Used on a collapsed table's closing brace.
fn keep_newlines(t: &TokenReference) -> Vec<Token> {
    t.trailing_trivia()
        .filter(|tok| match tok.token_type() {
            TokenType::Whitespace { characters } => characters.as_str().contains('\n'),
            _ => true,
        })
        .cloned()
        .collect()
}
fn retrivia(t: &TokenReference, lead: Vec<Token>, trail: Vec<Token>) -> TokenReference {
    TokenReference::new(lead, t.token().clone(), trail)
}
fn space() -> Token {
    Token::new(TokenType::Whitespace {
        characters: ShortString::new(" "),
    })
}
fn comma_space() -> TokenReference {
    let comma = TokenReference::symbol(",").expect("`,` is a valid symbol");
    TokenReference::new(vec![], comma.token().clone(), vec![space()])
}

#[cfg(test)]
mod tests {
    use crate::{format_source, Settings};

    fn fmt_narrow(src: &str) -> String {
        // Force a narrow width so StyLua would wrap, proving the inliner re-collapses.
        let mut s = Settings::default();
        s.stylua.column_width = 40;
        format_source(src, &s).expect("format")
    }

    #[test]
    fn long_item_entry_stays_on_one_line() {
        let src = r#"sets.x = {
    feet = { name = "Souveran Schuhs +1", augments = {"HP+105", "Enmity+9", "Potency"} },
    head = "H",
}
"#;
        let out = fmt_narrow(src);
        // The whole feet value (including augments) must be on a single line.
        let feet_line = out.lines().find(|l| l.contains("feet =")).unwrap();
        assert!(feet_line.contains("augments = {"), "augments not inlined:\n{out}");
        assert!(feet_line.trim_end().ends_with("},"), "feet value not on one line:\n{out}");
    }

    #[test]
    fn gear_set_stays_multiline() {
        let out = fmt_narrow("sets.x = {\n    head = \"H\",\n    feet = \"F\",\n}\n");
        // The set itself is one-slot-per-line, not collapsed.
        assert!(out.lines().filter(|l| l.contains("=")).count() >= 2, "set collapsed:\n{out}");
    }
}
