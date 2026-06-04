//! gearswap-fmt: an opinionated formatter for FFXI GearSwap Lua files.
//!
//! Pipeline: full_moon parse -> GearSwap-aware semantic transforms -> lossless
//! print -> StyLua lexical pass. See the plan/README for the design.

pub mod cli;
pub mod config;
pub mod discriminator;
pub mod inline;
pub mod item_entry;
pub mod pipeline;
pub mod reorder;
pub mod slots;
pub mod verify;
pub mod visitor;

pub use config::Settings;
pub use pipeline::{format_source, FormatError};
pub use verify::{run_safety_checks, SafetyError};
