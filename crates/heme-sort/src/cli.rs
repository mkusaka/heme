//! Command-line grammar, option validation and diagnostics.
use std::ffi::{OsStr, OsString};
use std::hash::{BuildHasher, RandomState};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

pub const VERSION: &str = concat!("hsort ", env!("CARGO_PKG_VERSION"), "\n");
pub const HELP: &str = include_str!("help.txt");

#[derive(Debug)]
pub enum Fault {
    /// A complete message (without the program name); exit 2.
    Usage(String),
    /// Like `Usage`, followed by the `--help` hint.
    Option(String),
    /// A bad `--sort` / `--check` word; exit 1.
    Choice {
        msg: String,
        valid: &'static str,
    },
    Io(String),
    Interrupted(i32),
    BrokenPipe,
}

pub type Res<T> = Result<T, Fault>;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Mode {
    #[default]
    Byte,
    Numeric,
    General,
    Human,
    Version,
    Month,
    Random,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Flags {
    pub mode: Mode,
    pub reverse: bool,
    pub fold: bool,
    pub blanks_start: bool,
    pub blanks_end: bool,
    pub dictionary: bool,
    pub printable: bool,
    pub local: bool,
}

impl Flags {
    pub fn filters(&self) -> bool {
        self.dictionary || self.printable
    }

    /// Any of `-d`, `-i` and `-f`.
    pub fn modified(&self) -> bool {
        self.fold || self.filters()
    }

    /// Unmodified byte order.
    pub fn is_plain_byte(&self) -> bool {
        self.mode == Mode::Byte && !self.modified()
    }
}

/// `F[.C][OPTS][,F[.C][OPTS]]`; zero means "not given" except for `start_field`.
#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub start_field: usize,
    pub start_char: usize,
    pub end_field: usize,
    pub end_char: usize,
    pub flags: Flags,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Check {
    No,
    Diagnose,
    Quiet,
}

#[derive(Debug)]
pub struct Options {
    pub global: Flags,
    pub keys: Vec<Key>,
    pub sep: Option<u8>,
    pub unique: bool,
    pub stable: bool,
    pub check: Check,
    pub merge: bool,
    pub zero: bool,
    pub output: Option<PathBuf>,
    /// `-S` in bytes; zero means the default budget.
    pub buffer: u64,
    pub temp_dirs: Vec<PathBuf>,
    pub parallel: u64,
    pub batch: usize,
    pub files: Vec<PathBuf>,
    /// Seeds `-R`, differently in each run.
    pub seed: u64,
}

impl Options {
    pub fn delim(&self) -> u8 {
        if self.zero { 0 } else { b'\n' }
    }

    /// Whole records in unmodified byte order, possibly reversed.
    pub fn is_plain(&self) -> bool {
        self.keys.is_empty() && self.global.is_plain_byte() && !self.global.blanks_start
    }

    /// Records with equal keys stay in input order.
    pub fn keeps_order(&self) -> bool {
        self.stable || self.unique
    }
}

pub enum Action {
    Run(Box<Options>),
    Help,
    Version,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opt {
    Blanks,
    Dictionary,
    Fold,
    Printable,
    Reverse,
    Mode(Mode),
    Sort,
    Check,
    CheckQuiet,
    Key,
    Merge,
    Output,
    Stable,
    Buffer,
    Separator,
    TempDir,
    Unique,
    Zero,
    Parallel,
    Batch,
    Help,
    Version,
    Reserved,
}

/// Long name, meaning, short letter (0 for none). GNU's order, which the
/// ambiguity diagnostic exposes; `Reserved` names exist only for that purpose.
pub const TABLE: [(&str, Opt, u8); 30] = [
    ("ignore-leading-blanks", Opt::Blanks, b'b'),
    ("check", Opt::Check, b'c'),
    ("compress-program", Opt::Reserved, 0),
    ("debug", Opt::Reserved, 0),
    ("dictionary-order", Opt::Dictionary, b'd'),
    ("ignore-case", Opt::Fold, b'f'),
    ("files0-from", Opt::Reserved, 0),
    ("general-numeric-sort", Opt::Mode(Mode::General), b'g'),
    ("ignore-nonprinting", Opt::Printable, b'i'),
    ("key", Opt::Key, b'k'),
    ("merge", Opt::Merge, b'm'),
    ("month-sort", Opt::Mode(Mode::Month), b'M'),
    ("numeric-sort", Opt::Mode(Mode::Numeric), b'n'),
    ("human-numeric-sort", Opt::Mode(Mode::Human), b'h'),
    ("version-sort", Opt::Mode(Mode::Version), b'V'),
    ("random-sort", Opt::Mode(Mode::Random), b'R'),
    ("random-source", Opt::Reserved, 0),
    ("sort", Opt::Sort, 0),
    ("output", Opt::Output, b'o'),
    ("reverse", Opt::Reverse, b'r'),
    ("stable", Opt::Stable, b's'),
    ("batch-size", Opt::Batch, 0),
    ("buffer-size", Opt::Buffer, b'S'),
    ("field-separator", Opt::Separator, b't'),
    ("temporary-directory", Opt::TempDir, b'T'),
    ("unique", Opt::Unique, b'u'),
    ("zero-terminated", Opt::Zero, b'z'),
    ("parallel", Opt::Parallel, 0),
    ("help", Opt::Help, 0),
    ("version", Opt::Version, 0),
];

impl Opt {
    pub fn takes_value(self) -> bool {
        matches!(
            self,
            Opt::Key
                | Opt::Sort
                | Opt::Output
                | Opt::Batch
                | Opt::Buffer
                | Opt::Separator
                | Opt::TempDir
                | Opt::Parallel
        )
    }

    pub fn of_short(c: u8) -> Option<Opt> {
        if c == b'C' {
            return Some(Opt::CheckQuiet);
        }
        let hit = TABLE.iter().find(|t| t.2 == c && c != 0)?;
        Some(hit.1)
    }

    /// The letter this option contributes to "options '-...' are incompatible".
    fn letter(self) -> Option<u8> {
        Some(match self {
            Opt::Dictionary => b'd',
            Opt::Fold => b'f',
            Opt::Printable => b'i',
            Opt::Mode(Mode::General) => b'g',
            Opt::Mode(Mode::Human) => b'h',
            Opt::Mode(Mode::Month) => b'M',
            Opt::Mode(Mode::Numeric) => b'n',
            Opt::Mode(Mode::Random) => b'R',
            Opt::Mode(Mode::Version) => b'V',
            _ => return None,
        })
    }
}

/// Ordering letters seen so far, for the incompatibility diagnostic.
#[derive(Default)]
struct Letters(Vec<u8>);

impl Letters {
    fn conflict(&self) -> Option<String> {
        let has = |c: u8| self.0.contains(&c);
        let numeric = b"ghn".iter().filter(|c| has(**c)).count();
        let (dict, print, month) = (has(b'd'), has(b'i'), has(b'M'));
        let other = has(b'R') || has(b'V') || dict || print;
        if !(numeric > 1 || numeric == 1 && (month || other) || month && other) {
            return None;
        }
        let shown: String = b"dfghiMnRV"
            .iter()
            .filter(|c| has(**c) && !(**c == b'i' && dict))
            .map(|c| char::from(*c))
            .collect();
        Some(format!("options '-{shown}' are incompatible"))
    }
}

/// Offset of the byte that makes `s` ill-formed UTF-8 (its length when `s`
/// ends inside a sequence).
fn bad_utf8(s: &[u8]) -> Option<usize> {
    let e = std::str::from_utf8(s).err()?;
    let at = e.valid_up_to();
    Some(match e.error_len() {
        None => s.len(),
        Some(n) if (0xC2..=0xF4).contains(&s[at]) => at + n,
        Some(_) => at,
    })
}

fn text(arg: usize, base: usize, s: &[u8]) -> Res<&str> {
    std::str::from_utf8(s).map_err(|_| {
        let at = bad_utf8(s).unwrap_or(0);
        let byte = s.get(at).copied().unwrap_or(0);
        Fault::Option(format!(
            "argument {arg} is not valid UTF-8 (byte {}: 0x{byte:02x})",
            base + at
        ))
    })
}

/// A path for diagnostics: ill-formed bytes appear as `\xHH`.
pub fn shown(path: impl AsRef<OsStr>) -> String {
    let mut out = String::new();
    for chunk in path.as_ref().as_bytes().utf8_chunks() {
        out.push_str(chunk.valid());
        for b in chunk.invalid() {
            out.push_str(&format!("\\x{b:02x}"));
        }
    }
    out
}

fn path(s: &[u8]) -> PathBuf {
    OsString::from_vec(s.to_vec()).into()
}

fn usage<T>(msg: impl Into<String>) -> Res<T> {
    Err(Fault::Usage(msg.into()))
}

/// Descriptors kept back from the merge fan-in: stdio, output and temporaries.
const RESERVED_FDS: u64 = 6;

pub fn max_batch(nofile: u64) -> u64 {
    nofile.saturating_sub(RESERVED_FDS)
}

struct Parser {
    o: Options,
    letters: Letters,
    batch: Option<usize>,
    /// `--help` / `--version` was seen: only the UTF-8 contract still applies.
    early: Option<Action>,
    /// An unknown option after `--help` makes even raw path values strict.
    strict: bool,
    max_batch: u64,
}

/// Parses `argv[1..]`. `nofile` is the soft descriptor limit and `physical`
/// answers the machine's memory size, needed only for `-S N%`.
pub fn parse(args: &[OsString], nofile: u64, physical: impl Fn() -> u64) -> Res<Action> {
    let mut p = Parser {
        o: Options {
            global: Flags::default(),
            keys: vec![],
            sep: None,
            unique: false,
            stable: false,
            check: Check::No,
            merge: false,
            zero: false,
            output: None,
            buffer: 0,
            temp_dirs: vec![],
            parallel: 0,
            batch: 16,
            files: vec![],
            seed: RandomState::new().hash_one(0u8),
        },
        letters: Letters::default(),
        batch: None,
        early: None,
        strict: false,
        max_batch: max_batch(nofile),
    };
    let mut literal = false;
    let mut i = 0;
    while let Some(arg) = args.get(i) {
        let raw = arg.as_bytes();
        i += 1;
        if p.strict {
            text(i, 0, raw)?;
        }
        if literal || raw == b"-" || !raw.starts_with(b"-") {
            if p.early.is_none() {
                p.o.files.push(path(raw));
            }
        } else if raw == b"--" {
            literal = true;
        } else if raw.starts_with(b"--") {
            p.long(args, &mut i, &physical)?;
        } else {
            p.cluster(args, &mut i, &physical)?;
        }
    }
    match p.early {
        Some(action) => Ok(action),
        None => p.finish().map(|o| Action::Run(Box::new(o))),
    }
}

impl Parser {
    fn long(&mut self, args: &[OsString], i: &mut usize, phys: &impl Fn() -> u64) -> Res<()> {
        let (arg_no, raw) = (*i, args[*i - 1].as_bytes());
        let eq = memchr::memchr(b'=', raw).unwrap_or(raw.len());
        let name = text(arg_no, 2, &raw[2..eq])?;
        let inline = raw.get(eq + 1..);
        let (full, opt) = match long_option(name) {
            Ok(hit) => hit,
            Err(fault) => {
                if let Some(v) = inline {
                    text(arg_no, eq + 1, v)?;
                }
                if self.early.is_none() {
                    return Err(fault);
                }
                self.strict = true;
                return Ok(());
            }
        };
        if opt.takes_value() || opt == Opt::Check && inline.is_some() {
            if let Some(v) = inline {
                return self.value(opt, v, arg_no, eq + 1, phys);
            }
            if let Some(next) = args.get(*i) {
                *i += 1;
                return self.value(opt, next.as_bytes(), *i, 0, phys);
            }
            if self.early.is_none() {
                return Err(Fault::Option(format!(
                    "option '--{full}' requires an argument"
                )));
            }
            return Ok(());
        }
        if let Some(v) = inline {
            text(arg_no, eq + 1, v)?;
            if self.early.is_none() {
                return Err(Fault::Option(format!(
                    "option '--{full}' doesn't allow an argument"
                )));
            }
            return Ok(());
        }
        self.flag(opt)
    }

    fn cluster(&mut self, args: &[OsString], i: &mut usize, phys: &impl Fn() -> u64) -> Res<()> {
        let (arg_no, raw) = (*i, args[*i - 1].as_bytes());
        for at in 1..raw.len() {
            let Some(opt) = Opt::of_short(raw[at]) else {
                let word = text(arg_no, 0, raw)?;
                if self.early.is_some() {
                    self.strict = true;
                    return Ok(());
                }
                let bad = if raw[at] < 128 {
                    &word[at..=at]
                } else {
                    &word[at..]
                };
                return Err(Fault::Option(format!("invalid option -- '{bad}'")));
            };
            if !opt.takes_value() {
                self.flag(opt)?;
                continue;
            }
            if at + 1 < raw.len() {
                return self.value(opt, &raw[at + 1..], arg_no, at + 1, phys);
            }
            if let Some(next) = args.get(*i) {
                *i += 1;
                return self.value(opt, next.as_bytes(), *i, 0, phys);
            }
            if self.early.is_none() {
                return Err(Fault::Option(format!(
                    "option requires an argument -- '{}'",
                    char::from(raw[at])
                )));
            }
        }
        Ok(())
    }

    fn flag(&mut self, opt: Opt) -> Res<()> {
        if self.early.is_some() {
            return Ok(());
        }
        if ordering(&mut self.o.global, &mut self.letters, opt, true, true) {
            return Ok(());
        }
        match opt {
            Opt::Check => self.check(Check::Diagnose)?,
            Opt::CheckQuiet => self.check(Check::Quiet)?,
            Opt::Merge => self.o.merge = true,
            Opt::Stable => self.o.stable = true,
            Opt::Unique => self.o.unique = true,
            Opt::Zero => self.o.zero = true,
            Opt::Help => self.early = Some(Action::Help),
            Opt::Version => self.early = Some(Action::Version),
            _ => unreachable!("value options never reach flag()"),
        }
        Ok(())
    }

    fn check(&mut self, mode: Check) -> Res<()> {
        if self.o.check != Check::No && self.o.check != mode {
            return usage("options '-cC' are incompatible");
        }
        self.o.check = mode;
        Ok(())
    }

    fn value(
        &mut self,
        opt: Opt,
        v: &[u8],
        arg_no: usize,
        base: usize,
        phys: &impl Fn() -> u64,
    ) -> Res<()> {
        if self.strict {
            text(arg_no, base, v)?;
        }
        let raw_ok = match opt {
            Opt::Output | Opt::TempDir => true,
            Opt::Separator => v.len() <= 1 || v == b"\\0",
            _ => false,
        };
        if self.early.is_some() {
            if !raw_ok {
                text(arg_no, base, v)?;
            }
            return Ok(());
        }
        let o = &mut self.o;
        match opt {
            Opt::Output => {
                let new = path(v);
                // Compare bytes: `Path` equality would normalize `a//b`.
                if o.output
                    .as_ref()
                    .is_some_and(|old| old.as_os_str() != new.as_os_str())
                {
                    return usage("multiple output files specified");
                }
                o.output = Some(new);
                return Ok(());
            }
            Opt::TempDir => {
                o.temp_dirs.push(path(v));
                return Ok(());
            }
            Opt::Separator => {
                let sep = match v {
                    [] => return usage("empty tab"),
                    [b] => *b,
                    b"\\0" => 0,
                    _ => {
                        let v = text(arg_no, base, v)?;
                        return usage(format!("multi-character tab '{v}'"));
                    }
                };
                if o.sep.is_some_and(|old| old != sep) {
                    return usage("incompatible tabs");
                }
                o.sep = Some(sep);
                return Ok(());
            }
            _ => {}
        }
        let v = text(arg_no, base, v)?;
        match opt {
            Opt::Key => o.keys.push(parse_key(v)?),
            Opt::Buffer => o.buffer = o.buffer.max(parse_size(v, phys)?.max(1)),
            Opt::Sort => {
                let mode = sort_word(v)?;
                ordering(
                    &mut o.global,
                    &mut self.letters,
                    Opt::Mode(mode),
                    true,
                    true,
                );
            }
            Opt::Parallel => {
                o.parallel = count(v, "--parallel")?;
                if o.parallel == 0 {
                    return usage("number in parallel must be nonzero");
                }
            }
            Opt::Batch => {
                let n = count(v, "--batch-size")?;
                self.batch = Some(self.batch_size(v, n)?);
            }
            Opt::Check => {
                let is = |word: &str| !v.is_empty() && word.starts_with(v);
                if is("quiet") || is("silent") {
                    self.check(Check::Quiet)?;
                } else if is("diagnose-first") {
                    self.check(Check::Diagnose)?;
                } else {
                    return Err(choice(
                        v,
                        "--check",
                        "  - 'quiet', 'silent'\n  - 'diagnose-first'",
                    ));
                }
            }
            _ => unreachable!("flags never reach value()"),
        }
        Ok(())
    }

    fn batch_size(&self, shown: &str, n: u64) -> Res<usize> {
        if n < 2 {
            return usage(format!(
                "invalid --batch-size argument '{shown}'\nhsort: minimum --batch-size argument is '2'"
            ));
        }
        if n > self.max_batch {
            return usage(format!(
                "--batch-size argument '{shown}' too large\nhsort: maximum --batch-size argument with current rlimit is {}",
                self.max_batch
            ));
        }
        Ok(usize::try_from(n).unwrap_or(usize::MAX))
    }

    fn finish(self) -> Res<Options> {
        let batch = match self.batch {
            Some(n) => n,
            None if self.max_batch < 2 => self.batch_size("2", 2)?,
            None => self.max_batch.min(16) as usize,
        };
        let mut o = self.o;
        o.batch = batch;
        if (o.keys.is_empty() || o.keys.iter().any(|k| !k.flags.local))
            && let Some(msg) = self.letters.conflict()
        {
            return usage(msg);
        }
        for key in &mut o.keys {
            if !key.flags.local {
                key.flags = o.global;
            }
        }
        if o.check != Check::No {
            let letter = if o.check == Check::Quiet { 'C' } else { 'c' };
            if let Some(extra) = o.files.get(1) {
                let extra = shown(extra);
                return usage(format!(
                    "extra operand '{extra}' not allowed with -{letter}"
                ));
            }
            if o.output.is_some() {
                return usage(format!("options '-{letter}o' are incompatible"));
            }
        }
        Ok(o)
    }
}

fn choice(word: &str, option: &str, valid: &'static str) -> Fault {
    let why = if word.is_empty() {
        "ambiguous"
    } else {
        "invalid"
    };
    Fault::Choice {
        msg: format!("{why} argument '{word}' for '{option}'"),
        valid,
    }
}

fn sort_word(word: &str) -> Res<Mode> {
    [
        ("general-numeric", Mode::General),
        ("human-numeric", Mode::Human),
        ("month", Mode::Month),
        ("numeric", Mode::Numeric),
        ("random", Mode::Random),
        ("version", Mode::Version),
    ]
    .iter()
    .find(|(name, _)| !word.is_empty() && name.starts_with(word))
    .map(|(_, mode)| *mode)
    .ok_or_else(|| {
        choice(
            word,
            "--sort",
            "  - 'general-numeric'\n  - 'human-numeric'\n  - 'month'\n  - 'numeric'\n  - 'random'\n  - 'version'",
        )
    })
}

pub fn long_option(name: &str) -> Res<(&'static str, Opt)> {
    let hits: Vec<_> = TABLE.iter().filter(|t| t.0.starts_with(name)).collect();
    let hit = match hits.iter().find(|t| t.0 == name) {
        Some(exact) => Some(*exact),
        None if hits.len() > 1 => {
            let list: String = hits.iter().map(|t| format!(" '--{}'", t.0)).collect();
            return Err(Fault::Option(format!(
                "option '--{name}' is ambiguous; possibilities:{list}"
            )));
        }
        None => hits.first().copied(),
    };
    match hit {
        Some(&(full, opt, _)) if opt != Opt::Reserved => Ok((full, opt)),
        _ => Err(Fault::Option(format!("unrecognized option '--{name}'"))),
    }
}

/// Applies one ordering option; false when `opt` is not an ordering option.
fn ordering(f: &mut Flags, letters: &mut Letters, opt: Opt, start: bool, end: bool) -> bool {
    match opt {
        Opt::Blanks => {
            f.blanks_start |= start;
            f.blanks_end |= end;
        }
        Opt::Dictionary => f.dictionary = true,
        Opt::Fold => f.fold = true,
        Opt::Printable => f.printable = true,
        Opt::Reverse => f.reverse = true,
        // `-R` is allowed together with `-V` and wins; other pairs are refused later.
        Opt::Mode(m) if m == Mode::Random || f.mode == Mode::Byte => f.mode = m,
        Opt::Mode(_) => {}
        _ => return false,
    }
    letters.0.extend(opt.letter());
    true
}

/// Optional blanks and `+`, then digits. Returns the saturated value, whether
/// it overflowed, and the rest; `Err` carries the offset where digits were due.
fn digits(s: &str) -> Result<(u64, bool, &str), usize> {
    let b = s.as_bytes();
    let mut at = b
        .iter()
        .take_while(|c| matches!(**c, b' ' | 9..=13))
        .count();
    if b.get(at) == Some(&b'+') {
        at += 1;
    }
    let end = at + b[at..].iter().take_while(|c| c.is_ascii_digit()).count();
    if end == at {
        return Err(at);
    }
    let value = b[at..end].iter().try_fold(0u64, |n, c| {
        n.checked_mul(10)?.checked_add(u64::from(c - b'0'))
    });
    Ok((value.unwrap_or(u64::MAX), value.is_none(), &s[end..]))
}

fn count(v: &str, option: &str) -> Res<u64> {
    match digits(v) {
        Err(_) => usage(format!("invalid {option} argument '{v}'")),
        Ok((n, _, "")) => Ok(n),
        Ok(_) => usage(format!("invalid suffix in {option} argument '{v}'")),
    }
}

fn parse_size(v: &str, physical: &impl Fn() -> u64) -> Res<u64> {
    let too_large = || Fault::Usage(format!("-S argument '{v}' too large"));
    let (n, overflow, rest) = match digits(v) {
        Ok(hit) => hit,
        // A lone magnitude letter counts as one of that unit.
        Err(0) if v.starts_with(|c| "kKmMgGtTPEZYRQ".contains(c)) => (1, false, v),
        Err(_) => return usage(format!("invalid -S argument '{v}'")),
    };
    let mut suffix = rest.bytes();
    let shift = match (suffix.next(), suffix.next()) {
        (None, _) | (Some(b'K' | b'k'), None) => 10,
        (Some(b'%'), None) => {
            let total = u128::from(physical()) * u128::from(n) / 100;
            return u64::try_from(total).map_err(|_| too_large());
        }
        (Some(b'b'), None) if !overflow => return Ok(n),
        (Some(b'M' | b'm'), None) => 20,
        (Some(b'G' | b'g'), None) => 30,
        (Some(b'T' | b't'), None) => 40,
        (Some(b'P'), None) => 50,
        (Some(b'E'), None) => 60,
        (Some(b'Z' | b'Y' | b'Q' | b'R'), None) => {
            return if n == 0 { Ok(0) } else { Err(too_large()) };
        }
        _ => return usage(format!("invalid suffix in -S argument '{v}'")),
    };
    if n > u64::MAX >> shift {
        return Err(too_large());
    }
    Ok(n << shift)
}

/// Letters that may follow the positions in `-k`.
pub const KEY_MODS: &[u8] = b"bdfghiMnrRV";

pub fn parse_key(def: &str) -> Res<Key> {
    let bad = |why: &str| Fault::Usage(format!("{why}: invalid field specification '{def}'"));
    let number = |s: &mut &str, place: &str| -> Res<usize> {
        let (n, _, rest) = digits(s).map_err(|_| {
            Fault::Usage(format!(
                "invalid number {place}: invalid count at start of '{s}'"
            ))
        })?;
        *s = rest;
        Ok(usize::try_from(n).unwrap_or(usize::MAX))
    };
    let mut flags = Flags::default();
    let mut letters = Letters::default();
    let mut modifiers = |s: &mut &str, start: bool| {
        while let Some(&c) = s.as_bytes().first() {
            let opt = Opt::of_short(c);
            let Some(opt) = opt.filter(|_| KEY_MODS.contains(&c)) else {
                break;
            };
            ordering(&mut flags, &mut letters, opt, start, !start);
            flags.local = true;
            *s = &s[1..];
        }
    };
    let mut s = def;
    let mut key = Key {
        start_field: number(&mut s, "at field start")?,
        start_char: 0,
        end_field: 0,
        end_char: 0,
        flags: Flags::default(),
    };
    if key.start_field == 0 {
        return Err(bad("field number is zero"));
    }
    if let Some(rest) = s.strip_prefix('.') {
        s = rest;
        key.start_char = number(&mut s, "after '.'")?;
        if key.start_char == 0 {
            return Err(bad("character offset is zero"));
        }
    }
    modifiers(&mut s, true);
    if let Some(rest) = s.strip_prefix(',') {
        s = rest;
        key.end_field = number(&mut s, "after ','")?;
        if key.end_field == 0 {
            return Err(bad("field number is zero"));
        }
        if let Some(rest) = s.strip_prefix('.') {
            s = rest;
            key.end_char = number(&mut s, "after '.'")?;
        }
        modifiers(&mut s, false);
    }
    if !s.is_empty() {
        return Err(bad("stray character in field spec"));
    }
    key.flags = flags;
    match letters.conflict() {
        Some(msg) => usage(msg),
        None => Ok(key),
    }
}

/// Options without any argument.
#[cfg(test)]
pub fn test_options() -> Options {
    match parse(&[], 256, || 0) {
        Ok(Action::Run(o)) => *o,
        _ => panic!("no arguments are a plain sort"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Res<Options> {
        let args: Vec<OsString> = args.iter().map(Into::into).collect();
        match parse(&args, 256, || 1000)? {
            Action::Run(o) => Ok(*o),
            _ => panic!("expected a run"),
        }
    }

    #[test]
    fn sizes_use_kib_suffixes_and_the_largest_request() {
        assert_eq!(run(&["-S", "3"]).unwrap().buffer, 3072);
        assert_eq!(run(&["-S3b", "-S", "2b"]).unwrap().buffer, 3);
        assert_eq!(run(&["-SM"]).unwrap().buffer, 1 << 20);
        assert_eq!(run(&["-S50%"]).unwrap().buffer, 500);
        assert_eq!(run(&["-S0"]).unwrap().buffer, 1);
        assert!(run(&["-S1Z"]).is_err() && run(&["-S0Z"]).is_ok());
    }

    #[test]
    fn keys_inherit_globals_only_without_local_modifiers() {
        let o = run(&["-r", "-k1", "-k2n"]).unwrap();
        assert!(o.keys[0].flags.reverse);
        assert!(!o.keys[1].flags.reverse && o.keys[1].flags.mode == Mode::Numeric);
    }

    #[test]
    fn ill_formed_utf8_reports_the_offending_byte() {
        assert_eq!(bad_utf8(b"a\xff"), Some(1));
        assert_eq!(bad_utf8(b"\xe3\x81"), Some(2));
        assert_eq!(bad_utf8(b"\xe3\x81x"), Some(2));
        assert_eq!(bad_utf8(b"\xc3("), Some(1));
        assert_eq!(bad_utf8("é".as_bytes()), None);
    }
}
