//! The command line: GNU's spellings on top of the shared matcher.
use crate::cli::{self, Error, Opt, Stop, Take};
use crate::compare::{Rules, Space};
use crate::sys;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Style {
    #[default]
    Normal,
    Unified,
    Context,
    Columns,
    Ed,
    ForwardEd,
    Rcs,
}

#[derive(Default)]
pub struct Options {
    pub style: Style,
    pub context: usize,
    pub width: usize,
    pub left_column: bool,
    pub suppress_common: bool,
    pub rules: Rules,
    pub color: bool,
    pub expand_tabs: bool,
    pub initial_tab: bool,
    pub suppress_blank_empty: bool,
    pub labels: Vec<Vec<u8>>,
    pub brief: bool,
    pub report_identical: bool,
    pub recursive: bool,
    pub new_file: bool,
    pub no_dereference: bool,
    pub text: bool,
    pub strip_cr: bool,
    pub stat: bool,
    pub apply: bool,
    pub check: bool,
    pub out: Option<Vec<u8>>,
    pub operands: Vec<Vec<u8>>,
    /// The options as given, for the `diff ...` line above each file of a directory.
    pub switches: Vec<u8>,
}

impl Options {
    /// Whether unequal bytes can count as equal.
    pub fn ignores(&self) -> bool {
        self.rules.normalizes() || self.rules.ignore_blank || self.strip_cr
    }
    /// Lines of context the output shows.
    pub fn margin(&self) -> usize {
        if !self.stat && matches!(self.style, Style::Unified | Style::Context) {
            self.context
        } else {
            0
        }
    }
}

pub enum Fault {
    Help,
    Version,
    /// The help page as an error.
    Usage,
    TooManyLabels,
    Bad(String),
}

const OPTS: &[Opt] = &[
    Opt::flag(0, "normal"),
    Opt::flag(b'u', "unified-flag"),
    Opt::value(b'U', "unified", "N"),
    Opt::flag(b'c', "context-flag"),
    Opt::value(b'C', "context", "N"),
    Opt::flag(b'e', "ed"),
    Opt::flag(b'f', "forward-ed"),
    Opt::flag(b'n', "rcs"),
    Opt::flag(b'y', "side-by-side"),
    Opt::value(b'W', "width", "N"),
    Opt::flag(0, "left-column"),
    Opt::flag(0, "suppress-common-lines"),
    Opt::value(b'L', "label", "TEXT"),
    Opt::flag(b'q', "brief"),
    Opt::flag(b's', "report-identical-files"),
    Opt::flag(b'r', "recursive"),
    Opt::flag(b'N', "new-file"),
    Opt::flag(0, "no-dereference"),
    Opt::flag(b'a', "text"),
    Opt::flag(b'd', "minimal"),
    Opt::flag(b'i', "ignore-case"),
    Opt::flag(b'w', "ignore-all-space"),
    Opt::flag(b'b', "ignore-space-change"),
    Opt::flag(b'Z', "ignore-trailing-space"),
    Opt::flag(b'B', "ignore-blank-lines"),
    Opt::flag(0, "strip-trailing-cr"),
    Opt::flag(b't', "expand-tabs"),
    Opt::flag(b'T', "initial-tab"),
    Opt::flag(0, "suppress-blank-empty"),
    Opt {
        long: "color",
        short: 0,
        take: Take::Optional("auto"),
        value_name: "COLOR",
    },
    Opt::flag(0, "stat"),
    Opt::flag(0, "apply"),
    Opt::flag(0, "check"),
    Opt::value(b'o', "output", "FILE"),
];

/// Adds one argument to the remembered switches, quoted for a shell when it has to be.
fn remember(out: &mut Vec<u8>, token: &[u8]) {
    out.push(b' ');
    let special = |(i, b): (usize, &u8)| match b {
        b'\t' | b'\n' | b'\r' | b'!' | b'"' | b'$' | b'&' | b'(' | b')' | b'*' | b';' | b'<'
        | b'=' | b'>' | b'?' | b'[' | b'\\' | b'^' | b'`' | b'|' => true,
        b'#' | b'~' => i == 0,
        b'{' | b'}' => token.len() == 1,
        _ => false,
    };
    let each = || token.iter().enumerate();
    let apostrophe = token.contains(&b'\'');
    let quotes = token.is_empty() || token.contains(&b' ') || each().any(special);
    let double_ok = !each().any(|(i, b)| {
        *b != b'\''
            && *b != b' '
            && (special((i, b)) || !(b' '..127).contains(b) || b"{}~#".contains(b))
    });
    if !quotes && !apostrophe {
        out.extend_from_slice(token);
    } else if apostrophe && double_ok {
        out.push(b'"');
        out.extend_from_slice(token);
        out.push(b'"');
    } else {
        out.push(b'\'');
        for b in token {
            match b {
                b'\'' => out.extend_from_slice(b"'\\''"),
                b => out.push(*b),
            }
        }
        out.push(b'\'');
    }
}

