//! The formatter for documents that need no tree (`sp_fmt_stream` in `fmt.blood`): one pass over
//! the text that writes each statement as it is read. `None` means that something is unusual and
//! the tree has to be used.
use crate::cst::{bare_scalar_end, quoted_end};
use crate::lex::{plain_basic_end, plain_literal_end};
use crate::out::{put, put_all};
use crate::text::{bare_end, is_bare, skip_ws};
use std::ops::Range;

/// The text of a comment without trailing spaces.
fn trimmed(s: &[u8], mut span: Range<usize>) -> &[u8] {
    while span.end > span.start && matches!(s[span.end - 1], b' ' | b'\t') {
        span.end -= 1;
    }
    &s[span]
}

/// The end of any valid string that starts at `at`.
#[inline(always)]
fn string_end(s: &[u8], at: usize) -> usize {
    let plain = if s[at] == b'"' {
        plain_basic_end(s, at)
    } else {
        plain_literal_end(s, at)
    };
    if plain > 0 { plain } else { quoted_end(s, at) }
}

/// The end of a string without escapes or of a bare scalar.
#[inline(always)]
fn simple_scalar_end(s: &[u8], at: usize) -> Option<usize> {
    let end = match s.get(at)? {
        b'"' => plain_basic_end(s, at),
        b'\'' => plain_literal_end(s, at),
        _ => bare_scalar_end(s, at),
    };
    (end > 0).then_some(end)
}

/// The end of a key segment without spaces around it.
#[inline(always)]
fn segment_end(s: &[u8], at: usize) -> Option<usize> {
    match s.get(at)? {
        b'"' | b'\'' => Some(string_end(s, at)),
        c if is_bare(*c) => Some(bare_end(s, at)),
        _ => None,
    }
}

/// The end of a bare, possibly dotted key without spaces.
#[inline(always)]
fn dotted_end(s: &[u8], at: usize) -> Option<usize> {
    if !is_bare(*s.get(at)?) {
        return None;
    }
    let mut i = bare_end(s, at);
    while s.get(i) == Some(&b'.') && s.get(i + 1).is_some_and(|b| is_bare(*b)) {
        i = bare_end(s, i + 1);
    }
    Some(i)
}

/// The value behind the `=` after a key that ends at `at`.
#[inline(always)]
fn value_at(s: &[u8], at: usize) -> Option<usize> {
    let equals = skip_ws(s, at);
    if s.get(equals) != Some(&b'=') {
        return None;
    }
    let value = skip_ws(s, equals + 1);
    (value < s.len()).then_some(value)
}

/// A bare header: whether it is of an array, its key, and its end.
#[inline(always)]
pub fn bare_header(s: &[u8], at: usize) -> Option<(bool, Range<usize>, usize)> {
    let array = s.get(at + 1) == Some(&b'[');
    let from = skip_ws(s, at + 1 + usize::from(array));
    let to = dotted_end(s, from)?;
    let close = skip_ws(s, to);
    let brackets: &[u8] = if array { b"]]" } else { b"]" };
    s[close..]
        .starts_with(brackets)
        .then(|| (array, from..to, close + brackets.len()))
}

/// The elements of an array of simple scalars without comments and without blank lines between
/// them. Returns the end, and whether the array takes several lines.
fn simple_array(s: &[u8], at: usize, items: &mut Vec<Range<usize>>) -> Option<(usize, bool)> {
    let mut tall = false;
    let mut i = at + 1;
    items.clear();
    loop {
        let mut lines = 0;
        loop {
            match s.get(i)? {
                b'\n' => lines += 1,
                b' ' | b'\t' => {}
                _ => break,
            }
            i += 1;
        }
        tall |= lines > 0;
        match s[i] {
            b']' => return Some((i + 1, tall)),
            b'#' | b'[' | b'{' => return None,
            _ if !items.is_empty() && lines >= 2 => return None,
            _ => {}
        }
        let end = simple_scalar_end(s, i)?;
        items.push(i..end);
        i = skip_ws(s, end);
        match s.get(i)? {
            b',' => i += 1,
            b']' => return Some((i + 1, tall)),
            _ => return None,
        }
    }
}

fn write_items(out: &mut Vec<u8>, s: &[u8], items: &[Range<usize>]) {
    out.push(b'[');
    for (i, item) in items.iter().enumerate() {
        put_all(out, [if i > 0 { b", " } else { b"" }, &s[item.clone()]]);
    }
    out.push(b']');
}

/// Writes an inline table on one line without comments and nested tables. Returns its end.
fn simple_inline(
    out: &mut Vec<u8>,
    s: &[u8],
    at: usize,
    items: &mut Vec<Range<usize>>,
) -> Option<usize> {
    let mut i = skip_ws(s, at + 1);
    if s.get(i)? == &b'}' {
        put(out, b"{}");
        return Some(i + 1);
    }
    put(out, b"{ ");
    loop {
        let end = dotted_end(s, i)?;
        let value = value_at(s, end)?;
        put_all(out, [&s[i..end], b" = "]);
        i = match s[value] {
            b'{' | b'\n' | b'#' => return None,
            b'[' => {
                let (end, tall) = simple_array(s, value, items)?;
                if tall {
                    return None;
                }
                write_items(out, s, items);
                end
            }
            _ => {
                let end = simple_scalar_end(s, value)?;
                put(out, &s[value..end]);
                end
            }
        };
        i = skip_ws(s, i);
        match s.get(i)? {
            b'}' => {
                put(out, b" }");
                return Some(i + 1);
            }
            b',' => {
                put(out, b", ");
                i = skip_ws(s, i + 1);
            }
            _ => return None,
        }
    }
}

