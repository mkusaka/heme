//! `std/cli/lib.blood`.
use crate::*;

/// A command's root header: its program name, about line, version text and after-help text.
/// `@derive(cli.Command)` populates it from type-level `@cli.Command(name: ..., about: ..., version: ..., after_help: ...)` (see [[cli.Command]] for fallback and root help-tier rules).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub name: Str,
    pub about: Str,
    pub version: Str,
    pub after_help: Str,
}
rt::shown_piece!(Header);
impl std::fmt::Display for Header {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Header {{ name: {}, about: {}, version: {}, after_help: {} }}",
            self.name, self.about, self.version, self.after_help
        )
    }
}

/// An opaque id for a command in a [[cli.Spec]] (the root is [[cli.ROOT_CMD]]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CmdId {
    pub(crate) id: u32,
}
rt::shown_piece!(CmdId);
impl std::fmt::Display for CmdId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CmdId {{ id: {} }}", self.id)
    }
}
impl rt::Hash for CmdId {
    fn hash(&self) -> u64 {
        (0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.id)).wrapping_mul(0x0000_0100_0000_01b3)
    }
}

/// An opaque id for one field of one command in a [[cli.Spec]].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArgId {
    pub(crate) id: u32,
}
rt::shown_piece!(ArgId);
impl std::fmt::Display for ArgId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ArgId {{ id: {} }}", self.id)
    }
}
impl rt::Hash for ArgId {
    fn hash(&self) -> u64 {
        (0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.id)).wrapping_mul(0x0000_0100_0000_01b3)
    }
}

/// The root command every spec starts with.
pub const ROOT_CMD: CmdId = CmdId { id: 0 };

/// Runtime form of the v2 `@cli.Command(...)` keys that are not spellings: the matcher reads
/// them from [[cli.Arg.opts]]. Every field is empty/false unless the attribute said otherwise.
#[derive(Clone, Debug)]
pub struct ArgOptions {
    /// Optional-value switch text (`--verify` reads this, `--verify=x` reads `"x"`).
    pub default_missing: Str,
    /// Split every value token on this text before reading it.
    pub delimiter: Str,
    /// Exact negation tokens (`-N`, `--no-line-number`), without the leading dashes removed.
    pub negate: Vec<Str>,
    /// Tokens this flag expands to where it is hit.
    pub expand: Vec<Str>,
    /// A positional accepts hyphen-leading tokens no option claims.
    pub allow_hyphen_values: bool,
    /// A positional accepts ASCII hyphen-leading tokens whose second byte is not an ASCII letter
    /// or `-` (such as `-1`, `-.a`, `-$x`), while still rejecting unknown `-z` / `--foo` flags.
    pub allow_non_letter_hyphens: bool,
    /// A repeated positional stops option scanning at its first operand without marking later
    /// operands `after_double_dash` (only a literal `--` does).
    pub trailing_var_arg: bool,
    /// `cli.prescan` records this argument.
    pub prescan: bool,
    /// Presence skips the missing-argument checks.
    pub early_exit: bool,
    /// Sibling fields this argument requires when hit.
    pub require: Vec<Str>,
    /// Sibling fields this argument cannot be combined with.
    pub conflicts: Vec<Str>,
    /// Environment fallback variable (sampled into [[cli.Matches.env_vals]]).
    pub env: Str,
    /// Preserves raw OS-byte tokens in [[cli.matches_bytes]] on POSIX without UTF-8 validation
    /// (set automatically for [[std.path.OsPath]] and [[cli.RawOperand]] fields).
    pub raw_bytes: bool,
    /// Preserves raw OS bytes on the second token of a 2-arity `(str, std.path.OsPath)` option
    /// on POSIX while still validating the first token (`str`) as strict UTF-8.
    pub raw_pair_value: bool,
}

