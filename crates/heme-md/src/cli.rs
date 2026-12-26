//! Command line of `bmd`, with the wording of Blood's `std.cli`.
use heme_md::Flavor;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};

const USAGE: &str = "Usage: hmd [OPTIONS] [FILE]";

const HELP: &str = "\
Render Markdown and GFM for a terminal or a page.

Usage: hmd [OPTIONS] [FILE]

Arguments:
  [FILE]  Read FILE or stdin (omitted or -); -- - reads a file named -

Options:
      --commonmark   CommonMark 0.31.2 (HTML unless --ansi)
      --gfm          GitHub Flavored Markdown (HTML unless --ansi)
      --html         Write semantic HTML5
      --ansi         Write ANSI for a terminal (the default)
      --unsafe-html  Trust raw HTML, and all URL schemes with --commonmark or --gfm
      --width <N>    Wrap ANSI at N columns (default 80)
  -V, --version      Print the version
  -h, --help         Print help
";

const LONG: [&str; 7] = [
    "commonmark",
    "gfm",
    "html",
    "ansi",
    "unsafe-html",
    "width",
    "version",
];

pub struct Args {
    pub flavor: Flavor,
    pub html: bool,
    pub width: usize,
    pub unsafe_html: bool,
    pub file: Option<OsString>,
}

pub enum Action {
    /// Text for stdout: help, version or a completion script.
    Print(&'static str),
    Render(Args),
}

fn usage(message: String) -> String {
    format!("error: {message}\n\n{USAGE}\n\nFor more information, try '--help'.")
}

/// The bytes as text, with every byte that is not UTF-8 written as `\xNN`.
pub fn display(b: &[u8]) -> String {
    let mut out = String::new();
    for chunk in b.utf8_chunks() {
        out.push_str(chunk.valid());
        for b in chunk.invalid() {
            out.push_str(&format!("\\x{b:02x}"));
        }
    }
    out
}

/// Decodes `tok[from..to]` of the argument numbered `no`. The diagnostic points at the byte that
/// breaks the sequence, not at its start; one that is cut off reports a zero past the end.
fn text(tok: &[u8], from: usize, to: usize, no: usize) -> Result<&str, String> {
    let part = &tok[from..to];
    std::str::from_utf8(part).map_err(|e| {
        let start = e.valid_up_to();
        let lead = matches!(part[start], 0xc2..=0xf4);
        let at = match e.error_len() {
            None => part.len(),
            Some(n) if lead => start + n,
            Some(_) => start,
        };
        usage(format!(
            "argument {no} is not valid UTF-8 (byte {}: 0x{:02x})",
            from + at,
            part.get(at).unwrap_or(&0)
        ))
    })
}

/// Optimal string alignment distance.
fn distance(a: &[u8], b: &[u8]) -> usize {
    let mut rows = vec![(0..=b.len()).collect::<Vec<_>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let mut d = (rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]))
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

fn unknown(flag: &str) -> String {
    let bare = flag.trim_start_matches('-');
    // The name itself is only worth offering when its dashes were wrong.
    let exact = flag != format!("--{bare}");
    let cap = match bare.len() {
        0..=2 => 0,
        3..=6 => 2,
        _ => 3,
    };
    let mut best = cap + 1;
    let mut near = None;
    if (1..=64).contains(&bare.len()) {
        for name in LONG {
            let d = distance(name.as_bytes(), bare.as_bytes());
            if d < best && (exact || d > 0) {
                best = d;
                near = Some(name);
            }
        }
    }
    let tip = match near {
        Some(name) => format!("a similar argument exists: '--{name}'"),
        None => format!("to pass '{flag}' as a value, use '-- {flag}'"),
    };
    usage(format!(
        "unexpected argument '{flag}' found\n\n  tip: {tip}"
    ))
}

fn completions(shell: &str) -> Result<&'static str, String> {
    match shell {
        "bash" => Ok(include_str!("completions/hmd.bash")),
        "zsh" => Ok(include_str!("completions/hmd.zsh")),
        "fish" => Ok(include_str!("completions/hmd.fish")),
        _ => Err(usage(format!(
            "invalid value '{shell}' for '--completions': expected bash, zsh or fish"
        ))),
    }
}

/// Only plain nonzero decimals; a value past the address space behaves as "never wrap".
fn positive(b: &[u8]) -> Option<usize> {
    if b.is_empty() || !b.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let n: u64 = std::str::from_utf8(b).ok()?.parse().ok()?;
    (n > 0).then(|| usize::try_from(n).unwrap_or(usize::MAX))
}

