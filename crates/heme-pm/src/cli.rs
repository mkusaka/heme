//! Argument parser for long options, with Blood's error wording and typo suggestions.

pub struct Opt {
    pub long: &'static str,
    /// Placeholder of the value, or empty for a flag.
    pub value: &'static str,
}

pub const fn flag(long: &'static str) -> Opt {
    Opt { long, value: "" }
}

pub const fn value(long: &'static str, value: &'static str) -> Opt {
    Opt { long, value }
}

#[derive(Debug, PartialEq)]
pub enum Stop {
    Help,
    Version,
    Completions(&'static str),
    /// The complete message for stderr.
    Error(String),
}

fn error(msg: &str) -> Stop {
    Stop::Error(format!(
        "error: {msg}\n\nUsage: hpm [OPTIONS]\n\nFor more information, try '--help'.\n"
    ))
}

fn unknown(opts: &[Opt], token: &str) -> Stop {
    let bare = token.trim_start_matches('-');
    let mut msg = format!("unexpected argument '{token}' found");
    if let Some(s) = suggest(opts, bare, token != format!("--{bare}")) {
        msg += &format!("\n\n  tip: a similar argument exists: '--{s}'");
    }
    error(&msg)
}

fn suggest(opts: &[Opt], name: &str, allow_exact: bool) -> Option<&'static str> {
    let cap = match name.len() {
        0 | 65.. => return None,
        1..=2 => 0,
        3..=6 => 2,
        _ => 3,
    };
    if cap == 0 && !allow_exact {
        return None;
    }
    let near = opts.iter().map(|o| (distance(o.long, name), o.long));
    let near = near.filter(|n| n.0 <= cap && (allow_exact || n.1 != name));
    // The first of equally close names wins.
    near.min_by_key(|n| n.0).map(|n| n.1)
}

fn no_value(name: &str, v: &str) -> Stop {
    error(&format!(
        "unexpected value '{v}' for '--{name}' found; no more were expected"
    ))
}

/// The options given, in order, as (long name, value).
pub type Hits = Vec<(&'static str, String)>;

pub fn parse(opts: &'static [Opt], args: &[String]) -> Result<Hits, Stop> {
    let mut hits = vec![];
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if arg == "--" {
            if let Some(a) = it.next() {
                return Err(error(&format!("unexpected argument '{a}' found")));
            }
            break;
        }
        let Some(body) = arg.strip_prefix("--") else {
            return Err(match arg.strip_prefix('-') {
                None | Some("") => error(&format!("unexpected argument '{arg}' found")),
                Some(cluster) => short(opts, cluster),
            });
        };
        let (name, inline) = match body.split_once('=') {
            Some((n, v)) => (n, Some(v)),
            None => (body, None),
        };
        if name.is_empty() {
            return Err(unknown(opts, arg));
        }
        if let Some(o) = opts.iter().find(|o| o.long == name) {
            let v = match (o.value.is_empty(), inline) {
                (true, Some(v)) => return Err(no_value(name, v)),
                (true, None) => String::new(),
                (false, Some(v)) => v.to_owned(),
                (false, None) => match it.next() {
                    Some(v) => v.clone(),
                    None => {
                        return Err(error(&format!(
                            "a value is required for '--{} <{}>' but none was supplied",
                            o.long, o.value
                        )));
                    }
                },
            };
            hits.push((o.long, v));
            continue;
        }
        return Err(match (name, inline) {
            ("completions", _) => match inline.or(it.next().map(|s| &s[..])) {
                None => error("a value is required for '--completions' but none was supplied"),
                Some("bash") => Stop::Completions(include_str!("completions/bash")),
                Some("zsh") => Stop::Completions(include_str!("completions/zsh")),
                Some("fish") => Stop::Completions(include_str!("completions/fish")),
                Some(v) => error(&format!(
                    "invalid value '{v}' for '--completions': expected bash, zsh or fish"
                )),
            },
            ("help" | "help-all" | "version", Some(v)) => no_value(name, v),
            ("help" | "help-all", None) => Stop::Help,
            ("version", None) => Stop::Version,
            _ => unknown(opts, &format!("--{name}")),
        });
    }
    Ok(hits)
}

/// Only `-h` and `-V` exist. A later unknown letter still wins over them.
fn short(opts: &[Opt], cluster: &str) -> Stop {
    if let Some(c) = cluster.chars().find(|c| !matches!(c, 'h' | 'V')) {
        return unknown(opts, &format!("-{c}"));
    }
    if cluster.starts_with('V') {
        Stop::Version
    } else {
        Stop::Help
    }
}

/// An unsigned number option; the last one given wins.
pub fn number(hits: &Hits, long: &str, value: &str) -> Result<Option<u64>, Stop> {
    let Some((_, raw)) = hits.iter().rfind(|h| h.0 == long) else {
        return Ok(None);
    };
    let digits = raw.strip_prefix('+').unwrap_or(raw);
    let is_number = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    match digits.parse() {
        Ok(v) if is_number => Ok(Some(v)),
        _ => {
            let limit = if is_number {
                format!(" at most {}", u64::MAX)
            } else {
                String::new()
            };
            Err(error(&format!(
                "invalid value '{raw}' for '--{long} <{value}>': expected a number{limit}"
            )))
        }
    }
}

/// Optimal string alignment distance: insert, delete, replace, or swap neighbours.
fn distance(a: &str, b: &str) -> usize {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut before: Vec<usize> = vec![];
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i];
        for j in 1..=b.len() {
            let mut d = (prev[j - 1] + (a[i - 1] != b[j - 1]) as usize)
                .min(prev[j] + 1)
                .min(cur[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(before[j - 2] + 1);
            }
            cur.push(d);
        }
        before = std::mem::replace(&mut prev, cur);
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPTS: &[Opt] = &[value("sort", "KEY"), flag("tree")];

    fn run(args: &[&str]) -> Result<Hits, Stop> {
        let v: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        parse(OPTS, &v)
    }

    #[test]
    fn values_and_errors() {
        assert_eq!(run(&["--sort=a", "--sort", "b"]).unwrap().len(), 2);
        assert_eq!(run(&["--help", "--nope"]), Err(Stop::Help));
        let text = |r: Result<Hits, Stop>| match r {
            Err(Stop::Error(e)) => e,
            other => panic!("{other:?}"),
        };
        assert!(text(run(&["--sotr"])).contains("'--sort'"));
        assert!(text(run(&["-hx"])).contains("'-x'"));
        assert!(text(run(&["--", "a"])).contains("'a'"));
    }

    #[test]
    fn numbers_are_checked() {
        let n = |v: &str| number(&vec![("n", v.into())], "n", "MS");
        assert_eq!(n("+5"), Ok(Some(5)));
        assert!(matches!(n("99999999999999999999"), Err(Stop::Error(e)) if e.contains("at most")));
        assert!(n("-1").is_err());
    }
}
