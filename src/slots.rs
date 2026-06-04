//! Equipment-slot model: alias resolution and canonical ordering.
//!
//! Slot identities and aliases come from GearSwap's own `slot_map` /
//! `default_slot_map` (Windower `addons/GearSwap/statics.lua`). The numeric
//! `SlotId` matches `default_slot_map`'s index — i.e. the game's native slot
//! order. Reordering a gear set's fields by `SlotId` is therefore both canonical
//! and provably semantics-preserving (slot keys are hash-table keys).

/// A canonical equipment slot, 0..=15, matching GearSwap's `default_slot_map`.
pub type SlotId = u8;

/// Number of equipment slots.
pub const SLOT_COUNT: usize = 16;

/// Resolve a slot name (any accepted GearSwap alias) to its canonical `SlotId`.
/// Case-insensitive. Returns `None` for anything that is not an equipment slot.
pub fn resolve(name: &str) -> Option<SlotId> {
    // Lowercase without allocating for the common ASCII case.
    let lower = name.to_ascii_lowercase();
    Some(match lower.as_str() {
        "main" => 0,
        "sub" => 1,
        "range" | "ranged" => 2,
        "ammo" => 3,
        "head" => 4,
        "body" => 5,
        "hands" => 6,
        "legs" => 7,
        "feet" => 8,
        "neck" => 9,
        "waist" => 10,
        "left_ear" | "ear1" | "learring" | "lear" => 11,
        "right_ear" | "ear2" | "rearring" | "rear" => 12,
        "left_ring" | "ring1" | "lring" => 13,
        "right_ring" | "ring2" | "rring" => 14,
        "back" => 15,
        _ => return None,
    })
}

/// The canonical (preferred) name for a slot, used by the optional
/// slot-name-normalization transform.
pub fn canonical_name(slot: SlotId) -> &'static str {
    match slot {
        0 => "main",
        1 => "sub",
        2 => "range",
        3 => "ammo",
        4 => "head",
        5 => "body",
        6 => "hands",
        7 => "legs",
        8 => "feet",
        9 => "neck",
        10 => "waist",
        11 => "left_ear",
        12 => "right_ear",
        13 => "left_ring",
        14 => "right_ring",
        15 => "back",
        _ => "?",
    }
}

/// A named canonical slot ordering. `game` is the default (`default_slot_map`
/// order); `paperdoll` matches the in-game equipment screen top-to-bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotOrder {
    Game,
    Paperdoll,
}

impl SlotOrder {
    /// The slot ids in display order. Index in this slice = rank.
    pub fn sequence(self) -> &'static [SlotId] {
        match self {
            // default_slot_map order == ascending SlotId.
            SlotOrder::Game => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            // main, sub, range, ammo, head, neck, ears, body, hands, rings, back, waist, legs, feet.
            SlotOrder::Paperdoll => &[0, 1, 2, 3, 4, 9, 11, 12, 5, 6, 13, 14, 15, 10, 7, 8],
        }
    }

    /// Rank of a slot within this ordering (lower sorts first). Slots not present
    /// in the sequence sort to the end, stably.
    pub fn rank(self, slot: SlotId) -> usize {
        self.sequence()
            .iter()
            .position(|&s| s == slot)
            .unwrap_or(SLOT_COUNT)
    }
}

impl std::str::FromStr for SlotOrder {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "game" => Ok(SlotOrder::Game),
            "paperdoll" => Ok(SlotOrder::Paperdoll),
            other => Err(format!("unknown slot order {other:?} (expected: game, paperdoll)")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_all_canonical_names() {
        for slot in 0..SLOT_COUNT as u8 {
            assert_eq!(resolve(canonical_name(slot)), Some(slot), "slot {slot}");
        }
    }

    #[test]
    fn resolves_aliases() {
        assert_eq!(resolve("ear1"), resolve("left_ear"));
        assert_eq!(resolve("ear2"), resolve("right_ear"));
        assert_eq!(resolve("ring1"), resolve("left_ring"));
        assert_eq!(resolve("ring2"), resolve("right_ring"));
        assert_eq!(resolve("ranged"), resolve("range"));
        assert_eq!(resolve("lring"), Some(13));
        assert_eq!(resolve("REAR"), Some(12)); // case-insensitive
    }

    #[test]
    fn rejects_non_slots() {
        for name in ["name", "augments", "bag", "priority", "Carbuncle", "", "ring3"] {
            assert_eq!(resolve(name), None, "{name} should not resolve");
        }
    }

    #[test]
    fn game_order_is_identity() {
        let seq = SlotOrder::Game.sequence();
        for (i, &slot) in seq.iter().enumerate() {
            assert_eq!(i as u8, slot);
        }
    }

    #[test]
    fn paperdoll_is_a_permutation() {
        let mut seen = SlotOrder::Paperdoll.sequence().to_vec();
        seen.sort();
        assert_eq!(seen, (0..16).collect::<Vec<u8>>());
    }
}
