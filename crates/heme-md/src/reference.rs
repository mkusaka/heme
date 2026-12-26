//! Link reference definitions and the link target grammar shared with inline links.
use crate::bytes::*;
use crate::entity;
use crate::inline::is_punct;
use crate::raw::skip_ws;
use crate::simd::{V16, find_first};
use crate::unicode::{push_fold, scalar};
use crate::url::{find_unsafe, is_safe};
use std::collections::HashMap;
use std::ops::Range;

/// Destination nesting is capped so that failed scans such as `[a]([a](` stay linear.
const DEST_PARENS: usize = 32;

/// Largest map that a reset keeps.
pub const KEEP_CAPACITY: usize = 256;

/// Where the bytes of a target live.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    Source,
    /// Decoded into the paragraph's pool.
    Paragraph,
    /// Decoded into the document's reference book.
    Document,
}

#[derive(Clone, Debug)]
pub struct Target {
    pub origin: Origin,
    pub dest: Range<usize>,
    pub title: Option<Range<usize>>,
    pub safe: bool,
    /// The destination needs no encoding in an HTML attribute.
    pub verbatim: bool,
}

#[derive(Default)]
pub struct RefBook {
    pub bytes: Vec<u8>,
    map: HashMap<Vec<u8>, Target>,
    key_bytes: usize,
}

fn label_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

/// First unescaped `]` of a nonempty label of at most 999 scalars.
fn label_end(s: &[u8], open: usize) -> Option<usize> {
    let (mut i, mut count, mut text) = (open + 1, 0, false);
    while i < s.len() && count <= 999 {
        let b = s[i];
        match b {
            b'[' => return None,
            b']' => return text.then_some(i),
            _ => {}
        }
        text |= !label_space(b);
        count += usize::from(b & 0xc0 != 0x80);
        if b == b'\\' && s.get(i + 1).is_some_and(|b| is_punct(*b)) {
            count += 1;
            i += 1;
        }
        i += 1;
    }
    None
}

/// Whether a label is its own key: visible ASCII without capitals.
#[inline]
pub fn is_folded(label: &[u8]) -> bool {
    let folded = |b: &u8| (33..127).contains(b) && !b.is_ascii_uppercase();
    label.iter().all(folded)
}

/// Folded label text with inner whitespace collapsed.
fn label_key(label: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(label.len());
    let (mut i, mut pending) = (0, false);
    while i < label.len() {
        let b = label[i];
        if label_space(b) {
            pending = !out.is_empty();
            i += 1;
            continue;
        }
        if std::mem::take(&mut pending) {
            out.push(b' ');
        }
        if b < 128 {
            out.push(b.to_ascii_lowercase());
            i += 1;
        } else {
            let (cp, next) = scalar(label, i);
            push_fold(&mut out, cp);
            i = next;
        }
    }
    out
}

pub fn unescape_into(out: &mut Vec<u8>, s: &[u8]) {
    let mut seg = 0;
    let mut i = 0;
    while let Some(k) = memchr::memchr2(b'\\', b'&', &s[i..]) {
        let hit = i + k;
        i = hit + 1;
        if s[hit] == b'\\' {
            if s.get(i).is_some_and(|b| is_punct(*b)) {
                out.extend_from_slice(&s[seg..hit]);
                seg = i;
                i += 1;
            }
        } else if let Some((next, text)) = entity::lookup(s, hit) {
            out.extend_from_slice(&s[seg..hit]);
            text.push_to(out);
            seg = next;
            i = next;
        }
    }
    out.extend_from_slice(&s[seg..]);
}

fn store(
    s: &[u8],
    dest: Range<usize>,
    title: Option<Range<usize>>,
    origin: Origin,
    pool: &mut Vec<u8>,
) -> Target {
    let mut put = |span: Range<usize>| {
        let start = pool.len();
        unescape_into(pool, &s[span]);
        start..pool.len()
    };
    let dest = put(dest);
    let title = title.map(put);
    let safe = is_safe(&pool[dest.clone()]);
    let verbatim = find_unsafe(&pool[dest.clone()], 0) == dest.len();
    Target {
        origin,
        dest,
        title,
        safe,
        verbatim,
    }
}

/// Span of a destination at `at` and the cursor after its optional angle brackets.
fn destination(s: &[u8], at: usize) -> Option<(Range<usize>, usize)> {
    let escaped = |i: usize| s[i] == b'\\' && s.get(i + 1).is_some_and(|b| is_punct(*b));
    let mut i = at;
    if *s.get(at)? == b'<' {
        i += 1;
        while i < s.len() {
            if escaped(i) {
                i += 1;
            } else if s[i] == b'>' {
                return Some((at + 1..i, i + 1));
            } else if s[i] == b'<' || s[i] == b'\n' {
                return None;
            }
            i += 1;
        }
        return None;
    }
    let mut depth = 0;
    // No byte above ')' other than a backslash and DEL can end the destination.
    i = find_first(
        s,
        i,
        |v| {
            v.le(V16::splat(b')'))
                .or(v.eq(V16::splat(b'\\')).or(v.eq(V16::splat(127))))
        },
        |b| b <= b')' || b == b'\\' || b == 127,
    );
    while i < s.len() {
        match s[i] {
            b'\\' if escaped(i) => i += 1,
            b'(' if depth == DEST_PARENS => return None,
            b'(' => depth += 1,
            b')' if depth == 0 => break,
            b')' => depth -= 1,
            1..=b' ' | 127 => break,
            _ => {}
        }
        i += 1;
    }
    (depth == 0).then_some((at..i, i))
}

