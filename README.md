# gearswap-fmt

An opinionated formatter for [GearSwap](https://docs.windower.net/addons/gearswap/)
Lua files — `go fmt` / `terraform fmt`, but for your FFXI job files.

It does two things:

1. **GearSwap-aware normalization** (what a generic Lua formatter can't do):
   - sorts the equipment slots within every gear set into one canonical order, so
     two sets diff cleanly and you can scan them at a glance;
   - canonicalizes item-entry key order to `name, augments, bag, priority`;
   - keeps each gear slot's value on a **single line** — even a long augmented
     item that would otherwise be wrapped across many lines — so a set stays
     scannable one-slot-per-row.
2. **Lexical normalization** via [StyLua](https://github.com/JohnnyMorganz/StyLua)
   (embedded as a library — no separate install): indentation, spacing, quotes,
   trailing commas, line wrapping.

It ships as a single self-contained binary.

## Safety

Reformatting your configs must never change what they equip. gearswap-fmt is built
around that:

- **Slot reordering is provably safe** — slot keys are Lua hash-table keys, so order
  in source is irrelevant to behavior. The same holds for item-entry keys.
- **Comments are preserved**, including the ones you rely on: gear you've toggled by
  commenting out a line, inline notes, and section banners. Each comment travels with
  the slot it belongs to when slots are reordered.
- A built-in **verification harness** (`--verify`) re-parses input and output and
  checks three invariants — gear data is unchanged (order-independent,
  quote-insensitive), no comment is dropped or duplicated, and no comment is
  re-attached to a different slot. The test suite runs these over a 67-file corpus.
- Formatting is **idempotent**: running it twice changes nothing the second time.
- Files it can't parse are reported and left **untouched** — a parse error never
  aborts a batch or corrupts a file.

## Install

```sh
cargo install --path .
# or, from a checkout:
cargo build --release   # -> target/release/gearswap-fmt
```

## Usage

```sh
gearswap-fmt .                  # format every *.lua under the current dir, in place
gearswap-fmt data/BLM.lua       # format a single file in place
gearswap-fmt --check .          # exit 1 if anything is unformatted (CI gate); writes nothing
gearswap-fmt --diff data/       # print a unified diff; writes nothing
gearswap-fmt --stdout f.lua     # print formatted result to stdout
cat f.lua | gearswap-fmt -      # read stdin, write stdout
gearswap-fmt --verify .         # run the safety harness; refuse to write on any violation
```

Directory walks respect `.gitignore` (use `--no-ignore` to override).

**Exit codes:** `0` success · `1` `--check`/`--diff` found changes needed · `2`
parse or IO error.

## Configuration

Defaults are tuned to the way GearSwap files are usually written (4-space indent,
double-quoted item names, Lua 5.1). Override them with a `gearswap-fmt.toml` at your
repo root (discovered upward from each file) or with CLI flags. See
[`gearswap-fmt.toml`](gearswap-fmt.toml) for the full annotated example.

```toml
slot-order = "game"          # or "paperdoll"
item-entry-normalize = true

[stylua]
indent-type = "spaces"
indent-width = 4
quote-style = "AutoPreferDouble"
column-width = 120
```

### A note on quotes

StyLua applies one global quote rule and has no "preserve" mode, so the common
GearSwap mix of double-quoted item names and single-quoted augments can't be kept
verbatim. The default, `AutoPreferDouble`, keeps item names double-quoted and never
produces backslash escapes; the **first** run reflows some augment quotes to match.
After that it's stable. Prefer `ForceSingle` if you'd rather keep augments single.

## How it works

`parse (full_moon) → reorder slots / item keys → print → StyLua → collapse gear-value
tables onto one line`. The semantic pass runs on a lossless AST (comments preserved
as token trivia) and only ever reorders hash keys; StyLua owns all whitespace at the
normal column width (so your imperative code is formatted normally), and a final pass
re-joins each over-width gear slot onto a single line. The whole pipeline is iterated
to a fixed point so the result is idempotent.

A table is treated as a gear set only if every key is a recognized equipment slot
(all GearSwap aliases — `ear1`/`left_ear`, `ring2`/`right_ring`, `ranged`/`range`,
… — are understood). Lookup tables, `S{...}` sets, augment lists, and ordinary code
are left alone.

Item-entry key normalization applies to any table whose keys are all
`name`/`augments`/`bag`/`priority` — whether it's a slot value, a `gear.*`
definition, or a standalone table that happens to share that shape. Reordering
those keys only ever rearranges Lua hash keys, so it can't change behavior, and the
safety harness models these tables too so the change is verified, not just argued.

## Not yet implemented

- **Slot-name normalization** (rewriting `ear1` → `left_ear` etc.). Deferred because
  a set that mixes two aliases for one slot would normalize to a duplicate Lua key;
  needs a guard for that case first.
- **Augment-array sorting.** GearSwap matches augments order-independently, so it's
  legal, but order is preserved by default to stay aligned with `//gs export`.
- Custom slot orders beyond `game` and `paperdoll`.

## Development

```sh
cargo test          # unit tests + full-corpus safety/idempotency integration test
cargo clippy
```

Point `GEARSWAP_FMT_CORPUS` at a directory of real GearSwap files to run the
integration test against it; it's skipped if absent.
