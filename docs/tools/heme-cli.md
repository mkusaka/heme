# heme-cli

Command-line parsing as a library: a Rust port of Blood's `std/cli`. `hwc`, `hhash`, `hloc`, `hdiff`, `htoml` and `hfzf` use it.

## Usage

```toml
heme-cli = { path = "../heme-cli", version = "0.1.0" }
```

```rust
use heme_cli::{Attrs, Kind, ROOT, Spec};

let mut spec = Spec::new("app", "Does things").version("app 1.0");
spec.flag(ROOT, "no_color", "", "Print without color");
spec.arg(ROOT, "depth", Kind::One, Attrs::option().short("d").default("3"));
spec.arg(ROOT, "paths", Kind::Many, Attrs::positional().raw_bytes(true));

match spec.matches_bytes(&args) {
    Ok(m) => {
        let depth: u64 = m.read(ROOT, "depth")?;
        let paths = m.raw_operands(ROOT, "paths");
        let color = !m.has(ROOT, "no_color");
    }
    // `--help`, `--version`, `--completions` and mistakes.
    Err(usage) => exit(usage.report()),
}
```

| Item | Purpose |
|---|---|
| `Spec::new`, `version`, `after_help`, `usage_lines`, `wrap`, `error_style` | The program |
| `Spec::arg`, `flag`, `sub`, `sub_aliased`, `default_sub`, `hide` | Its arguments and commands |
| `Attrs`, `Options`, `Kind` | How an argument is written, and what it takes |
| `Spec::matches`, `matches_bytes`, `matches_env` | Reads words that are text, words of a process, and variables as well |
| `Spec::prescan`, `next_value_words` | A look at the command line before it is read |
| `Matches::text`, `texts`, `has`, `count`, `read`, `raw_operands`, `os_paths`, `pairs`, `groups`, `last_of`, `chosen`, `hit_arg_nos` | The values |
| `Usage`: `message`, `usage`, `code`, `kind`, `report`, `write` | What to print instead of running |
| `Matches::invalid`, `conflicts_of`, `Usage::refuse` | Errors that the program finds itself |
| `Spec::help`, `usage`, `complete`, `render_error` | The texts |
| `Value`, `ValueError`, `Toggle`, `ColorMode` | Types of values |

The name of a field is also its long option in kebab case. Help, errors and completion scripts come from the spec, so a tool needs no help or completion files.

A path that does not have to be UTF-8 needs `raw_bytes`. Every other argument is refused with `argument 2 is not valid UTF-8 (byte 4: 0xff)`.

## How it works

`scan.rs` has one state machine that says what each word means. The matcher and `prescan` both step through it, and help and errors ask the same lookup which spellings reach an argument. An option of the innermost command wins, then the commands above it, then the default commands below.

The first of `--help`, `--version` and `--completions` decides the result. Mistakes before it count, and mistakes after it do not, except for words that are not UTF-8.

## Port map

| Blood (`std/cli`) | Heme | State | Reason |
|---|---|---|---|
| `spec.blood` | `spec.rs` | same | `help`, `section` and the like are in `Attrs`, which `Arg` keeps, instead of in a second form |
| `scan.blood`: lookup, `ArgvFeed`, `argv_token`, `step_argv`, `next_value_words_bytes` | `scan.rs` | same | |
| `hits.blood` | `hits.rs` | same | One path for text and bytes. A value keeps its bytes only when it is not UTF-8 |
| `parse.blood`: `matches`, `matches_bytes`, `prescan`, `report` | `parse.rs` | same | The environment comes from a function of the caller |
| `matches.blood`, `internal/matches.blood` | `matches.rs` | same | |
| `error.blood` | `error.rs` | same | |
| `help.blood` | `help.rs`, `text.rs` | same | |
| `complete.blood`, `complete/*.blood` | `complete.rs`, `complete/*.rs` | same | |
| `lib.blood`: `Value`, readers | `value.rs` | same | |
| `internal/derive.blood`, `plan.blood`, `emit.blood`, `decode.blood`, `derive_value.blood` | none | missing | They write code from types with Blood's `@derive`. A tool declares its arguments with `Spec::arg` |
| `parse_self`, `run`, `run_as` | none | missing | They wrap a derived type. The tools know their names |
| `std.text`: display width, graphemes | `unicode-width`, `unicode-segmentation` | replaced | Help pages are the only users, and the tests compare whole pages |

## Test map

302 of Blood's 386 tests are ported, one for one, in `src/tests/`, with the same command lines and checks. `src/tests.rs` declares commands from types with a macro, so the tests read like the originals.

| Blood test file | Tests | Rust file | Ported | Not ported |
|---|---|---|---|---|
| `cli_tests.blood` | 141 | `cli.rs` | 131 | 10 |
| `cli_f32_tests.blood` | 2 | `cli.rs` | 2 | |
| `spec_tests.blood` | 57 | `spec.rs` | 57 | |
| `parse_tests.blood` | 28 | `parse.rs` | 26 | 2 |
| `help_tests.blood` | 23 | `help.rs` | 23 | |
| `error_tests.blood` | 20 | `error.rs` | 20 | |
| `complete_tests.blood` | 43 | `complete.rs` | 43 | |
| `derive_tests.blood` | 70 | | 0 | 70 |
| `internal/internal_tests.blood` | 2 | | 0 | 2 |

Not ported:

- All of `derive_tests.blood` and `internal_tests.blood`, and the eight tests "derive_command ..." and "derive_command refuses ..." of `cli_tests.blood` that look at refused types: they are about the code that `@derive` writes and refuses at compile time.
- "parse_self and run take the program name from the process's own path", "cli.run accepts inline closures with ambient services, propagates fails E, and run_as wires --version", and "env_program handles executable path edges and parse_self falls back to the derived name": the functions do not exist here.
- "an id past the u32 capacity traps instead of wrapping": an id is a `usize`.

Left out of ported tests: functions declared as commands, which are derived as well, and `OsPath` as a `Value`, since paths are bytes that `os_paths` reads. "Refined" number types of Blood are types with a `Value` of their own here.

The tests that run the completion scripts need `bash`. The parts for `zsh` and `fish` are skipped without them, as in Blood.

## Verification

- The help pages and completion scripts of the six tools equal the files that were compared with the original tools before the move.
- Random command lines gave the same exit code and output as the original tools: 1,500 for hfzf, 1,000 for hloc, 3,000 for htoml, 2,000 for hwc, 2,000 for hdiff, 1,200 for hhash. For htoml the version number was made equal first.
- Not checked: execution on Linux.