/// Parses the words after the program name. `Err` is the complete diagnostic for stderr.
pub fn parse(words: Vec<OsString>) -> Result<Action, String> {
    let mut flavor = Flavor::Document;
    let mut html = None;
    let mut unsafe_html = false;
    let mut version = false;
    let mut widths: Vec<Vec<u8>> = vec![];
    let mut file: Option<(OsString, bool)> = None;
    // Help and completions win over later mistakes, but not over earlier ones.
    let mut early: Option<&'static str> = None;
    let mut saw_unknown = false;
    let mut options = true;
    let mut words = words.into_iter().enumerate().map(|(i, w)| (i + 1, w));
    while let Some((no, word)) = words.next() {
        let tok = word.as_bytes();
        let n = tok.len();
        if options && tok == b"--" {
            options = false;
        } else if options && tok.starts_with(b"--") {
            let end = memchr::memchr(b'=', tok).unwrap_or(n);
            let name = text(tok, 2, end, no)?;
            let inline = (end < n).then_some(end + 1);
            match name {
                "width" => {
                    let (value, no, from) = match inline {
                        Some(from) => (tok.to_vec(), no, from),
                        None => match words.next() {
                            Some((no, v)) => (v.into_vec(), no, 0),
                            None if early.is_some() => break,
                            None => {
                                return Err(usage(
                                    "a value is required for '--width <N>' but none was supplied"
                                        .into(),
                                ));
                            }
                        },
                    };
                    if saw_unknown {
                        text(&value, from, value.len(), no)?;
                    }
                    widths.push(value[from..].to_vec());
                }
                "completions" => {
                    let (value, no, from) = match inline {
                        Some(from) => (tok.to_vec(), no, from),
                        None => match words.next() {
                            Some((no, v)) => (v.into_vec(), no, 0),
                            None if early.is_some() => break,
                            None => {
                                return Err(usage(
                                    "a value is required for '--completions' but none was supplied"
                                        .into(),
                                ));
                            }
                        },
                    };
                    let shell = text(&value, from, value.len(), no)?;
                    if early.is_none() {
                        early = Some(completions(shell)?);
                    }
                }
                "commonmark" | "gfm" | "html" | "ansi" | "unsafe-html" | "version" | "help"
                | "help-all" => {
                    if let Some(from) = inline {
                        let value = text(tok, from, n, no)?;
                        if early.is_none() {
                            return Err(usage(format!(
                                "unexpected value '{value}' for '--{name}' found; no more were expected"
                            )));
                        }
                        continue;
                    }
                    match name {
                        "commonmark" => flavor = Flavor::CommonMark,
                        "gfm" => flavor = Flavor::Gfm,
                        "html" => html = Some(true),
                        "ansi" => html = Some(false),
                        "unsafe-html" => unsafe_html = true,
                        "version" => version = true,
                        _ => early = early.or(Some(HELP)),
                    }
                }
                _ => {
                    let (name, all) = match inline {
                        // An empty name keeps its whole token in the message.
                        None => (name, text(tok, 0, n, no)?),
                        Some(from) => {
                            text(tok, from, n, no)?;
                            (name, text(tok, 0, n, no)?)
                        }
                    };
                    if early.is_none() {
                        return Err(unknown(if name.is_empty() { all } else { &all[..end] }));
                    }
                    saw_unknown = true;
                }
            }
        } else if options && n > 1 && tok[0] == b'-' {
            let mut at = 1;
            let mut info = None;
            while at < n {
                match tok[at] {
                    b'V' => version = true,
                    b'h' => info = info.or(Some(HELP)),
                    _ => {
                        let len = tok[at..]
                            .utf8_chunks()
                            .next()
                            .and_then(|c| c.valid().chars().next())
                            .map(char::len_utf8);
                        let Some(len) = len else {
                            return Err(text(tok, at, n, no).err().unwrap_or_default());
                        };
                        // A cluster is checked to its end before `-h` in it counts.
                        if early.is_none() {
                            let unit = text(tok, at, at + len, no)?;
                            return Err(unknown(&format!("-{unit}")));
                        }
                        saw_unknown = true;
                        text(tok, at + len, n, no)?;
                        break;
                    }
                }
                at += 1;
            }
            early = early.or(info);
        } else if file.is_none() {
            if saw_unknown {
                text(tok, 0, n, no)?;
            }
            file = Some((word, options));
        } else {
            let word = text(tok, 0, n, no)?;
            if early.is_none() {
                return Err(usage(format!("unexpected argument '{word}' found")));
            }
        }
    }
    if let Some(page) = early {
        return Ok(Action::Print(page));
    }
    if version {
        return Ok(Action::Print(concat!(
            "hmd ",
            env!("CARGO_PKG_VERSION"),
            "\n"
        )));
    }
    let mut width = 80;
    for w in widths {
        width = positive(&w).ok_or_else(|| {
            usage(format!(
                "invalid value '{}' for '--width <N>': expected a positive number",
                display(&w)
            ))
        })?;
    }
    Ok(Action::Render(Args {
        flavor,
        html: html.unwrap_or(flavor != Flavor::Document),
        width,
        unsafe_html,
        file: file
            .filter(|(f, opts)| !(*opts && f == OsStr::new("-")))
            .map(|f| f.0),
    }))
}
