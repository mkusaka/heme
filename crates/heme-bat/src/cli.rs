//! The command line: token matching, then environment defaults, then option semantics.
//!
//! The order of checks is observable, because only the first problem is reported.
use crate::types::*;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP: &str = include_str!("help.txt");
const USAGE: &str = "Usage: hbat [OPTIONS] [FILE]...";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Opt {
    Number,
    Plain,
    Style,
    ShowAll,
    Notation,
    Color,
    Decorations,
    StripAnsi,
    Tabs,
    Wrap,
    ChopLongLines,
    TerminalWidth,
    FileName,
    Language,
    Theme,
    HighlightLine,
    LineRange,
    Paging,
    Pager,
    Diff,
    DiffContext,
    SqueezeBlank,
    SqueezeLimit,
    ListLanguages,
    ListThemes,
    Help,
    Version,
}

struct Spec {
    opt: Opt,
    short: Option<char>,
    long: &'static str,
    /// Empty for a flag.
    value: &'static str,
    /// Accepted values of a choice option, in the order of the help text.
    choices: &'static [&'static str],
}

const fn flag(opt: Opt, short: Option<char>, long: &'static str) -> Spec {
    value(opt, short, long, "")
}

const fn value(opt: Opt, short: Option<char>, long: &'static str, value: &'static str) -> Spec {
    choice(opt, short, long, value, &[])
}

const fn choice(
    opt: Opt,
    short: Option<char>,
    long: &'static str,
    value: &'static str,
    choices: &'static [&'static str],
) -> Spec {
    Spec {
        opt,
        short,
        long,
        value,
        choices,
    }
}

/// Declaration order decides ties between suggestions and between invalid choices.
static SPECS: [Spec; 27] = [
    flag(Opt::Number, Some('n'), "number"),
    flag(Opt::Plain, Some('p'), "plain"),
    value(Opt::Style, None, "style", "LIST"),
    flag(Opt::ShowAll, Some('A'), "show-all"),
    choice(
        Opt::Notation,
        None,
        "nonprintable-notation",
        "MODE",
        &["unicode", "caret"],
    ),
    choice(
        Opt::Color,
        None,
        "color",
        "WHEN",
        &["never", "always", "auto"],
    ),
    choice(
        Opt::Decorations,
        None,
        "decorations",
        "WHEN",
        &["auto", "always", "never"],
    ),
    choice(
        Opt::StripAnsi,
        None,
        "strip-ansi",
        "WHEN",
        &["auto", "always", "never"],
    ),
    value(Opt::Tabs, None, "tabs", "N"),
    choice(
        Opt::Wrap,
        None,
        "wrap",
        "MODE",
        &["auto", "character", "never"],
    ),
    flag(Opt::ChopLongLines, Some('S'), "chop-long-lines"),
    value(Opt::TerminalWidth, None, "terminal-width", "N"),
    value(Opt::FileName, None, "file-name", "NAME"),
    value(Opt::Language, Some('l'), "language", "LANG"),
    value(Opt::Theme, None, "theme", "NAME"),
    value(Opt::HighlightLine, Some('H'), "highlight-line", "SPEC"),
    value(Opt::LineRange, Some('r'), "line-range", "SPEC"),
    choice(
        Opt::Paging,
        None,
        "paging",
        "WHEN",
        &["auto", "always", "never"],
    ),
    value(Opt::Pager, None, "pager", "CMD"),
    flag(Opt::Diff, Some('d'), "diff"),
    value(Opt::DiffContext, None, "diff-context", "N"),
    flag(Opt::SqueezeBlank, Some('s'), "squeeze-blank"),
    value(Opt::SqueezeLimit, None, "squeeze-limit", "N"),
    flag(Opt::ListLanguages, Some('L'), "list-languages"),
    flag(Opt::ListThemes, None, "list-themes"),
    flag(Opt::Help, Some('h'), "help"),
    flag(Opt::Version, Some('V'), "version"),
];

