//! Glob patterns of ignore files and `--exclude`: `*` and `?` stay inside one path segment, `**`
//! spans whole segments, and `[...]`, `\` and `{a,b}` work as in gitignore and ripgrep.

const MAX_VARIANTS: usize = 256;
const MAX_VARIANT_BYTES: usize = 64 * 1024;

/// The end of `[:name:]` when `from` is just after `[:`: the name and the position after `:]`.
fn posix_class(p: &[u8], from: usize) -> Option<(&[u8], usize)> {
    for j in from..p.len().saturating_sub(1) {
        match (p[j], p[j + 1]) {
            (b':', b']') => return Some((&p[from..j], j + 2)),
            (b']', _) => return None,
            _ => {}
        }
    }
    None
}

fn posix_contains(name: &[u8], b: u8) -> bool {
    match name {
        b"alnum" => b.is_ascii_alphanumeric(),
        b"alpha" => b.is_ascii_alphabetic(),
        b"ascii" => b.is_ascii(),
        b"blank" => matches!(b, b' ' | b'\t'),
        b"cntrl" => b.is_ascii_control(),
        b"digit" => b.is_ascii_digit(),
        b"graph" => b.is_ascii_graphic(),
        b"lower" => b.is_ascii_lowercase(),
        b"print" => b.is_ascii_graphic() || b == b' ',
        b"punct" => b.is_ascii_punctuation(),
        b"space" => matches!(b, b' ' | 9..=13),
        b"upper" => b.is_ascii_uppercase(),
        b"word" => b.is_ascii_alphanumeric() || b == b'_',
        b"xdigit" => b.is_ascii_hexdigit(),
        _ => false,
    }
}

/// One member of a class, with its escape removed, and the position after it.
fn class_byte(p: &[u8], i: usize) -> (u8, usize) {
    if p[i] == b'\\' && i + 1 < p.len() {
        (p[i + 1], i + 2)
    } else {
        (p[i], i + 1)
    }
}

/// Reads the class at the start of `p` (`p[0] == b'['`) and tests `b` against it. Returns the
/// length of the class, or `None` when it is never closed and the bracket is a literal.
fn class(p: &[u8], b: u8) -> Option<(usize, bool)> {
    let negated = matches!(p.get(1), Some(b'!' | b'^'));
    let mut i = if negated { 2 } else { 1 };
    let (mut first, mut found, mut inverted) = (true, false, false);
    while i < p.len() {
        if !first && p[i] == b']' {
            let hit = !inverted && b != b'/' && found != negated;
            return Some((i + 1, hit));
        }
        first = false;
        if p[i] == b'['
            && p.get(i + 1) == Some(&b':')
            && let Some((name, next)) = posix_class(p, i + 2)
        {
            found |= posix_contains(name, b);
            i = next;
            continue;
        }
        let (lo, next) = class_byte(p, i);
        i = next;
        if p.get(i) == Some(&b'-') && p.get(i + 1).is_some_and(|c| *c != b']') {
            let (hi, next) = class_byte(p, i + 1);
            i = next;
            inverted |= lo > hi;
            found |= (lo..=hi).contains(&b);
        } else {
            found |= lo == b;
        }
    }
    None
}

/// The position after the class that starts at `open`, or after a literal bracket.
fn skip_class(p: &[u8], open: usize) -> usize {
    open + class(&p[open..], 0).map_or(1, |c| c.0)
}

fn odd_backslashes(p: &[u8]) -> bool {
    p.iter().rev().take_while(|b| **b == b'\\').count() % 2 == 1
}

/// Matches one path segment.
pub fn segment(p: &[u8], text: &[u8]) -> bool {
    let (mut i, mut t) = (0, 0);
    // Where to resume after the last star, and the text position it gave up on.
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
        if i == p.len() && t == text.len() {
            return true;
        }
        if i < p.len() && t < text.len() {
            let step = match p[i] {
                b'?' => Some(1),
                b'\\' => match p.get(i + 1) {
                    None => return false,
                    Some(c) => (*c == text[t]).then_some(2),
                },
                b'[' => match class(&p[i..], text[t]) {
                    Some((len, hit)) => hit.then_some(len),
                    None => (text[t] == b'[').then_some(1),
                },
                c => (c == text[t]).then_some(1),
            };
            if let Some(n) = step {
                i += n;
                t += 1;
                continue;
            }
        }
        match star {
            Some((after, at)) if at < text.len() => {
                star = Some((after, at + 1));
                i = after;
                t = at + 1;
            }
            _ => return false,
        }
    }
}

