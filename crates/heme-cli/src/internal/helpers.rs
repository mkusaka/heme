//! `std/cli/internal/helpers.blood`.
use crate::*;

/// Compile-time attribute schema accepted inside `@cli.Command(...)` on a command header, fields
/// and enum variants. Every key is a `bool`, `u8` or `str`, so a header, field or variant names
/// it directly and `std.meta` validates the key and type before `cli.internal.derive_command`
/// runs.
///
/// Command header (type-level `@cli.Command(...)` of a struct or enum only):
/// - `name`: root program name (default: the type name in acronym-aware kebab case; explicit
///   `""` falls back to the default).
/// - `about`: root about line (default: the first line of the type's doc comment, or `""` for
///   an option-group enum or when a `root: true` variant carries its own help so the default
///   action's help wins; explicit `""` falls back to the default).
/// - `version`: version line printed by `-V` / `--version`.
/// - `after_help`: text emitted verbatim on all three root help tiers (`-h`, `--help`,
///   `--help-all`), separated by a leading blank line, terminated with `\n` when absent, and
///   placed before the `Run '<cmd> --help'` / `--help-all` tier tip.
///
/// Role, cardinality and value shape:
/// - `positional`: a positional argument, not an option.
/// - `root`: on an enum variant, makes it the command's default action when no subcommand is named.
/// - `flag`: on an enum variant, an option-group arm of the parent command.
/// - `count`: repeatable flag counting occurrences into `u8`, `u16`, `u32` or `u64` (saturating).
/// - `last_wins`: allow repeating a single-value option (`-n 1 -n 2`), keeping the last value.
/// - `exclusive`: on an option-group field, a second hit is [[cli.Usage]] conflict.
/// - `arity`: number of argv tokens consumed per option occurrence (`2` for `--arg KEY VALUE`).
/// - `default_missing`: optional-value switch text: `--verify` reads this, `--verify=full` reads
///   `"full"`, and a separate following word is never consumed.
/// - `delimiter`: split every value token on this text (`","`) before reading it.
///
/// Spellings, negation and macros:
/// - `short` / `long`: one-character short flag (`-d`) / option name (default kebab-case field).
/// - `alias`: other names an option, flag, count or subcommand answers to (space-separated). A
///   leading `+` or `-` makes it an exact token: `alias: "+i -safe"`.
/// - `negatable`: on a `bool` or `cli.Toggle` flag, also accepts `--no-<long>` setting it false.
/// - `negate`: extra negation spellings for one argument (`"-N, --no-line-number"`); on an option
///   a negation resets it to its declared initializer.
/// - `negate_help`: non-empty gives the negation its own `--help` row; `"hidden"` adds none.
/// - `expand`: inline shorthand expanded where the flag is hit
///   (`"--color=always --heading --line-number"`).
///
/// Scanning, relations and environment:
/// - `allow_hyphen_values`: a positional accepts `-7`, `-.a` or `-foo` without `--`.
/// - `trailing_var_arg`: a final repeated positional stops option scanning at its first operand
///   without marking later operands `after_double_dash` (only a literal `--` does).
/// - `prescan`: tracked by [[cli.prescan]] before config-file splicing (`--no-config`, `--config`).
/// - `early_exit`: an informational flag (`--type-list`) that skips the missing-argument checks.
/// - `env`: environment fallback read into [[cli.Matches.env_vals]] at the process entry points
///   (`argv` > `env` > the field's own initializer).
/// - `require`: space-separated sibling fields this argument needs when hit.
/// - `conflicts`: space-separated sibling fields this argument cannot be combined with.
///
/// Documentation, help tiers and completions:
/// - `section`: section heading in declaration order (`""` = `Options` / `Commands`).
/// - `help`: line shown in `--help` (overrides the first paragraph of the doc comment).
/// - `default`: text read as if it had been given (including `""` for an empty default).
/// - `value_name`: placeholder in usage/help/errors (default uppercase field name; for multi-arity
///   options, space-separated names such as `"KEY VALUE"` render as `<KEY> <VALUE>`).
/// - `hidden`: omitted from `-h`, `--help`, offered shell completions, and typo suggestions
///   (still recognized when typed); shown by `--help-all` and `man`.
/// - `short_help`: shown by `-h` (false defers the row to `--help` / `--help-all`).
/// - `complete`: `""` (from the `Value` type), `"files"`, `"dirs"`, `"none"`, or words.
///
/// `cli.internal.derive_command` validates mutually exclusive keys and lowers each field into a
/// typed [[cli.ArgRole]] plus [[cli.ArgOptions]] on [[cli.Attrs]].
#[derive(Clone, Debug)]
pub struct CommandAttrs {
    // Command header (type-level only)
    pub name: Str,
    pub about: Str,
    pub version: Str,
    pub after_help: Str,
    // Role and cardinality
    pub positional: bool,
    pub root: bool,
    pub flag: bool,
    pub count: bool,
    pub last_wins: bool,
    pub exclusive: bool,
    pub arity: u8,
    pub default_missing: Str,
    pub delimiter: Str,
    // Spellings, negation and macros
    pub short: Str,
    pub long: Str,
    pub alias: Str,
    pub negatable: bool,
    pub negate: Str,
    pub negate_help: Str,
    pub expand: Str,
    // Scanning, relations, prescan and early exit
    pub allow_hyphen_values: bool,
    pub allow_non_letter_hyphens: bool,
    pub trailing_var_arg: bool,
    pub prescan: bool,
    pub early_exit: bool,
    pub env: Str,
    pub require: Str,
    pub conflicts: Str,
    // Documentation, help tiers and completions
    pub section: Str,
    pub help: Str,
    pub default: Str,
    pub value_name: Str,
    pub hidden: bool,
    pub short_help: bool,
    pub complete: Str,
}

