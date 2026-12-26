//! A small argument parser for a CLI without subcommands.
//! Accepted syntax, help and error text follow Blood's `std/cli` (clap style).
use std::fmt::Write as _;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `--flag`, also accepting `--flag=true|false`; the last occurrence wins.
    Toggle,
    /// Takes one value; the last occurrence wins.
    One,
    /// Takes one value and may be repeated.
    Many,
    /// A repeatable positional argument.
    Positional,
}

pub struct Arg {
    pub long: &'static str,
    pub short: Option<char>,
    pub kind: Kind,
    pub negatable: bool,
    pub value_name: &'static str,
    pub default: Option<&'static str>,
    /// Value used when none is attached; such an option never consumes the next word.
    pub default_missing: Option<&'static str>,
    pub choices: &'static [&'static str],
    pub help: &'static str,
}

impl Arg {
    const fn new(long: &'static str, short: Option<char>, kind: Kind, vn: &'static str) -> Arg {
        Arg {
            long,
            short,
            kind,
            negatable: false,
            value_name: vn,
            default: None,
            default_missing: None,
            choices: &[],
            help: "",
        }
    }
    pub const fn flag(long: &'static str, short: Option<char>, help: &'static str) -> Arg {
        Arg {
            help,
            ..Arg::new(long, short, Kind::Toggle, "")
        }
    }
    pub const fn one(
        long: &'static str,
        short: Option<char>,
        vn: &'static str,
        help: &'static str,
    ) -> Arg {
        Arg {
            help,
            ..Arg::new(long, short, Kind::One, vn)
        }
    }
    pub const fn many(
        long: &'static str,
        short: Option<char>,
        vn: &'static str,
        help: &'static str,
    ) -> Arg {
        Arg {
            help,
            ..Arg::new(long, short, Kind::Many, vn)
        }
    }
    pub const fn default(mut self, v: &'static str) -> Arg {
        self.default = Some(v);
        self
    }
    fn display(&self) -> String {
        match self.kind {
            Kind::Toggle => format!("--{}", self.long),
            Kind::Positional => format!("[{}]...", self.value_name),
            _ => format!("--{} <{}>", self.long, self.value_name),
        }
    }
}

/// Total width of a help page.
const WIDTH: usize = 100;

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for w in text.split_whitespace() {
        let cur = lines.last_mut().unwrap();
        if !cur.is_empty() && cur.len() + 1 + w.len() > width {
            lines.push(w.into());
        } else {
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(w);
        }
    }
    lines
}

pub struct Spec {
    pub name: &'static str,
    pub version: &'static str,
    pub after_help: &'static str,
    pub args: &'static [Arg],
}

pub struct Hit {
    pub arg: usize,
    /// `None` for a bare toggle.
    pub text: Option<String>,
}

pub enum Stop {
    /// Help, version or completions: print to stdout and exit 0.
    Info(String),
    /// A usage error.
    Error(String),
}

pub struct Matches {
    pub spec: &'static Spec,
    pub hits: Vec<Hit>,
}