/// The end of the pattern segment at `from`: a slash outside a class.
fn segment_end(p: &[u8], from: usize) -> usize {
    let mut i = from;
    while i < p.len() {
        i = match p[i] {
            b'/' => return i,
            b'[' => skip_class(p, i),
            b'\\' if p.get(i + 1).is_some_and(|b| *b != b'/') => i + 2,
            _ => i + 1,
        };
    }
    p.len()
}

/// Matches a whole path. The last `**` seen is retried one segment later on a mismatch.
pub fn path(p: &[u8], text: &[u8]) -> bool {
    let end = |from: usize| {
        let rest = &text[from..];
        memchr::memchr(b'/', rest).map_or(text.len(), |n| from + n)
    };
    let (mut ps, mut ts) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    loop {
        if ps >= p.len() {
            if ts >= text.len() {
                return true;
            }
        } else {
            let (pe, te) = (segment_end(p, ps), end(ts.min(text.len())));
            let seg = &p[ps..pe];
            if seg == b"**" {
                if pe == p.len() {
                    return true;
                }
                ps = pe + 1;
                star = Some((ps, ts));
                continue;
            }
            let last = pe == p.len();
            // An escaped slash is just a slash.
            let seg = if !last && odd_backslashes(seg) {
                &seg[..seg.len() - 1]
            } else {
                seg
            };
            if last == (te == text.len()) && segment(seg, &text[ts.min(te)..te]) {
                if last {
                    return true;
                }
                ps = pe + 1;
                ts = te + 1;
                continue;
            }
        }
        let Some((after, at)) = star else {
            return false;
        };
        let te = end(at);
        if te == text.len() {
            return false;
        }
        star = Some((after, te + 1));
        ps = after;
        ts = te + 1;
    }
}

