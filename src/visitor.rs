//! Wires the semantic transforms into a full_moon `VisitorMut` walk.
//!
//! `visit_table_constructor` fires on every table literal in the file (including
//! item-entry tables nested inside sets). The discriminator decides which ones
//! are gear sets; only those are reordered. Everything else — imperative logic,
//! lookup tables, `S{...}` objects — passes through untouched.

use full_moon::ast::TableConstructor;
use full_moon::visitors::VisitorMut;

use crate::config::Settings;
use crate::discriminator::is_gear_set;
use crate::item_entry::{is_item_entry, normalize_item_entry};
use crate::reorder::reorder_fields;

pub struct Transformer<'a> {
    pub settings: &'a Settings,
}

impl<'a> Transformer<'a> {
    pub fn new(settings: &'a Settings) -> Self {
        Transformer { settings }
    }
}

impl VisitorMut for Transformer<'_> {
    fn visit_table_constructor(&mut self, tc: TableConstructor) -> TableConstructor {
        // Gear sets and item-entry tables are disjoint (slot keys vs item keys),
        // and is_gear_set is checked first. Nested item tables are reached when the
        // visitor recurses into the (already reordered) gear set's field values.
        if is_gear_set(&tc) {
            reorder_fields(tc, self.settings.slot_order)
        } else if self.settings.item_entry_normalize && is_item_entry(&tc) {
            normalize_item_entry(tc)
        } else {
            tc
        }
    }
}
