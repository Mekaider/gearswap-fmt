//! Command-line interface, modeled on `go fmt` / `terraform fmt`.

use std::collections::HashMap;
use std::io::{IsTerminal, Read};
use std::path::{Path, PathBuf};

use clap::Parser;
use ignore::WalkBuilder;

use crate::config::{FileConfig, IndentType, QuoteStyle, Settings};
use crate::{format_source, run_safety_checks};

#[derive(Parser, Debug)]
#[command(
    name = "gearswap-fmt",
    version,
    about = "An opinionated formatter for FFXI GearSwap Lua files."
)]
pub struct Cli {
    /// Files or directories to format (recursive over *.lua). Defaults to ".".
    /// Use "-" to read from stdin and write to stdout.
    paths: Vec<PathBuf>,

    /// Exit non-zero if any file is not already formatted; write nothing.
    #[arg(long, conflicts_with_all = ["diff", "stdout"])]
    check: bool,

    /// Print a unified diff of the changes; write nothing.
    #[arg(long, conflicts_with_all = ["check", "stdout"])]
    diff: bool,

    /// Print the formatted result to stdout; write nothing.
    #[arg(long, conflicts_with_all = ["check", "diff"])]
    stdout: bool,

    /// Run the safety harness on each file; refuse to write (and fail) on violation.
    #[arg(long)]
    verify: bool,

    /// Explicit gearswap-fmt.toml (otherwise discovered upward from each path).
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,

    /// Canonical slot order: game (default) or paperdoll.
    #[arg(long, value_name = "ORDER")]
    slot_order: Option<String>,

    /// Do not reorder keys within item tables (name/augments/bag/priority).
    #[arg(long)]
    no_item_entry_normalize: bool,

    /// StyLua indent width.
    #[arg(long, value_name = "N")]
    indent_width: Option<usize>,

    /// StyLua indent type: spaces (default) or tabs.
    #[arg(long, value_name = "TYPE")]
    indent_type: Option<String>,

    /// StyLua quote style: AutoPreferDouble (default), AutoPreferSingle, ForceDouble, ForceSingle.
    #[arg(long, value_name = "STYLE")]
    quote_style: Option<String>,

    /// Do not respect .gitignore when walking directories.
    #[arg(long)]
    no_ignore: bool,

    /// Suppress the list of changed files.
    #[arg(short, long)]
    quiet: bool,
}

/// Process outcome, mapped to an exit code. `needs_format` is only set by the
/// CI-gate modes (`--check`, `--diff`); in-place and stdout formatting succeed
/// with exit 0 even when they change files.
#[derive(Default)]
struct Outcome {
    needs_format: bool,
    error: bool,
}

impl Outcome {
    fn exit_code(&self) -> i32 {
        if self.error {
            2
        } else if self.needs_format {
            1
        } else {
            0
        }
    }
    fn merge(&mut self, other: Outcome) {
        self.needs_format |= other.needs_format;
        self.error |= other.error;
    }
}

/// Run the CLI. Returns the process exit code.
pub fn run() -> i32 {
    let cli = Cli::parse();
    match run_inner(&cli) {
        Ok(outcome) => outcome.exit_code(),
        Err(msg) => {
            eprintln!("gearswap-fmt: {msg}");
            2
        }
    }
}

fn run_inner(cli: &Cli) -> Result<Outcome, String> {
    // stdin mode: explicit "-", or no paths with piped stdin.
    let stdin_mode = cli.paths.iter().any(|p| p.as_os_str() == "-")
        || (cli.paths.is_empty() && !std::io::stdin().is_terminal());
    if stdin_mode {
        return run_stdin(cli);
    }

    let paths: Vec<PathBuf> = if cli.paths.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        cli.paths.clone()
    };

    // Cache resolved settings per directory — config discovery (ancestor walk +
    // canonicalize + TOML parse) is identical for every file in the same folder.
    let mut cache: HashMap<PathBuf, Settings> = HashMap::new();
    let mut outcome = Outcome::default();
    for root in &paths {
        for file in collect_lua_files(root, cli.no_ignore) {
            let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
            let settings = match cache.get(&dir) {
                Some(s) => s.clone(),
                None => {
                    let s = resolve_settings(cli, &file)?;
                    cache.insert(dir, s.clone());
                    s
                }
            };
            outcome.merge(process_file(cli, &file, &settings));
        }
    }
    Ok(outcome)
}

fn run_stdin(cli: &Cli) -> Result<Outcome, String> {
    let mut src = String::new();
    std::io::stdin()
        .read_to_string(&mut src)
        .map_err(|e| format!("reading stdin: {e}"))?;
    let settings = resolve_settings(cli, Path::new("."))?;
    match format_source(&src, &settings) {
        Ok(out) => {
            if cli.verify {
                if let Err(e) = run_safety_checks(&src, &out) {
                    return Err(format!("<stdin>: safety check failed: {e}"));
                }
            }
            if cli.check {
                return Ok(Outcome { needs_format: out != src, error: false });
            }
            if cli.diff {
                if out != src {
                    print!("{}", unified_diff("<stdin>", &src, &out));
                }
                return Ok(Outcome { needs_format: out != src, error: false });
            }
            // Default and --stdout both write the formatted result to stdout.
            print!("{out}");
            Ok(Outcome::default())
        }
        Err(e) => Err(format!("<stdin>: {e}")),
    }
}

