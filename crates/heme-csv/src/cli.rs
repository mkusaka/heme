//! Command-line grammar and its diagnostics.
use crate::fault::{Res, bad_utf8, usage};
use crate::index::MAX_STRIDE;
use crate::ops::filter::Op;
use crate::ops::sinks::Slice;
use crate::out::Out;
use heme_csv::Options;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

pub const VERSION: &str = concat!("hcsv ", env!("CARGO_PKG_VERSION"), "\n");
pub const HELP: &str = concat!(
    "hcsv ",
    env!("CARGO_PKG_VERSION"),
    " - ",
    include_str!("help.txt")
);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    Count,
    Index,
    Stats,
    Headers,
    Select,
    Filter,
    Slice,
    ToTsv,
    ToJson,
    Dump,
}

pub const COMMANDS: [(&str, Command); 10] = [
    ("count", Command::Count),
    ("index", Command::Index),
    ("stats", Command::Stats),
    ("headers", Command::Headers),
    ("select", Command::Select),
    ("filter", Command::Filter),
    ("slice", Command::Slice),
    ("to-tsv", Command::ToTsv),
    ("to-json", Command::ToJson),
    ("dump", Command::Dump),
];

impl Command {
    pub fn parse(word: &[u8]) -> Option<Command> {
        let hit = COMMANDS.iter().find(|c| c.0.as_bytes() == word);
        hit.map(|c| c.1)
    }

    pub fn name(self) -> &'static str {
        COMMANDS.iter().find(|c| c.1 == self).expect("listed").0
    }

    /// How many operands follow the command: COL, or COL OP VAL.
    pub fn arity(self) -> usize {
        match self {
            Command::Select | Command::Stats => 1,
            Command::Filter => 3,
            _ => 0,
        }
    }

    /// How many operands precede FILE, counting the command itself.
    pub fn file_slot(self) -> usize {
        1 + self.arity()
    }
}

#[derive(Debug)]
pub enum Input {
    /// No FILE: refused on a terminal.
    Implicit,
    Stdin,
    File(PathBuf),
}

#[derive(Debug)]
pub struct Opts {
    pub command: Command,
    pub args: Vec<String>,
    pub op: Option<Op>,
    pub input: Input,
    pub dialect: Options,
    pub comment: Option<u8>,
    pub jobs: usize,
    pub headers: bool,
    pub bom: bool,
    pub start: Option<usize>,
    pub len: Option<usize>,
    pub output: Option<PathBuf>,
    pub stride: Option<usize>,
}

impl Opts {
    /// The sink of `slice`.
    pub fn slice(&self) -> Slice {
        let out = Out::new(self.comment);
        Slice::new(self.dialect, self.start.unwrap_or(0), self.len, out)
    }
}

pub enum Action {
    Run(Box<Opts>),
    Help,
    Version,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Opt {
    Delimiter,
    Tsv,
    Quote,
    Comment,
    MaxFieldBytes,
    Jobs,
    Start,
    Len,
    Output,
    Stride,
    NoHeaders,
    Strict,
    Bom,
    KeepBom,
    Version,
}

/// Option, long name, short letter (0 for none), and its value's name if any.
const TABLE: [(Opt, &str, u8, &str); 15] = [
    (Opt::Delimiter, "delimiter", b'd', "CHAR"),
    (Opt::Tsv, "tsv", 0, ""),
    (Opt::Quote, "quote", b'q', "CHAR"),
    (Opt::Comment, "comment", 0, "CHAR"),
    (Opt::MaxFieldBytes, "max-field-bytes", 0, "N"),
    (Opt::Jobs, "jobs", 0, "N"),
    (Opt::Start, "start", 0, "N"),
    (Opt::Len, "len", 0, "M"),
    (Opt::Output, "output", b'o', "PATH"),
    (Opt::Stride, "stride", 0, "N"),
    (Opt::NoHeaders, "no-headers", 0, ""),
    (Opt::Strict, "strict", 0, ""),
    (Opt::Bom, "bom", 0, ""),
    (Opt::KeepBom, "keep-bom", 0, ""),
    (Opt::Version, "version", b'V', ""),
];

impl Opt {
    fn row(self) -> &'static (Opt, &'static str, u8, &'static str) {
        TABLE.iter().find(|t| t.0 == self).expect("listed option")
    }

