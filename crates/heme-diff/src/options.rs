//! The command line: GNU's spellings on top of heme-cli.
use crate::compare::{Rules, Space};
use crate::rows::Presentation;
use crate::sys;
use heme_cli::{Attrs, HelpLevel, Kind, ParseError, ROOT, Spec, UsageKind};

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
    pub look: Presentation,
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
    /// The line to print.
    Version(String),
    /// The help page as an error.
    Usage,
    TooManyLabels,
    Bad(String),
}

/// Declares the options in the order of the help page.
fn spec() -> Spec {
    let mut s = Spec::new("hdiff", "").version(concat!("hdiff ", env!("CARGO_PKG_VERSION")));
    s.flag(ROOT, "normal", "", "Normal output (default).");
    let hidden = Attrs::flag().short("u").hidden(true);
    s.arg(ROOT, "unified_flag", Kind::Flag, hidden);
    let unified = Attrs::option().short("U").value_name("N");
    let unified = unified.help("-u or --unified[=N]: unified patch (default 3 lines of context).");
    s.arg(ROOT, "unified", Kind::Many, unified);
    let hidden = Attrs::flag().short("c").hidden(true);
    s.arg(ROOT, "context_flag", Kind::Flag, hidden);
    let context = Attrs::option().short("C").value_name("N");
    let context = context.help("-c or --context[=N]: context diff (default 3 lines).");
    s.arg(ROOT, "context", Kind::Many, context);
    s.flag(ROOT, "ed", "e", "Write an ed script.");
    s.flag(ROOT, "forward_ed", "f", "Write a forward ed script.");
    s.flag(ROOT, "rcs", "n", "Write an RCS diff.");
    s.flag(ROOT, "side_by_side", "y", "Show both files in columns.");
    let width = Attrs::option().short("W").value_name("N");
    let width = width.help("Use N columns (default 130).");
    s.arg(ROOT, "width", Kind::Many, width);
    s.flag(
        ROOT,
        "left_column",
        "",
        "Show only the left side for common lines.",
    );
    s.flag(
        ROOT,
        "suppress_common_lines",
        "",
        "Hide common lines in side-by-side output.",
    );
    let label = Attrs::option().short("L").value_name("TEXT");
    let label = label.help("Replace one filename and timestamp. Repeat for both sides.");
    s.arg(ROOT, "label", Kind::Many, label);
    s.flag(ROOT, "brief", "q", "Report only whether files differ.");
    s.flag(
        ROOT,
        "report_identical_files",
        "s",
        "Report identical files.",
    );
    s.flag(ROOT, "recursive", "r", "Recurse into subdirectories.");
    s.flag(ROOT, "new_file", "N", "Compare missing files as empty.");
    s.flag(
        ROOT,
        "no_dereference",
        "",
        "Compare symbolic links themselves.",
    );
    s.flag(ROOT, "text", "a", "Treat binary files as text.");
    s.flag(
        ROOT,
        "minimal",
        "d",
        "Find a smallest set of changes, even on difficult inputs.",
    );
    s.flag(ROOT, "ignore_case", "i", "Ignore ASCII case.");
    s.flag(ROOT, "ignore_all_space", "w", "Ignore all white space.");
    s.flag(
        ROOT,
        "ignore_space_change",
        "b",
        "Ignore changes in the amount of white space.",
    );
    s.flag(
        ROOT,
        "ignore_trailing_space",
        "Z",
        "Ignore trailing white space.",
    );
    s.flag(
        ROOT,
        "ignore_blank_lines",
        "B",
        "Ignore changes containing only blank lines.",
    );
    s.flag(
        ROOT,
        "strip_trailing_cr",
        "",
        "Remove a carriage return immediately before a newline.",
    );
    s.flag(ROOT, "expand_tabs", "t", "Expand tabs in output.");
    s.flag(
        ROOT,
        "initial_tab",
        "T",
        "Make tabs line up by prepending a tab.",
    );
    s.flag(
        ROOT,
        "suppress_blank_empty",
        "",
        "Omit the prefix space on blank context lines.",
    );
    let color = Attrs::option()
        .default_missing("auto")
        .choices(&["never", "always", "auto"]);
    let color = color.help("Use --color[=WHEN]; bare --color detects a terminal.");
    s.arg(ROOT, "color", Kind::Many, color);
    s.flag(
        ROOT,
        "stat",
        "",
        "Count visible additions, deletions and unchanged lines.",
    );
    s.flag(ROOT, "apply", "", "Apply a unified PATCH to BASE.");
    s.flag(
        ROOT,
        "check",
        "",
        "With --apply, only check whether the patch fits; exit 0, 1, or 2.",
    );
    let output = Attrs::option().short("o").value_name("FILE");
    let output = output.help("Write the patched file here instead of stdout.");
    s.arg(ROOT, "output", Kind::Many, output);
    let files = Attrs::positional().value_name("FILE");
    let files = files.help("Two files or directories. Use - for stdin.");
    s.arg(ROOT, "files", Kind::Many, files);
    s
}

