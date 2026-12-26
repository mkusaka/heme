//! Argument parser with Blood's error wording, checking order, and typo suggestions.

pub struct Opt {
    pub short: u8,
    pub long: &'static str,
    /// Placeholder of the value, or empty for a flag.
    pub value: &'static str,
    pub repeat: bool,
}

pub const fn flag(short: u8, long: &'static str) -> Opt {
    Opt {
        short,
        long,
        value: "",
        repeat: true,
    }
}

pub const fn value(short: u8, long: &'static str, value: &'static str) -> Opt {
    Opt {
        short,
        long,
        value,
        repeat: false,
    }
}

pub struct Spec {
    pub usage: &'static str,
    pub opts: &'static [Opt],
}

pub enum Stop {
    Help,
    Version,
    /// The complete message for stderr, without a final newline.
    Error(String),
}

#[derive(Default)]
pub struct Parsed {
    /// Options in the order given, as (long name, value).
    pub hits: Vec<(&'static str, Vec<u8>)>,
    pub operands: Vec<Vec<u8>>,
}

impl Parsed {
    pub fn has(&self, long: &str) -> bool {
        self.hits.iter().any(|h| h.0 == long)
    }
    pub fn all(&self, long: &str) -> impl Iterator<Item = &[u8]> {
        self.hits
            .iter()
            .filter(move |h| h.0 == long)
            .map(|h| &h.1[..])
    }
    pub fn get(&self, long: &str) -> Option<&[u8]> {
        self.all(long).next()
    }
}

impl Spec {
    fn error(&self, msg: &str) -> Stop {
        Stop::Error(format!(
            "error: {msg}\n\nUsage: {}\n\nFor more information, try '--help'.",
            self.usage
        ))
    }

    fn unknown(&self, token: &str) -> Stop {
        let bare = token.trim_start_matches('-');
        let near = self.suggest(bare, token != format!("--{bare}"));
        self.error(&match near {
            Some(s) => format!(
                "unexpected argument '{token}' found\n\n  tip: a similar argument exists: '--{s}'"
            ),
            None => format!(
                "unexpected argument '{token}' found\n\n  tip: to pass '{token}' as a value, \
                 use '-- {token}'"
            ),
        })
    }

    fn suggest(&self, name: &str, allow_exact: bool) -> Option<&'static str> {
        let cap = match name.len() {
            0 => return None,
            65.. => return None,
            1..=2 => 0,
            3..=6 => 2,
            _ => 3,
        };
        if cap == 0 && !allow_exact {
            return None;
        }
        let near = self.opts.iter().map(|o| (distance(o.long, name), o.long));
        let near = near.filter(|n| n.0 <= cap && (allow_exact || n.1 != name));
        // The first of equally close names wins.
        near.min_by_key(|n| n.0).map(|n| n.1)
    }

    fn missing(&self, o: &Opt) -> Stop {
        self.error(&format!(
            "a value is required for '--{} <{}>' but none was supplied",
            o.long, o.value
        ))
    }

    pub fn invalid(&self, long: &str, raw: &[u8], expected: &str) -> Stop {
        let shown = match self.opts.iter().find(|o| o.long == long) {
            Some(o) => format!("--{} <{}>", o.long, o.value),
            None => format!("--{long}"),
        };
        self.error(&format!(
            "invalid value '{}' for '{shown}': expected {expected}",
            String::from_utf8_lossy(raw)
        ))
    }