    fn takes_value(self) -> bool {
        !self.row().3.is_empty()
    }

    /// `--name <VALUE>`, as error messages show it.
    fn shown(self) -> String {
        let (_, name, _, value) = self.row();
        format!("--{name} <{value}>")
    }

    fn long(name: &[u8]) -> Option<Opt> {
        let hit = TABLE.iter().find(|t| t.1.as_bytes() == name)?;
        Some(hit.0)
    }

    fn short(c: u8) -> Option<Opt> {
        let hit = TABLE.iter().find(|t| t.2 == c && c != 0)?;
        Some(hit.0)
    }
}

/// Upstream's option parser prints its errors with a usage block.
fn refuse<T>(msg: impl std::fmt::Display) -> Res<T> {
    usage(format!(
        "error: {msg}\n\nUsage: hcsv [OPTIONS]\n\nFor more information, try '--help'.\n"
    ))
}

fn utf8_message(arg_no: usize, base: usize, s: &[u8]) -> Option<String> {
    let at = bad_utf8(s)?;
    let byte = s.get(at).copied().unwrap_or(0);
    Some(format!(
        "argument {arg_no} is not valid UTF-8 (byte {}: 0x{byte:02x})",
        base + at
    ))
}

fn text(arg_no: usize, s: &OsStr) -> Res<&str> {
    match utf8_message(arg_no, 0, s.as_bytes()) {
        Some(msg) => usage(msg),
        None => Ok(s.to_str().expect("just checked")),
    }
}