#[derive(Debug)]
pub struct Config {
    pub inputs: Vec<InputSpec>,
    pub file_names: Vec<String>,
    pub style: StyleFlags,
    pub style_explicit: bool,
    pub plain_count: usize,
    /// `-n` was given and no later `-p` undid it. Unlike `--style`, it also numbers a pipe.
    pub number_from_cli: bool,
    pub color: When,
    pub decorations: When,
    pub paging: When,
    /// The last `--paging`, which `-n` returns to when it cancels the "no pager" of `-pp`.
    paging_request: Option<When>,
    pub pager: Option<String>,
    pub language: Option<String>,
    pub theme: Option<String>,
    pub ranges: Vec<LineRange>,
    pub highlight_lines: Vec<LineRange>,
    pub show_all: bool,
    pub show_all_notation: ShowAllNotation,
    pub tabs: usize,
    pub wrap: WrapMode,
    pub terminal_width: Option<usize>,
    pub terminal_width_delta: isize,
    pub diff_only: bool,
    pub diff_context: usize,
    pub squeeze_blank: bool,
    pub squeeze_limit: usize,
    pub strip_ansi: When,
}

pub enum Action {
    Run(Box<Config>),
    Help(String),
    Version,
    ListLanguages,
    ListThemes,
}

type Res<T> = Result<T, String>;

fn usage_error(head: impl std::fmt::Display) -> String {
    format!("error: {head}\n\n{USAGE}\n")
}

fn unexpected(shown: &str, query: &str, short: bool) -> String {
    let tip = match suggest(query, short) {
        Some(s) => format!("a similar argument exists: '--{s}'"),
        None => format!("to pass '{shown}' as a value, use '-- {shown}'"),
    };
    usage_error(format!(
        "unexpected argument '{shown}' found\n\n  tip: {tip}"
    ))
}

fn unexpected_value(value: &str, shown: &str) -> String {
    usage_error(format!(
        "unexpected value '{value}' for '{shown}' found; no more were expected"
    ))
}

fn missing_value(shown: &str) -> String {
    usage_error(format!(
        "a value is required for '{shown}' but none was supplied"
    ))
}

fn suggest(query: &str, short: bool) -> Option<&'static str> {
    let cap = match query.len() {
        0..=2 => 0,
        3..=6 => 2,
        7..=64 => 3,
        _ => return None,
    };
    if cap == 0 && !short || query.is_empty() {
        return None;
    }
    let mut best: Option<(usize, &str)> = None;
    for s in &SPECS {
        if !short && s.long == query {
            continue;
        }
        let d = edit_distance(s.long.as_bytes(), query.as_bytes());
        if d <= cap && best.is_none_or(|b| d < b.0) {
            best = Some((d, s.long));
        }
    }
    best.map(|b| b.1)
}

/// Optimal string alignment: insertions, deletions, substitutions and adjacent swaps.
fn edit_distance(a: &[u8], b: &[u8]) -> usize {
    let mut rows = vec![vec![0; b.len() + 1]; a.len() + 1];
    rows[0] = (0..=b.len()).collect();
    for i in 1..=a.len() {
        rows[i][0] = i;
        for j in 1..=b.len() {
            let mut d = (rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]))
                .min(rows[i - 1][j] + 1)
                .min(rows[i][j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = d;
        }
    }
    rows[a.len()][b.len()]
}

/// The offset at which `b` stops being UTF-8: inside an ill-formed sequence, its first byte that
/// cannot continue it.
fn malformed_at(b: &[u8]) -> Option<usize> {
    let start = std::str::from_utf8(b).err()?.valid_up_to();
    let rest = &b[start..];
    let second = match rest[0] {
        0xC2..=0xDF | 0xE1..=0xEC | 0xEE | 0xEF | 0xF1..=0xF3 => 0x80..=0xBF,
        0xE0 => 0xA0..=0xBF,
        0xED => 0x80..=0x9F,
        0xF0 => 0x90..=0xBF,
        0xF4 => 0x80..=0x8F,
        _ => return Some(start),
    };
    if !rest.get(1).is_some_and(|c| second.contains(c)) {
        return Some(start + 1);
    }
    let bad = rest[2..].iter().position(|c| !(0x80..=0xBF).contains(c));
    Some(start + 2 + bad.unwrap_or(rest.len() - 2))
}