/// The first `{...}` with a non-empty alternative.
fn brace_group(p: &[u8]) -> Option<(usize, usize)> {
    let mut i = 0;
    while i < p.len() {
        match p[i] {
            b'\\' => i += 2,
            b'[' => i = skip_class(p, i),
            b'{' => {
                let (mut depth, mut j, mut from, mut full) = (1, i + 1, i + 1, false);
                while j < p.len() {
                    match p[j] {
                        b'\\' => {
                            j += 2;
                            continue;
                        }
                        b'[' => {
                            j = skip_class(p, j);
                            continue;
                        }
                        b'{' => depth += 1,
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                if full || j > from {
                                    return Some((i, j));
                                }
                                break;
                            }
                        }
                        b',' if depth == 1 => {
                            full |= j > from;
                            from = j + 1;
                        }
                        _ => {}
                    }
                    j += 1;
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

/// The non-empty alternatives between the braces.
fn alternatives(p: &[u8]) -> Vec<&[u8]> {
    let (mut out, mut depth, mut from, mut i) = (Vec::new(), 0, 0, 0);
    while i < p.len() {
        match p[i] {
            b'\\' => {
                i += 2;
                continue;
            }
            b'[' => {
                i = skip_class(p, i);
                continue;
            }
            b'{' => depth += 1,
            b'}' if depth > 0 => depth -= 1,
            b',' if depth == 0 => {
                out.push(&p[from..i]);
                from = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(&p[from..]);
    out.retain(|a| !a.is_empty());
    out
}

/// Every pattern `{a,b}` stands for. A group that would exceed the limits stays literal.
pub fn expand(p: &[u8]) -> Vec<Vec<u8>> {
    let mut cur = vec![p.to_vec()];
    for _ in 0..32 {
        let mut next: Vec<Vec<u8>> = Vec::new();
        let mut left: usize = cur.iter().map(Vec::len).sum();
        let (mut bytes, mut expanded, mut capped) = (0, false, false);
        let count = cur.len();
        for (n, item) in cur.into_iter().enumerate() {
            left -= item.len();
            if !capped && let Some((open, close)) = brace_group(&item) {
                let alts = alternatives(&item[open + 1..close]);
                let frame = item.len() - (close + 1 - open);
                let grow: usize = alts.iter().map(|a| frame + a.len()).sum();
                let fits = next.len() + alts.len() + (count - n - 1) <= MAX_VARIANTS
                    && bytes + grow + left <= MAX_VARIANT_BYTES;
                if fits && !alts.is_empty() {
                    let built = |a: &&[u8]| [&item[..open], a, &item[close + 1..]].concat();
                    next.extend(alts.iter().map(built));
                    bytes += grow;
                    expanded = true;
                    continue;
                }
                capped |= !alts.is_empty();
            }
            bytes += item.len();
            next.push(item);
        }
        cur = next;
        if !expanded || capped {
            break;
        }
    }
    cur
}

/// One pattern with the slashes that anchor it or limit it to directories taken off.
#[derive(Debug)]
pub struct Pattern {
    text: Vec<u8>,
    pub anchored: bool,
    pub dir_only: bool,
    /// The text has no special byte.
    literal: bool,
}

impl Pattern {
    /// `None` for a pattern that can match nothing.
    fn new(text: &[u8], mut anchored: bool, mut dir_only: bool) -> Option<Pattern> {
        let mut t = text;
        if !dir_only && let Some(rest) = t.strip_suffix(b"/") {
            dir_only = true;
            t = rest;
        }
        if !anchored && let Some(rest) = t.strip_prefix(b"/") {
            anchored = true;
            t = rest;
        }
        if t.is_empty() || odd_backslashes(t) {
            return None;
        }
        Some(Pattern {
            text: t.to_vec(),
            anchored: anchored || t.contains(&b'/'),
            dir_only,
            literal: !t.iter().any(|b| b"*?[\\".contains(b)),
        })
    }

    pub fn matches_name(&self, name: &[u8]) -> bool {
        if self.literal {
            self.text == name
        } else {
            segment(&self.text, name)
        }
    }

    pub fn matches_path(&self, rel: &[u8]) -> bool {
        if self.literal {
            self.text == rel
        } else {
            path(&self.text, rel)
        }
    }
}

/// A line of an ignore file or an `--exclude` value.
#[derive(Debug)]
pub struct Rule {
    pub negated: bool,
    pub patterns: Vec<Pattern>,
}

/// Parses a pattern whose line ending and comments are already gone.
pub fn parse(line: &[u8]) -> Option<Rule> {
    let (negated, mut t) = match line.strip_prefix(b"!") {
        Some(rest) => (true, rest),
        None => (false, line),
    };
    let dir_only = t.ends_with(b"/");
    if dir_only {
        t = &t[..t.len() - 1];
    }
    let anchored = t.starts_with(b"/");
    if anchored {
        t = &t[1..];
    }
    if t.is_empty() || odd_backslashes(t) {
        return None;
    }
    // Lines that are not UTF-8 keep their braces as text.
    let variants = if t.contains(&b'{') && std::str::from_utf8(t).is_ok() {
        expand(t)
    } else {
        vec![t.to_vec()]
    };
    let patterns = variants
        .iter()
        .filter_map(|v| Pattern::new(v, anchored, dir_only))
        .collect();
    Some(Rule { negated, patterns })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments() {
        for (p, t) in [
            ("*.rs", "a.rs"),
            ("a*b*c", "axbxbc"),
            ("?", "x"),
            ("[a-c]x", "bx"),
            ("[!a]x", "bx"),
            ("[]]", "]"),
            ("[[:digit:]]", "7"),
            (r"\*", "*"),
            ("[a", "[a"),
            ("**", "x"),
            ("*a*a*b", "aaab"),
        ] {
            assert!(segment(p.as_bytes(), t.as_bytes()), "{p} {t}");
        }
        for (p, t) in [
            ("*.rs", "a.rsx"),
            ("?", ""),
            ("[z-a]", "z"),
            ("[!a]x", "ax"),
            (r"a\", "a"),
        ] {
            assert!(!segment(p.as_bytes(), t.as_bytes()), "{p} {t}");
        }
    }

    #[test]
    fn paths() {
        for (p, t) in [
            ("**/x", "x"),
            ("**/x", "a/b/x"),
            ("a/**/b", "a/b"),
            ("a/**/b", "a/c/d/b"),
            ("a/**", "a/b"),
            ("a/*", "a/b"),
            ("**/a/**", "x/a/y"),
            (r"a\/b", "a/b"),
        ] {
            assert!(path(p.as_bytes(), t.as_bytes()), "{p} {t}");
        }
        for (p, t) in [
            ("a/*", "a/b/c"),
            ("a/**", "a"),
            ("*", "a/b"),
            ("a/**/b", "ab"),
        ] {
            assert!(!path(p.as_bytes(), t.as_bytes()), "{p} {t}");
        }
    }

    #[test]
    fn braces() {
        let e = |p: &str| -> Vec<String> {
            let v = expand(p.as_bytes());
            v.into_iter()
                .map(|b| String::from_utf8(b).unwrap())
                .collect()
        };
        assert_eq!(e("*.{c,h}"), ["*.c", "*.h"]);
        assert_eq!(e("{a,{b,c}}{x,}"), ["ax", "bx", "cx"]);
        assert_eq!(e("{}{a"), ["{}{a"]);
        assert_eq!(e(r"\{a,b}"), [r"\{a,b}"]);
        assert_eq!(e(&"{a,b}".repeat(9)).len(), 256);
    }
}
