//! Command line: argument scanning, config files, option values and the resulting [`Options`].
use crate::engine;
use crate::glob::{self, Glob};
use crate::types::{Defs, Filter};
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Lines,
    Files,
    Count,
    CountMatches,
    List,
    FilesWithoutMatch,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CaseMode {
    Sensitive,
    Insensitive,
    Smart,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RegexEngine {
    Default,
    Pcre2,
    Auto,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Encoding {
    Auto,
    None,
    Utf8,
    Utf16Le,
    Utf16Be,
    Latin1,
}

/// How ripgrep would read a named file, which decides where a late NUL byte stops output.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mmap {
    Auto,
    Always,
    Never,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortKey {
    None,
    Path,
    Modified,
    Accessed,
    Created,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Buffering {
    Auto,
    Line,
    Block,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorWhen {
    Never,
    Always,
    Auto,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Color {
    Ansi(u8),
    Ansi256(u8),
    Rgb(u8, u8, u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Style {
    pub fg: Option<Color>,
    pub bg: Option<Color>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub intense: bool,
}

impl Style {
    pub fn is_plain(&self) -> bool {
        self.fg.is_none() && self.bg.is_none() && !self.bold && !self.italic && !self.underline
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Styles {
    pub path: Style,
    pub line: Style,
    pub column: Style,
    pub matched: Style,
    pub highlight: Style,
}

#[derive(Clone)]
pub struct Options {
    pub mode: Mode,
    pub json: bool,
    pub hidden: bool,
    pub no_ignore: bool,
    pub no_ignore_vcs: bool,
    pub no_ignore_parent: bool,
    pub no_ignore_dot: bool,
    pub no_ignore_global: bool,
    pub no_ignore_exclude: bool,
    pub no_ignore_files: bool,
    pub ignore_file_case_insensitive: bool,
    pub no_require_git: bool,
    pub one_file_system: bool,
    pub follow: bool,
    pub vimgrep: bool,
    pub stats: bool,
    pub passthru: bool,
    pub crlf: bool,
    pub ignore_case: bool,
    pub case_mode: CaseMode,
    pub fixed: bool,
    pub no_messages: bool,
    pub quiet: bool,
    pub invert: bool,
    pub word: bool,
    pub line_regexp: bool,
    pub only_matching: bool,
    pub text: bool,
    pub binary: bool,
    pub search_zip: bool,
    pub encoding: Encoding,
    pub cache: Option<bool>,
    pub mmap: Mmap,
    pub multiline: bool,
    /// `-U` was given together with `--null-data`, whose records replace it.
    pub multiline_requested: bool,
    pub multiline_dotall: bool,
    pub engine: RegexEngine,
    pub no_unicode: bool,
    pub include_zero: bool,
    pub max_columns: Option<usize>,
    pub max_columns_preview: bool,
    pub trim: bool,
    pub with_filename: Option<bool>,
    pub line_number: Option<bool>,
    pub heading: Option<bool>,
    pub column: Option<bool>,
    pub byte_offset: bool,
    pub null_sep: bool,
    pub null_data: bool,
    pub path_separator: Option<u8>,
    pub hyperlink: bool,
    pub sort: SortKey,
    pub sort_reverse: bool,
    pub buffering: Buffering,
    pub color: ColorWhen,
    pub styles: Styles,
    pub before: u64,
    pub after: u64,
    pub threads: u64,
    pub limit: Option<u64>,
    pub max_depth: Option<u64>,
    pub max_filesize: Option<u64>,
    pub replace: Option<String>,
    pub match_sep: Vec<u8>,
    pub context_sep: Vec<u8>,
    pub group_sep: Option<String>,
    pub patterns: Vec<String>,
    pub pattern_files: Vec<Vec<u8>>,
    pub ignore_files: Vec<Vec<u8>>,
    pub roots: Vec<Vec<u8>>,
    /// No path was given, so the working directory is walked and `./` is not printed.
    pub implicit_root: bool,
    pub globs: Vec<Glob>,
    pub types: Filter,
}

impl Options {
    pub fn message(&self, text: &str) {
        if !self.no_messages {
            eprintln!("hgrep: {text}");
        }
    }

    pub fn is_count(&self) -> bool {
        matches!(self.mode, Mode::Count | Mode::CountMatches)
    }

    /// `-q` can stop at the first match unless a summary needs every file.
    pub fn stop_on_match(&self) -> bool {
        self.quiet && !self.stats && !self.json
    }

    pub fn sorts_by_time(&self) -> bool {
        !matches!(self.sort, SortKey::None | SortKey::Path)
    }

    pub fn use_heading(&self) -> bool {
        self.heading == Some(true) && !self.json && !self.vimgrep && self.mode == Mode::Lines
    }

    pub fn show_name(&self) -> bool {
        self.with_filename == Some(true)
    }

    pub fn show_line_number(&self) -> bool {
        self.line_number == Some(true)
    }

    pub fn show_column(&self) -> bool {
        self.column == Some(true)
    }

    /// Fills the defaults that depend on the terminal and on what is searched.
    pub fn resolve_output(&mut self, tty: bool, single_file: bool, sole_stdin: bool) {
        let name = *self
            .with_filename
            .get_or_insert(self.vimgrep || !single_file);
        let column = *self.column.get_or_insert(self.vimgrep);
        self.line_number
            .get_or_insert(self.vimgrep || (tty && !sole_stdin) || column || self.json);
        self.heading.get_or_insert(!self.vimgrep && tty && name);
    }
}

/// Why parsing did not produce options.
pub enum Stop {
    Usage(String),
    Help,
    Version,
    TypeList(String),
}

type Res<T> = Result<T, Stop>;

fn usage<T>(msg: impl Into<String>) -> Res<T> {
    Err(Stop::Usage(msg.into()))
}

#[derive(Clone, Copy)]
struct Flag {
    long: &'static str,
    short: u8,
    value: bool,
}

const fn f(long: &'static str, short: u8) -> Flag {
    Flag {
        long,
        short,
        value: false,
    }
}

const fn v(long: &'static str, short: u8) -> Flag {
    Flag {
        long,
        short,
        value: true,
    }
}

#[rustfmt::skip]
const FLAGS: &[Flag] = &[
    f("type-list", 0), f("no-encoding", 0), f("json", 0), f("files", 0), f("count", b'c'),
    f("count-matches", 0), f("include-zero", 0), f("no-include-zero", 0),
    f("files-with-matches", b'l'), f("files-without-match", 0), f("hidden", b'.'),
    f("no-hidden", 0), f("no-ignore", 0), f("no-ignore-vcs", 0), f("no-ignore-parent", 0),
    f("no-require-git", 0), f("follow", b'L'), f("no-follow", 0), f("mmap", 0), f("no-mmap", 0),
    f("cache", 0), f("no-cache", 0), f("vimgrep", 0), f("stats", 0), f("passthru", 0),
    f("trim", 0), f("crlf", 0), f("no-crlf", 0), f("unrestricted", b'u'), f("ignore-case", b'i'),
    f("case-sensitive", b's'), f("smart-case", b'S'), f("fixed-strings", b'F'),
    f("multiline", b'U'), f("no-multiline", 0), f("multiline-dotall", 0),
    f("no-multiline-dotall", 0), f("pcre2", b'P'), f("no-pcre2", 0), f("auto-hybrid-regex", 0),
    f("text", b'a'), f("binary", 0), f("search-zip", b'z'), f("no-search-zip", 0),
    f("no-messages", 0), f("invert-match", b'v'), f("word-regexp", b'w'), f("line-regexp", b'x'),
    f("only-matching", b'o'), f("quiet", b'q'), f("pretty", b'p'), f("null", b'0'),
    f("null-data", 0), v("path-separator", 0), v("hyperlink-format", 0), f("no-unicode", 0),
    f("no-pcre2-unicode", 0), f("unicode", 0), f("pcre2-unicode", 0),
    f("no-glob-case-insensitive", 0), f("no-ignore-dot", 0), f("no-ignore-global", 0),
    f("no-ignore-exclude", 0), f("no-ignore-files", 0), f("ignore-file-case-insensitive", 0),
    f("one-file-system", 0), f("require-git", 0), f("column", 0), f("no-column", 0),
    f("byte-offset", b'b'), f("no-byte-offset", 0), f("no-config", 0), f("heading", 0),
    f("no-heading", 0), f("with-filename", b'H'), f("no-filename", b'I'), f("line-number", b'n'),
    f("no-line-number", b'N'), f("max-columns-preview", 0), f("no-max-columns-preview", 0),
    f("line-buffered", 0), f("block-buffered", 0), v("threads", b'j'), v("sort", 0),
    v("sortr", 0), f("sort-files", 0), f("no-sort-files", 0), v("after-context", b'A'),
    v("before-context", b'B'), v("context", b'C'), v("max-count", b'm'), v("max-depth", b'd'),
    v("maxdepth", 0), v("max-filesize", 0), v("max-columns", b'M'), v("replace", b'r'),
    v("color", 0), v("colors", 0), v("field-match-separator", 0),
    v("field-context-separator", 0), v("context-separator", 0), f("no-context-separator", 0),
    v("glob", b'g'), v("glob-not", b'G'), v("iglob", 0), f("glob-case-insensitive", 0),
    v("ignore-file", 0), v("type-add", 0), v("type-clear", 0), v("type", b't'),
    v("type-not", b'T'), v("encoding", b'E'), v("engine", 0), v("regexp", b'e'), v("file", b'f'),
    f("help", b'h'), f("version", b'V'), v("completions", 0),
];

fn long_flag(name: &[u8]) -> Option<&'static Flag> {
    FLAGS.iter().find(|f| f.long.as_bytes() == name)
}

fn short_flag(b: u8) -> Option<&'static Flag> {
    FLAGS.iter().find(|f| f.short == b && b != 0)
}

/// One argument of the command line.
enum Token<'a> {
    /// A flag and its value if it takes one.
    Flag(&'static Flag, Option<&'a [u8]>),
    Unknown(String),
    /// A value given to a flag that takes none.
    Extra(String, &'a [u8]),
    MissingValue,
    Word(&'a [u8]),
}

/// Splits arguments the way the option table reads them.
fn tokens(args: &[Vec<u8>]) -> Vec<(usize, Token<'_>)> {
    let mut out = vec![];
    let mut it = args.iter().enumerate();
    while let Some((i, a)) = it.next() {
        if a == b"--" {
            out.extend(it.by_ref().map(|(i, a)| (i, Token::Word(a))));
            break;
        }
        if let Some(body) = a.strip_prefix(b"--") {
            let eq = body.iter().position(|b| *b == b'=');
            let name = &body[..eq.unwrap_or(body.len())];
            let shown = format!("--{}", String::from_utf8_lossy(name));
            let inline = eq.map(|e| &body[e + 1..]);
            let tok = match (long_flag(name), inline) {
                (None, _) => Token::Unknown(shown),
                (Some(f), v) if f.value => match v.or_else(|| it.next().map(|(_, a)| &a[..])) {
                    None => Token::MissingValue,
                    v => Token::Flag(f, v),
                },
                (Some(_), Some(v)) => Token::Extra(shown, v),
                (Some(f), None) => Token::Flag(f, None),
            };
            out.push((i, tok));
            continue;
        }
        if a.len() < 2 || a[0] != b'-' {
            out.push((i, Token::Word(a)));
            continue;
        }
        let mut k = 1;
        while k < a.len() {
            let Some(f) = short_flag(a[k]) else {
                let rest = String::from_utf8_lossy(&a[k..]);
                let c = rest.chars().next().unwrap_or('\0');
                out.push((i, Token::Unknown(format!("-{c}"))));
                k += c.len_utf8();
                continue;
            };
            k += 1;
            if !f.value {
                out.push((i, Token::Flag(f, None)));
                continue;
            }
            let value = if k == a.len() {
                it.next().map(|(_, a)| &a[..])
            } else {
                Some(a[k..].strip_prefix(b"=").unwrap_or(&a[k..]))
            };
            out.push((
                i,
                match value {
                    None => Token::MissingValue,
                    v => Token::Flag(f, v),
                },
            ));
            break;
        }
    }
    out
}

/// Reports the first argument that must be UTF-8 and is not. Paths may hold any bytes.
fn check_utf8(args: &[Vec<u8>]) -> Res<()> {
    let bad = |i: usize, base: usize, b: &[u8]| -> Res<()> {
        match std::str::from_utf8(b) {
            Ok(_) => Ok(()),
            Err(e) => {
                let at = e.valid_up_to();
                usage(format!(
                    "argument {} is not valid UTF-8 (byte {}: 0x{:02x})",
                    i + 1,
                    base + at,
                    b[at]
                ))
            }
        }
    };
    const PATTERN: &str = "pattern given is not valid UTF-8";
    let given = |names: &[&str]| {
        tokens(args)
            .iter()
            .any(|(_, t)| matches!(t, Token::Flag(f, ..) if names.contains(&f.long)))
    };
    let mut pattern_seen = given(&["regexp", "file", "files"]);
    let mut i = 0;
    let mut only_words = false;
    let value = |i: usize, base: usize, long: &str, b: &[u8]| match long {
        "regexp" if std::str::from_utf8(b).is_err() => usage(PATTERN),
        "replace" if std::str::from_utf8(b).is_err() => {
            usage("error parsing flag -r: replacement value is not valid UTF-8")
        }
        "file" | "ignore-file" => Ok(()),
        _ => bad(i, base, b),
    };
    while i < args.len() {
        let a = &args[i];
        i += 1;
        if only_words || a.len() < 2 || a[0] != b'-' {
            if !pattern_seen {
                pattern_seen = true;
                if std::str::from_utf8(a).is_err() {
                    return usage(PATTERN);
                }
            }
            continue;
        }
        if a == b"--" {
            only_words = true;
            continue;
        }
        if a.starts_with(b"--") {
            let eq = a.iter().position(|b| *b == b'=').unwrap_or(a.len());
            bad(i - 1, 0, &a[..eq])?;
            let flag = long_flag(&a[2..eq]).filter(|f| f.value);
            if eq < a.len() {
                value(i - 1, eq + 1, flag.map_or("", |f| f.long), &a[eq + 1..])?;
            } else if let Some(f) = flag
                && i < args.len()
            {
                value(i, 0, f.long, &args[i])?;
                i += 1;
            }
            continue;
        }
        let k = (1..a.len())
            .find(|k| a[*k] >= 0x80 || short_flag(a[*k]).is_some_and(|f| f.value))
            .unwrap_or(a.len());
        match a.get(k).and_then(|b| short_flag(*b)) {
            Some(f) if k + 1 < a.len() => {
                let at = k + 1 + usize::from(a[k + 1] == b'=');
                value(i - 1, at, f.long, &a[at..])?;
            }
            Some(f) if i < args.len() => {
                value(i, 0, f.long, &args[i])?;
                i += 1;
            }
            Some(_) => {}
            None => bad(i - 1, 0, a)?,
        }
    }
    Ok(())
}

/// Puts the arguments of the config file named by the environment before `args`.
fn with_config(args: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    use std::os::unix::ffi::OsStrExt;
    let off = tokens(&args)
        .iter()
        .any(|(_, t)| matches!(t, Token::Flag(f, ..) if f.long == "no-config"));
    let found = [
        "HGREP_CONFIG_PATH",
        "BGREP_CONFIG_PATH",
        "RIPGREP_CONFIG_PATH",
    ]
    .iter()
    .find_map(|n| {
        let v = std::env::var_os(n).filter(|v| !v.is_empty())?;
        Some((n, v))
    });
    let Some((name, path)) = found.filter(|_| !off) else {
        return args;
    };
    let data = match std::fs::read(&path) {
        Ok(d) => d,
        Err(e) => {
            let shown = String::from_utf8_lossy(path.as_bytes());
            let kind = config_error(&e);
            eprintln!("hgrep: failed to read the file specified in {name}: {shown}: {kind}");
            return args;
        }
    };
    let data = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&data);
    let mut out: Vec<Vec<u8>> = data
        .split(|b| *b == b'\n')
        .map(|l| String::from_utf8_lossy(l).trim().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::into_bytes)
        .collect();
    out.extend(args);
    out
}

fn config_error(e: &std::io::Error) -> String {
    crate::os::error_text(e)
}

fn unescape(raw: &str) -> Vec<u8> {
    let b = raw.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut it = b.iter().copied().collect::<VecDeque<u8>>();
    while let Some(c) = it.pop_front() {
        if c != b'\\' {
            out.push(c);
            continue;
        }
        let Some(e) = it.pop_front() else {
            out.push(c);
            break;
        };
        match e {
            b'0' => out.push(0),
            b'\\' => out.push(b'\\'),
            b'r' => out.push(13),
            b'n' => out.push(10),
            b't' => out.push(9),
            b'x' => {
                let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
                let mut seen = b"\\x".to_vec();
                let mut value = Some(0u8);
                for _ in 0..2 {
                    let Some(d) = it.pop_front() else {
                        value = None;
                        break;
                    };
                    seen.push(d);
                    value = value.zip(hex(d)).map(|(v, d)| v << 4 | d);
                    if value.is_none() {
                        break;
                    }
                }
                match value {
                    Some(v) => out.push(v),
                    None => out.extend(seen),
                }
            }
            _ => out.extend([b'\\', e]),
        }
    }
    out
}

fn count_value(text: &str, flag: &str) -> Res<u64> {
    let digits = text.strip_prefix('+').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return usage(format!("invalid number '{text}' for '{flag}'"));
    }
    digits.parse().or_else(|_| {
        usage(format!(
            "invalid number '{text}' for '{flag}': number too large"
        ))
    })
}

fn file_size(text: &str) -> Res<u64> {
    const P: &str = "error parsing flag --max-filesize:";
    if text.is_empty() {
        return usage(format!("{P} invalid empty size"));
    }
    let (digits, mult) = match text.as_bytes()[text.len() - 1].to_ascii_lowercase() {
        b'k' => (&text[..text.len() - 1], 1u64 << 10),
        b'm' => (&text[..text.len() - 1], 1 << 20),
        b'g' => (&text[..text.len() - 1], 1 << 30),
        _ => (text, 1),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return usage(format!("{P} invalid size '{text}'"));
    }
    match digits.parse::<u64>().ok().and_then(|n| n.checked_mul(mult)) {
        Some(n) => Ok(n),
        None => usage(format!("{P} size '{text}' too large")),
    }
}

fn encoding(v: &str) -> Res<Encoding> {
    Ok(match v.to_ascii_lowercase().as_str() {
        "auto" => Encoding::Auto,
        "none" => Encoding::None,
        "utf-8" | "utf8" => Encoding::Utf8,
        "utf-16" | "utf16" | "utf-16le" | "utf16le" => Encoding::Utf16Le,
        "utf-16be" | "utf16be" => Encoding::Utf16Be,
        // WHATWG treats Latin-1 as an alias of windows-1252.
        "latin1" | "latin-1" | "iso-8859-1" | "iso_8859_1" | "l1" | "iso-ir-100" | "cp819"
        | "ibm819" | "windows-1252" | "cp1252" | "win1252" | "x-cp1252" | "ascii" | "us-ascii"
        | "ansi_x3.4-1968" => Encoding::Latin1,
        _ => return usage(format!("error parsing flag -E: unknown encoding '{v}'")),
    })
}

fn sort_key(v: &str) -> Res<SortKey> {
    Ok(match v {
        "none" => SortKey::None,
        "path" => SortKey::Path,
        "modified" => SortKey::Modified,
        "accessed" => SortKey::Accessed,
        "created" => SortKey::Created,
        _ => {
            return usage(format!(
                "invalid sort '{v}' (expected none, path, modified, accessed, or created)"
            ));
        }
    })
}

fn color(arg: &str, spec: &str) -> Res<Color> {
    const P: &str = "error parsing flag --colors:";
    const NAMES: [&str; 8] = [
        "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
    ];
    if let Some(i) = NAMES.iter().position(|n| *n == arg) {
        return Ok(Color::Ansi(i as u8));
    }
    let byte = |s: &str| {
        let hex = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"));
        let (digits, radix) = hex.map_or((s, 10), |h| (h, 16));
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(digits, radix)
            .ok()
            .and_then(|n| u8::try_from(n).ok())
    };
    if arg.contains(',') {
        let parts: Vec<Option<u8>> = arg.split(',').map(byte).collect();
        return match parts[..] {
            [Some(r), Some(g), Some(b)] => Ok(Color::Rgb(r, g, b)),
            _ => usage(format!("{P} invalid RGB color in '{spec}'")),
        };
    }
    if arg.starts_with(|c: char| c.is_ascii_digit()) {
        return byte(arg).map(Color::Ansi256).map_or_else(
            || usage(format!("{P} unrecognized ansi256 color '{arg}'")),
            Ok,
        );
    }
    usage(format!("{P} unrecognized color name '{arg}'"))
}

fn apply_color(styles: &mut Styles, val: &str) -> Res<()> {
    const P: &str = "error parsing flag --colors:";
    if val.is_empty() {
        return usage(format!("{P} invalid empty color spec"));
    }
    let bad = || usage(format!("{P} unrecognized color spec '{val}'"));
    let Some((role, rest)) = val.split_once(':') else {
        return bad();
    };
    let style = match role {
        "path" => &mut styles.path,
        "line" => &mut styles.line,
        "column" => &mut styles.column,
        "match" => &mut styles.matched,
        "highlight" => &mut styles.highlight,
        _ => return usage(format!("{P} unrecognized output type '{role}'")),
    };
    if rest == "none" {
        *style = Style::default();
        return Ok(());
    }
    let Some((attr, arg)) = rest.split_once(':') else {
        return bad();
    };
    if arg.is_empty() || arg.contains(':') {
        return bad();
    }
    match attr {
        "fg" => style.fg = Some(color(arg, val)?),
        "bg" => style.bg = Some(color(arg, val)?),
        "style" => {
            let (on, name) = match arg.strip_prefix("no") {
                Some(n) => (false, n),
                None => (true, arg),
            };
            *match name {
                "bold" => &mut style.bold,
                "intense" => &mut style.intense,
                "underline" => &mut style.underline,
                "italic" => &mut style.italic,
                _ => return usage(format!("{P} unrecognized style attribute '{arg}'")),
            } = on;
        }
        _ => return usage(format!("{P} unrecognized attribute '{attr}'")),
    }
    Ok(())
}

fn defaults() -> Options {
    let fg = |c| Style {
        fg: Some(Color::Ansi(c)),
        ..Style::default()
    };
    Options {
        mode: Mode::Lines,
        json: false,
        hidden: false,
        no_ignore: false,
        no_ignore_vcs: false,
        no_ignore_parent: false,
        no_ignore_dot: false,
        no_ignore_global: false,
        no_ignore_exclude: false,
        no_ignore_files: false,
        ignore_file_case_insensitive: false,
        no_require_git: false,
        one_file_system: false,
        follow: false,
        vimgrep: false,
        stats: false,
        passthru: false,
        crlf: false,
        ignore_case: false,
        case_mode: CaseMode::Sensitive,
        fixed: false,
        no_messages: false,
        quiet: false,
        invert: false,
        word: false,
        line_regexp: false,
        only_matching: false,
        text: false,
        binary: false,
        search_zip: false,
        encoding: Encoding::Auto,
        cache: None,
        mmap: Mmap::Auto,
        multiline: false,
        multiline_requested: false,
        multiline_dotall: false,
        engine: RegexEngine::Default,
        no_unicode: false,
        include_zero: false,
        max_columns: None,
        max_columns_preview: false,
        trim: false,
        with_filename: None,
        line_number: None,
        heading: None,
        column: None,
        byte_offset: false,
        null_sep: false,
        null_data: false,
        path_separator: None,
        hyperlink: false,
        sort: SortKey::None,
        sort_reverse: false,
        buffering: Buffering::Auto,
        color: ColorWhen::Auto,
        styles: Styles {
            path: fg(5),
            line: fg(2),
            column: Style::default(),
            matched: Style {
                bold: true,
                ..fg(1)
            },
            highlight: Style::default(),
        },
        before: 0,
        after: 0,
        threads: 0,
        limit: None,
        max_depth: None,
        max_filesize: None,
        replace: None,
        match_sep: b":".to_vec(),
        context_sep: b"-".to_vec(),
        group_sep: Some("--".into()),
        patterns: vec![],
        pattern_files: vec![],
        ignore_files: vec![],
        roots: vec![],
        implicit_root: false,
        globs: vec![],
        types: Filter::default(),
    }
}

/// Reads the command line, with the config file's arguments in front.
pub fn parse(args: Vec<Vec<u8>>) -> Res<Options> {
    check_utf8(&args)?;
    parse_args(&with_config(args))
}

fn parse_args(args: &[Vec<u8>]) -> Res<Options> {
    let toks = tokens(args);
    // An information flag wins over any later mistake, but not over an earlier one.
    let mut info: Option<Stop> = None;
    for (_, t) in &toks {
        match t {
            Token::Unknown(name) if info.is_none() => {
                return usage(format!("unrecognized flag '{name}'"));
            }
            Token::Extra(name, v) if info.is_none() => {
                let v = String::from_utf8_lossy(v);
                return usage(format!(
                    "unexpected value '{v}' for '{name}' found; no more were expected"
                ));
            }
            Token::MissingValue if info.is_none() => {
                let last = String::from_utf8_lossy(&args[args.len() - 1]);
                let name = if last.starts_with("--") {
                    last.to_string()
                } else {
                    format!("-{}", last.chars().last().unwrap_or('-'))
                };
                return usage(format!("flag '{name}' requires a value"));
            }
            Token::Flag(f, ..) if f.long == "help" => drop(info.get_or_insert(Stop::Help)),
            Token::Flag(f, ..) if f.long == "version" => {
                info.get_or_insert(Stop::Version);
            }
            Token::Flag(f, Some(v)) if f.long == "completions" && info.is_none() => {
                if ![&b"bash"[..], b"zsh", b"fish"].contains(v) {
                    let v = String::from_utf8_lossy(v);
                    return usage(format!(
                        "invalid value '{v}' for '--completions': expected bash, zsh or fish"
                    ));
                }
                info = Some(Stop::Help);
            }
            _ => {}
        }
    }
    if let Some(s) = info {
        return Err(s);
    }
    let mut o = defaults();
    let mut words: Vec<Vec<u8>> = vec![];
    let mut unrestricted = 0;
    let (mut ctx, mut before, mut after) = (None, None, None);
    let mut type_list = false;
    let mut defs: Option<Defs> = None;
    let mut types: Vec<(String, bool)> = vec![];
    let mut globs: Vec<(String, bool)> = vec![];
    let mut glob_fold = false;
    // Errors name the last spelling of a flag anywhere on the line.
    let label = |long: &str, short: u8| {
        for a in args.iter().rev() {
            if !a.is_ascii() {
                continue;
            }
            let a = String::from_utf8_lossy(a);
            if a == long || a.starts_with(&format!("{long}=")) {
                return long.to_string();
            }
            if a.len() >= 2
                && a.starts_with('-')
                && !a.starts_with("--")
                && a.contains(short as char)
            {
                return format!("-{}", short as char);
            }
        }
        long.to_string()
    };
    for (_, t) in &toks {
        let (flag, value) = match t {
            Token::Word(w) => {
                words.push(w.to_vec());
                continue;
            }
            Token::Flag(f, v) => (f.long, v.unwrap_or_default()),
            _ => continue,
        };
        let text = || String::from_utf8_lossy(value).into_owned();
        let number = |long: &str, short: u8| count_value(&text(), &label(long, short));
        match flag {
            "type-list" => type_list = true,
            "no-encoding" => o.encoding = Encoding::Auto,
            "json" => (o.json, o.mode) = (true, Mode::Lines),
            "files" => (o.json, o.mode) = (false, Mode::Files),
            "count" => (o.json, o.mode) = (false, Mode::Count),
            "count-matches" => (o.json, o.mode) = (false, Mode::CountMatches),
            "files-with-matches" => (o.json, o.mode) = (false, Mode::List),
            "files-without-match" => (o.json, o.mode) = (false, Mode::FilesWithoutMatch),
            "include-zero" => o.include_zero = true,
            "no-include-zero" => o.include_zero = false,
            "sort-files" => (o.sort, o.sort_reverse) = (SortKey::Path, false),
            "no-sort-files" => (o.sort, o.sort_reverse) = (SortKey::None, false),
            "hidden" => o.hidden = true,
            "no-hidden" => o.hidden = false,
            "no-ignore" => o.no_ignore = true,
            "no-ignore-vcs" => o.no_ignore_vcs = true,
            "no-ignore-parent" => o.no_ignore_parent = true,
            "no-require-git" => o.no_require_git = true,
            "require-git" => o.no_require_git = false,
            "follow" => o.follow = true,
            "no-follow" => o.follow = false,
            "vimgrep" => o.vimgrep = true,
            "stats" => o.stats = true,
            "passthru" => {
                o.passthru = true;
                (ctx, before, after) = (None, None, None);
            }
            "trim" => o.trim = true,
            "crlf" => (o.crlf, o.null_data) = (true, false),
            "no-crlf" => o.crlf = false,
            "null-data" => (o.crlf, o.null_data) = (false, true),
            "unrestricted" => {
                unrestricted += 1;
                match unrestricted {
                    1 => o.no_ignore = true,
                    2 => o.hidden = true,
                    3 => (o.binary, o.text) = (true, false),
                    _ => {}
                }
            }
            "ignore-case" => o.case_mode = CaseMode::Insensitive,
            "case-sensitive" => o.case_mode = CaseMode::Sensitive,
            "smart-case" => o.case_mode = CaseMode::Smart,
            "fixed-strings" => o.fixed = true,
            "multiline" => o.multiline = true,
            "no-multiline" => o.multiline = false,
            "multiline-dotall" => o.multiline_dotall = true,
            "no-multiline-dotall" => o.multiline_dotall = false,
            "pcre2" => o.engine = RegexEngine::Pcre2,
            "no-pcre2" => o.engine = RegexEngine::Default,
            "auto-hybrid-regex" => o.engine = RegexEngine::Auto,
            "text" => (o.text, o.binary) = (true, false),
            "binary" => (o.text, o.binary) = (false, true),
            "search-zip" => o.search_zip = true,
            "no-search-zip" => o.search_zip = false,
            "cache" => o.cache = Some(true),
            "no-cache" => o.cache = Some(false),
            "mmap" => o.mmap = Mmap::Always,
            "no-mmap" => o.mmap = Mmap::Never,
            "no-messages" => o.no_messages = true,
            "invert-match" => o.invert = true,
            "word-regexp" => (o.word, o.line_regexp) = (true, false),
            "line-regexp" => (o.word, o.line_regexp) = (false, true),
            "only-matching" => o.only_matching = true,
            "quiet" => o.quiet = true,
            "pretty" => {
                o.color = ColorWhen::Always;
                (o.heading, o.line_number) = (Some(true), Some(true));
            }
            "null" => o.null_sep = true,
            "no-unicode" | "no-pcre2-unicode" => o.no_unicode = true,
            "unicode" | "pcre2-unicode" => o.no_unicode = false,
            "glob-case-insensitive" => glob_fold = true,
            "no-glob-case-insensitive" => glob_fold = false,
            "no-ignore-dot" => o.no_ignore_dot = true,
            "no-ignore-global" => o.no_ignore_global = true,
            "no-ignore-exclude" => o.no_ignore_exclude = true,
            "no-ignore-files" => o.no_ignore_files = true,
            "ignore-file-case-insensitive" => o.ignore_file_case_insensitive = true,
            "one-file-system" => o.one_file_system = true,
            "column" => o.column = Some(true),
            "no-column" => o.column = Some(false),
            "byte-offset" => o.byte_offset = true,
            "no-byte-offset" => o.byte_offset = false,
            "heading" => o.heading = Some(true),
            "no-heading" => o.heading = Some(false),
            "with-filename" => o.with_filename = Some(true),
            "no-filename" => o.with_filename = Some(false),
            "line-number" => o.line_number = Some(true),
            "no-line-number" => o.line_number = Some(false),
            "no-context-separator" => o.group_sep = None,
            "max-columns-preview" => o.max_columns_preview = true,
            "no-max-columns-preview" => o.max_columns_preview = false,
            "line-buffered" => o.buffering = Buffering::Line,
            "block-buffered" => o.buffering = Buffering::Block,
            "ignore-file" => o.ignore_files.push(value.to_vec()),
            "file" => o.pattern_files.push(value.to_vec()),
            "threads" => o.threads = number("--threads", b'j')?,
            "sort" | "sortr" => {
                o.sort = sort_key(&text())?;
                o.sort_reverse = flag == "sortr";
            }
            "after-context" => {
                after = Some(number("--after-context", b'A')?);
                o.passthru = false;
            }
            "before-context" => {
                before = Some(number("--before-context", b'B')?);
                o.passthru = false;
            }
            "context" => {
                ctx = Some(number("--context", b'C')?);
                o.passthru = false;
            }
            "max-count" => o.limit = Some(number("--max-count", b'm')?),
            "max-depth" => o.max_depth = Some(number("--max-depth", b'd')?),
            "maxdepth" => o.max_depth = Some(number("--maxdepth", b'd')?),
            "max-filesize" => o.max_filesize = Some(file_size(&text())?),
            "max-columns" => {
                let n = number("--max-columns", b'M')?;
                o.max_columns = (n > 0).then_some(n as usize);
            }
            "replace" => o.replace = Some(text()),
            "color" => {
                o.color = match text().as_str() {
                    "never" | "no" => ColorWhen::Never,
                    "always" | "yes" | "ansi" => ColorWhen::Always,
                    "auto" => ColorWhen::Auto,
                    t => {
                        return usage(format!(
                            "invalid color '{t}' (expected never, always, auto, or ansi)"
                        ));
                    }
                }
            }
            "colors" => apply_color(&mut o.styles, &text())?,
            "field-match-separator" => o.match_sep = unescape(&text()),
            "field-context-separator" => o.context_sep = unescape(&text()),
            "path-separator" => {
                const P: &str = "error parsing flag --path-separator:";
                let raw = text();
                o.path_separator = match unescape(&raw)[..] {
                    [] => None,
                    [b] if b < 128 => Some(b),
                    [_] => {
                        return usage(format!(
                            "{P} a separator byte at or above \\x80 is not valid UTF-8"
                        ));
                    }
                    ref s => {
                        return usage(format!(
                            "{P} A path separator must be exactly one byte, but the given \
                             separator is {} bytes: {raw}",
                            s.len()
                        ));
                    }
                };
            }
            "hyperlink-format" => {
                o.hyperlink = match text().as_str() {
                    "none" => false,
                    "default" | "file" | "grep+" | "kitty" | "vscode" | "vscode-insiders" => true,
                    t if t.starts_with("file://") => true,
                    t => {
                        return usage(format!(
                            "invalid hyperlink format '{t}' (expected none or default)"
                        ));
                    }
                }
            }
            "context-separator" => o.group_sep = Some(text()),
            "glob" | "iglob" | "glob-not" => {
                let mut g = text();
                if flag == "glob-not" {
                    g = match g.strip_prefix('!') {
                        Some(r) => r.to_string(),
                        None => format!("!{g}"),
                    };
                }
                if let Err(e) = glob::validate(&g) {
                    return usage(format!("error parsing glob '{g}': {e}"));
                }
                globs.push((g, flag == "iglob"));
            }
            "type-add" => defs
                .get_or_insert_with(Defs::builtin)
                .add(&text())
                .map_err(Stop::Usage)?,
            "type-clear" => defs.get_or_insert_with(Defs::builtin).clear(&text()),
            "type" => types.push((text(), true)),
            "type-not" => types.push((text(), false)),
            "encoding" => o.encoding = encoding(&text())?,
            "engine" => {
                o.engine = match text().as_str() {
                    "default" => RegexEngine::Default,
                    "pcre2" => RegexEngine::Pcre2,
                    "auto" => RegexEngine::Auto,
                    t => {
                        return usage(format!(
                            "error parsing flag --engine: unrecognized regex engine '{t}'"
                        ));
                    }
                }
            }
            "regexp" => o.patterns.push(text()),
            _ => {}
        }
    }
    if type_list {
        return Err(Stop::TypeList(defs.unwrap_or_else(Defs::builtin).list()));
    }
    o.globs = globs
        .iter()
        .map(|(g, fold)| Glob::parse(g.as_bytes(), *fold || glob_fold))
        .filter(|g| !g.is_empty())
        .collect();
    if !types.is_empty() {
        let defs = defs.unwrap_or_else(Defs::builtin);
        for (name, include) in types {
            o.types.add(&defs, &name, include).map_err(Stop::Usage)?;
        }
    }
    o.before = before.or(ctx).unwrap_or(0);
    o.after = after.or(ctx).unwrap_or(0);
    if o.mode != Mode::Files && o.patterns.is_empty() && o.pattern_files.is_empty() {
        if words.is_empty() {
            return usage("");
        }
        match String::from_utf8(words.remove(0)) {
            Ok(p) => o.patterns.push(p),
            Err(_) => return usage("pattern given is not valid UTF-8"),
        }
    }
    o.roots = words;
    if o.null_data {
        o.text = true;
    }
    o.resolve_case();
    if o.roots.is_empty() {
        o.implicit_root = true;
        o.roots.push(b".".to_vec());
    }
    Ok(o)
}

impl Options {
    pub fn resolve_case(&mut self) {
        self.ignore_case = match self.case_mode {
            CaseMode::Sensitive => false,
            CaseMode::Insensitive => true,
            CaseMode::Smart => !self.patterns.iter().any(|p| engine::has_upper(p, self)),
        };
    }
}