/// What role an argument plays on a command. Illegal combinations (such as a positional with
/// `short`/`long`/`count`/`negatable`/`arity`, a count flag with `last_wins`/`negatable`/
/// `default`/`value_name`, or a flag with `arity`/`value_name`) cannot be constructed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArgRole {
    Option {
        short: Str,
        long: Str,
        aliases: Vec<Str>,
        last_wins: bool,
        arity: u8,
        value_name: Str,
        default: Option<Str>,
    },
    Flag {
        short: Str,
        long: Str,
        aliases: Vec<Str>,
        negatable: bool,
        default: Option<Str>,
    },
    Count {
        short: Str,
        long: Str,
        aliases: Vec<Str>,
    },
    Positional {
        value_name: Str,
        default: Option<Str>,
    },
}
rt::shown_piece!(ArgRole);
impl std::fmt::Display for ArgRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArgRole::Option {
                short: v0,
                long: v1,
                aliases: v2,
                last_wins: v3,
                arity: v4,
                value_name: v5,
                default: v6,
            } => write!(
                f,
                "ArgRole.Option {{ short: {}, long: {}, aliases: {}, last_wins: {}, arity: {}, value_name: {}, default: {} }}",
                v0,
                v1,
                rt::Shown(v2),
                v3,
                v4,
                v5,
                rt::Shown(v6)
            ),
            ArgRole::Flag {
                short: v0,
                long: v1,
                aliases: v2,
                negatable: v3,
                default: v4,
            } => write!(
                f,
                "ArgRole.Flag {{ short: {}, long: {}, aliases: {}, negatable: {}, default: {} }}",
                v0,
                v1,
                rt::Shown(v2),
                v3,
                rt::Shown(v4)
            ),
            ArgRole::Count {
                short: v0,
                long: v1,
                aliases: v2,
            } => write!(
                f,
                "ArgRole.Count {{ short: {}, long: {}, aliases: {} }}",
                v0,
                v1,
                rt::Shown(v2)
            ),
            ArgRole::Positional {
                value_name: v0,
                default: v1,
            } => write!(
                f,
                "ArgRole.Positional {{ value_name: {}, default: {} }}",
                v0,
                rt::Shown(v1)
            ),
        }
    }
}

/// Argument metadata passed to [[cli.arg]]: its [[cli.ArgRole]], its help line, and the matcher
/// keys [[cli.ArgOptions]] carries.
#[derive(Clone, Debug)]
pub struct Attrs {
    pub role: ArgRole,
    pub help: Str,
    pub opts: ArgOptions,
    /// Section heading the argument is listed under (`""` = `Arguments` / `Options`).
    pub section: Str,
    /// Omitted from `-h`, `--help`, offered shell completions, and typo suggestions (still
    /// recognized when typed); shown by `--help-all` and `man`.
    pub hidden: bool,
    /// Whether `-h` lists the argument at all (`false` defers its row to `--help`).
    pub short_help: bool,
    /// What a shell should offer as the value (`""` uses the type's `choices()`).
    pub complete: Str,
    /// The spellings the value type accepts, which help lists and completions offer.
    pub choices: Vec<Str>,
}

/// How many times an argument takes a value: never (a flag or `--flag=true|false` toggle),
/// exactly once, at most once, or any number of times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Flag,
    Toggle,
    One,
    Maybe,
    Many,
}
rt::shown_piece!(Kind);
impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Kind::Flag => f.write_str("Kind.Flag"),
            Kind::Toggle => f.write_str("Kind.Toggle"),
            Kind::One => f.write_str("Kind.One"),
            Kind::Maybe => f.write_str("Kind.Maybe"),
            Kind::Many => f.write_str("Kind.Many"),
        }
    }
}

/// One positional argument carrying lossless OS bytes ([[std.path.OsPath]]) and whether it
/// appeared after a literal `--`, so a file tool keeps non-UTF-8 paths and tells `-` (stdin)
/// from `-- -` (a literal file named `-`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawOperand {
    /// The operand's raw bytes.
    pub path: OsPath,
    /// Whether the operand appeared after a literal `--` (not merely after `trailing_var_arg`
    /// stopped option scanning).
    pub after_double_dash: bool,
}
rt::shown_piece!(RawOperand);
impl std::fmt::Display for RawOperand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "RawOperand {{ path: {}, after_double_dash: {} }}",
            rt::Shown(&self.path),
            self.after_double_dash
        )
    }
}