pub fn help() -> String {
    spec().help(ROOT, HelpLevel::Long)
}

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
    args: Vec<String>,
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
            _ if v.is_empty() => self.args.push(format!("-{}0", char::from(short))),
            _ => {
                let v = std::str::from_utf8(v).map_err(|_| Fault::Usage)?;
                self.args.push(format!("-{}{v}", char::from(short)));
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
                b"--unified" => self.args.push("-u".into()),
                b"--context" => self.args.push("-c".into()),
                b"--unified-flag" | b"--context-flag" => return Err(Fault::Usage),
                _ if short != 0 && eq < raw.len() => self.value(short, &raw[eq + 1..])?,
                _ if short != 0 && i + 1 < words.len() => {
                    i += 1;
                    remember(&mut self.o.switches, &words[i]);
                    self.value(short, &words[i])?;
                }
                _ => {
                    let raw = std::str::from_utf8(raw).map_err(|_| Fault::Usage)?;
                    self.args.push(raw.into());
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
                        self.args.push(format!("-{}", char::from(k)));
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
                b'v' => self.args.push("-V".into()),
                k => self.args.push(format!("-{}", char::from(k))),
            }
        }
        Ok(i)
    }
}

/// GNU's wording for a mistake.
fn describe(e: ParseError, args: &[String]) -> Fault {
    let short = |flag: &str| match flag.as_bytes() {
        [b'-', c] if *c != b'-' => Some(char::from(*c)),
        _ => None,
    };
    Fault::Bad(match e {
        ParseError::UnknownFlag { flag, .. } => match short(&flag) {
            Some(c) => format!("invalid option -- '{c}'"),
            None => {
                // Show the word with its value.
                let given = args.iter().find(|a| {
                    let rest = a.strip_prefix(&flag[..]);
                    rest.is_some_and(|r| r.starts_with('='))
                });
                format!("unrecognized option '{}'", given.unwrap_or(&flag))
            }
        },
        ParseError::MissingValue { flag, .. } => match short(&flag) {
            Some(c) => format!("option requires an argument -- '{c}'"),
            None => format!("option '{flag}' requires an argument"),
        },
        ParseError::UnexpectedValue { flag, .. } => {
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
    let spec = spec();
    let m = spec.matches(&args).map_err(|u| match u.kind {
        UsageKind::Version => Fault::Version(u.message),
        UsageKind::Help(_) | UsageKind::Completion(_) => Fault::Help,
        UsageKind::Error(e) => describe(e, &args),
    })?;
    for when in m.texts(ROOT, "color") {
        o.look.color = wants_color(&when)?;
    }
    let (unified, context) = (m.texts(ROOT, "unified"), m.texts(ROOT, "context"));
    let styles = [
        (Style::Normal, m.has(ROOT, "normal")),
        (
            Style::Unified,
            m.has(ROOT, "unified_flag") || !unified.is_empty(),
        ),
        (
            Style::Context,
            m.has(ROOT, "context_flag") || !context.is_empty(),
        ),
        (Style::Ed, m.has(ROOT, "ed")),
        (Style::ForwardEd, m.has(ROOT, "forward_ed")),
        (Style::Rcs, m.has(ROOT, "rcs")),
        (Style::Columns, m.has(ROOT, "side_by_side")),
    ];
    let mut chosen = styles.iter().filter(|s| s.1);
    o.style = chosen.next().map_or(Style::Normal, |s| s.0);
    if chosen.next().is_some() {
        return Err(Fault::Bad("conflicting output style options".into()));
    }
    // The largest context asked for counts; `-u` and `-c` ask for three.
    let bare = m.has(ROOT, "unified_flag") || m.has(ROOT, "context_flag");
    o.context = if bare { 3 } else { 0 };
    for n in unified.iter().chain(&context) {
        o.context = o.context.max(number(n, "context length")?);
    }
    if let Some(old) = old_context {
        let explicit = unified.len() + context.len() > 0;
        o.context = if explicit { o.context.max(old) } else { old };
    }
    o.width = 130;
    for w in m.texts(ROOT, "width") {
        o.width = number(&w, "width")?;
        if o.width == 0 || o.style == Style::Columns && o.width > i32::MAX as usize {
            return Err(Fault::Bad(format!("invalid width '{w}'")));
        }
    }
    o.left_column = m.has(ROOT, "left_column");
    o.suppress_common = m.has(ROOT, "suppress_common_lines");
    o.rules = Rules {
        space: if m.has(ROOT, "ignore_all_space") {
            Space::All
        } else if m.has(ROOT, "ignore_space_change") {
            Space::Change
        } else if m.has(ROOT, "ignore_trailing_space") {
            Space::Trailing
        } else {
            Space::Exact
        },
        ignore_case: m.has(ROOT, "ignore_case"),
        ignore_blank: m.has(ROOT, "ignore_blank_lines"),
        minimal: m.has(ROOT, "minimal"),
    };
    o.look.expand_tabs = m.has(ROOT, "expand_tabs");
    o.look.initial_tab = m.has(ROOT, "initial_tab");
    o.look.suppress_blank_empty = m.has(ROOT, "suppress_blank_empty");
    o.recursive = m.has(ROOT, "recursive");
    o.new_file = m.has(ROOT, "new_file");
    o.no_dereference = m.has(ROOT, "no_dereference");
    o.brief = m.has(ROOT, "brief");
    o.report_identical = m.has(ROOT, "report_identical_files");
    o.text = m.has(ROOT, "text");
    o.strip_cr = m.has(ROOT, "strip_trailing_cr");
    o.stat = m.has(ROOT, "stat");
    o.apply = m.has(ROOT, "apply");
    o.check = m.has(ROOT, "check");
    Ok(o)
}
