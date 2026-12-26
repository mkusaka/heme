//! The glob shared by `-g`, file types and ignore rules: `*` within one path segment, `**` across
//! segments, `?`, `[...]` with POSIX classes, `\` escapes and `{a,b}` alternatives.
//!
//! Matching works on raw bytes and only moves forward, so a star-heavy pattern stays cheap.
use crate::regex::sets;

const MAX_VARIANTS: usize = 256;
const MAX_BRACE_BYTES: usize = 65_536;
const MAX_PASSES: usize = 32;

#[derive(Clone, Debug)]
pub struct Variant {
    pub pattern: Vec<u8>,
    /// Matched against the whole relative path instead of the last segment.
    pub anchored: bool,
    pub dir_only: bool,
}

#[derive(Clone, Debug)]
pub struct Glob {
    pub variants: Vec<Variant>,
    pub negated: bool,
    pub fold: bool,
}

impl Glob {
    pub fn parse(text: &[u8], fold: bool) -> Glob {
        let (negated, body) = match text.strip_prefix(b"!") {
            Some(r) => (true, r),
            None => (false, text),
        };
        Glob {
            variants: variants(body),
            negated,
            fold,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.variants.is_empty()
    }

    /// Matches `path`, whose last segment starts at `leaf`.
    pub fn matches(&self, path: &[u8], leaf: usize, is_dir: bool) -> bool {
        self.variants.iter().any(|v| {
            (is_dir || !v.dir_only)
                && if v.anchored {
                    path_match(&v.pattern, path, self.fold)
                } else {
                    segment_match(&v.pattern, &path[leaf..], self.fold)
                }
        })
    }
}

/// Splits a rule body into brace-free patterns, each with its own anchoring.
pub fn variants(body: &[u8]) -> Vec<Variant> {
    let (outer_dir, body) = match body.strip_suffix(b"/") {
        Some(b) => (true, b),
        None => (false, body),
    };
    let mut out = vec![];
    for v in expand_braces(body) {
        let mut v = &v[..];
        let mut dir_only = outer_dir;
        if !outer_dir && let Some(r) = v.strip_suffix(b"/") {
            (dir_only, v) = (true, r);
        }
        let lead = v.first() == Some(&b'/');
        if lead {
            v = &v[1..];
        }
        if v.is_empty() || dangling_escape(v) {
            continue;
        }
        out.push(Variant {
            anchored: lead || v.contains(&b'/'),
            pattern: v.to_vec(),
            dir_only,
        });
    }
    out
}

pub fn dangling_escape(p: &[u8]) -> bool {
    p.iter().rev().take_while(|b| **b == b'\\').count() % 2 == 1
}

fn class_token(p: &[u8], from: usize) -> Option<(&[u8], usize)> {
    let mut j = from;
    while j + 1 < p.len() {
        if p[j] == b']' {
            return None;
        }
        if p[j] == b':' && p[j + 1] == b']' {
            return Some((&p[from..j], j + 2));
        }
        j += 1;
    }
    None
}

/// The offset after the `]` closing the class at `open`, or `open + 1` when it never closes.
fn skip_class(p: &[u8], open: usize) -> usize {
    let mut i = open + 1;
    if matches!(p.get(i), Some(b'!' | b'^')) {
        i += 1;
    }
    let mut first = true;
    while i < p.len() {
        if p[i..].starts_with(b"[:")
            && let Some((_, next)) = class_token(p, i + 2)
        {
            i = next;
            first = false;
            continue;
        }
        if !first && p[i] == b']' {
            return i + 1;
        }
        first = false;
        let step = |i: usize| {
            if p[i] == b'\\' && i + 1 < p.len() {
                i + 2
            } else {
                i + 1
            }
        };
        i = step(i);
        if i + 1 < p.len() && p[i] == b'-' && p[i + 1] != b']' {
            i = step(i + 1);
        }
    }
    open + 1
}

fn segment_end(p: &[u8], from: usize) -> usize {
    let mut i = from;
    while i < p.len() {
        match p[i] {
            b'/' => return i,
            b'[' => i = skip_class(p, i),
            b'\\' if p.get(i + 1).is_some_and(|b| *b != b'/') => i += 2,
            _ => i += 1,
        }
    }
    p.len()
}

fn same(a: u8, b: u8, fold: bool) -> bool {
    a == b || (fold && a.eq_ignore_ascii_case(&b))
}

enum Class {
    /// The `[` never closes and is an ordinary byte.
    Literal,
    Hit(usize),
    Miss,
}

fn match_class(p: &[u8], open: usize, t: u8, fold: bool) -> Class {
    let mut i = open + 1;
    let negate = matches!(p.get(i), Some(b'!' | b'^'));
    if negate {
        i += 1;
    }
    let (mut first, mut found, mut bad) = (true, false, false);
    while i < p.len() {
        if !first && p[i] == b']' {
            return if !bad && t != b'/' && found != negate {
                Class::Hit(i + 1)
            } else {
                Class::Miss
            };
        }
        first = false;
        if p[i..].starts_with(b"[:")
            && let Some((name, next)) = class_token(p, i + 2)
        {
            let has =
                |n: &[u8]| t < 128 && sets::posix(n).is_some_and(|s| s.contains(u32::from(t)));
            found |= if fold && matches!(name, b"lower" | b"upper") {
                has(b"alpha")
            } else {
                has(name)
            };
            i = next;
            continue;
        }
        let mut take = || {
            if p[i] == b'\\' && i + 1 < p.len() {
                i += 1;
            }
            i += 1;
            p[i - 1]
        };
        let lo = take();
        if i + 1 < p.len() && p[i] == b'-' && p[i + 1] != b']' {
            i += 1;
            let mut take = || {
                if p[i] == b'\\' && i + 1 < p.len() {
                    i += 1;
                }
                i += 1;
                p[i - 1]
            };
            let hi = take();
            bad |= lo > hi;
            let within = |t: u8| (lo..=hi).contains(&t);
            found |= within(t) || (fold && t.is_ascii_alphabetic() && within(t ^ 32));
        } else {
            found |= same(t, lo, fold);
        }
    }
    Class::Literal
}

/// Matches one path segment against one pattern segment.
pub fn segment_match(p: &[u8], text: &[u8], fold: bool) -> bool {
    if !fold {
        // Most patterns end in literal bytes, so the end decides quickly.
        let plain = |b: &u8| !matches!(b, b'*' | b'?' | b'[' | b']' | b'\\');
        let tail = p.iter().rev().take_while(|b| plain(b)).count();
        if tail == p.len() {
            return p == text;
        }
        let end = &p[p.len() - tail..];
        let escaped = p[p.len() - tail - 1] == b'\\';
        if !escaped {
            if !text.ends_with(end) {
                return false;
            }
            if tail + 1 == p.len() && p[0] == b'*' {
                return true;
            }
        }
    }
    let (mut i, mut t) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    loop {
        if p.get(i) == Some(&b'*') {
            while p.get(i) == Some(&b'*') {
                i += 1;
            }
            if i == p.len() {
                return true;
            }
            star = Some((i, t));
            continue;
        }
        if i < p.len() && t < text.len() {
            let next = match p[i] {
                b'?' => Some(i + 1),
                b'\\' => match p.get(i + 1) {
                    None => return false,
                    Some(b) => same(text[t], *b, fold).then_some(i + 2),
                },
                b'[' => match match_class(p, i, text[t], fold) {
                    Class::Hit(n) => Some(n),
                    Class::Literal => (text[t] == b'[').then_some(i + 1),
                    Class::Miss => None,
                },
                b => same(text[t], b, fold).then_some(i + 1),
            };
            if let Some(n) = next {
                i = n;
                t += 1;
                continue;
            }
        } else if i >= p.len() && t >= text.len() {
            return true;
        }
        match star {
            Some((after, at)) if at < text.len() => {
                star = Some((after, at + 1));
                (i, t) = (after, at + 1);
            }
            _ => return false,
        }
    }
}

/// Matches a whole path segment by segment; a `**` segment absorbs any number of them.
pub fn path_match(p: &[u8], text: &[u8], fold: bool) -> bool {
    let seg = |t: usize| memchr::memchr(b'/', &text[t..]).map_or(text.len(), |k| t + k);
    let (mut i, mut t) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    loop {
        let (pe, te) = (segment_end(p, i), seg(t));
        let mut body = &p[i.min(p.len())..pe];
        if i < p.len() && body == b"**" {
            if pe >= p.len() {
                return true;
            }
            star = Some((pe + 1, t));
            i = pe + 1;
            continue;
        }
        if pe < p.len() && dangling_escape(body) {
            body = &body[..body.len() - 1];
        }
        if i >= p.len() {
            if t >= text.len() {
                return true;
            }
        } else if (pe >= p.len()) == (te >= text.len()) && segment_match(body, &text[t..te], fold) {
            if pe >= p.len() {
                return true;
            }
            (i, t) = (pe + 1, te + 1);
            continue;
        }
        let Some((after, at)) = star else {
            return false;
        };
        let e = seg(at);
        if e >= text.len() {
            return false;
        }
        star = Some((after, e + 1));
        (i, t) = (after, e + 1);
    }
}

/// The first balanced `{...}` with at least one non-empty alternative, and those alternatives.
fn find_brace(s: &[u8]) -> Option<(usize, usize, Vec<&[u8]>)> {
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            b'\\' => i += 2,
            b'[' => i = skip_class(s, i),
            b'{' => {
                let (mut depth, mut j, mut from) = (1, i + 1, i + 1);
                let mut alts = vec![];
                while j < s.len() {
                    match s[j] {
                        b'\\' => {
                            j += 2;
                            continue;
                        }
                        b'[' => {
                            j = skip_class(s, j);
                            continue;
                        }
                        b'{' => depth += 1,
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                alts.push(&s[from..j]);
                                break;
                            }
                        }
                        b',' if depth == 1 => {
                            alts.push(&s[from..j]);
                            from = j + 1;
                        }
                        _ => {}
                    }
                    j += 1;
                }
                alts.retain(|a| !a.is_empty());
                if depth == 0 && !alts.is_empty() {
                    return Some((i, j, alts));
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

/// Expands braces, leaving a group literal when it would exceed the size limits.
fn expand_braces(pat: &[u8]) -> Vec<Vec<u8>> {
    let mut cur = vec![pat.to_vec()];
    if !pat.contains(&b'{') {
        return cur;
    }
    for _ in 0..MAX_PASSES {
        let total: usize = cur.iter().map(Vec::len).sum();
        let (mut next, mut bytes, mut left) = (vec![], 0, total);
        let (mut expanded, mut capped) = (false, false);
        let n = cur.len();
        for (idx, item) in cur.iter().enumerate() {
            left -= item.len();
            if let Some((open, close, alts)) = (!capped).then(|| find_brace(item)).flatten() {
                let frame = open + item.len() - close - 1;
                let grow: usize = alts.iter().map(|a| a.len() + frame).sum();
                if next.len() + alts.len() + n - idx - 1 <= MAX_VARIANTS
                    && bytes + grow + left <= MAX_BRACE_BYTES
                {
                    bytes += grow;
                    for a in alts {
                        next.push([&item[..open], a, &item[close + 1..]].concat());
                    }
                    expanded = true;
                    continue;
                }
                capped = true;
            }
            bytes += item.len();
            next.push(item.clone());
        }
        cur = next;
        if !expanded || capped {
            break;
        }
    }
    cur
}

/// Rejects the glob syntax errors ripgrep reports, returning the reason.
pub fn validate(raw: &str) -> Result<(), &'static str> {
    let b = raw.as_bytes();
    let char_at = |i: usize| raw[i..].chars().next().unwrap_or('\0');
    let mut i = usize::from(b.first() == Some(&b'!'));
    let mut depth = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => {
                if i + 1 >= b.len() {
                    return Err("dangling '\\'");
                }
                i += 1 + char_at(i + 1).len_utf8();
                continue;
            }
            b'[' => {
                i += 1;
                if matches!(b.get(i), Some(b'!' | b'^')) {
                    i += 1;
                }
                let start = i;
                let mut prev: Option<char> = None;
                loop {
                    let Some(&c) = b.get(i) else {
                        return Err("unclosed character class");
                    };
                    if c == b'['
                        && let Some(k @ (b':' | b'.' | b'=')) = b.get(i + 1)
                        && let Some(e) = raw[i + 2..].find(&format!("{}]", *k as char))
                    {
                        i += e + 4;
                        prev = None;
                        continue;
                    }
                    if c == b']' && i > start {
                        i += 1;
                        break;
                    }
                    let item = |mut at: usize| {
                        if b[at] == b'\\' {
                            at += 1;
                            if at >= b.len() {
                                return None;
                            }
                        }
                        let ch = char_at(at);
                        Some((ch, at + ch.len_utf8()))
                    };
                    let range = c == b'-' && b.get(i + 1).is_some_and(|n| *n != b']');
                    if let (true, Some(lo)) = (range, prev) {
                        let Some((hi, next)) = item(i + 1) else {
                            return Err("unclosed character class");
                        };
                        if lo > hi {
                            return Err("invalid character range");
                        }
                        prev = None;
                        i = next;
                        continue;
                    }
                    let Some((ch, next)) = item(i) else {
                        return Err("unclosed character class");
                    };
                    prev = Some(ch);
                    i = next;
                }
                continue;
            }
            b'{' => depth += 1,
            b'}' => {
                if depth == 0 {
                    return Err("unopened alternate group");
                }
                depth -= 1;
            }
            _ => {}
        }
        i += 1;
    }
    if depth > 0 {
        return Err("unclosed alternate group");
    }
    Ok(())
}