fn process_file(cli: &Cli, file: &Path, settings: &Settings) -> Outcome {
    let src = match std::fs::read_to_string(file) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("gearswap-fmt: {}: read error: {e}", file.display());
            return Outcome { needs_format: false, error: true };
        }
    };

    let formatted = match format_source(&src, settings) {
        Ok(out) => out,
        Err(e) => {
            // Pass-through policy: report, leave the file untouched, don't abort the batch.
            eprintln!("gearswap-fmt: {}: {e}", file.display());
            return Outcome { needs_format: false, error: true };
        }
    };

    if cli.verify {
        if let Err(e) = run_safety_checks(&src, &formatted) {
            eprintln!("gearswap-fmt: {}: SAFETY CHECK FAILED, not writing:\n{e}", file.display());
            return Outcome { needs_format: false, error: true };
        }
    }

    let differs = formatted != src;

    if cli.diff {
        if differs {
            print!("{}", unified_diff(&file.display().to_string(), &src, &formatted));
        }
        return Outcome { needs_format: differs, error: false };
    }
    if cli.stdout {
        print!("{formatted}");
        return Outcome::default();
    }
    if cli.check {
        if differs && !cli.quiet {
            println!("{}", file.display());
        }
        return Outcome { needs_format: differs, error: false };
    }

    // Default: write in place if changed (exit 0 on success).
    if differs {
        if let Err(e) = std::fs::write(file, &formatted) {
            eprintln!("gearswap-fmt: {}: write error: {e}", file.display());
            return Outcome { needs_format: false, error: true };
        }
        if !cli.quiet {
            println!("{}", file.display());
        }
    }
    Outcome::default()
}

fn collect_lua_files(root: &Path, no_ignore: bool) -> Vec<PathBuf> {
    if root.is_file() {
        return vec![root.to_path_buf()];
    }
    let mut files = Vec::new();
    let walker = WalkBuilder::new(root)
        .standard_filters(!no_ignore)
        .build();
    for result in walker.flatten() {
        let path = result.path();
        if path.is_file() && path.extension().is_some_and(|e| e == "lua") {
            files.push(path.to_path_buf());
        }
    }
    files.sort();
    files
}

/// Resolve settings: defaults <- discovered/explicit toml <- CLI overrides.
fn resolve_settings(cli: &Cli, near: &Path) -> Result<Settings, String> {
    let mut settings = Settings::default();

    let config_path = match &cli.config {
        Some(p) => Some(p.clone()),
        None => discover_config(near),
    };
    if let Some(path) = config_path {
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("reading {}: {e}", path.display()))?;
        let fc = FileConfig::from_toml(&text)
            .map_err(|e| format!("parsing {}: {e}", path.display()))?;
        fc.apply_to(&mut settings).map_err(|e| format!("{}: {e}", path.display()))?;
    }

    // CLI overrides (highest precedence).
    if let Some(order) = &cli.slot_order {
        settings.slot_order = order.parse()?;
    }
    if cli.no_item_entry_normalize {
        settings.item_entry_normalize = false;
    }
    if let Some(w) = cli.indent_width {
        settings.stylua.indent_width = w;
    }
    if let Some(t) = &cli.indent_type {
        settings.stylua.indent_type = match t.to_ascii_lowercase().as_str() {
            "spaces" => IndentType::Spaces,
            "tabs" => IndentType::Tabs,
            other => return Err(format!("unknown indent-type {other:?} (spaces|tabs)")),
        };
    }
    if let Some(q) = &cli.quote_style {
        settings.stylua.quote_style = match q.as_str() {
            "AutoPreferDouble" => QuoteStyle::AutoPreferDouble,
            "AutoPreferSingle" => QuoteStyle::AutoPreferSingle,
            "ForceDouble" => QuoteStyle::ForceDouble,
            "ForceSingle" => QuoteStyle::ForceSingle,
            other => return Err(format!("unknown quote-style {other:?}")),
        };
    }
    Ok(settings)
}

/// Walk up from `near` looking for a `gearswap-fmt.toml`.
fn discover_config(near: &Path) -> Option<PathBuf> {
    let start = if near.is_file() {
        near.parent()?.to_path_buf()
    } else {
        near.to_path_buf()
    };
    let abs = std::fs::canonicalize(&start).unwrap_or(start);
    for dir in abs.ancestors() {
        let candidate = dir.join("gearswap-fmt.toml");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn unified_diff(name: &str, before: &str, after: &str) -> String {
    similar::TextDiff::from_lines(before, after)
        .unified_diff()
        .header(&format!("a/{name}"), &format!("b/{name}"))
        .to_string()
}