impl RawOperand {
    /// Whether `op` is a bare `-` before a literal `--` (the POSIX stdin/stdout convention).
    pub fn is_stdin(&self) -> bool {
        !self.after_double_dash && self.path.eq_bytes(b"-")
    }
}

/// Why a value's text doesn't read: the text, what was expected instead, and, when they differ,
/// the domain diagnostic to print verbatim (`"unknown encoding 'x'"`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueError {
    /// The text that failed.
    pub text: Str,
    /// What the argument wanted (`"a number"`).
    pub expected: Str,
    /// A domain diagnostic, printed instead of `expected` when non-empty.
    pub detail: Str,
}
rt::shown_piece!(ValueError);
impl std::fmt::Display for ValueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ValueError {{ text: {}, expected: {}, detail: {} }}",
            self.text, self.expected, self.detail
        )
    }
}

/// A type an argument's text reads as. `kind` says how many values it takes, `read` gets every
/// text given for it in order (none for an absent `Maybe`, `Many` or flag), and `choices` lists
/// the spellings a reader may type (`[]` when the type takes free text), which `--help` prints as
/// `[possible values: …]` and completions offer. Deriving `cli.Value` on a unit-variant enum `T`
/// also emits `T.parse(text: str) -> T fails { cli.ValueError }` alongside the impl.
///
/// `@cli.Value(...)` on a unit variant accepts:
/// - `name`: primary spelling (default: the variant name in kebab case).
/// - `alias`: space-separated aliases.
/// - `case_insensitive`: ASCII case-insensitive match.
/// - `hidden`: accepted when read, omitted from completions and expected values.
pub trait Value: Sized {
    fn kind() -> Kind;
    fn read(texts: Vec<Str>) -> Result<Self, ValueError>;
    fn choices() -> Vec<Str>;
}

/// Why parsing stopped, as data: the help tier `-h`/`--help`/`--help-all` asked for (`code` 0),
/// `--version` (`code` 0), the shell `--completions` asked for (`code` 0), or the [[cli.ParseError]]
/// that refused the line (`code` 2). The payload says what happened, so a caller never re-words a
/// message and every renderer reads the same facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsageKind {
    /// `-h` (`Short`), `--help` (`Long`) or `--help-all` (`All`); `message` is the page.
    Help(HelpLevel),
    /// `-V` or `--version`; `message` is the version line.
    Version,
    /// `--completions <SHELL>`; `message` is the script and `spec` is the tree it completes.
    Completion(Shell),
    /// A refused command line, rendered from `err` against `spec` in `spec.error_style`.
    Error(ParseError),
}
rt::shown_piece!(UsageKind);
impl std::fmt::Display for UsageKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UsageKind::Help(v0) => write!(f, "UsageKind.Help {{ level: {} }}", v0),
            UsageKind::Version => f.write_str("UsageKind.Version"),
            UsageKind::Completion(v0) => write!(f, "UsageKind.Completion {{ shell: {} }}", v0),
            UsageKind::Error(v0) => write!(f, "UsageKind.Error {{ err: {} }}", v0),
        }
    }
}

/// Why parsing stopped. `message` is what the outcome prints: the help page, the version line,
/// the completion script, or the [[cli.render_error]] block of a refused line (rendered once,
/// when the line was refused). `usage` is the usage line of the command it happened in, and
/// `kind` carries the structured outcome, so a caller branches on facts instead of prose.
#[derive(Clone, Debug)]
pub struct Usage {
    pub message: Str,
    pub usage: Str,
    pub code: u8,
    pub kind: UsageKind,
}

/// A refusal a program words itself (`code` 2): `message` verbatim, carried as a
/// [[cli.ParseError.Custom]] so a structured reader sees the same text.
pub fn refuse(message: Str) -> Usage {
    Usage {
        message: message.clone(),
        usage: Str::new(),
        code: 2,
        kind: UsageKind::Error(ParseError::Custom {
            cmd: ROOT_CMD,
            message,
        }),
    }
}