/// Edit distance with adjacent transpositions.
fn distance(a: &[u8], b: &[u8]) -> usize {
    let mut rows = vec![(0..=b.len()).collect::<Vec<_>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let same = usize::from(a[i - 1] != b[j - 1]);
            let mut d = (rows[i - 1][j - 1] + same)
                .min(rows[i - 1][j] + 1)
                .min(row[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(rows[i - 2][j - 2] + 1);
            }
            row.push(d);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}

fn unknown<T>(flag: &str) -> Res<T> {
    let name = flag.trim_start_matches('-');
    let cap = match name.len() {
        0..=2 | 65.. => 0,
        3..=6 => 2,
        _ => 3,
    };
    let best = TABLE
        .iter()
        .map(|t| (distance(t.1.as_bytes(), name.as_bytes()), t.1))
        .filter(|(d, _)| (1..=cap).contains(d))
        .min_by_key(|(d, _)| *d);
    let tip = best.map_or(String::new(), |(_, long)| {
        format!("\n\n  tip: a similar argument exists: '--{long}'")
    });
    refuse(format!("unexpected argument '{flag}' found{tip}"))
}

fn byte(s: &str, what: &str) -> Res<u8> {
    match s.as_bytes() {
        b"\\t" | b"tab" => Ok(b'\t'),
        [b] if !matches!(b, b'\n' | b'\r') => Ok(*b),
        _ => usage(format!(
            "{what} must be one byte other than CR or LF (or \\t / tab), got '{s}'"
        )),
    }
}

fn number(opt: Opt, s: &str) -> Res<usize> {
    s.parse().or_else(|e: std::num::ParseIntError| {
        let limit = if *e.kind() == std::num::IntErrorKind::PosOverflow {
            format!(" at most {}", u64::MAX)
        } else {
            String::new()
        };
        refuse(format!(
            "invalid value '{s}' for '{}': expected a number{limit}",
            opt.shown()
        ))
    })
}

fn not_negative(opt: Opt, s: &str) -> Res<()> {
    if matches!(opt, Opt::Start | Opt::Len | Opt::Stride) && s.starts_with('-') {
        return usage(format!(
            "invalid value '{s}' for '--{}': must be a non-negative integer",
            opt.row().1
        ));
    }
    Ok(())
}

/// Splits `--name=value`.
fn split_long(word: &[u8]) -> (&[u8], Option<&[u8]>) {
    let body = &word[2..];
    match memchr::memchr(b'=', body) {
        Some(p) => (&body[..p], Some(&body[p + 1..])),
        None => (body, None),
    }
}

/// The option whose value is the next argument, if `word` leaves one owed.
/// `Err(())` stands for `--completions`, which is recognized but not an option.
fn owes_value(word: &[u8]) -> Option<Result<Opt, ()>> {
    if word.starts_with(b"--") {
        let (name, inline) = split_long(word);
        if inline.is_some() {
            return None;
        }
        if name == b"completions" {
            return Some(Err(()));
        }
        return Opt::long(name).filter(|o| o.takes_value()).map(Ok);
    }
    for (i, c) in word.iter().enumerate().skip(1) {
        match Opt::short(*c) {
            Some(o) if o.takes_value() => return (i + 1 == word.len()).then_some(Ok(o)),
            None if *c != b'h' => return None,
            _ => {}
        }
    }
    None
}

/// `--output=PATH` or `-oPATH`, whose bytes are not text.
fn is_inline_output(word: &[u8]) -> bool {
    if word.starts_with(b"--") {
        matches!(split_long(word), (b"output", Some(_)))
    } else {
        word.len() > 2 && word.starts_with(b"-o")
    }
}

/// Values that `filter` accepts although they look like options.
fn is_literal(word: &[u8]) -> bool {
    matches!(word, b"-h" | b"-d" | [b'-', b'0'..=b'9' | b'.', ..])
}

/// First pass: separates operands, with their argument numbers, from option words.
#[derive(Default)]
struct Words<'a> {
    options: Vec<&'a OsStr>,
    operands: Vec<(usize, &'a OsStr)>,
    command: Option<Command>,
    help: bool,
    /// The number of the `--` argument.
    literal_from: Option<usize>,
}

fn split(args: &[OsString]) -> Res<Words<'_>> {
    let mut w = Words::default();
    let mut owed: Option<Result<Opt, ()>> = None;
    let mut literal = false;
    for (i, arg) in args.iter().enumerate() {
        let (no, raw) = (i + 1, arg.as_bytes());
        if let Some(opt) = owed.take() {
            if opt != Ok(Opt::Output) {
                let v = text(no, arg)?;
                if let Ok(opt) = opt {
                    not_negative(opt, v)?;
                }
            }
            w.options.push(arg);
            continue;
        }
        if literal || raw.len() <= 1 || raw[0] != b'-' {
            if w.operands.is_empty() {
                w.command = Command::parse(raw);
            }
            w.operands.push((no, arg));
        } else if raw == b"--" {
            literal = true;
            w.literal_from = Some(no);
        } else if is_inline_output(raw) {
            w.options.push(arg);
        } else {
            let word = text(no, arg)?;
            if w.command == Some(Command::Filter) && w.operands.len() == 3 && is_literal(raw) {
                w.operands.push((no, arg));
            } else if matches!(word, "--help" | "--help-all" | "-h") {
                w.help = true;
            } else {
                owed = owes_value(raw);
                if word.starts_with("--")
                    && let (name, Some(v)) = split_long(raw)
                    && let Some(opt) = Opt::long(name)
                {
                    not_negative(opt, std::str::from_utf8(v).expect("part of a string"))?;
                }
                w.options.push(arg);
            }
        }
    }
    Ok(w)
}

/// `-c` for the character at `at`.
fn short_unit(word: &OsStr, at: usize) -> String {
    let rest = word.to_str().map_or("", |w| &w[at..]);
    rest.chars()
        .take(1)
        .fold("-".into(), |unit, c| unit + c.encode_utf8(&mut [0; 4]))
}

/// Second pass: option words to values. `Ok(None)` asks for the help page.
fn values(words: &[&OsStr]) -> Res<Option<Vec<(Opt, OsString)>>> {
    let mut found: Vec<(Opt, OsString)> = vec![];
    let mut early = false;
    let mut add = |opt: Opt, v: &[u8], early: bool| {
        if opt.takes_value() && found.iter().any(|f| f.0 == opt) {
            if early {
                return Ok(());
            }
            return refuse(format!(
                "the argument '{}' cannot be used multiple times",
                opt.shown()
            ));
        }
        found.push((opt, OsString::from_vec(v.to_vec())));
        Ok(())
    };
    let missing = |shown: &str| {
        refuse(format!(
            "a value is required for '{shown}' but none was supplied"
        ))
    };
    let mut it = words.iter();
    while let Some(word) = it.next() {
        let raw = word.as_bytes();
        if !raw.starts_with(b"--") {
            for at in 1..raw.len() {
                match Opt::short(raw[at]) {
                    None if raw[at] == b'h' => {
                        // The rest of this cluster must still make sense.
                        let claims = |c: &&u8| Opt::short(**c).is_some_and(Opt::takes_value);
                        let rest = raw[at + 1..].iter().take_while(|c| !claims(c));
                        let known = rest
                            .clone()
                            .take_while(|c| **c == b'h' || Opt::short(**c).is_some());
                        let known = known.count();
                        if !early && known < rest.count() {
                            return unknown(&short_unit(word, at + 1 + known));
                        }
                        early = true;
                    }
                    None => {
                        if !early {
                            return unknown(&short_unit(word, at));
                        }
                        // The rest of a multi-byte character is not an option either.
                        break;
                    }
                    Some(opt) if !opt.takes_value() => add(opt, b"", early)?,
                    Some(opt) if at + 1 < raw.len() => {
                        add(opt, &raw[at + 1..], early)?;
                        break;
                    }
                    Some(opt) => match it.next() {
                        Some(v) => add(opt, v.as_bytes(), early)?,
                        None if early => {}
                        None => return missing(&opt.shown()),
                    },
                }
            }
            continue;
        }
        let (name, inline) = split_long(raw);
        let shown = format!("--{}", String::from_utf8_lossy(name));
        if name == b"completions" {
            let shell = match inline {
                Some(v) => v,
                None => match it.next() {
                    Some(v) => v.as_bytes(),
                    None if early => continue,
                    None => return missing("--completions"),
                },
            };
            if !early && !matches!(shell, b"bash" | b"zsh" | b"fish") {
                let shell = String::from_utf8_lossy(shell);
                return refuse(format!(
                    "invalid value '{shell}' for '--completions': expected bash, zsh or fish"
                ));
            }
            early = true;
            continue;
        }
        let known = Opt::long(name);
        match (known, inline) {
            (Some(opt), Some(v)) if opt.takes_value() => add(opt, v, early)?,
            (Some(opt), None) if opt.takes_value() => match it.next() {
                Some(v) => add(opt, v.as_bytes(), early)?,
                None if early => {}
                None => return missing(&opt.shown()),
            },
            (Some(opt), None) => add(opt, b"", early)?,
            _ if early => {}
            (Some(_), Some(v)) => {
                let v = String::from_utf8_lossy(v);
                return refuse(format!(
                    "unexpected value '{v}' for '{shown}' found; no more were expected"
                ));
            }
            (None, Some(v)) if name == b"help" || name == b"help-all" => {
                let v = String::from_utf8_lossy(v);
                return refuse(format!(
                    "unexpected value '{v}' for '{shown}' found; no more were expected"
                ));
            }
            (None, _) => return unknown(&shown),
        }
    }
    Ok((!early).then_some(found))
}

/// Parses `argv[1..]`.
pub fn parse(args: &[OsString]) -> Res<Action> {
    if let [only] = args
        && (only == "--version" || only == "-V")
    {
        return Ok(Action::Version);
    }
    let w = split(args)?;
    let slot = w.command.map(Command::file_slot);
    for (k, (no, operand)) in w.operands.iter().enumerate() {
        // Only FILE may be any bytes; an unknown command has no FILE.
        if slot != Some(k) {
            text(*no, operand)?;
        }
    }
    let Some(found) = values(&w.options)? else {
        return Ok(Action::Help);
    };
    let get = |opt: Opt| found.iter().find(|f| f.0 == opt).map(|f| f.1.as_os_str());
    let word = |opt: Opt| get(opt).map(|v| v.to_str().expect("checked text"));
    let count = |opt: Opt| word(opt).map(|v| number(opt, v)).transpose();
    let max_field = count(Opt::MaxFieldBytes)?;
    let jobs = count(Opt::Jobs)?;
    let (start, len) = (count(Opt::Start)?, count(Opt::Len)?);
    let stride = count(Opt::Stride)?;

    let mut dialect = Options {
        strict_quotes: get(Opt::Strict).is_some(),
        max_field_bytes: max_field.unwrap_or(Options::RFC4180.max_field_bytes),
        ..Options::RFC4180
    };
    if let Some(q) = word(Opt::Quote) {
        dialect.quote = byte(q, "quote")?;
    }
    let tsv = get(Opt::Tsv).is_some();
    if tsv && get(Opt::Delimiter).is_some() {
        return usage("choose either --delimiter or --tsv");
    }
    if tsv {
        dialect.delimiter = b'\t';
    }
    if let Some(d) = word(Opt::Delimiter) {
        dialect.delimiter = byte(d, "delimiter")?;
    }
    if dialect.delimiter == dialect.quote {
        return usage("delimiter and quote must differ");
    }
    let comment = word(Opt::Comment).map(|c| byte(c, "comment")).transpose()?;
    if comment.is_some_and(|c| c == dialect.quote || c == dialect.delimiter) {
        return usage("comment must differ from quote and delimiter");
    }
    if jobs.is_some_and(|n| !(1..=32).contains(&n)) {
        return usage("--jobs must be in 1..32");
    }
    let jobs = jobs.unwrap_or(1);
    if get(Opt::Bom).is_some() && get(Opt::KeepBom).is_some() {
        return usage("choose either --bom or --keep-bom");
    }
    if stride.is_some_and(|n| !(1..=MAX_STRIDE).contains(&n)) {
        return usage(format!("--stride must be in 1..{MAX_STRIDE}"));
    }
    let output = get(Opt::Output).map(PathBuf::from);
    if output.as_ref().is_some_and(|p| p.as_os_str().is_empty()) {
        return usage("invalid empty --output path");
    }
    if w.help {
        return Ok(Action::Help);
    }
    if get(Opt::Version).is_some() {
        return usage("use --version on its own");
    }

    let Some((_, first)) = w.operands.first() else {
        return usage("missing command (try 'hcsv --help')");
    };
    let Some(command) = w.command else {
        let first = first.to_string_lossy();
        return usage(format!("unknown command '{first}' (try 'hcsv --help')"));
    };
    let headers = get(Opt::NoHeaders).is_none();
    if command == Command::Headers && !headers {
        return usage("'headers' cannot be used with --no-headers");
    }
    let slot = command.file_slot();
    if w.operands.len() < slot {
        return usage(match command {
            Command::Stats => "'stats' requires COL (e.g. hcsv stats amount [FILE])",
            Command::Select => "'select' requires a column list (e.g. hcsv select 1,3 [FILE])",
            _ => "'filter' requires COL OP VAL (e.g. hcsv filter col '==' val [FILE])",
        });
    }
    if let Some((_, extra)) = w.operands.get(slot + 1) {
        let name = command.name();
        let extra = extra.to_string_lossy();
        return usage(format!("unexpected argument '{extra}' for '{name}'"));
    }
    if (start.is_some() || len.is_some()) && command != Command::Slice {
        return usage("'--start' and '--len' only apply to 'slice'");
    }
    if (output.is_some() || stride.is_some()) && command != Command::Index {
        return usage("'--output' and '--stride' only apply to 'index'");
    }
    let args: Vec<String> = w.operands[1..slot]
        .iter()
        .map(|a| a.1.to_string_lossy().into_owned())
        .collect();
    let op = match command {
        Command::Filter => Some(Op::parse(&args[1])?),
        _ => None,
    };
    let input = match w.operands.get(slot) {
        None => Input::Implicit,
        // After `--`, a lone dash is a file name.
        Some((no, dash)) if *dash == "-" && w.literal_from.is_none_or(|l| *no < l) => Input::Stdin,
        Some((_, path)) => Input::File(PathBuf::from(path)),
    };
    let from_file = matches!(input, Input::File(_));
    if command == Command::Index && !from_file {
        return usage("'index' requires a regular input file (cannot index stdin)");
    }
    let splittable = matches!(command, Command::Count | Command::Stats | Command::Index);
    if jobs > 1 && (!from_file || !splittable || comment.is_some()) {
        return usage("parallel jobs require count, stats or index on a file without --comment");
    }
    Ok(Action::Run(Box::new(Opts {
        command,
        args,
        op,
        input,
        dialect,
        comment,
        jobs,
        headers,
        bom: get(Opt::KeepBom).is_none(),
        start,
        len,
        output,
        stride,
    })))
}
