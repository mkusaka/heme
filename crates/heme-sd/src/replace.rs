//! Compiles FIND and REPLACE, and walks the matches of a buffer.
use crate::matcher::{Groups, Matcher, Span};
use crate::pattern::{self, Refused};
use crate::pike::decode;
use regex_syntax::hir::Look;

#[derive(Clone, Copy, Default)]
pub struct Flags {
    pub ignore_case: bool,
    pub whole_word: bool,
    pub single_line: bool,
    pub dot_all: bool,
}

pub enum Part {
    Literal(Vec<u8>),
    Group(usize),
}

/// How input may be cut into pieces of whole lines without changing the result.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Streaming {
    /// A match can depend on more than its own line.
    Whole,
    Lines,
    /// Leave the final newline out of each piece, so `$` and empty matches fall before it.
    LinesWithoutEnd,
}

pub struct Replacer {
    matcher: Matcher,
    template: Vec<Part>,
    needs_groups: bool,
    pub streaming: Streaming,
    pub can_match_empty: bool,
}

pub struct Hit {
    pub span: Span,
    pub groups: Groups,
}

fn is_meta(b: u8) -> bool {
    br"\.^$*+?()[]{}|".contains(&b)
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        if c.is_ascii() && is_meta(c as u8) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Decodes the backslash escapes of a replacement. As in `sd`, one invalid escape leaves all of
/// them as they were.
fn unescape(raw: &str) -> Option<String> {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(p) = rest.find('\\') {
        out.push_str(&rest[..p]);
        let c = *rest.as_bytes().get(p + 1)?;
        let tail = &rest[p + 1..];
        let (decoded, len) = match c {
            b'n' => ('\n', 1),
            b'r' => ('\r', 1),
            b't' => ('\t', 1),
            b'b' => ('\x08', 1),
            b'f' => ('\x0c', 1),
            b'\\' | b'"' | b'\'' => (char::from(c), 1),
            b'x' | b'u' => {
                let len = if c == b'x' { 3 } else { 5 };
                let digits = tail.get(1..len)?;
                if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return None;
                }
                let v = u32::from_str_radix(digits, 16).ok()?;
                (char::from_u32(v)?, len)
            }
            b'0'..=b'7' => {
                let max = if c <= b'3' { 3 } else { 2 };
                let len = tail
                    .bytes()
                    .take(max)
                    .take_while(|b| (b'0'..=b'7').contains(b))
                    .count();
                if len < 2 {
                    return None;
                }
                (
                    char::from_u32(u32::from_str_radix(&tail[..len], 8).ok()?)?,
                    len,
                )
            }
            _ => return None,
        };
        out.push(decoded);
        rest = &tail[len..];
    }
    out.push_str(rest);
    Some(out)
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Splits a `$`-template. `resolve` maps a group key to its index.
fn template(
    raw: &str,
    resolve: &dyn Fn(&str) -> Result<usize, &'static str>,
) -> Result<Vec<Part>, Refused> {
    let b = raw.as_bytes();
    let (mut parts, mut lit) = (vec![], vec![]);
    let refuse = |from, to, why: &str| {
        let why = format!("{why} in replacement template");
        Err(Refused { from, to, why })
    };
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'$' {
            lit.push(b[i]);
            i += 1;
            continue;
        }
        let (key, end) = match b.get(i + 1) {
            Some(b'$') => {
                lit.push(b'$');
                i += 2;
                continue;
            }
            Some(b'{') => {
                let start = i + 2;
                let is_key = |b: &u8| !b.is_ascii() || is_ident(*b) || b".[]".contains(b);
                let len = b[start..].iter().take_while(|b| is_key(b)).count();
                let close = start + len;
                if b.get(close) != Some(&b'}') {
                    return refuse(i, b.len(), "unclosed `${` capture reference");
                }
                if len == 0 {
                    return refuse(i, close + 1, "empty `${}` capture reference");
                }
                (&raw[start..close], close + 1)
            }
            Some(c) if is_ident(*c) => {
                let len = b[i + 1..].iter().take_while(|b| is_ident(**b)).count();
                (&raw[i + 1..i + 1 + len], i + 1 + len)
            }
            _ => {
                lit.push(b'$');
                i += 1;
                continue;
            }
        };
        let index = match resolve(key) {
            Ok(n) => n,
            Err(why) => return refuse(i, end, why),
        };
        if !lit.is_empty() {
            parts.push(Part::Literal(std::mem::take(&mut lit)));
        }
        parts.push(Part::Group(index));
        i = end;
    }
    if !lit.is_empty() {
        parts.push(Part::Literal(lit));
    }
    Ok(parts)
}

fn group_index(key: &str, names: &[Option<String>]) -> Result<usize, &'static str> {
    if key.bytes().all(|b| b.is_ascii_digit())
        && let Ok(n) = key.parse::<u64>()
    {
        return match usize::try_from(n) {
            Ok(n) if n <= names.len() => Ok(n),
            _ => Err("capture group index out of range"),
        };
    }
    names
        .iter()
        .position(|n| n.as_deref() == Some(key))
        .map(|p| p + 1)
        .ok_or("unknown capture group name")
}