/// `header` names the program and gives its about, version and after-help text. `spec` adds
/// this type's arguments (a struct) or subcommands (an enum) to command `cmd`, and `decode` reads
/// them back from `m`. The header's `name` is the program's name when it is the root;
/// [[cli.parse_self]] and [[cli.run]] take the basename of the running executable's path as
/// reported by `std.sys.Process.self_path()`, so `@derive(cli.Command)` on `struct Args` shows
/// the binary's name rather than `args`.
///
/// On a function, `@derive(cli.Command) fn resize(@cli.Command(short: "w") width: u64)` writes
/// `Command_for_resize`, a program entry that parses its arguments into the function's
/// parameters (the same options a struct with those fields would take, the doc comment's first
/// line as its help) and calls it. It returns the
/// function's `u8` (or 0 for `()`), and 2 after printing a usage error; it provides
/// `std.sys.SystemEnv`, `std.sys.SystemStdio` and the function's own `needs`, so a CLI needs no
/// `std.os.Libc` (no FFI) to run.
///
/// Accepted `@cli.Command(...)` keys:
/// - Header keys (type-level on a struct or enum only): `name` (root program name; default
///   acronym-aware kebab-case type name; explicit `""` falls back), `about` (root about line;
///   default first line of the type doc comment, or `""` for an option-group enum or when a
///   `root: true` variant provides its own help; explicit `""` falls back), `version`
///   (printed by `-V` / `--version`), `after_help` (emitted verbatim on `-h`, `--help`, and
///   `--help-all` with a leading blank line and trailing `\n` when absent, before the tier tip).
/// - Field and variant keys:
///   - Role and cardinality: `positional`, `root`, `flag`, `count`, `last_wins`,
///     `exclusive`, `arity`, `default_missing`, `delimiter`.
///   - Spellings, negation and macros: `short`, `long`, `alias`, `negatable`, `negate`,
///     `negate_help`, `expand`.
///   - Scanning, relations and environment: `allow_hyphen_values`,
///     `allow_non_letter_hyphens`, `trailing_var_arg`, `prescan`, `early_exit`, `env`,
///     `require`, `conflicts`.
///   - Documentation, help tiers and completions: `section`, `help`, `default`,
///     `value_name`, `hidden`, `short_help`, `complete`.
pub trait Command: Sized {
    fn header() -> Header;
    fn spec(s: &mut Spec, cmd: CmdId);
    fn decode(m: &Matches, cmd: CmdId) -> Result<Self, Usage>;
}

pub(crate) fn read_u64_max(text: &str, max: u64, limit: &str) -> Result<u64, ValueError> {
    let v: u64 = match rt::num::parse_u64(text) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => {
            return Err(ValueError {
                text: rt::owned(&text),
                expected: Str::lit("a number"),
                detail: Str::new(),
            });
        }
        Err(rt::OneOf2::B(Overflow {})) => {
            return Err(ValueError {
                text: rt::owned(&text),
                expected: rt::text(&[&"a number at most ", &limit]),
                detail: Str::new(),
            });
        }
    };
    if v > max {
        return Err(ValueError {
            text: rt::owned(&text),
            expected: rt::text(&[&"a number at most ", &limit]),
            detail: Str::new(),
        });
    }
    Ok(v)
}

pub(crate) fn read_last_u64(texts: &Vec<Str>, max: u64, limit: &str) -> Result<u64, ValueError> {
    if texts.is_empty() {
        return read_u64_max("", max, limit);
    }
    let mut out: u64 = 0;
    for t in texts.iter() {
        out = read_u64_max(t, max, limit)?;
    }
    Ok(out)
}

pub(crate) fn read_last_i64(texts: &Vec<Str>) -> Result<i64, ValueError> {
    if texts.is_empty() {
        return read_i64("");
    }
    let mut out: i64 = 0;
    for t in texts.iter() {
        out = read_i64(t)?;
    }
    Ok(out)
}

/// Parses an unsigned decimal integer (optional single leading `+`, matching `std.num.parse_u64`).
pub fn read_u64(text: &str) -> Result<u64, ValueError> {
    read_u64_max(text, u64::MAX, "18446744073709551615")
}

