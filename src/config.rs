//! Configuration: the resolved `Settings` that drive a format run, plus the
//! on-disk `gearswap-fmt.toml` schema and its merge with CLI overrides.
//!
//! Defaults are grounded in the real corpus: 4-space indent, Lua 5.1 syntax,
//! `AutoPreferDouble` quotes, augment-sort and slot-normalize off.

use serde::Deserialize;

use crate::slots::SlotOrder;

/// Fully-resolved settings for a format run.
#[derive(Debug, Clone)]
pub struct Settings {
    /// Canonical slot ordering used by the reorder transform.
    pub slot_order: SlotOrder,
    /// Reorder item-entry keys into `[name, augments, bag, priority]`.
    pub item_entry_normalize: bool,
    /// Settings passed through to the StyLua lexical pass.
    pub stylua: StyluaSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            slot_order: SlotOrder::Game,
            item_entry_normalize: true,
            stylua: StyluaSettings::default(),
        }
    }
}

/// The subset of StyLua's configuration we expose.
#[derive(Debug, Clone)]
pub struct StyluaSettings {
    pub indent_type: IndentType,
    pub indent_width: usize,
    pub quote_style: QuoteStyle,
    pub column_width: usize,
}

impl Default for StyluaSettings {
    fn default() -> Self {
        StyluaSettings {
            indent_type: IndentType::Spaces,
            indent_width: 4,
            quote_style: QuoteStyle::AutoPreferDouble,
            column_width: 120,
        }
    }
}

impl StyluaSettings {
    /// Build the concrete `stylua_lib::Config` for this run.
    pub fn to_stylua_config(&self) -> stylua_lib::Config {
        stylua_lib::Config {
            syntax: stylua_lib::LuaVersion::Lua51, // GearSwap runs on Windower Lua 5.1
            indent_type: self.indent_type.into(),
            indent_width: self.indent_width,
            quote_style: self.quote_style.into(),
            column_width: self.column_width,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IndentType {
    Tabs,
    Spaces,
}

impl From<IndentType> for stylua_lib::IndentType {
    fn from(i: IndentType) -> Self {
        match i {
            IndentType::Tabs => stylua_lib::IndentType::Tabs,
            IndentType::Spaces => stylua_lib::IndentType::Spaces,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum QuoteStyle {
    AutoPreferDouble,
    AutoPreferSingle,
    ForceDouble,
    ForceSingle,
}

impl From<QuoteStyle> for stylua_lib::QuoteStyle {
    fn from(q: QuoteStyle) -> Self {
        match q {
            QuoteStyle::AutoPreferDouble => stylua_lib::QuoteStyle::AutoPreferDouble,
            QuoteStyle::AutoPreferSingle => stylua_lib::QuoteStyle::AutoPreferSingle,
            QuoteStyle::ForceDouble => stylua_lib::QuoteStyle::ForceDouble,
            QuoteStyle::ForceSingle => stylua_lib::QuoteStyle::ForceSingle,
        }
    }
}

/// On-disk `gearswap-fmt.toml`. Every field optional; unset falls back to default.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct FileConfig {
    pub slot_order: Option<String>,
    pub item_entry_normalize: Option<bool>,
    #[serde(default)]
    pub stylua: StyluaFileConfig,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct StyluaFileConfig {
    pub indent_type: Option<IndentType>,
    pub indent_width: Option<usize>,
    pub quote_style: Option<QuoteStyle>,
    pub column_width: Option<usize>,
}

impl FileConfig {
    /// Parse a `gearswap-fmt.toml` string.
    pub fn from_toml(s: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(s)
    }

    /// Apply this file config onto `settings`, overriding only the fields it sets.
    pub fn apply_to(&self, settings: &mut Settings) -> Result<(), String> {
        if let Some(order) = &self.slot_order {
            settings.slot_order = order.parse()?;
        }
        if let Some(v) = self.item_entry_normalize {
            settings.item_entry_normalize = v;
        }
        if let Some(v) = self.stylua.indent_type {
            settings.stylua.indent_type = v;
        }
        if let Some(v) = self.stylua.indent_width {
            settings.stylua.indent_width = v;
        }
        if let Some(v) = self.stylua.quote_style {
            settings.stylua.quote_style = v;
        }
        if let Some(v) = self.stylua.column_width {
            settings.stylua.column_width = v;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_corpus() {
        let s = Settings::default();
        assert_eq!(s.slot_order, SlotOrder::Game);
        assert_eq!(s.stylua.indent_width, 4);
        assert_eq!(s.stylua.indent_type, IndentType::Spaces);
        assert_eq!(s.stylua.quote_style, QuoteStyle::AutoPreferDouble);
    }

    #[test]
    fn toml_overrides_apply() {
        let toml = r#"
slot-order = "paperdoll"
item-entry-normalize = false
[stylua]
indent-type = "tabs"
indent-width = 2
quote-style = "ForceSingle"
"#;
        let fc = FileConfig::from_toml(toml).expect("parse toml");
        let mut s = Settings::default();
        fc.apply_to(&mut s).expect("apply");
        assert_eq!(s.slot_order, SlotOrder::Paperdoll);
        assert!(!s.item_entry_normalize);
        assert_eq!(s.stylua.indent_type, IndentType::Tabs);
        assert_eq!(s.stylua.indent_width, 2);
        assert_eq!(s.stylua.quote_style, QuoteStyle::ForceSingle);
    }

    #[test]
    fn empty_toml_is_defaults() {
        let fc = FileConfig::from_toml("").expect("parse");
        let mut s = Settings::default();
        fc.apply_to(&mut s).expect("apply");
        assert_eq!(s.slot_order, SlotOrder::Game);
        assert!(s.item_entry_normalize);
    }
}
