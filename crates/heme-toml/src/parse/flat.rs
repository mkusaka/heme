//! Loops over runs of `key = value` lines in one table (`parse/core/flat.blood`).
//!
//! They keep the keys of the table on the stack, stay inside when the same `[[header]]` comes
//! again, and stop at anything unusual, which the document loop then handles.
use super::fast::{ends_statement, kept_scalar, plain_number, scan_array, scan_value};
use super::tree::{Doc, Field, Focus, Key, Origin, write_safe_key};
use super::value::value;
use super::{MAX_DEPTH, Mode, Source};
use crate::json;
use crate::lex::plain_basic_end;
use crate::out::{put, put_all};
use crate::text::{bare_end, is_bare, skip_ws, stop};

pub const MAX_KEYS: usize = 32;

/// The keys of the current table, all bare.
pub struct Keys {
    pub starts: [usize; MAX_KEYS],
    pub lens: [usize; MAX_KEYS],
    pub composite: [bool; MAX_KEYS],
}

impl Keys {
    pub fn new() -> Keys {
        Keys {
            starts: [0; MAX_KEYS],
            lens: [0; MAX_KEYS],
            composite: [false; MAX_KEYS],
        }
    }

    #[inline(always)]
    pub fn has(&self, s: &[u8], count: usize, from: usize, to: usize) -> bool {
        let key = &s[from..to];
        (0..count).any(|j| {
            self.lens[j] == key.len() && {
                let start = self.starts[j];
                let last = key.len() - 1;
                s[start + last] == key[last] && s[start..start + key.len()] == *key
            }
        })
    }

    #[inline(always)]
    pub fn set(&mut self, i: usize, from: usize, to: usize, composite: bool) {
        self.starts[i] = from;
        self.lens[i] = to - from;
        self.composite[i] = composite;
    }
}

/// The array of tables that the current table is an element of.
#[derive(Clone, Copy, Default)]
pub struct Repeat {
    /// The header's name in the source; empty when there is no array.
    pub from: usize,
    pub len: usize,
    pub array: usize,
    /// The number of elements so far.
    pub count: usize,
    /// The element that is wanted, before which the loop has to stop.
    pub stop: Option<usize>,
}

impl Repeat {
    /// The end of the header if it is at `at` once more.
    #[inline(always)]
    pub fn again(&self, s: &[u8], at: usize) -> Option<usize> {
        let to = at + 2 + self.len;
        let same = self.len > 0
            && s.get(at + 1) == Some(&b'[')
            && s.get(to..to + 2) == Some(b"]]")
            && s[at + 2..to] == s[self.from..self.from + self.len];
        same.then_some(to + 2)
    }
}

/// Why a loop stopped.
pub enum Pause {
    /// At something it does not handle.
    Other,
    /// At a key that the table already has.
    Duplicate,
    /// Behind a statement whose line does not simply end.
    LineEnd,
}

#[inline(always)]
pub fn skip_blank(s: &[u8], mut at: usize) -> usize {
    while matches!(s.get(at), Some(b' ' | b'\t' | b'\n')) {
        at += 1;
    }
    at
}

/// The start of the line after the comment at `at`; `None` if a character is not allowed.
#[inline(always)]
fn comment_end(s: &[u8], at: usize) -> Option<usize> {
    let mut i = at + 1;
    loop {
        i = stop(s, i, 0, 0);
        match s.get(i) {
            None => return Some(i),
            Some(b'\n') => return Some(i + 1),
            Some(b'\t') => i += 1,
            Some(_) => return None,
        }
    }
}

/// The start of the next line, if nothing but a comment follows.
#[inline(always)]
pub fn line_end(s: &[u8], at: usize) -> Option<usize> {
    let at = skip_ws(s, at);
    match s.get(at) {
        None => Some(at),
        Some(b'\n') => Some(at + 1),
        Some(b'#') => comment_end(s, at),
        Some(_) => None,
    }
}

/// The end of a bare key at `at` and the start of its value.
#[inline(always)]
pub fn bare_assignment(s: &[u8], at: usize) -> Option<(usize, usize)> {
    let end = bare_end(s, at);
    let equals = if s[end..].starts_with(b" =") {
        end + 1
    } else {
        skip_ws(s, end)
    };
    if s.get(equals) != Some(&b'=') {
        return None;
    }
    let from = skip_ws(s, equals + 1);
    (from < s.len()).then_some((end, from))
}

/// The end of an array of plain strings without comments, or zero.
#[inline(always)]
fn string_array_end(s: &[u8], at: usize) -> usize {
    let mut i = at + 1;
    loop {
        i = skip_blank(s, i);
        match s.get(i) {
            Some(b']') => return i + 1,
            Some(b'"') => i = plain_basic_end(s, i),
            _ => return 0,
        }
        if i == 0 {
            return 0;
        }
        i = skip_blank(s, i);
        match s.get(i) {
            Some(b',') => i += 1,
            Some(b']') => return i + 1,
            _ => return 0,
        }
    }
}