/// Decode `arg[from..]`, naming the argument and byte in the error.
fn utf8(arg: &[u8], from: usize, number: usize) -> Res<&str> {
    let part = &arg[from..];
    std::str::from_utf8(part).map_err(|_| {
        let at = from + malformed_at(part).unwrap_or(0);
        usage_error(format!(
            "argument {number} is not valid UTF-8 (byte {at}: 0x{:02x})",
            arg.get(at).copied().unwrap_or(0)
        ))
    })
}

struct Matches<'a> {
    /// Options in argument order; clusters are taken apart.
    hits: Vec<(&'static Spec, String)>,
    files: Vec<(&'a OsStr, bool)>,
}

impl Matches<'_> {
    fn values(&self, opt: Opt) -> impl DoubleEndedIterator<Item = &str> {
        self.hits
            .iter()
            .filter(move |h| h.0.opt == opt)
            .map(|h| h.1.as_str())
    }

    fn has(&self, opt: Opt) -> bool {
        self.values(opt).next().is_some()
    }

    fn last(&self, opt: Opt) -> Option<String> {
        self.values(opt).next_back().map(String::from)
    }
}

enum Awaiting {
    Nothing,
    Value(&'static Spec),
    Completions,
}

/// Match the tokens. `--help-all` and `--completions` are not advertised: like the original,
/// they report their text as an error, and unknown options after them are ignored.
struct Matcher<'a> {
    m: Matches<'a>,
    awaiting: Awaiting,
    info: Option<String>,
    saw_unknown: bool,
}

impl<'a> Matcher<'a> {
    /// Report `message` unless the run already has its answer.
    fn fail(&mut self, message: String) -> Res<()> {
        if self.info.is_some() {
            return Ok(());
        }
        Err(message)
    }

    fn value(&mut self, spec: &'static Spec, arg: &[u8], from: usize, number: usize) -> Res<()> {
        let v = if self.saw_unknown {
            String::from_utf8_lossy(&arg[from..]).into_owned()
        } else {
            utf8(arg, from, number)?.into()
        };
        self.m.hits.push((spec, v));
        Ok(())
    }

    fn completions(&mut self, shell: &str) -> Res<()> {
        if self.info.is_some() {
            return Ok(());
        }
        let script = match shell {
            "bash" => include_str!("completions/hbat.bash"),
            "zsh" => include_str!("completions/hbat.zsh"),
            "fish" => include_str!("completions/hbat.fish"),
            _ => {
                return Err(usage_error(format!(
                    "invalid value '{shell}' for '--completions': expected bash, zsh or fish"
                )));
            }
        };
        self.info = Some(script.into());
        Ok(())
    }

    fn long(&mut self, arg: &'a [u8], number: usize) -> Res<()> {
        let eq = arg.iter().position(|b| *b == b'=');
        let end = eq.unwrap_or(arg.len());
        if end == 2 {
            let shown = utf8(arg, 0, number)?;
            return if self.info.is_some() {
                self.saw_unknown = true;
                Ok(())
            } else {
                Err(unexpected(shown, shown.trim_start_matches('-'), true))
            };
        }
        let name = utf8(&arg[..end], 2, number)?;
        let shown = format!("--{name}");
        if let Some(spec) = SPECS.iter().find(|s| s.long == name) {
            match (spec.value.is_empty(), eq) {
                (true, None) => self.m.hits.push((spec, String::new())),
                (true, Some(i)) => {
                    let v = utf8(arg, i + 1, number)?;
                    return self.fail(unexpected_value(v, &shown));
                }
                (false, None) => self.awaiting = Awaiting::Value(spec),
                (false, Some(i)) => return self.value(spec, arg, i + 1, number),
            }
            return Ok(());
        }
        let inline = eq.map(|i| utf8(arg, i + 1, number)).transpose()?;
        match (name, inline) {
            ("help-all", None) => {
                self.info.get_or_insert_with(help_text);
            }
            ("help-all", Some(v)) => return self.fail(unexpected_value(v, &shown)),
            ("completions", None) => self.awaiting = Awaiting::Completions,
            ("completions", Some(v)) => return self.completions(v),
            _ if self.info.is_some() => self.saw_unknown = true,
            _ => return Err(unexpected(&shown, name.trim_start_matches('-'), false)),
        }
        Ok(())
    }