/// A count as GNU reads it: white space and a sign are allowed, and it stops at the largest value.
fn number(s: &str, name: &str) -> Result<usize, Fault> {
    let bad = || Fault::Bad(format!("invalid {name} '{s}'"));
    let t = s.trim_start_matches([' ', '\t', '\n', '\x0b', '\x0c', '\r']);
    let (negative, digits) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    if digits.is_empty() && !s.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad());
    }
    let n = digits.bytes().fold(0usize, |n, b| {
        n.saturating_mul(10).saturating_add(usize::from(b - b'0'))
    });
    if negative && n != 0 {
        Err(bad())
    } else {
        Ok(n)
    }
}

/// What the raw scan takes out before the matcher runs.
struct Scan<'a> {
    words: &'a [Vec<u8>],
    o: Options,
    args: Vec<Vec<u8>>,
    /// The old `-NUM` spelling.
    old_context: Option<usize>,
}

impl Scan<'_> {
    /// Labels and output names may be any bytes; numbers go to the matcher.
    fn value(&mut self, short: u8, v: &[u8]) -> Result<(), Fault> {
        match short {
            b'L' if self.o.labels.len() == 2 => return Err(Fault::TooManyLabels),
            b'L' => self.o.labels.push(v.to_vec()),
            b'o' => self.o.out = Some(v.to_vec()),
            b'W' if v.is_empty() => return Err(Fault::Bad("invalid width ''".into())),
            _ if v.is_empty() => self.args.push(vec![b'-', short, b'0']),
            _ => {
                std::str::from_utf8(v).map_err(|_| Fault::Usage)?;
                self.args.push([&[b'-', short], v].concat());
            }
        }
        Ok(())
    }

    /// Reads the option at `i` and returns the index of the last word it used.
    fn option(&mut self, mut i: usize) -> Result<usize, Fault> {
        let words = self.words;
        let raw = &words[i][..];
        remember(&mut self.o.switches, raw);
        if raw.starts_with(b"--") {
            let eq = memchr::memchr(b'=', &raw[2..]).map_or(raw.len(), |e| e + 2);
            let short = match &raw[..eq] {
                b"--label" => b'L',
                b"--output" => b'o',
                b"--width" => b'W',
                _ => 0,
            };
            match raw {
                b"--unified" => self.args.push(b"-u".to_vec()),
                b"--context" => self.args.push(b"-c".to_vec()),
                b"--unified-flag" | b"--context-flag" => return Err(Fault::Usage),
                _ if short != 0 && eq < raw.len() => self.value(short, &raw[eq + 1..])?,
                _ if short != 0 && i + 1 < words.len() => {
                    i += 1;
                    remember(&mut self.o.switches, &words[i]);
                    self.value(short, &words[i])?;
                }
                _ => {
                    std::str::from_utf8(raw).map_err(|_| Fault::Usage)?;
                    self.args.push(raw.to_vec());
                }
            }
            return Ok(i);
        }
        let mut j = 1;
        while j < raw.len() {
            let k = raw[j];
            j += 1;
            match k {
                b'L' | b'o' | b'U' | b'C' | b'W' => {
                    if j < raw.len() {
                        self.value(k, &raw[j..])?;
                    } else if i + 1 < words.len() {
                        i += 1;
                        remember(&mut self.o.switches, &words[i]);
                        self.value(k, &words[i])?;
                    } else {
                        self.args.push(vec![b'-', k]);
                    }
                    break;
                }
                b'0'..=b'9' => {
                    let first = j - 1;
                    while raw.get(j).is_some_and(u8::is_ascii_digit) {
                        j += 1;
                    }
                    let digits = std::str::from_utf8(&raw[first..j]).map_err(|_| Fault::Usage)?;
                    self.old_context = Some(number(digits, "context length")?);
                }
                128.. => return Err(Fault::Usage),
                b'v' => self.args.push(b"-V".to_vec()),
                k => self.args.push(vec![b'-', k]),
            }
        }
        Ok(i)
    }
}

/// GNU's wording for a mistake.
fn describe(e: Error, args: &[Vec<u8>]) -> Fault {
    let short = |flag: &str| match flag.as_bytes() {
        [b'-', c] if *c != b'-' => Some(*c as char),
        _ => None,
    };
    Fault::Bad(match e {
        Error::Unknown { flag } => match short(&flag) {
            Some(c) => format!("invalid option -- '{c}'"),
            None => {
                // Show the word with its value.
                let given = args.iter().find(|a| {
                    a.strip_prefix(flag.as_bytes())
                        .is_some_and(|r| r.starts_with(b"="))
                });
                let shown = given.map_or(flag, |a| String::from_utf8_lossy(a).into_owned());
                format!("unrecognized option '{shown}'")
            }
        },
        Error::MissingValue { flag, .. } => match short(&flag) {
            Some(c) => format!("option requires an argument -- '{c}'"),
            None => format!("option '{flag}' requires an argument"),
        },
        Error::UnexpectedValue { flag, .. } => {
            format!("option '{flag}' doesn't allow an argument")
        }
        _ => return Fault::Usage,
    })
}