/// Compile-time attribute schema accepted inside `@cli.Value(...)` on the unit variants of an
/// enum deriving `@derive(cli.Value)`.
#[derive(Clone, Debug)]
pub struct ValueAttrs {
    /// Primary spelling (default: the variant name in acronym-aware kebab case).
    pub name: Str,
    /// Space-separated accepted aliases (`"yes ansi"`).
    pub alias: Str,
    /// ASCII case-insensitive match.
    pub case_insensitive: bool,
    /// Accepted when read, omitted from completions and the expected list.
    pub hidden: bool,
}

/// The text up to its first line break (what `-h` prints for one row), handling CRLF.
pub fn first_line(text: &str) -> Str {
    let parts: Pair = rt::text::split_once(text, "\n").unwrap_or_else(|_| Pair {
        before: rt::owned(&text),
        after: Str::new(),
    });
    let line = &parts.before;
    let lb = line.as_bytes();
    if !lb.is_empty() && lb[lb.len() - 1] == b'\r' {
        return Str::from(&line[..(lb.len() as u64 - 1) as usize]);
    }
    rt::owned(&line)
}

/// Whether `alias` carries a leading `+` or `-`, making it an exact argv token (`+i`, `-safe`)
/// rather than a bare long name matched under `--`.
pub fn is_exact_alias(alias: &str) -> bool {
    alias.starts_with("+") || alias.starts_with("-")
}

/// `name` in kebab case, acronym-aware: `noColor`, `no_color` and `no-color` all become
/// `no-color`, and a run of capitals ends where a lowercase starts, so `HTTPServer` is
/// `http-server` (not `h-t-t-p-server`) and `Utf16Be` is `utf16-be`.
pub fn kebab_name(name: &str) -> Str {
    let n: u64 = name.len() as u64;
    if n == 0 {
        return Str::new();
    }
    let bs = name.as_bytes();
    let mut prev_dash: bool = true;
    let clean: bool = 'find_1: {
        for k in 0..n {
            let c: u8 = bs[k as usize];
            if c == b'_' || (c >= b'A' && c <= b'Z') {
                break 'find_1 false;
            } else if c == b'-' {
                if prev_dash {
                    break 'find_1 false;
                }
                prev_dash = true;
            } else {
                prev_dash = false;
            }
        }
        true
    };
    if clean {
        return rt::owned(&name);
    }
    let mut out: Str = if n > 20 {
        Str::with_capacity((n + 4) as usize)
    } else {
        Str::new()
    };
    let mut i: u64 = 0;
    let mut prev_lower: bool = false;
    let mut last_dash: bool = false;
    while i < n {
        let c: u8 = bs[i as usize];
        if c == b'_' || c == b'-' {
            if !out.is_empty() && !last_dash {
                rt::text::push_byte(&mut out, b'-');
                last_dash = true;
            }
            prev_lower = false;
            i += 1;
        } else if c >= b'A' && c <= b'Z' {
            let next: u8 = if i + 1 < n { bs[(i + 1) as usize] } else { 0 };
            let next_lower: bool = (next >= b'a' && next <= b'z') || next >= 128;
            if !out.is_empty() && !last_dash && (prev_lower || next_lower) {
                rt::text::push_byte(&mut out, b'-');
            }
            rt::text::push_byte(&mut out, c + 32);
            last_dash = false;
            prev_lower = false;
            i += 1;
        } else if c >= 128 {
            // One whole UTF-8 scalar, byte for byte: `push_byte` refuses every byte at or past
            // 128 because no prefix of a multi-byte scalar is a string, so a name like "café"
            // would trap. The scalar is a letter to the kebab rule, so it counts as lower case
            // (`caféHTTP` is `café-http`); its bytes are copied unchanged, never case-folded.
            let d: Decoded = rt::text::decode_char(name, i);
            out.push_str(&name[i as usize..(i + d.len) as usize]);
            last_dash = false;
            prev_lower = true;
            i += d.len;
        } else {
            rt::text::push_byte(&mut out, c);
            last_dash = false;
            prev_lower = (c >= b'a' && c <= b'z') || (c >= b'0' && c <= b'9');
            i += 1;
        }
    }
    out
}

/// The last of `texts`: a value given twice takes the second (`matches` refuses duplicates for
/// single-value options unless `last_wins` is set).
pub fn last(texts: &Vec<Str>) -> Str {
    let n: u64 = texts.len() as u64;
    if n == 0 {
        Str::new()
    } else {
        texts[(n - 1) as usize].clone()
    }
}

/// Number of argv tokens one occurrence of argument `a` consumes (1 unless it is a multi-arity
/// option).
pub fn arg_arity(a: &Arg) -> u64 {
    match &a.form {
        ArgForm::Option { arity, .. } => {
            if *arity == 0 {
                1
            } else {
                *arity as u64
            }
        }
        _ => 1,
    }
}