    fn cluster(&mut self, arg: &'a [u8], number: usize) -> Res<()> {
        let mut at = 1;
        while at < arg.len() {
            // Decode one character; the rest of the token may be an arbitrary value.
            let c = arg[at..arg.len().min(at + 4)]
                .utf8_chunks()
                .next()
                .and_then(|c| c.valid().chars().next());
            let Some(c) = c else {
                utf8(arg, at, number)?;
                return Ok(());
            };
            let next = at + c.len_utf8();
            let Some(spec) = SPECS.iter().find(|s| s.short == Some(c)) else {
                if self.info.is_some() {
                    self.saw_unknown = true;
                    utf8(arg, next, number)?;
                    return Ok(());
                }
                return Err(unexpected(&format!("-{c}"), &c.to_string(), true));
            };
            if spec.value.is_empty() {
                self.m.hits.push((spec, String::new()));
                at = next;
            } else if next == arg.len() {
                self.awaiting = Awaiting::Value(spec);
                return Ok(());
            } else {
                return self.value(spec, arg, next, number);
            }
        }
        Ok(())
    }

    fn run(args: &'a [OsString]) -> Res<Matches<'a>> {
        let mut s = Matcher {
            m: Matches {
                hits: Vec::new(),
                files: Vec::new(),
            },
            awaiting: Awaiting::Nothing,
            info: None,
            saw_unknown: false,
        };
        let mut only_files = false;
        for (i, arg) in args.iter().enumerate() {
            let (b, number) = (arg.as_bytes(), i + 1);
            match std::mem::replace(&mut s.awaiting, Awaiting::Nothing) {
                Awaiting::Value(spec) => s.value(spec, b, 0, number)?,
                Awaiting::Completions => {
                    let shell = utf8(b, 0, number)?;
                    s.completions(shell)?;
                }
                Awaiting::Nothing if only_files => s.m.files.push((arg, true)),
                Awaiting::Nothing if b == b"--" => only_files = true,
                Awaiting::Nothing if b.starts_with(b"--") => s.long(b, number)?,
                Awaiting::Nothing if b.len() > 1 && b[0] == b'-' => s.cluster(b, number)?,
                Awaiting::Nothing => s.m.files.push((arg, false)),
            }
        }
        if let Some(text) = s.info {
            return Err(text);
        }
        match s.awaiting {
            Awaiting::Nothing => Ok(s.m),
            Awaiting::Completions => Err(missing_value("--completions")),
            Awaiting::Value(spec) => {
                Err(missing_value(&format!("--{} <{}>", spec.long, spec.value)))
            }
        }
    }
}

fn check_choices(m: &Matches) -> Res<()> {
    for spec in SPECS.iter().filter(|s| !s.choices.is_empty()) {
        if let Some(bad) = m.values(spec.opt).find(|v| !spec.choices.contains(v)) {
            return Err(usage_error(format!(
                "invalid value '{bad}' for '--{} <{}>': expected one of: {}",
                spec.long,
                spec.value,
                spec.choices.join(", ")
            )));
        }
    }
    Ok(())
}

fn help_text() -> String {
    format!("hbat {VERSION}\n{HELP}")
}

/// Signs are range and width operators, never part of a number.
pub fn parse_dec(s: &str) -> Option<usize> {
    if s.bytes().all(|b| b.is_ascii_digit()) {
        s.parse().ok()
    } else {
        None
    }
}

/// `auto`, `default`, `full` and `plain` replace the style; the first bare component starts
/// from plain; `+name` and `-name` edit it.
fn parse_style(list: &str, style: &mut StyleFlags) -> Res<()> {
    if list.is_empty() {
        return Err("empty --style value".into());
    }
    let mut reset = false;
    for c in list.split(',') {
        let (name, on) = match c.as_bytes().first() {
            None => return Err(format!("empty component in --style value {list}")),
            Some(b'+') => (&c[1..], true),
            Some(b'-') => (&c[1..], false),
            _ => {
                let whole = match c {
                    "default" | "auto" => Some(StyleFlags::DEFAULT),
                    "full" => Some(StyleFlags::FULL),
                    "plain" => Some(StyleFlags::default()),
                    _ => None,
                };
                if whole.is_some() || !reset {
                    *style = whole.unwrap_or_default();
                    reset = true;
                }
                if whole.is_some() {
                    continue;
                }
                (c, true)
            }
        };
        let flag = match name {
            "numbers" => &mut style.numbers,
            "changes" => &mut style.changes,
            "grid" => &mut style.grid,
            "header" | "header-filename" => &mut style.header_filename,
            "header-filesize" => &mut style.header_filesize,
            "rule" => &mut style.rule,
            "snip" => &mut style.snip,
            _ => return Err(format!("unknown style component in {list}")),
        };
        *flag = on;
    }
    Ok(())
}

/// `N`, `N:M`, `:M`, `N:` or `N:+K`, where `N:+K` ends at line `N + K`.
fn parse_range(s: &str) -> Res<LineRange> {
    const ZERO: &str = "line numbers start at 1";
    if s.is_empty() {
        return Err("empty line range".into());
    }
    let Some((from, to)) = s.split_once(':') else {
        return match parse_dec(s) {
            None => Err(format!("invalid line number {s}")),
            Some(0) => Err(ZERO.into()),
            Some(n) => Ok(LineRange { start: n, end: n }),
        };
    };
    let number = |n: &str| match parse_dec(n) {
        None => Err(format!("invalid line range {s}")),
        Some(n) => Ok(n),
    };
    let mut start = 0;
    if !from.is_empty() {
        start = number(from)?;
        if start == 0 {
            return Err(ZERO.into());
        }
    }
    if to.is_empty() {
        return Ok(LineRange { start, end: 0 });
    }
    if let Some(k) = to.strip_prefix('+') {
        let (k, start) = (number(k)?, start.max(1));
        return match start.checked_add(k) {
            Some(end) => Ok(LineRange { start, end }),
            None => Err(format!("line range {s} is out of bounds")),
        };
    }
    match number(to)? {
        0 => Err(ZERO.into()),
        end if end < start => Err("a line range ends before it starts".into()),
        end => Ok(LineRange { start, end }),
    }
}

fn parse_tabs(s: &str, label: &str) -> Res<usize> {
    match parse_dec(s) {
        None => Err(format!("{label} expects a number, not {s}")),
        Some(n) if n > MAX_TABS => Err(format!("{label} value {s} exceeds maximum ({MAX_TABS})")),
        Some(n) => Ok(n),
    }
}

fn parse_count(s: &str, label: &str) -> Res<usize> {
    parse_dec(s).ok_or_else(|| format!("{label} expects a number, not {s}"))
}

/// Looks up an environment variable; one that is not UTF-8 counts as unset.
pub type Env = dyn Fn(&str) -> Option<String>;

/// A default that is only a default when it has a value.
fn env_default(env: &Env, name: &str) -> Option<String> {
    env(name).filter(|v| !v.is_empty())
}

fn parse_when(s: &str) -> When {
    match s {
        "always" => When::Always,
        "never" => When::Never,
        _ => When::Auto,
    }
}

impl Config {
    fn new() -> Self {
        Config {
            inputs: Vec::new(),
            file_names: Vec::new(),
            style: StyleFlags::DEFAULT,
            style_explicit: false,
            plain_count: 0,
            number_from_cli: false,
            color: When::Auto,
            decorations: When::Auto,
            paging: When::Auto,
            paging_request: None,
            pager: None,
            language: None,
            theme: None,
            ranges: Vec::new(),
            highlight_lines: Vec::new(),
            show_all: false,
            show_all_notation: ShowAllNotation::Unicode,
            tabs: 0,
            wrap: WrapMode::Auto,
            terminal_width: None,
            terminal_width_delta: 0,
            diff_only: false,
            diff_context: 2,
            squeeze_blank: false,
            squeeze_limit: 1,
            strip_ansi: When::Auto,
        }
    }

