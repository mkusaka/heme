//! Argument matcher with the rules of Blood's `std.cli`.
//!
//! Tokens are read left to right. The first `--help`, `--version` or `--completions` decides the
//! result: a mistake before it is an error, a mistake after it is ignored. Long names are never
//! abbreviated, and a flag never accepts `=value`.
//!
//! The same file is used by hwc, hhash, hloc, hdiff, htoml and hfzf.
#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Take {
    Flag,
    /// Takes a value; every occurrence is kept.
    Value,
    /// Takes a value; a second occurrence is an error.
    Once,
    /// Takes a value only inline; the text is used when it is absent.
    Optional(&'static str),
}

pub struct Opt {
    pub long: &'static str,
    /// Zero when there is no short spelling.
    pub short: u8,
    pub take: Take,
    pub value_name: &'static str,
}

impl Opt {
    pub const fn flag(short: u8, long: &'static str) -> Opt {
        Opt {
            long,
            short,
            take: Take::Flag,
            value_name: "",
        }
    }
    pub const fn value(short: u8, long: &'static str, value_name: &'static str) -> Opt {
        Opt {
            long,
            short,
            take: Take::Value,
            value_name,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Hit {
    /// The long name of the option.
    pub name: &'static str,
    /// The value, empty for a flag.
    pub value: String,
    /// The spelling used on the command line.
    pub shown: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Operand {
    pub text: Vec<u8>,
    /// Whether it came after `--`.
    pub literal: bool,
    /// Position in argv, counting from 1.
    pub index: usize,
}

#[derive(Default, PartialEq, Eq, Debug)]
pub struct Matches {
    pub hits: Vec<Hit>,
    pub operands: Vec<Operand>,
}

impl Matches {
    pub fn has(&self, name: &str) -> bool {
        self.hits.iter().any(|h| h.name == name)
    }
    pub fn last(&self, name: &str) -> Option<&str> {
        let hit = self.hits.iter().rfind(|h| h.name == name);
        hit.map(|h| h.value.as_str())
    }
    pub fn all(&self, name: &str) -> Vec<&str> {
        let hits = self.hits.iter().filter(|h| h.name == name);
        hits.map(|h| h.value.as_str()).collect()
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Error {
    Unknown {
        flag: String,
    },
    UnexpectedValue {
        flag: String,
        value: String,
    },
    MissingValue {
        name: Option<&'static str>,
        flag: String,
    },
    Duplicate {
        name: &'static str,
        flag: String,
    },
    BadShell(String),
    /// Token number (from 1), byte offset in it, and the byte that is not UTF-8.
    BadUtf8 {
        index: usize,
        at: usize,
        byte: u8,
    },
}

#[derive(PartialEq, Eq, Debug)]
pub enum Stop {
    Help,
    Version,
    Completions(Shell),
    Error(Error),
}

struct Matcher<'a> {
    opts: &'a [Opt],
    out: Matches,
    info: Option<Stop>,
    saw_unknown: bool,
}

impl Matcher<'_> {
    /// An error unless help or the version was already asked for.
    fn refuse(&mut self, e: Error) -> Result<(), Stop> {
        self.saw_unknown |= matches!(e, Error::Unknown { .. });
        if self.info.is_none() {
            Err(Stop::Error(e))
        } else {
            Ok(())
        }
    }

    fn hit(&mut self, i: usize, value: String, shown: String) -> Result<(), Stop> {
        let (name, take) = (self.opts[i].long, self.opts[i].take);
        if take == Take::Once && self.out.has(name) {
            return self.refuse(Error::Duplicate { name, flag: shown });
        }
        self.out.hits.push(Hit { name, value, shown });
        Ok(())
    }

    fn shell(&mut self, word: &str) -> Result<(), Stop> {
        let shell = match word {
            "bash" => Shell::Bash,
            "zsh" => Shell::Zsh,
            "fish" => Shell::Fish,
            _ => return self.refuse(Error::BadShell(word.into())),
        };
        self.info.get_or_insert(Stop::Completions(shell));
        Ok(())
    }
}

fn utf8(b: &[u8], index: usize, at: usize) -> Result<&str, Stop> {
    std::str::from_utf8(b).map_err(|e| {
        let bad = first_bad(b, e);
        Stop::Error(Error::BadUtf8 {
            index,
            at: at + bad,
            // A sequence cut short by the end reads as followed by NUL, as in a C string.
            byte: b.get(bad).copied().unwrap_or(0),
        })
    })
}

/// The first byte that cannot continue what is before it: past the start of a cut-off sequence.
fn first_bad(b: &[u8], e: std::str::Utf8Error) -> usize {
    let start = e.valid_up_to();
    match e.error_len() {
        None => b.len(),
        Some(_) if !(0xc2..=0xf4).contains(&b[start]) => start,
        Some(n) => start + n,
    }
}

/// Matches `args` (without the program name) against `opts`.
///
/// Operands may be any bytes, except with `strict` after an unknown option that was let through.
pub fn parse(opts: &[Opt], args: &[Vec<u8>], strict: bool) -> Result<Matches, Stop> {
    let mut m = Matcher {
        opts,
        out: Matches::default(),
        info: None,
        saw_unknown: false,
    };
    let mut i = 0;
    let mut literal = false;
    while i < args.len() {
        let tok = &args[i][..];
        i += 1;
        if literal || tok.len() < 2 || tok[0] != b'-' {
            if strict && m.saw_unknown {
                utf8(tok, i, 0)?;
            }
            m.out.operands.push(Operand {
                text: tok.to_vec(),
                literal,
                index: i,
            });
        } else if tok == b"--" {
            literal = true;
        } else if tok[1] == b'-' {
            let eq = memchr::memchr(b'=', tok);
            let shown = utf8(&tok[..eq.unwrap_or(tok.len())], i, 0)?.to_string();
            let name = &shown[2..];
            let inline = match eq {
                Some(e) => Some(utf8(&tok[e + 1..], i, e + 1)?.to_string()),
                None => None,
            };
            if name.is_empty() {
                let flag = utf8(tok, i, 0)?.to_string();
                m.refuse(Error::Unknown { flag })?;
                continue;
            }
            let known = m.opts.iter().position(|o| o.long == name);
            match (known, inline) {
                (Some(k), inline) => match (m.opts[k].take, inline) {
                    (Take::Flag, None) => m.hit(k, String::new(), shown)?,
                    (Take::Flag, Some(value)) => {
                        m.refuse(Error::UnexpectedValue { flag: shown, value })?;
                    }
                    (_, Some(v)) => m.hit(k, v, shown)?,
                    (Take::Optional(d), None) => m.hit(k, d.into(), shown)?,
                    (_, None) => next_value(&mut m, args, &mut i, k, shown)?,
                },
                (None, Some(v)) if name == "completions" => m.shell(&v)?,
                (None, None) if name == "completions" => match args.get(i) {
                    Some(w) => {
                        i += 1;
                        let w = utf8(w, i, 0)?.to_string();
                        m.shell(&w)?;
                    }
                    None => m.refuse(Error::MissingValue {
                        name: None,
                        flag: shown,
                    })?,
                },
                (None, None) if name == "help" || name == "help-all" => {
                    m.info.get_or_insert(Stop::Help);
                }
                (None, None) if name == "version" => {
                    m.info.get_or_insert(Stop::Version);
                }
                (None, Some(value)) if matches!(name, "help" | "help-all" | "version") => {
                    m.refuse(Error::UnexpectedValue { flag: shown, value })?;
                }
                (None, _) => m.refuse(Error::Unknown { flag: shown })?,
            }
        } else {
            cluster(&mut m, args, &mut i, tok)?;
        }
    }
    match m.info {
        Some(s) => Err(s),
        None => Ok(m.out),
    }
}

fn next_value(
    m: &mut Matcher,
    args: &[Vec<u8>],
    i: &mut usize,
    k: usize,
    shown: String,
) -> Result<(), Stop> {
    let Some(w) = args.get(*i) else {
        return m.refuse(Error::MissingValue {
            name: Some(m.opts[k].long),
            flag: shown,
        });
    };
    *i += 1;
    let v = utf8(w, *i, 0)?.to_string();
    m.hit(k, v, shown)
}

/// The first unit of `tok[at..]` that names nothing, stopping at an option that takes a value.
fn bad_tail(m: &Matcher, tok: &str, at: usize) -> Option<char> {
    for c in tok[at..].chars() {
        match m.opts.iter().find(|o| u32::from(o.short) == c as u32) {
            Some(o) if o.take != Take::Flag => return None,
            Some(_) => {}
            None if c == 'h' || c == 'V' => {}
            None => return Some(c),
        }
    }
    None
}

/// `-abc`: flags, then at most one option whose value is the rest of the token.
fn cluster(m: &mut Matcher, args: &[Vec<u8>], i: &mut usize, tok: &[u8]) -> Result<(), Stop> {
    let valid = match std::str::from_utf8(tok) {
        Ok(s) => s,
        Err(e) => std::str::from_utf8(&tok[..e.valid_up_to()]).unwrap_or(""),
    };
    let mut at = 1;
    while let Some(c) = valid[at..].chars().next() {
        let shown = format!("-{c}");
        let next = at + c.len_utf8();
        let known = m
            .opts
            .iter()
            .position(|o| o.short != 0 && u32::from(o.short) == c as u32);
        if let Some(k) = known {
            match m.opts[k].take {
                Take::Flag => m.hit(k, String::new(), shown)?,
                _ if next < tok.len() => {
                    let v = utf8(&tok[next..], *i, next)?.to_string();
                    return m.hit(k, v, shown);
                }
                Take::Optional(d) => return m.hit(k, d.into(), shown),
                _ => return next_value(m, args, i, k, shown),
            }
        } else if c == 'h' || c == 'V' {
            // `-hx` is refused although `-h` comes first: the rest of the cluster is checked.
            if m.info.is_none()
                && let Some(bad) = bad_tail(m, valid, next)
            {
                return Err(Stop::Error(Error::Unknown {
                    flag: format!("-{bad}"),
                }));
            }
            let stop = if c == 'h' { Stop::Help } else { Stop::Version };
            m.info.get_or_insert(stop);
        } else {
            m.refuse(Error::Unknown { flag: shown })?;
            utf8(&tok[next..], *i, next)?;
            return Ok(());
        }
        at = next;
    }
    utf8(&tok[at..], *i, at).map(|_| ())
}

/// Byte insertions, deletions, substitutions and swaps of neighbors that turn `a` into `b`.
fn distance(a: &str, b: &str) -> usize {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut rows = vec![vec![0; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            rows[i][j] = if i == 0 || j == 0 {
                i + j
            } else {
                let same = usize::from(a[i - 1] != b[j - 1]);
                let mut d = (rows[i - 1][j] + 1)
                    .min(rows[i][j - 1] + 1)
                    .min(rows[i - 1][j - 1] + same);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    d = d.min(rows[i - 2][j - 2] + 1);
                }
                d
            };
        }
    }
    rows[a.len()][b.len()]
}

/// The long option closest to a mistyped name, or its exact name after the wrong dashes.
pub fn suggest<'a>(names: impl Iterator<Item = &'a str>, flag: &str) -> Option<&'a str> {
    let name = flag.trim_start_matches('-');
    let cap = match name.len() {
        0 | 65.. => return None,
        1..=2 => 0,
        3..=6 => 2,
        7.. => 3,
    };
    let exact = flag.strip_prefix("--") != Some(name);
    let near = names.map(|n| (distance(n, name), n));
    near.filter(|n| n.0 <= cap && (n.0 > 0 || exact))
        .min_by_key(|n| n.0)
        .map(|n| n.1)
}

/// `--name <VALUE>`, or `--name` for a flag.
pub fn display(opts: &[Opt], name: &str) -> String {
    match opts.iter().find(|o| o.long == name) {
        Some(o) if o.take != Take::Flag => format!("--{name} <{}>", o.value_name),
        _ => format!("--{name}"),
    }
}

/// The first paragraphs of an error report, without the `error: ` prefix.
pub fn describe(e: &Error, opts: &[Opt], operands: bool) -> String {
    match e {
        Error::Unknown { flag } => {
            let tip = match suggest(opts.iter().map(|o| o.long), flag) {
                Some(s) => format!("\n\n  tip: a similar argument exists: '--{s}'"),
                None if operands => {
                    format!("\n\n  tip: to pass '{flag}' as a value, use '-- {flag}'")
                }
                None => String::new(),
            };
            format!("unexpected argument '{flag}' found{tip}")
        }
        Error::UnexpectedValue { flag, value } => {
            format!("unexpected value '{value}' for '{flag}' found; no more were expected")
        }
        Error::MissingValue { name, flag } => {
            let shown = name.map_or_else(|| flag.clone(), |n| display(opts, n));
            format!("a value is required for '{shown}' but none was supplied")
        }
        Error::Duplicate { name, .. } => {
            let shown = display(opts, name);
            format!("the argument '{shown}' cannot be used multiple times")
        }
        Error::BadShell(s) => {
            format!("invalid value '{s}' for '--completions': expected bash, zsh or fish")
        }
        Error::BadUtf8 { index, at, byte } => {
            format!("argument {index} is not valid UTF-8 (byte {at}: 0x{byte:02x})")
        }
    }
}

/// The whole error report, as clap 4 prints it.
pub fn report(text: &str, usage: &str) -> String {
    format!("error: {text}\n\n{usage}\n\nFor more information, try '--help'.\n")
}