    /// An unsigned number option.
    pub fn number(&self, p: &Parsed, long: &str) -> Result<Option<u64>, Stop> {
        let Some(raw) = p.get(long) else {
            return Ok(None);
        };
        let digits = raw.strip_prefix(b"+").unwrap_or(raw);
        if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
            return Err(self.invalid(long, raw, "a number"));
        }
        let v = std::str::from_utf8(digits)
            .ok()
            .and_then(|s| s.parse().ok());
        let limit = || format!("a number at most {}", u64::MAX);
        v.map(Some).ok_or_else(|| self.invalid(long, raw, &limit()))
    }

    fn short(&self, c: u8) -> Option<&'static Opt> {
        self.opts.iter().find(|o| o.short == c && c != 0)
    }

    /// Splits `-X=value` into two words. This happens before parsing, so it also applies to a
    /// word that turns out to be another option's value.
    fn split_short(&self, args: &[Vec<u8>]) -> Vec<Vec<u8>> {
        let end = args.iter().position(|a| a == b"--").unwrap_or(args.len());
        let mut out = vec![];
        for a in &args[..end] {
            let takes = |c| self.short(c).is_some_and(|o| !o.value.is_empty());
            if a.len() > 2 && a[0] == b'-' && a[2] == b'=' && takes(a[1]) {
                out.extend([a[..2].to_vec(), a[3..].to_vec()]);
            } else {
                out.push(a.clone());
            }
        }
        out.extend_from_slice(&args[end..]);
        out
    }

    pub fn parse(&self, args: &[Vec<u8>]) -> Result<Parsed, Stop> {
        let args = &self.split_short(args)[..];
        let mut out = Parsed::default();
        let mut i = 0;
        let hit = |out: &mut Parsed, o: &'static Opt, v: Vec<u8>| {
            if !o.repeat && out.has(o.long) {
                return Err(self.error(&format!(
                    "the argument '--{} <{}>' cannot be used multiple times",
                    o.long, o.value
                )));
            }
            out.hits.push((o.long, v));
            Ok(())
        };
        while let Some(arg) = args.get(i) {
            i += 1;
            if arg == b"--" {
                out.operands.extend_from_slice(&args[i..]);
                break;
            }
            if arg.len() > 2 && arg.starts_with(b"--") {
                let text = String::from_utf8_lossy(arg);
                let (name, inline) = match text[2..].split_once('=') {
                    Some((n, _)) => (n, Some(&arg[n.len() + 3..])),
                    None => (&text[2..], None),
                };
                if name.is_empty() {
                    return Err(self.unknown(&text));
                }
                let Some(o) = self.opts.iter().find(|o| o.long == name) else {
                    return Err(self.builtin(name, inline, args.get(i)));
                };
                match (o.value.is_empty(), inline) {
                    (true, None) => hit(&mut out, o, vec![])?,
                    (true, Some(v)) => {
                        return Err(self.unexpected_value(name, v));
                    }
                    (false, Some(v)) => hit(&mut out, o, v.to_vec())?,
                    (false, None) => {
                        let v = args.get(i).ok_or_else(|| self.missing(o))?;
                        hit(&mut out, o, v.clone())?;
                        i += 1;
                    }
                }
            } else if arg.len() > 1 && arg[0] == b'-' {
                let mut k = 1;
                while k < arg.len() {
                    let Some(o) = self.short(arg[k]) else {
                        return Err(self.short_stop(&arg[k..]));
                    };
                    k += 1;
                    if o.value.is_empty() {
                        hit(&mut out, o, vec![])?;
                        continue;
                    }
                    let v = if k < arg.len() {
                        arg[k..].to_vec()
                    } else {
                        i += 1;
                        args.get(i - 1).ok_or_else(|| self.missing(o))?.clone()
                    };
                    hit(&mut out, o, v)?;
                    break;
                }
            } else {
                out.operands.push(arg.clone());
            }
        }
        Ok(out)
    }

    fn unexpected_value(&self, name: &str, v: &[u8]) -> Stop {
        self.error(&format!(
            "unexpected value '{}' for '--{name}' found; no more were expected",
            String::from_utf8_lossy(v)
        ))
    }

    fn builtin(&self, name: &str, inline: Option<&[u8]>, next: Option<&Vec<u8>>) -> Stop {
        match (name, inline) {
            ("completions", _) => match inline.or(next.map(|v| &v[..])) {
                None => self.error("a value is required for '--completions' but none was supplied"),
                // Blood answers a valid shell name with the help page.
                Some(b"bash" | b"zsh" | b"fish") => Stop::Help,
                Some(v) => self.invalid(name, v, "bash, zsh or fish"),
            },
            ("help" | "help-all" | "version", Some(v)) => self.unexpected_value(name, v),
            ("help" | "help-all", None) => Stop::Help,
            ("version", None) => Stop::Version,
            _ => self.unknown(&format!("--{name}")),
        }
    }

    /// `rest` starts at a character that no option declares.
    fn short_stop(&self, rest: &[u8]) -> Stop {
        let mut stop = None;
        let mut i = 0;
        while i < rest.len() {
            match (rest[i], self.short(rest[i])) {
                (_, Some(o)) if o.value.is_empty() => {}
                (_, Some(_)) => break,
                (b'V', _) => stop = stop.or(Some(Stop::Version)),
                (b'h', _) => stop = stop.or(Some(Stop::Help)),
                _ => {
                    let c = String::from_utf8_lossy(&rest[i..]);
                    let c = c.chars().next().unwrap_or('?');
                    return self.unknown(&format!("-{c}"));
                }
            }
            i += 1;
        }
        stop.unwrap_or(Stop::Help)
    }

    /// Checks that everything but operands and path values is UTF-8. `paths` names the options
    /// whose values may be any bytes. Returns (argument number, offset, byte).
    pub fn check_utf8(&self, args: &[Vec<u8>], paths: &[&str]) -> Result<(), (usize, usize, u8)> {
        fn check(n: usize, arg: &[u8], from: usize, to: usize) -> Result<&str, (usize, usize, u8)> {
            let part = &arg[from..to];
            std::str::from_utf8(part).map_err(|e| {
                let at = e.valid_up_to();
                (n, from + at, part[at])
            })
        }
        // Whether the next word is a value, and whether that value is a path.
        let mut owed: Option<bool> = None;
        for (i, arg) in args.iter().enumerate() {
            let n = i + 1;
            match owed.take() {
                Some(true) => continue,
                Some(false) => {
                    check(n, arg, 0, arg.len())?;
                    continue;
                }
                None => {}
            }
            if arg == b"--" {
                break;
            }
            if arg.len() > 2 && arg.starts_with(b"--") {
                let eq = arg[2..].iter().position(|b| *b == b'=');
                let end = eq.map_or(arg.len(), |e| e + 2);
                let name = check(n, arg, 0, end)?.trim_start_matches("--");
                let is_path = paths.contains(&name);
                let takes = name == "completions"
                    || self
                        .opts
                        .iter()
                        .any(|o| o.long == name && !o.value.is_empty());
                if eq.is_some() {
                    if !is_path {
                        check(n, arg, end + 1, arg.len())?;
                    }
                } else if takes {
                    owed = Some(is_path);
                }
                continue;
            }
            if arg.len() < 2 || arg[0] != b'-' {
                continue;
            }
            for k in 1..arg.len() {
                if arg[k] >= 0x80 {
                    let len = match arg[k] {
                        0xC0..=0xDF => 2,
                        0xE0..=0xEF => 3,
                        0xF0..=0xF7 => 4,
                        _ => arg.len() - k,
                    };
                    check(n, arg, k, (k + len).min(arg.len()))?;
                    break;
                }
                let Some(o) = self.short(arg[k]).filter(|o| !o.value.is_empty()) else {
                    continue;
                };
                let is_path = paths.contains(&o.long);
                if k + 1 == arg.len() {
                    owed = Some(is_path);
                } else if !is_path {
                    let eq = k == 1 && arg[2] == b'=';
                    check(n, arg, k + 1 + eq as usize, arg.len())?;
                }
                break;
            }
        }
        Ok(())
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

    const SPEC: Spec = Spec {
        usage: "x",
        opts: &[flag(b's', "sum"), value(b'd', "depth", "N")],
    };

    fn run(args: &[&str]) -> Result<Parsed, String> {
        let v: Vec<_> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
        SPEC.parse(&v).map_err(|s| match s {
            Stop::Help => "help".into(),
            Stop::Version => "version".into(),
            Stop::Error(e) => e,
        })
    }

    #[test]
    fn clusters_and_values() {
        let p = run(&["-sd3", "a", "--", "-s"]).unwrap();
        assert!(p.has("sum"));
        assert_eq!(p.get("depth"), Some(&b"3"[..]));
        assert_eq!(p.operands, [b"a".to_vec(), b"-s".to_vec()]);
        assert_eq!(run(&["-d=4"]).unwrap().get("depth"), Some(&b"4"[..]));
        assert_eq!(run(&["-sd=4"]).unwrap().get("depth"), Some(&b"=4"[..]));
    }

    #[test]
    fn the_first_problem_wins() {
        assert_eq!(run(&["--help", "--nope"]).err().unwrap(), "help");
        assert_eq!(run(&["-sVs"]).err().unwrap(), "version");
        assert!(run(&["-VZ"]).err().unwrap().contains("'-Z'"));
        assert!(run(&["--dpeth"]).err().unwrap().contains("'--depth'"));
        assert!(run(&["-d1", "-d2"]).err().unwrap().contains("multiple"));
    }

    #[test]
    fn invalid_utf8_is_located() {
        let bad = |a: &[u8]| SPEC.check_utf8(&[a.to_vec()], &[]);
        assert_eq!(bad(b"-d\xff"), Err((1, 2, 0xff)));
        assert_eq!(bad(b"--sum=\xfe"), Err((1, 6, 0xfe)));
        assert_eq!(bad(b"\xfe"), Ok(()));
    }
}