fn wants_color(when: &str) -> Result<bool, Fault> {
    let set = |name: &str| std::env::var_os(name).unwrap_or_default();
    let forced = |name: &str| !set(name).is_empty() && set(name) != "0";
    match when {
        "never" => Ok(false),
        "always" => Ok(true),
        "auto" if !set("NO_COLOR").is_empty() => Ok(false),
        "auto" if forced("FORCE_COLOR") || forced("CLICOLOR_FORCE") => Ok(true),
        "auto" => Ok(set("CLICOLOR") != "0" && set("TERM") != "dumb" && sys::is_tty(sys::STDOUT)),
        _ => Err(Fault::Bad(format!("invalid color '{when}'"))),
    }
}

pub fn parse(words: &[Vec<u8>]) -> Result<Options, Fault> {
    let mut s = Scan {
        words,
        o: Options::default(),
        args: Vec::new(),
        old_context: None,
    };
    let mut literal = false;
    let mut i = 0;
    while i < words.len() {
        let w = &words[i];
        if literal || w.len() < 2 || w[0] != b'-' {
            s.o.operands.push(w.clone());
        } else if w == b"--" {
            remember(&mut s.o.switches, w);
            literal = true;
        } else {
            i = s.option(i)?;
        }
        i += 1;
    }
    let Scan {
        mut o,
        args,
        old_context,
        ..
    } = s;
    let m = cli::parse(OPTS, &args, false).map_err(|s| match s {
        Stop::Version => Fault::Version,
        Stop::Help | Stop::Completions(_) => Fault::Help,
        Stop::Error(e) => describe(e, &args),
    })?;
    for when in m.all("color") {
        o.color = wants_color(when)?;
    }
    let (unified, context) = (m.all("unified"), m.all("context"));
    let styles = [
        (Style::Normal, m.has("normal")),
        (Style::Unified, m.has("unified-flag") || !unified.is_empty()),
        (Style::Context, m.has("context-flag") || !context.is_empty()),
        (Style::Ed, m.has("ed")),
        (Style::ForwardEd, m.has("forward-ed")),
        (Style::Rcs, m.has("rcs")),
        (Style::Columns, m.has("side-by-side")),
    ];
    let mut chosen = styles.iter().filter(|s| s.1);
    o.style = chosen.next().map_or(Style::Normal, |s| s.0);
    if chosen.next().is_some() {
        return Err(Fault::Bad("conflicting output style options".into()));
    }
    // The largest context asked for counts; `-u` and `-c` ask for three.
    let bare = m.has("unified-flag") || m.has("context-flag");
    o.context = if bare { 3 } else { 0 };
    for n in unified.iter().chain(&context) {
        o.context = o.context.max(number(n, "context length")?);
    }
    if let Some(old) = old_context {
        let explicit = unified.len() + context.len() > 0;
        o.context = if explicit { o.context.max(old) } else { old };
    }
    o.width = 130;
    for w in m.all("width") {
        o.width = number(w, "width")?;
        if o.width == 0 || o.style == Style::Columns && o.width > i32::MAX as usize {
            return Err(Fault::Bad(format!("invalid width '{w}'")));
        }
    }
    o.left_column = m.has("left-column");
    o.suppress_common = m.has("suppress-common-lines");
    o.rules = Rules {
        space: if m.has("ignore-all-space") {
            Space::All
        } else if m.has("ignore-space-change") {
            Space::Change
        } else if m.has("ignore-trailing-space") {
            Space::Trailing
        } else {
            Space::Exact
        },
        ignore_case: m.has("ignore-case"),
        ignore_blank: m.has("ignore-blank-lines"),
        minimal: m.has("minimal"),
    };
    o.expand_tabs = m.has("expand-tabs");
    o.initial_tab = m.has("initial-tab");
    o.suppress_blank_empty = m.has("suppress-blank-empty");
    o.recursive = m.has("recursive");
    o.new_file = m.has("new-file");
    o.no_dereference = m.has("no-dereference");
    o.brief = m.has("brief");
    o.report_identical = m.has("report-identical-files");
    o.text = m.has("text");
    o.strip_cr = m.has("strip-trailing-cr");
    o.stat = m.has("stat");
    o.apply = m.has("apply");
    o.check = m.has("check");
    Ok(o)
}