    /// A style or tab width that the arguments replace is never read from the environment, so a
    /// broken one cannot fail the run.
    fn apply_env(&mut self, m: &Matches, env: &Env) -> Res<()> {
        self.theme = env_default(env, "BAT_THEME");
        self.language = env_default(env, "BAT_LANGUAGE");
        // An empty pager is an instruction not to page, so it must not fall through.
        self.pager = env("BAT_PAGER").or_else(|| env("PAGER"));
        let replaced = m.has(Opt::Number)
            || m.has(Opt::Plain)
            || m.values(Opt::Style).any(|s| !s.starts_with(['+', '-']));
        if !replaced && let Some(v) = env_default(env, "BAT_STYLE") {
            parse_style(&v, &mut self.style)?;
            self.style_explicit = true;
        }
        if !m.has(Opt::Tabs)
            && let Some(v) = env_default(env, "BAT_TABS")
        {
            self.tabs = parse_tabs(&v, "BAT_TABS")?;
        }
        Ok(())
    }

    /// Options whose effect depends on their order, even inside a cluster such as `-ppnp`.
    fn apply_ordered(&mut self, m: &Matches) -> Res<()> {
        for (spec, v) in &m.hits {
            match spec.opt {
                Opt::Number => {
                    self.style = StyleFlags {
                        numbers: true,
                        ..StyleFlags::default()
                    };
                    self.style_explicit = true;
                    self.number_from_cli = true;
                    self.plain_count = 0;
                    if self.paging == When::Never {
                        self.paging = self.paging_request.unwrap_or(When::Auto);
                    }
                }
                Opt::Plain => {
                    self.plain_count += 1;
                    self.style = StyleFlags::default();
                    self.style_explicit = true;
                    self.number_from_cli = false;
                    if self.plain_count >= 2 {
                        self.paging = When::Never;
                    }
                }
                Opt::Style => {
                    let mut style = self.style;
                    parse_style(v, &mut style)?;
                    // An active -n or -p forces its own style but never suppresses validation.
                    if !self.number_from_cli && self.plain_count == 0 {
                        self.style = style;
                    }
                    self.style_explicit = true;
                }
                Opt::Paging => {
                    self.paging = parse_when(v);
                    self.paging_request = Some(self.paging);
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn set_terminal_width(&mut self, s: &str) -> Res<()> {
        if s.is_empty() {
            return Err("--terminal-width needs a number".into());
        }
        let digits = s.strip_prefix(['+', '-']);
        let width = parse_dec(digits.unwrap_or(s))
            .filter(|w| *w <= MAX_TERMINAL_WIDTH && (digits.is_some() || *w > 0))
            .ok_or_else(|| format!("invalid --terminal-width value {s}"))?;
        self.terminal_width = digits.is_none().then_some(width);
        self.terminal_width_delta = match (digits, s.starts_with('-')) {
            (None, _) => 0,
            (_, true) => -(width as isize),
            (_, false) => width as isize,
        };
        Ok(())
    }

    fn apply_options(&mut self, m: &Matches) -> Res<()> {
        self.show_all = m.has(Opt::ShowAll);
        self.squeeze_blank = m.has(Opt::SqueezeBlank);
        if m.has(Opt::Diff) {
            self.diff_only = true;
            if !self.style_explicit {
                self.style.changes = true;
            }
        }
        self.language = m.last(Opt::Language).or(self.language.take());
        self.theme = m.last(Opt::Theme).or(self.theme.take());
        self.pager = m.last(Opt::Pager).or(self.pager.take());
        for (spec, v) in &m.hits {
            match (spec.opt, v.as_str()) {
                (Opt::ChopLongLines, _) | (Opt::Wrap, "never") => self.wrap = WrapMode::Never,
                (Opt::Wrap, "character") => self.wrap = WrapMode::Character,
                (Opt::Wrap, _) => self.wrap = WrapMode::Auto,
                (Opt::Color, v) => self.color = parse_when(v),
                (Opt::Decorations, v) => self.decorations = parse_when(v),
                (Opt::StripAnsi, v) => self.strip_ansi = parse_when(v),
                (Opt::Notation, "caret") => self.show_all_notation = ShowAllNotation::Caret,
                (Opt::Notation, _) => self.show_all_notation = ShowAllNotation::Unicode,
                (Opt::FileName, v) => self.file_names.push(v.into()),
                _ => {}
            }
        }
        for v in m.values(Opt::Tabs) {
            self.tabs = parse_tabs(v, "--tabs")?;
        }
        for v in m.values(Opt::TerminalWidth) {
            self.set_terminal_width(v)?;
        }
        for v in m.values(Opt::DiffContext) {
            self.diff_context = parse_count(v, "--diff-context")?;
        }
        for v in m.values(Opt::SqueezeLimit) {
            self.squeeze_limit = parse_count(v, "--squeeze-limit")?;
        }
        for v in m.values(Opt::LineRange) {
            self.ranges.push(parse_range(v)?);
        }
        for v in m.values(Opt::HighlightLine) {
            self.highlight_lines.push(parse_range(v)?);
        }
        for (path, literal) in &m.files {
            self.inputs.push(InputSpec {
                path: display_path(path),
                os_path: (*path).into(),
                is_stdin: !literal && *path == "-",
            });
        }
        Ok(())
    }
}

/// Escape each invalid UTF-8 byte as `\xHH`, so the name never looks like another file.
fn display_path(path: &OsStr) -> String {
    let mut out = String::new();
    for chunk in path.as_bytes().utf8_chunks() {
        out.push_str(chunk.valid());
        for b in chunk.invalid() {
            out.push_str(&format!("\\x{b:02x}"));
        }
    }
    out
}

pub fn parse(args: &[OsString], env: &Env) -> Res<Action> {
    let m = Matcher::run(args)?;
    check_choices(&m)?;
    // The first action wins, even inside a cluster such as `-LV`.
    let action = m.hits.iter().find_map(|h| match h.0.opt {
        Opt::Help => Some(Action::Help(help_text())),
        Opt::Version => Some(Action::Version),
        Opt::ListLanguages => Some(Action::ListLanguages),
        Opt::ListThemes => Some(Action::ListThemes),
        _ => None,
    });
    let mut cfg = Config::new();
    if action.is_none() {
        cfg.apply_env(&m, env)?;
    }
    cfg.apply_ordered(&m)?;
    cfg.apply_options(&m)?;
    if let Some(action) = action {
        return Ok(action);
    }
    if cfg.inputs.is_empty() {
        cfg.inputs.push(InputSpec {
            path: "-".into(),
            os_path: "-".into(),
            is_stdin: true,
        });
    }
    Ok(Action::Run(Box::new(cfg)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_offset_is_the_byte_that_breaks_the_sequence() {
        assert_eq!(malformed_at(b"ab\xff"), Some(2));
        assert_eq!(malformed_at(b"\xc3x"), Some(1));
        assert_eq!(malformed_at(b"\xe3\x81"), Some(2));
        assert_eq!(malformed_at(b"\xf0\x80\x80\x80"), Some(1));
        assert_eq!(malformed_at("é".as_bytes()), None);
    }

    #[test]
    fn number_and_plain_cancel_each_other_in_order() {
        let run = |a: &[&str]| {
            let args: Vec<OsString> = a.iter().map(Into::into).collect();
            let Ok(Action::Run(c)) = parse(&args, &|_| None) else {
                panic!("{a:?}")
            };
            (c.number_from_cli, c.plain_count, c.paging)
        };
        assert_eq!(run(&["-ppn"]), (true, 0, When::Auto));
        assert_eq!(run(&["-npp"]), (false, 2, When::Never));
        assert_eq!(run(&["--paging=always", "-ppn"]), (true, 0, When::Always));
    }
}