/// Parses a signed 64-bit decimal integer (optional leading `+` or `-`, matching `std.num.parse_i64`).
pub(crate) fn read_i64(text: &str) -> Result<i64, ValueError> {
    Ok(match rt::num::parse_i64(text) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => {
            return Err(ValueError {
                text: rt::owned(&text),
                expected: Str::lit("a whole number"),
                detail: Str::new(),
            });
        }
        Err(rt::OneOf2::B(Overflow {})) => {
            return Err(ValueError {
                text: rt::owned(&text),
                expected: Str::lit("a number from -9223372036854775808 to 9223372036854775807"),
                detail: Str::new(),
            });
        }
    })
}

/// The last of `texts` as a signed integer inside `lo..=hi`, or `expected` when it overflows.
pub(crate) fn read_last_i64_range(
    texts: &Vec<Str>,
    lo: i64,
    hi: i64,
    expected: &str,
) -> Result<i64, ValueError> {
    let mut out: i64 = 0;
    if texts.is_empty() {
        return read_i64("");
    }
    for t in texts.iter() {
        let v: i64 = match rt::num::parse_i64(t) {
            Ok(v) => v,
            Err(rt::OneOf2::A(Malformed { .. })) => {
                return Err(ValueError {
                    text: rt::owned(&t),
                    expected: Str::lit("a whole number"),
                    detail: Str::new(),
                });
            }
            Err(rt::OneOf2::B(Overflow {})) => {
                return Err(ValueError {
                    text: rt::owned(&t),
                    expected: rt::owned(&expected),
                    detail: Str::new(),
                });
            }
        };
        if v < lo || v > hi {
            return Err(ValueError {
                text: rt::owned(&t),
                expected: rt::owned(&expected),
                detail: Str::new(),
            });
        }
        out = v;
    }
    Ok(out)
}

/// Parses a decimal floating-point number (``12.5``, `1e9`, `-0.25`, matching `std.num.parse_f64`).
pub(crate) fn read_f64(text: &str) -> Result<f64, ValueError> {
    Ok(match rt::num::parse_f64(text) {
        Ok(v) => v,
        Err(Malformed { .. }) => {
            return Err(ValueError {
                text: rt::owned(&text),
                expected: Str::lit("a number"),
                detail: Str::new(),
            });
        }
    })
}

/// Parses a decimal `f32` with single IEEE-754 rounding (matching `std.num.parse_f64` syntax).
pub(crate) fn read_f32(text: &str) -> Result<f32, ValueError> {
    Ok(match rt::num::parse_f32_bytes(text.as_bytes()) {
        Ok(v) => v,
        Err(Malformed { .. }) => {
            return Err(ValueError {
                text: rt::owned(&text),
                expected: Str::lit("a number"),
                detail: Str::new(),
            });
        }
    })
}

/// A flag's last text as a boolean: absent is false, `"true"` is true, `"false"` and `""` are
/// false, and any other text (a bad programmatic `default`, or `--flag=<other>`) fails `cli.ValueError`.
pub(crate) fn read_flag(texts: Vec<Str>) -> Result<bool, ValueError> {
    if texts.is_empty() {
        return Ok(false);
    }
    let text: Str = last(&texts);
    if text == "true" {
        Ok(true)
    } else if text == "false" || text == "" {
        Ok(false)
    } else {
        Err(ValueError {
            text: text.clone(),
            expected: Str::lit("true or false"),
            detail: Str::new(),
        })
    }
}

