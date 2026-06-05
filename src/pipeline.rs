//! The format pipeline: parse -> semantic transforms -> lossless print -> StyLua.
//!
//! The String boundary between our full_moon pass and StyLua is deliberate: it
//! decouples our `full_moon` version from StyLua's internal one (no shared `Ast`
//! type), and lets StyLua own all whitespace/quote/comma normalization.

use full_moon::visitors::VisitorMut;

use crate::config::Settings;
use crate::inline::Inliner;
use crate::visitor::Transformer;

/// Why a single source string could not be formatted.
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    #[error("parse error: {0}")]
    Parse(String),
    #[error("stylua error: {0}")]
    Stylua(String),
}

/// Maximum whole-pipeline passes before we give up looking for a stable format.
const MAX_PASSES: usize = 8;

/// Pick the line ending to emit: Windows (CRLF) if the input is mostly CRLF, else
/// Unix (LF). Detecting is required because StyLua has no preserve mode.
fn detect_line_endings(input: &str) -> stylua_lib::LineEndings {
    let crlf = input.matches("\r\n").count();
    let bare_lf = input.matches('\n').count() - crlf;
    if crlf > bare_lf {
        stylua_lib::LineEndings::Windows
    } else {
        stylua_lib::LineEndings::Unix
    }
}

/// Format one GearSwap Lua source string. Pure: no IO.
///
/// Runs the full pipeline (parse -> semantic transforms -> print -> StyLua) to a
/// fixed point. A single pass is not idempotent: StyLua needs a second pass to
/// settle some borderline-width nested tables (keeping an over-width line inline on
/// one pass, breaking it on the next), and our comma normalization can nudge a line
/// across that threshold. Returning a fixed point of one pass makes `format_source`
/// idempotent by construction.
pub fn format_source(input: &str, settings: &Settings) -> Result<String, FormatError> {
    let mut config = settings.stylua.to_stylua_config();
    // StyLua has no "preserve" line-ending mode and defaults to LF, which would
    // silently rewrite every line of a CRLF file (the norm on Windows/Windower).
    // Match the input's dominant ending instead.
    config.line_endings = detect_line_endings(input);

    let mut current = one_pass(input, settings, &config)?;
    for _ in 1..MAX_PASSES {
        let next = one_pass(&current, settings, &config)?;
        if next == current {
            return Ok(current);
        }
        current = next;
    }
    Err(FormatError::Stylua(format!(
        "did not reach a stable format within {MAX_PASSES} passes"
    )))
}

/// One pipeline pass: parse, transform, print, lexically format once.
fn one_pass(
    input: &str,
    settings: &Settings,
    config: &stylua_lib::Config,
) -> Result<String, FormatError> {
    // 1. Parse (lossless; comments preserved as trivia).
    let ast = full_moon::parse(input).map_err(|errs| {
        let msg = errs
            .iter()
            .map(|e| e.to_string())
            .collect::<Vec<_>>()
            .join("; ");
        FormatError::Parse(msg)
    })?;

    // 2. Semantic transforms on the AST.
    let ast = Transformer::new(settings).visit_ast(ast);

    // 3. Lossless print back to source (only field order changed).
    let printed = ast.to_string();

    // 4. Lexical pass via StyLua. OutputVerification::Full re-parses StyLua's own
    //    output and errors if it altered the AST (a free safety net).
    let formatted = stylua_lib::format_code(
        &printed,
        *config,
        None,
        stylua_lib::OutputVerification::Full,
    )
    .map_err(|e| FormatError::Stylua(e.to_string()))?;

    // 5. Collapse gear-value tables (item entries + their augment arrays) back onto
    //    one line, so an over-width slot isn't scattered across many lines.
    let ast = full_moon::parse(&formatted).map_err(|errs| {
        let msg = errs.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("; ");
        FormatError::Parse(msg)
    })?;
    Ok(Inliner.visit_ast(ast).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fmt(src: &str) -> String {
        format_source(src, &Settings::default()).expect("format")
    }

    #[test]
    fn reorders_and_normalizes() {
        let out = fmt("sets.idle={feet='F',head='H',ammo='A'}\n");
        // Game order: ammo, head, feet. Quotes -> double. Spaced out.
        let ammo = out.find("ammo").unwrap();
        let head = out.find("head").unwrap();
        let feet = out.find("feet").unwrap();
        assert!(ammo < head && head < feet, "wrong order: {out}");
        assert!(out.contains("\"F\"") && out.contains("\"H\""), "quotes not normalized: {out}");
    }

    #[test]
    fn idempotent() {
        let once = fmt("sets.idle={feet='F',head='H',ammo='A'}\n");
        let twice = format_source(&once, &Settings::default()).expect("format");
        assert_eq!(once, twice, "not idempotent");
    }

    #[test]
    fn leaves_non_sets_alone() {
        // A pacts-style lookup table must not be reordered.
        let src = "pacts = { ['Garuda'] = 'Whispering Wind', ['Carbuncle'] = 'Healing Ruby' }\n";
        let out = fmt(src);
        let garuda = out.find("Garuda").unwrap();
        let carby = out.find("Carbuncle").unwrap();
        assert!(garuda < carby, "non-set was reordered: {out}");
    }

    #[test]
    fn preserves_commented_out_gear() {
        let src = "sets.x = {\n    feet = 'F',\n    head = 'H',\n    -- legs = 'L',\n}\n";
        let out = fmt(src);
        assert!(out.contains("-- legs = 'L'") || out.contains("-- legs = \"L\""), "lost commented gear: {out}");
    }
}