fn title_span(s: &[u8], at: usize) -> Option<Range<usize>> {
    let closer = match s.get(at)? {
        b'(' => b')',
        q @ (b'"' | b'\'') => *q,
        _ => return None,
    };
    let mut i = at + 1;
    while i < s.len() {
        let b = s[i];
        if b == b'\\' && s.get(i + 1).is_some_and(|b| is_punct(*b)) {
            i += 1;
        } else if b == closer {
            return Some(at + 1..i);
        } else if closer == b')' && b == b'(' {
            return None;
        }
        i += 1;
    }
    None
}

fn after_spaces(s: &[u8], from: usize) -> usize {
    from + s[from..].iter().take_while(|b| is_space(**b)).count()
}

pub struct InlineTarget {
    pub dest: Range<usize>,
    pub title: Option<Range<usize>>,
    /// Position of the closing parenthesis.
    pub close: usize,
}

/// Parses `(dest "title")` starting at `s[at] == '('` without decoding it.
pub fn inline_target_spans(s: &[u8], at: usize) -> Option<InlineTarget> {
    let (dest, after) = destination(s, after_spaces(s, at + 1))?;
    let mut close = after_spaces(s, after);
    let mut title = None;
    if close > after
        && let Some(t) = title_span(s, close)
    {
        close = after_spaces(s, t.end + 1);
        title = Some(t);
    }
    (s.get(close) == Some(&b')')).then_some(InlineTarget { dest, title, close })
}

pub fn inline_target(s: &[u8], at: usize, pool: &mut Vec<u8>) -> Option<(Target, usize)> {
    let InlineTarget { dest, title, close } = inline_target_spans(s, at)?;
    let target = if memchr::memchr2(b'\\', b'&', &s[dest.start..close]).is_none() {
        Target {
            origin: Origin::Source,
            safe: is_safe(&s[dest.clone()]),
            verbatim: false,
            dest,
            title,
        }
    } else {
        store(s, dest, title, Origin::Paragraph, pool)
    };
    Some((target, close + 1))
}

/// What follows a definition's destination: its title and the start of the next line. If a
/// title on a later line fails, the definition still stands without it.
fn definition_tail(s: &[u8], after: usize) -> Option<(Option<Range<usize>>, usize)> {
    let last = after_blanks(s, after);
    let at = if s.get(last) == Some(&b'\n') {
        after_blanks(s, last + 1)
    } else {
        last
    };
    if at > after
        && let Some(title) = title_span(s, at)
    {
        let end = after_blanks(s, title.end + 1);
        match s.get(end) {
            None => return Some((Some(title), end)),
            Some(b'\n') => return Some((Some(title), end + 1)),
            _ => {}
        }
    }
    match s.get(last) {
        None => Some((None, last)),
        Some(b'\n') => Some((None, last + 1)),
        _ => None,
    }
}

impl RefBook {
    /// Forgets all definitions. A large map is dropped rather than kept for the next document.
    pub fn reset(&mut self) {
        self.bytes.clear();
        self.key_bytes = 0;
        if self.map.capacity() > KEEP_CAPACITY {
            self.map = HashMap::new();
        } else {
            self.map.clear();
        }
    }

    #[cfg(test)]
    pub fn capacity(&self) -> usize {
        self.map.capacity()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn held_bytes(&self) -> usize {
        self.bytes.len()
            + self.key_bytes
            + self.map.len() * (size_of::<Vec<u8>>() + size_of::<Target>())
    }

    /// Looks up a label. ASCII labels up to 128 bytes are folded on the stack.
    fn get(&self, label: &[u8]) -> Option<&Target> {
        if is_folded(label) {
            return self.map.get(label);
        }
        if label.len() <= 128 && label.is_ascii() {
            let mut buf = [0; 128];
            let (mut n, mut pending) = (0, false);
            for b in label {
                if label_space(*b) {
                    pending = n > 0;
                    continue;
                }
                if std::mem::take(&mut pending) {
                    buf[n] = b' ';
                    n += 1;
                }
                buf[n] = b.to_ascii_lowercase();
                n += 1;
            }
            return self.map.get(&buf[..n]);
        }
        self.map.get(&label_key(label))
    }

    /// Records the definitions at the start of a paragraph and returns their total length. The
    /// first definition of a label wins, which also makes a replay idempotent.
    pub fn take_definitions(&mut self, s: &[u8]) -> usize {
        let mut i = 0;
        while s.get(i) == Some(&b'[') {
            let Some(close) = label_end(s, i) else { break };
            if s.get(close + 1) != Some(&b':') {
                break;
            }
            let at = skip_ws(s, close + 2);
            let Some((dest, after)) = destination(s, at) else {
                break;
            };
            if at == after {
                break;
            }
            let Some((title, end)) = definition_tail(s, after) else {
                break;
            };
            let label = &s[i + 1..close];
            if self.get(label).is_none() {
                let key = label_key(label);
                self.key_bytes += key.len();
                let target = store(s, dest, title, Origin::Document, &mut self.bytes);
                self.map.insert(key, target);
            }
            i = end;
        }
        i
    }

    /// Resolves the full, collapsed and shortcut forms of `s[open..=close]`. A second label takes
    /// precedence even when it is undefined.
    pub fn resolve(&self, s: &[u8], open: usize, close: usize) -> Option<(Target, usize)> {
        if self.is_empty() {
            return None;
        }
        let after = close + 1;
        let mut end = after;
        if s.get(after) == Some(&b'[') {
            if s.get(after + 1) == Some(&b']') {
                end += 2;
            } else if let Some(last) = label_end(s, after) {
                let t = self.get(&s[after + 1..last])?;
                return Some((t.clone(), last + 1));
            }
        }
        if label_end(s, open)? != close {
            return None;
        }
        Some((self.get(&s[open + 1..close])?.clone(), end))
    }
}