impl Value for bool {
    fn kind() -> Kind {
        Kind::Flag
    }
    fn read(texts: Vec<Str>) -> Result<bool, ValueError> {
        read_flag(texts)
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

impl Value for Str {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<Str, ValueError> {
        Ok(last(&texts))
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

impl Value for u64 {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<u64, ValueError> {
        read_last_u64(&texts, u64::MAX, "18446744073709551615")
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

impl Value for u32 {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<u32, ValueError> {
        Ok(read_last_u64(&texts, u32::MAX as u64, "4294967295")? as u32)
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

impl Value for u16 {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<u16, ValueError> {
        Ok(read_last_u64(&texts, u16::MAX as u64, "65535")? as u16)
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

impl Value for u8 {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<u8, ValueError> {
        Ok(read_last_u64(&texts, u8::MAX as u64, "255")? as u8)
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

impl Value for i64 {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<i64, ValueError> {
        read_last_i64(&texts)
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

impl Value for i32 {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<i32, ValueError> {
        Ok(read_last_i64_range(
            &texts,
            -2147483648,
            2147483647,
            "a number from -2147483648 to 2147483647",
        )? as i32)
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

impl Value for i16 {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<i16, ValueError> {
        Ok(read_last_i64_range(&texts, -32768, 32767, "a number from -32768 to 32767")? as i16)
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

impl Value for i8 {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<i8, ValueError> {
        Ok(read_last_i64_range(&texts, -128, 127, "a number from -128 to 127")? as i8)
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

impl Value for f64 {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<f64, ValueError> {
        if texts.is_empty() {
            return read_f64("");
        }
        let mut out: f64 = 0.0;
        for t in texts.iter() {
            out = read_f64(t)?;
        }
        Ok(out)
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

impl Value for f32 {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<f32, ValueError> {
        if texts.is_empty() {
            return read_f32("");
        }
        let mut out: f32 = 0.0f32;
        for t in texts.iter() {
            out = read_f32(t)?;
        }
        Ok(out)
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

/// Every text given for the field, as raw bytes: the argument's text encoded as UTF-8.
/// What `impl cli.Value for std.bytes.Bytes` reads. `Bytes` and `Vec<u8>` are one type in Rust, and `Vec<u8>` is a list of numbers here.
pub struct BytesValue(pub Bytes);

impl Value for BytesValue {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<BytesValue, ValueError> {
        let text: Str = last(&texts);
        let mut out: Bytes = Bytes::with_capacity(text.len());
        rt::push_bytes(&mut out, text.as_bytes());
        Ok(BytesValue(out))
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

/// A lossless OS path read from an argument's (UTF-8) text; positional fields should be typed
/// [[cli.RawOperand]], which the derive reads with its internal reader and which also carries
/// `--` provenance.
impl Value for OsPath {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<OsPath, ValueError> {
        Ok(rt::OsPath::from_str(&last(&texts)))
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

/// The color policy as an option value: `never`, `always` or `auto`, in declaration order.
/// Reads through [[std.sys.ColorMode.parse]], which decides the accepted spellings.
impl Value for ColorMode {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<ColorMode, ValueError> {
        let text: Str = last(&texts);
        Ok(match rt::ColorMode::parse(&text) {
            Ok(v) => v,
            Err(Malformed { .. }) => {
                return Err(ValueError {
                    text: text.clone(),
                    expected: Str::lit("one of: never, always, auto"),
                    detail: Str::new(),
                });
            }
        })
    }
    fn choices() -> Vec<Str> {
        vec![Str::lit("never"), Str::lit("always"), Str::lit("auto")]
    }
}

/// A raw positional operand read from its text (`after_double_dash` is false; positional
/// fields typed [[cli.RawOperand]] are read by the derive with `--` provenance).
impl Value for RawOperand {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<RawOperand, ValueError> {
        Ok(RawOperand {
            path: rt::OsPath::from_str(&last(&texts)),
            after_double_dash: false,
        })
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

/// An absent-or-present value: `.None` when the argument never appeared, else `T.read`'s answer.
/// `Option<bool>` keeps [[cli.Kind.Flag]], so `.None` is omitted, `.Some(true)` is `--flag`, and
/// `.Some(false)` is `--no-flag` (or any spelling in `negate:`).
impl<T: Value> Value for Option<T> {
    fn kind() -> Kind {
        match T::kind() {
            Kind::Flag => Kind::Flag,
            Kind::Toggle => Kind::Toggle,
            _ => Kind::Maybe,
        }
    }
    fn read(texts: Vec<Str>) -> Result<Option<T>, ValueError> {
        if texts.is_empty() {
            Ok(None)
        } else {
            Ok(Some(T::read(texts)?))
        }
    }
    fn choices() -> Vec<Str> {
        T::choices()
    }
}

/// Every value given, each read on its own by `T`: `-e a -e b` is two, and a
/// `delimiter: ","` option splits each token first.
impl<T: Value> Value for Vec<T> {
    fn kind() -> Kind {
        Kind::Many
    }
    fn read(texts: Vec<Str>) -> Result<Vec<T>, ValueError> {
        let mut out: Vec<T> = Vec::new();
        for text in texts.iter() {
            let one: Vec<Str> = vec![rt::owned(&text)];
            out.push(T::read(one)?);
        }
        Ok(out)
    }
    fn choices() -> Vec<Str> {
        T::choices()
    }
}

/// A multi-arity value: `--point 1 2` reads `A` from the first token and `B` from the second.
/// Every occurrence adds whole pairs, so `texts` must be even; a repeated option
/// (`--point 1 2 --point 3 4`) reads its **last** pair, the one `last_wins` keeps.
impl<A: Value, B: Value> Value for (A, B) {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<(A, B), ValueError> {
        if texts.len() < 2 || texts.len() as u64 % 2 != 0 {
            let got: Str = last(&texts);
            return Err(ValueError {
                text: got,
                expected: Str::lit("two values"),
                detail: Str::new(),
            });
        }
        let n: u64 = texts.len() as u64;
        let first: Vec<Str> = vec![texts[(n - 2) as usize].clone()];
        let second: Vec<Str> = vec![texts[(n - 1) as usize].clone()];
        Ok((A::read(first)?, B::read(second)?))
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

/// A boolean flag that also accepts `--flag=true` and `--flag=false`, last occurrence winning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Toggle {
    pub on: bool,
}
rt::shown_piece!(Toggle);
impl std::fmt::Display for Toggle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Toggle {{ on: {} }}", self.on)
    }
}

impl Value for Toggle {
    fn kind() -> Kind {
        Kind::Toggle
    }
    fn read(texts: Vec<Str>) -> Result<Toggle, ValueError> {
        Ok(Toggle {
            on: read_flag(texts)?,
        })
    }
    fn choices() -> Vec<Str> {
        Vec::new()
    }
}

/// A raw command-line argument in `argv[1..]` whose bytes are not valid UTF-8:
/// `index` is 1-based (`1` for `argv[1]`), `at` is the byte offset within that argument of the
/// first invalid byte (a continuation byte when a sequence breaks after its lead, or the
/// argument's length when it ends mid-sequence, where `byte` is 0), and `byte` is the byte at `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Utf8Error {
    pub index: u64,
    pub at: u64,
    pub byte: u8,
}
rt::shown_piece!(Utf8Error);
impl std::fmt::Display for Utf8Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Utf8Error {{ index: {}, at: {}, byte: {} }}",
            self.index, self.at, self.byte
        )
    }
}

impl Utf8Error {
    /// Formats `e` without ever echoing a lossy `U+FFFD` spelling:
    /// `"argument <index> is not valid UTF-8 (byte <at>: 0x<hh>)"`.
    pub fn message(self) -> Str {
        let hex: Str = Str::lit("0123456789abcdef");
        let hi: u64 = (self.byte >> 4u8) as u64;
        let lo: u64 = (self.byte & 15) as u64;
        let mut msg: Str = rt::text(&[
            &"argument ",
            &self.index,
            &" is not valid UTF-8 (byte ",
            &self.at,
            &": 0x",
        ]);
        rt::text::push_byte(&mut msg, hex.as_bytes()[hi as usize] & 127);
        rt::text::push_byte(&mut msg, hex.as_bytes()[lo as usize] & 127);
        msg.push_str(")");
        msg
    }
}

/// Decodes every raw argument in `raw` (`argv[1..]`) to one `str` before option parsing or
/// filesystem access, failing [[cli.Utf8Error]] on the first ill-formed token.
pub fn decode_words(raw: &[Bytes]) -> Result<Vec<Str>, Utf8Error> {
    let mut out: Vec<Str> = Vec::with_capacity(raw.len());
    for i in 0..raw.len() as u64 {
        let slice = &raw[i as usize];
        let word: Str = match bytes_to_str(slice) {
            Ok(v) => v,
            Err(Malformed { at }) => {
                let bad: u8 = if at < slice.len() as u64 {
                    slice[at as usize]
                } else {
                    0
                };
                return Err(Utf8Error {
                    index: i + 1,
                    at,
                    byte: bad,
                });
            }
        };
        out.push(word);
    }
    Ok(out)
}