/// What the path wants from each element: the last value of this key.
pub struct Leaf<'k> {
    pub key: &'k [u8],
    /// The plain string found last, with its quotes.
    pub found: Option<(usize, usize)>,
    /// Whether an element came that makes the values before it obsolete.
    pub cleared: bool,
}

/// Checks statements without keeping them. With `leaf`, its value is noted.
#[inline(always)]
fn skip_or_seek(
    src: Source,
    at: &mut usize,
    depth: usize,
    (keys, count): (&mut Keys, &mut usize),
    repeat: &mut Repeat,
    mut leaf: Option<&mut Leaf>,
) -> Pause {
    let s = src.s;
    let mut unused = Vec::new();
    loop {
        *at = skip_blank(s, *at);
        let Some(&c) = s.get(*at) else {
            return Pause::Other;
        };
        if is_bare(c) && *count < MAX_KEYS {
            let from = *at;
            let Some((to, value_at)) = bare_assignment(s, from) else {
                return Pause::Other;
            };
            let mut i = value_at;
            let mut composite = false;
            let wanted = leaf.as_ref().is_some_and(|l| s[from..to] == *l.key);
            let first = s[i];
            let plain = if first == b'"' {
                plain_basic_end(s, i)
            } else {
                0
            };
            if plain > 0 {
                i = plain;
            } else if wanted {
                return Pause::Other;
            } else if first == b'[' && depth < MAX_DEPTH {
                composite = true;
                let end = string_array_end(s, i);
                if end > 0 {
                    i = end;
                } else if scan_array(src, &mut i, depth, Mode::Check, &mut unused).is_none() {
                    return Pause::Other;
                }
            } else if kept_scalar(s, &mut i, Key::safe(0, 0)).is_none() {
                match scan_value(src, &mut i, depth, Mode::Check, &mut unused) {
                    Some(c) => composite = c,
                    None => return Pause::Other,
                }
            }
            if keys.has(s, *count, from, to) {
                return Pause::Duplicate;
            }
            if wanted && let Some(l) = &mut leaf {
                l.found = Some((value_at, i));
            }
            keys.set(*count, from, to, composite);
            *count += 1;
            match line_end(s, i) {
                Some(next) => *at = next,
                None => {
                    *at = i;
                    return Pause::LineEnd;
                }
            }
            continue;
        }
        if c == b'['
            && (leaf.is_some() || repeat.stop != Some(repeat.count))
            && let Some(end) = repeat.again(s, *at)
        {
            *count = 0;
            repeat.count += 1;
            if let Some(l) = &mut leaf {
                l.found = None;
                l.cleared = true;
            }
            *at = end;
            if s.get(end) != Some(&b'\n') {
                return Pause::LineEnd;
            }
            continue;
        }
        match comment_end(s, *at).filter(|_| c == b'#') {
            Some(next) => *at = next,
            None => return Pause::Other,
        }
    }
}

pub fn run_skip(
    src: Source,
    at: &mut usize,
    depth: usize,
    keys: (&mut Keys, &mut usize),
    repeat: &mut Repeat,
) -> Pause {
    skip_or_seek(src, at, depth, keys, repeat, None)
}

pub fn run_seek(
    src: Source,
    at: &mut usize,
    depth: usize,
    keys: (&mut Keys, &mut usize),
    repeat: &mut Repeat,
    leaf: &mut Leaf,
) -> Pause {
    skip_or_seek(src, at, depth, keys, repeat, Some(leaf))
}

/// The end of a plain string array with up to 16 elements, whose places are noted.
#[inline(always)]
fn short_string_array(
    s: &[u8],
    at: usize,
    items: &mut [(usize, usize); 16],
) -> Option<(usize, usize)> {
    let mut i = skip_blank(s, at + 1);
    let mut n = 0;
    while s.get(i) != Some(&b']') {
        if n == items.len() || s.get(i) != Some(&b'"') {
            return None;
        }
        let end = plain_basic_end(s, i);
        if end == 0 {
            return None;
        }
        items[n] = (i, end);
        n += 1;
        i = skip_blank(s, end);
        match s.get(i) {
            Some(b',') => i = skip_blank(s, i + 1),
            Some(b']') => {}
            _ => return None,
        }
    }
    Some((i + 1, n))
}