fn build_pattern(find: &str, fixed: bool, f: Flags) -> String {
    let core = if fixed {
        escape(find)
    } else {
        find.to_string()
    };
    let wrapped = if f.whole_word {
        format!(r"\b(?:{core})\b")
    } else {
        core
    };
    if fixed {
        let prefix = if f.ignore_case { "(?i)" } else { "" };
        return format!("{prefix}{wrapped}");
    }
    let mut flags = String::new();
    for (on, c) in [
        (f.ignore_case, 'i'),
        (!f.single_line, 'm'),
        (f.dot_all, 's'),
    ] {
        if on {
            flags.push(c);
        }
    }
    match (&flags[..], wrapped.strip_prefix('^')) {
        ("", _) => wrapped,
        ("i", Some(rest)) if !f.whole_word => format!("^(?i){rest}"),
        _ => format!("(?{flags}){wrapped}"),
    }
}

pub enum Error {
    Regex(Refused),
    Template(Refused),
}

impl Replacer {
    pub fn new(find: &str, replace: &str, fixed: bool, flags: Flags) -> Result<Self, Error> {
        let decoded = if fixed { None } else { unescape(replace) };
        let replace = decoded.as_deref().unwrap_or(replace);
        // A template that only names the whole match cannot fail, whatever FIND is.
        let simple = if fixed {
            Some(vec![Part::Literal(replace.into())])
        } else {
            template(replace, &|k| if k == "0" { Ok(0) } else { Err("") }).ok()
        };
        let plain = fixed || !find.bytes().any(is_meta);
        if plain
            && !find.is_empty()
            && !flags.ignore_case
            && !flags.whole_word
            && let Some(t) = simple
        {
            return Ok(Self {
                matcher: Matcher::literal(find.as_bytes()),
                template: t,
                needs_groups: false,
                streaming: if find.contains('\n') {
                    Streaming::Whole
                } else {
                    Streaming::Lines
                },
                can_match_empty: false,
            });
        }
        let text = build_pattern(find, fixed, flags);
        let p = pattern::parse(&text).map_err(Error::Regex)?;
        let needs_groups = simple.is_none();
        let template = match simple {
            Some(t) => t,
            None => template(replace, &|k| group_index(k, &p.names)).map_err(Error::Template)?,
        };
        let matcher = Matcher::new(&p, needs_groups).map_err(|why| {
            Error::Regex(Refused {
                from: 0,
                to: text.len(),
                why,
            })
        })?;
        let can_match_empty = p.root.can_be_empty();
        let text_anchor = p.root.has_look(&|l| matches!(l, Look::Start | Look::End));
        let edges = p.has_multiline || can_match_empty;
        let whole = text_anchor || p.root.can_match('\n') || (edges && p.has_lookahead);
        Ok(Self {
            matcher,
            template,
            needs_groups,
            streaming: match (whole, edges) {
                (true, _) => Streaming::Whole,
                (_, true) => Streaming::LinesWithoutEnd,
                _ => Streaming::Lines,
            },
            can_match_empty,
        })
    }

    /// Calls `f` for up to `max` matches (0 for all) and returns how many there were.
    fn each(&mut self, hay: &[u8], max: u64, mut f: impl FnMut(Span, &Groups, &[Part])) -> u64 {
        let (mut at, mut count, mut last_end) = (0, 0, None);
        let mut groups = vec![];
        while at <= hay.len() && (max == 0 || count < max) {
            let found = if self.needs_groups {
                self.matcher.groups_at(hay, at, &mut groups)
            } else {
                self.matcher.find_at(hay, at)
            };
            let Some(sp) = found else { break };
            let empty = sp.lo == sp.hi;
            // An empty match right after another match is not a match of its own.
            if !(empty && last_end == Some(sp.hi)) {
                last_end = Some(sp.hi);
                count += 1;
                f(sp, &groups, &self.template);
            }
            at = if !empty {
                sp.hi
            } else if sp.lo < hay.len() {
                sp.lo + decode(hay, sp.lo).1
            } else {
                hay.len() + 1
            };
        }
        count
    }

    /// Appends the rewritten `hay` to `out`, or nothing at all when nothing matches.
    pub fn apply(&mut self, hay: &[u8], max: u64, out: &mut Vec<u8>) -> u64 {
        let mut done = 0;
        let n = self.each(hay, max, |sp, groups, template| {
            out.extend_from_slice(&hay[done..sp.lo]);
            expand(template, hay, sp, groups, out);
            done = sp.hi;
        });
        if n > 0 {
            out.extend_from_slice(&hay[done..]);
        }
        n
    }

    pub fn hits(&mut self, hay: &[u8], max: u64) -> Vec<Hit> {
        let mut v = vec![];
        self.each(hay, max, |span, groups, _| {
            let groups = groups.clone();
            v.push(Hit { span, groups });
        });
        v
    }

    pub fn expand(&self, hay: &[u8], hit: &Hit, out: &mut Vec<u8>) {
        expand(&self.template, hay, hit.span, &hit.groups, out);
    }
}

fn expand(template: &[Part], hay: &[u8], sp: Span, groups: &Groups, out: &mut Vec<u8>) {
    for p in template {
        match p {
            Part::Literal(l) => out.extend_from_slice(l),
            Part::Group(0) => out.extend_from_slice(&hay[sp.lo..sp.hi]),
            Part::Group(g) => {
                if let Some(s) = groups[*g] {
                    out.extend_from_slice(&hay[s.lo..s.hi]);
                }
            }
        }
    }
}