fn damerau_levenshtein(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let sub = d[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut v = sub.min(d[i - 1][j] + 1).min(d[i][j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
        }
    }
    d[a.len()][b.len()]
}

impl Spec {
    fn usage(&self) -> String {
        let mut s = format!("Usage: {} [OPTIONS]", self.name);
        for a in self.args.iter().filter(|a| a.kind == Kind::Positional) {
            write!(s, " {}", a.display()).unwrap();
        }
        s
    }

    pub fn error(&self, head: &str) -> Stop {
        Stop::Error(format!(
            "error: {head}\n\n{}\n\nFor more information, try '--help'.\n",
            self.usage()
        ))
    }

    fn unknown_flag(&self, flag: &str) -> Stop {
        let bare = flag.trim_start_matches('-');
        let exact_ok = flag != format!("--{bare}");
        let cap = match bare.len() {
            0..=2 => 0,
            3..=6 => 2,
            _ => 3,
        };
        let mut best: Option<(usize, String)> = None;
        if !bare.is_empty() && bare.len() <= 64 {
            let mut offer = |cand: String| {
                if !exact_ok && cand == bare || cand.len() > 64 {
                    return;
                }
                let d = damerau_levenshtein(&cand, bare);
                if d <= cap && best.as_ref().is_none_or(|b| d < b.0) {
                    best = Some((d, cand));
                }
            };
            for a in self.args.iter().filter(|a| a.kind != Kind::Positional) {
                offer(a.long.to_string());
                if a.negatable {
                    offer(format!("no-{}", a.long));
                }
            }
        }
        let tip = match best {
            Some((_, v)) => format!("a similar argument exists: '--{v}'"),
            None => format!("to pass '{flag}' as a value, use '-- {flag}'"),
        };
        self.error(&format!(
            "unexpected argument '{flag}' found\n\n  tip: {tip}"
        ))
    }

    fn help(&self, short: bool) -> String {
        let mut rows: Vec<(String, String)> = vec![];
        let mut pos: Vec<(String, String)> = vec![];
        for a in self.args {
            let mut text = if short {
                a.help.lines().next().unwrap_or("").to_string()
            } else {
                a.help.to_string()
            };
            if let Some(d) = a.default {
                write!(text, " [default: {d}]").unwrap();
            }
            if !a.choices.is_empty() {
                write!(text, " [possible values: {}]", a.choices.join(", ")).unwrap();
            }
            if a.kind == Kind::Positional {
                pos.push((a.display(), text));
                continue;
            }
            let lead = a.short.map_or("    ".to_string(), |c| format!("-{c}, "));
            let no = if a.negatable { "[no-]" } else { "" };
            let val = if a.kind == Kind::Toggle {
                String::new()
            } else {
                format!(" <{}>", a.value_name)
            };
            rows.push((format!("{lead}--{no}{}{val}", a.long), text));
        }
        rows.push(("-h, --help".into(), "Print help".into()));
        rows.push(("-V, --version".into(), "Print version".into()));
        let mut out = self.usage() + "\n";
        for (title, rows) in [("Arguments", pos), ("Options", rows)] {
            let w = rows.iter().map(|r| r.0.len()).max().unwrap_or(0);
            writeln!(out, "\n{title}:").unwrap();
            for (l, t) in rows {
                let hang = format!("\n{:1$}", "", w + 4);
                writeln!(out, "  {l:w$}  {}", wrap(&t, WIDTH - w - 4).join(&hang)).unwrap();
            }
        }
        writeln!(out, "\n{}", self.after_help).unwrap();
        out
    }

    fn completions(&self, shell: &str) -> Result<String, Stop> {
        match shell {
            "bash" => Ok(include_str!("completions/hbench.bash").into()),
            "zsh" => Ok(include_str!("completions/hbench.zsh").into()),
            "fish" => Ok(include_str!("completions/hbench.fish").into()),
            _ => Err(self.error(&format!(
                "invalid value '{shell}' for '--completions': expected bash, zsh or fish"
            ))),
        }
    }

    pub fn parse(&'static self, words: &[String]) -> Result<Matches, Stop> {
        let mut hits: Vec<Hit> = vec![];
        // Informational requests win only after the whole line is read; most later errors are ignored.
        let mut early: Option<String> = None;
        let find = |n: &str| {
            self.args
                .iter()
                .position(|a| a.kind != Kind::Positional && a.long == n)
        };
        let find_short = |c: char| self.args.iter().position(|a| a.short == Some(c));
        let positional = self.args.iter().position(|a| a.kind == Kind::Positional);
        let mut options = true;
        let mut it = words.iter();
        while let Some(w) = it.next() {
            if !options || w == "-" || !w.starts_with('-') {
                hits.push(Hit {
                    arg: positional.expect("spec has a positional"),
                    text: Some(w.clone()),
                });
                continue;
            }
            if w == "--" {
                options = false;
                continue;
            }
            if let Some(body) = w.strip_prefix("--") {
                let (name, inline) = match body.split_once('=') {
                    Some((n, v)) => (n, Some(v)),
                    None => (body, None),
                };
                let shown = format!("--{name}");
                if let Some(i) = find(name) {
                    let a = &self.args[i];
                    if a.kind == Kind::Toggle {
                        match inline {
                            None | Some("true" | "false") => hits.push(Hit {
                                arg: i,
                                text: inline.map(Into::into),
                            }),
                            Some(v) if early.is_none() => {
                                return Err(self.error(&format!(
                                    "invalid value '{v}' for '{}': expected true or false",
                                    a.display()
                                )));
                            }
                            Some(_) => {}
                        }
                        continue;
                    }
                    let v = match (inline, a.default_missing) {
                        (Some(v), _) => Some(v.to_string()),
                        (None, Some(d)) => Some(d.to_string()),
                        (None, None) => it.next().cloned(),
                    };
                    match v {
                        Some(v) => hits.push(Hit {
                            arg: i,
                            text: Some(v),
                        }),
                        None => return self.missing(early, &a.display()),
                    }
                    continue;
                }
                let neg = name.strip_prefix("no-").and_then(&find);
                if let Some(i) = neg.filter(|i| self.args[*i].negatable) {
                    match inline {
                        None => hits.push(Hit {
                            arg: i,
                            text: Some("false".into()),
                        }),
                        Some(v) if early.is_none() => return Err(self.no_value(v, &shown)),
                        Some(_) => {}
                    }
                    continue;
                }
                match (name, inline) {
                    ("completions", _) => {
                        let shell = match inline {
                            Some(v) => v.to_string(),
                            None => match it.next() {
                                Some(v) => v.clone(),
                                None => return self.missing(early, "--completions"),
                            },
                        };
                        if early.is_none() {
                            early = Some(self.completions(&shell)?);
                        }
                    }
                    ("help" | "help-all", None) => {
                        early.get_or_insert_with(|| self.help(false));
                    }
                    ("version", None) => {
                        early.get_or_insert_with(|| self.version.to_string() + "\n");
                    }
                    _ if early.is_some() => {}
                    ("help" | "help-all" | "version", Some(v)) => {
                        return Err(self.no_value(v, &shown));
                    }
                    _ => return Err(self.unknown_flag(&shown)),
                }
                continue;
            }
            // A short cluster; an option that takes a value consumes the rest of it.
            let mut rest = w[1..].chars();
            let mut checked = false;
            while let Some(c) = rest.next() {
                if let Some(i) = find_short(c) {
                    if self.args[i].kind == Kind::Toggle {
                        hits.push(Hit { arg: i, text: None });
                        continue;
                    }
                    let v = if rest.as_str().is_empty() {
                        it.next().cloned()
                    } else {
                        Some(rest.as_str().to_string())
                    };
                    match v {
                        Some(v) => hits.push(Hit {
                            arg: i,
                            text: Some(v),
                        }),
                        None => return self.missing(early, &self.args[i].display()),
                    }
                    break;
                }
                if c == 'h' || c == 'V' {
                    // An unknown unit in the rest of the cluster is reported before the help page.
                    if !checked && early.is_none() {
                        for t in rest.as_str().chars() {
                            match find_short(t) {
                                Some(i) if self.args[i].kind != Kind::Toggle => break,
                                None if t != 'h' && t != 'V' => {
                                    return Err(self.unknown_flag(&format!("-{t}")));
                                }
                                _ => {}
                            }
                        }
                        checked = true;
                    }
                    early.get_or_insert_with(|| {
                        if c == 'h' {
                            self.help(true)
                        } else {
                            self.version.to_string() + "\n"
                        }
                    });
                } else if early.is_none() {
                    return Err(self.unknown_flag(&format!("-{c}")));
                } else {
                    break;
                }
            }
        }
        match early {
            Some(m) => Err(Stop::Info(m)),
            None => Ok(Matches { spec: self, hits }),
        }
    }

    fn no_value(&self, v: &str, shown: &str) -> Stop {
        self.error(&format!(
            "unexpected value '{v}' for '{shown}' found; no more were expected"
        ))
    }

    fn missing(&self, early: Option<String>, shown: &str) -> Result<Matches, Stop> {
        Err(match early {
            Some(m) => Stop::Info(m),
            None => self.error(&format!(
                "a value is required for '{shown}' but none was supplied"
            )),
        })
    }
}

impl Matches {
    fn texts<'a>(&'a self, long: &'a str) -> impl Iterator<Item = &'a str> {
        self.hits
            .iter()
            .filter(move |h| self.spec.args[h.arg].long == long)
            .map(|h| h.text.as_deref().unwrap_or("true"))
    }
    pub fn has(&self, long: &str) -> bool {
        self.texts(long).next().is_some()
    }
    pub fn on(&self, long: &str) -> bool {
        self.texts(long).last() == Some("true")
    }
    pub fn all(&self, long: &str) -> Vec<String> {
        self.texts(long).map(Into::into).collect()
    }
    /// Values of several options that share one ordered list.
    pub fn all_of(&self, names: &[&str]) -> Vec<String> {
        self.hits
            .iter()
            .filter(|h| names.contains(&self.spec.args[h.arg].long))
            .filter_map(|h| h.text.clone())
            .collect()
    }
    pub fn str(&self, long: &str) -> Option<String> {
        self.texts(long).last().map(Into::into)
    }
    /// Whichever of `names` appeared last.
    pub fn last_of(&self, names: &[&'static str]) -> Option<&'static str> {
        self.hits.iter().rev().find_map(|h| {
            let long = self.spec.args[h.arg].long;
            names.iter().copied().find(|n| *n == long)
        })
    }
    pub fn invalid(&self, long: &str, raw: &str, expected: &str) -> Stop {
        let a = self.spec.args.iter().find(|a| a.long == long).unwrap();
        self.spec.error(&format!(
            "invalid value '{raw}' for '{}': expected {expected}",
            a.display()
        ))
    }
    fn one_u64(&self, long: &str, t: &str) -> Result<u64, Stop> {
        let digits = t.strip_prefix('+').unwrap_or(t);
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(self.invalid(long, t, "a number"));
        }
        digits
            .parse()
            .map_err(|_| self.invalid(long, t, "a number at most 18446744073709551615"))
    }
    pub fn all_u64(&self, long: &str) -> Result<Vec<u64>, Stop> {
        self.texts(long).map(|t| self.one_u64(long, t)).collect()
    }
    /// Overridden occurrences are validated too.
    pub fn u64(&self, long: &str) -> Result<Option<u64>, Stop> {
        Ok(self.all_u64(long)?.pop())
    }
    pub fn f64(&self, long: &str) -> Result<Option<f64>, Stop> {
        let mut out = None;
        for t in self.texts(long) {
            out = Some(t.parse().map_err(|_| self.invalid(long, t, "a number"))?);
        }
        Ok(out)
    }
}