/// Writes plain statements as the members of a JSON object.
pub fn run_json(
    src: Source,
    at: &mut usize,
    depth: usize,
    (keys, count): (&mut Keys, &mut usize),
    repeat: &mut Repeat,
    tagged: bool,
    out: &mut Vec<u8>,
) -> Pause {
    let s = src.s;
    loop {
        *at = skip_blank(s, *at);
        let Some(&c) = s.get(*at) else {
            return Pause::Other;
        };
        if is_bare(c) && *count < MAX_KEYS {
            let from = *at;
            let Some((to, i)) = bare_assignment(s, from) else {
                return Pause::Other;
            };
            let key = &s[from..to];
            let first = s[i];
            let end;
            if first == b'[' && depth < MAX_DEPTH {
                let mut items = [(0, 0); 16];
                let Some((e, n)) = short_string_array(s, i, &mut items) else {
                    return Pause::Other;
                };
                if keys.has(s, *count, from, to) {
                    return Pause::Duplicate;
                }
                write_safe_key(out, *count > 0, key);
                put(out, b"[");
                for (k, item) in items[..n].iter().enumerate() {
                    if k > 0 {
                        put(out, b",");
                    }
                    json::quoted(out, &s[item.0..item.1], tagged);
                }
                put(out, b"]");
                end = e;
            } else {
                // The value as written, and its tags.
                let (written, open, close): (_, &[u8], &[u8]) = match first {
                    b'"' => {
                        end = plain_basic_end(s, i);
                        if end == 0 {
                            return Pause::Other;
                        }
                        (&s[i..end], json::TAG_STRING, b"}")
                    }
                    b'0'..=b'9' | b'-' => match plain_number(s, i) {
                        Some(n) if ends_statement(s, n.end) => {
                            end = n.end;
                            let tag = if n.float {
                                json::TAG_FLOAT
                            } else {
                                json::TAG_INTEGER
                            };
                            (&s[i..n.written], tag, b"\"}")
                        }
                        _ => return Pause::Other,
                    },
                    b't' if s[i..].starts_with(b"true") && ends_statement(s, i + 4) => {
                        end = i + 4;
                        let text = if tagged { json::TAG_TRUE } else { b"true" };
                        (text, b"", b"")
                    }
                    b'f' if s[i..].starts_with(b"false") && ends_statement(s, i + 5) => {
                        end = i + 5;
                        let text = if tagged { json::TAG_FALSE } else { b"false" };
                        (text, b"", b"")
                    }
                    _ => return Pause::Other,
                };
                if keys.has(s, *count, from, to) {
                    return Pause::Duplicate;
                }
                write_safe_key(out, *count > 0, key);
                if tagged {
                    put_all(out, [open, written, close]);
                } else {
                    put(out, written);
                }
            }
            keys.set(*count, from, to, first == b'[');
            *count += 1;
            match line_end(s, end) {
                Some(next) => *at = next,
                None => {
                    *at = end;
                    return Pause::LineEnd;
                }
            }
            continue;
        }
        if c == b'['
            && let Some(end) = repeat.again(s, *at)
        {
            put(out, b"},{");
            *count = 0;
            repeat.count += 1;
            *at = end;
            if s.get(end) != Some(&b'\n') {
                return Pause::LineEnd;
            }
            continue;
        }
        match comment_end(s, *at).filter(|_| c == b'#') {
            Some(next) => *at = next,
            None => return Pause::Other,
        }
    }
}

/// Keeps the statements of a table that is still empty.
pub fn run_keep<'a>(
    src: Source<'a>,
    at: &mut usize,
    doc: &mut Doc<'a, '_>,
    repeat: &Repeat,
) -> Pause {
    let s = src.s;
    let mut keys = Keys::new();
    let mut fields: Vec<Field> = Vec::with_capacity(MAX_KEYS);
    let pause = loop {
        *at = skip_blank(s, *at);
        let Some(&c) = s.get(*at) else {
            break Pause::Other;
        };
        if is_bare(c) && fields.len() < MAX_KEYS - 1 {
            let from = *at;
            let Some((to, mut i)) = bare_assignment(s, from) else {
                break Pause::Other;
            };
            let key = Key::safe(from, to);
            let field = match kept_scalar(s, &mut i, key) {
                Some(f) => f,
                None => match value(src, &mut i, true, doc.header_depth) {
                    Ok(v) => doc.field_for(key, v),
                    Err(_) => break Pause::Other,
                },
            };
            if keys.has(s, fields.len(), from, to) {
                return Pause::Duplicate;
            }
            keys.set(fields.len(), from, to, false);
            fields.push(field);
            match line_end(s, i) {
                Some(next) => *at = next,
                None => {
                    *at = i;
                    break Pause::LineEnd;
                }
            }
            continue;
        }
        if c == b'['
            && let Some(end) = repeat.again(s, *at)
        {
            doc.add_kept(doc.section, &fields, true);
            fields.clear();
            let item = doc.new_table(Origin::Explicit, Focus::Keep);
            let array = &mut doc.arrays[repeat.array];
            array.items.push(item);
            array.count += 1;
            doc.section = item;
            match line_end(s, end) {
                Some(next) => *at = next,
                None => {
                    *at = end;
                    break Pause::LineEnd;
                }
            }
            continue;
        }
        match comment_end(s, *at).filter(|_| c == b'#') {
            Some(next) => *at = next,
            None => break Pause::Other,
        }
    };
    let closed = matches!(s.get(*at), None | Some(b'[')) && !matches!(pause, Pause::LineEnd);
    doc.add_kept(doc.section, &fields, closed);
    pause
}