/// Ends the line whose content ends at `at` in the source, with its comment. Returns the start of
/// the next one.
#[inline(always)]
fn end_line(out: &mut Vec<u8>, s: &[u8], at: usize) -> Option<usize> {
    let mut i = skip_ws(s, at);
    if s.get(i) == Some(&b'#') {
        let end = memchr::memchr(b'\n', &s[i..]).map_or(s.len(), |n| i + n);
        put_all(out, [b" ", trimmed(s, i..end)]);
        i = end;
    }
    out.push(b'\n');
    match s.get(i) {
        None => Some(i),
        Some(b'\n') => Some(i + 1),
        Some(_) => None,
    }
}

/// Comments that wait for what comes after them, and where blank lines were.
struct Pending {
    comments: Vec<Range<usize>>,
    /// Whether there is a blank line before and after them.
    before: bool,
    after: bool,
    /// Whether the section has a line already.
    body: bool,
}

impl Pending {
    fn write(&mut self, out: &mut Vec<u8>, s: &[u8], blank: bool) {
        if blank {
            out.push(b'\n');
        }
        for c in self.comments.drain(..) {
            put_all(out, [trimmed(s, c), b"\n"]);
        }
    }
}

/// Formats a valid document whose line endings are LF, keeping the order of keys.
pub fn format(s: &[u8], indent: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 2 + 256);
    let mut p = Pending {
        comments: Vec::new(),
        before: false,
        after: false,
        body: false,
    };
    let mut items = Vec::new();
    // Whether anything was written.
    let mut started = false;
    let mut at = 0;
    loop {
        at = skip_ws(s, at);
        let Some(&c) = s.get(at) else { break };
        if c == b'\n' {
            if !p.comments.is_empty() {
                p.after = true;
            } else if p.body {
                p.before = true;
            }
            at += 1;
            continue;
        }
        if c == b'#' {
            if p.after && !p.comments.is_empty() {
                let blank = p.before && p.body;
                p.write(&mut out, s, blank);
                started = true;
                p.body = true;
                p.before = true;
                p.after = false;
            }
            let end = memchr::memchr(b'\n', &s[at..]).map_or(s.len(), |n| at + n);
            p.comments.push(at..end);
            at = (end + 1).min(s.len());
            continue;
        }
        if c == b'[' {
            let (array, key, end) = bare_header(s, at)?;
            if p.after && !p.comments.is_empty() {
                // Comments with a blank line below them belong to the section before.
                let blank = p.before && p.body;
                p.write(&mut out, s, blank);
                started = true;
            }
            p.write(&mut out, s, started);
            let (open, close): (&[u8], &[u8]) = if array { (b"[[", b"]]") } else { (b"[", b"]") };
            put_all(&mut out, [open, &s[key], close]);
            at = end_line(&mut out, s, end)?;
            started = true;
            p.body = false;
            p.before = false;
            p.after = false;
            continue;
        }
        let from = at;
        let mut to = segment_end(s, from)?;
        while s.get(to) == Some(&b'.') {
            to = segment_end(s, to + 1)?;
        }
        let value = value_at(s, to)?;
        // Arrays are looked at first, as their form decides about the tree.
        let array = if s[value] == b'[' {
            Some(simple_array(s, value, &mut items)?)
        } else {
            None
        };
        started = true;
        if !p.comments.is_empty() {
            let blank = p.before && p.body;
            p.write(&mut out, s, blank);
            p.body = true;
            p.before = p.after;
            p.after = false;
        }
        if p.before && p.body {
            out.push(b'\n');
        }
        p.before = false;
        p.body = true;
        put_all(&mut out, [&s[from..to], b" = "]);
        let end = match (s[value], array) {
            (_, Some((end, tall))) => {
                if items.is_empty() {
                    put(&mut out, b"[]");
                } else if !tall {
                    write_items(&mut out, s, &items);
                } else {
                    put(&mut out, b"[\n");
                    for item in &items {
                        out.resize(out.len() + indent, b' ');
                        put_all(&mut out, [&s[item.clone()], b",\n"]);
                    }
                    out.push(b']');
                }
                end
            }
            (b'{', _) => simple_inline(&mut out, s, value, &mut items)?,
            (c, _) => {
                let end = if matches!(c, b'"' | b'\'') {
                    string_end(s, value)
                } else {
                    bare_scalar_end(s, value)
                };
                put(&mut out, &s[value..end]);
                end
            }
        };
        at = end_line(&mut out, s, end)?;
    }
    if !p.comments.is_empty() {
        let blank = p.before && p.body;
        p.write(&mut out, s, blank);
    }
    Some(out)
}
