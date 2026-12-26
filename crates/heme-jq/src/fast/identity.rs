//! `.` without building values: compact, and indented by two spaces.
use super::scan::{
    Dup, Kinds, MAX_DEPTH, Span, Track, WALK, needs_layout, push_number, push_str, skip_scalar,
    skip_str, skip_val, skip_ws, stop_at,
};
use super::{Hit, Step, emitted};
use crate::write::{FLUSH, Style};

/// One compact document. Text that is already compact is copied in runs.
pub fn compact(
    out: &mut Vec<u8>,
    dup: &mut Dup,
    d: &[u8],
    at: usize,
    eof: bool,
    style: Style,
) -> Hit {
    let mut whole = None;
    let step = compact_or_whole(out, dup, d, at, eof, style, &mut whole)?;
    if let Some(all) = whole {
        out.extend_from_slice(all.of(d));
        if style != Style::Join {
            out.push(b'\n');
        }
    }
    Some(step)
}

/// `compact`, except that a long document that needs no change is returned in `whole` and not
/// copied.
pub fn compact_or_whole(
    out: &mut Vec<u8>,
    dup: &mut Dup,
    d: &[u8],
    at: usize,
    eof: bool,
    style: Style,
    whole: &mut Option<Span>,
) -> Hit {
    let c = *d.get(at)?;
    let nl = style != Style::Join;
    if !matches!(c, b'{' | b'[') {
        let end = scalar(out, d, at, eof, style != Style::Json)?;
        if nl {
            out.push(b'\n');
        }
        return Some(Step::Emitted {
            end,
            truthy: !matches!(c, b'n' | b'f'),
        });
    }
    dup.reset();
    let saved = out.len();
    let mut run = at;
    let end = container(out, dup, d, at, 0, &mut run)?;
    if run == at && out.len() == saved && end - at >= crate::write::FLUSH {
        *whole = Some(Span { start: at, end });
        return emitted(end);
    }
    out.extend_from_slice(&d[run..end]);
    if nl {
        out.push(b'\n');
    }
    emitted(end)
}

/// One value inside another, without a line end.
pub fn nested(
    out: &mut Vec<u8>,
    dup: &mut Dup,
    d: &[u8],
    at: usize,
    depth: usize,
) -> Option<usize> {
    if !matches!(d.get(at)?, b'{' | b'[') {
        return scalar(out, d, at, false, false);
    }
    let mut run = at;
    let end = container(out, dup, d, at, depth, &mut run)?;
    out.extend_from_slice(&d[run..end]);
    Some(end)
}

fn scalar(out: &mut Vec<u8>, d: &[u8], at: usize, eof: bool, raw: bool) -> Option<usize> {
    if d[at] == b'"' {
        let (end, escaped) = skip_str(d, at)?;
        push_str(out, d, Span { start: at, end }, escaped, raw);
        return Some(end);
    }
    let mut clean = true;
    let end = skip_scalar(d, at, Track::Clean, eof, &mut clean)?;
    if clean {
        out.extend_from_slice(&d[at..end]);
    } else {
        push_number(out, &d[at..end]);
    }
    Some(end)
}

/// Steps over white space, which ends the current run of copied text.
#[inline(always)]
fn gap(out: &mut Vec<u8>, d: &[u8], i: usize, run: &mut usize) -> usize {
    if d.get(i).is_some_and(|c| *c > 32) {
        return i;
    }
    let next = skip_ws(d, i);
    if next != i {
        out.extend_from_slice(&d[*run..i]);
        *run = next;
    }
    next
}

/// Checks the container at `at` and copies what precedes each change; `run` is where the text
/// that is still to be copied starts.
fn container(
    out: &mut Vec<u8>,
    dup: &mut Dup,
    d: &[u8],
    at: usize,
    base: usize,
    run: &mut usize,
) -> Option<usize> {
    let mut kinds = Kinds::default();
    let (mut i, mut open) = (at, 0);
    let mut key = false;
    // Replaces an escaped string that the writer would spell differently.
    let respell = |out: &mut Vec<u8>, i: usize, end: usize, run: &mut usize| {
        let at = Span { start: i, end };
        if !super::scan::is_canonical(at.body(d)) {
            out.extend_from_slice(&d[*run..i]);
            push_str(out, d, at, true, false);
            *run = end;
        }
    };
    loop {
        if key {
            if *d.get(i)? != b'"' {
                return None;
            }
            let (end, escaped) = skip_str(d, i)?;
            let depth = base + open - 1;
            let new = if escaped {
                respell(out, i, end, run);
                dup.add_escaped(depth, d, i + 1, end - 1)
            } else {
                dup.add(depth, d, i + 1, end - 1)
            };
            if !new {
                return None;
            }
            i = gap(out, d, end, run);
            if *d.get(i)? != b':' {
                return None;
            }
            i = gap(out, d, i + 1, run);
        }
        match *d.get(i)? {
            b'"' => {
                let (end, escaped) = skip_str(d, i)?;
                if escaped {
                    respell(out, i, end, run);
                }
                i = end;
            }
            c @ (b'{' | b'[') => {
                if base + open >= MAX_DEPTH {
                    return None;
                }
                i = gap(out, d, i + 1, run);
                if *d.get(i)? == c + 2 {
                    i += 1;
                } else {
                    key = c == b'{';
                    kinds.set(open, key);
                    if key {
                        dup.push(base + open);
                    }
                    open += 1;
                    continue;
                }
            }
            _ => {
                let mut clean = true;
                let end = skip_scalar(d, i, Track::Clean, false, &mut clean)?;
                if !clean {
                    out.extend_from_slice(&d[*run..i]);
                    push_number(out, &d[i..end]);
                    *run = end;
                }
                i = end;
            }
        }
        loop {
            if open == 0 {
                return Some(i);
            }
            i = gap(out, d, i, run);
            key = kinds.object(open - 1);
            let c = *d.get(i)?;
            i += 1;
            if c == b',' {
                i = gap(out, d, i, run);
                break;
            }
            if c != if key { b'}' } else { b']' } {
                return None;
            }
            open -= 1;
            if key {
                dup.pop(base + open);
            }
        }
    }
}

/// How much one pass may gather before the document is checked first and then streamed.
const ONE_PASS_MAX: usize = 131_072;

const PADS: [&[u8; 66]; 4] = [
    b"\n                                                                 ",
    b",\n                                                                ",
    b"{\n                                                                ",
    b"[\n                                                                ",
];

/// A line break and two spaces per level.
#[inline(always)]
pub fn newline(out: &mut Vec<u8>, level: usize) {
    if let Some(p) = PADS[0].get(..1 + level * 2) {
        out.extend_from_slice(p);
    } else {
        out.push(b'\n');
        out.resize(out.len() + level * 2, b' ');
    }
}

/// `,`, `{`, or `[` and `newline` in one copy.
#[inline(always)]
fn lead(out: &mut Vec<u8>, c: u8, level: usize) {
    let pad = match c {
        b',' => PADS[1],
        b'{' => PADS[2],
        _ => PADS[3],
    };
    if let Some(p) = pad.get(..2 + level * 2) {
        out.extend_from_slice(p);
    } else {
        out.push(c);
        newline(out, level);
    }
}

/// Where the indented printer is.
struct Cursor {
    i: usize,
    kinds: Kinds,
    open: usize,
    key: bool,
}

/// What ended a stretch of printing.
#[derive(PartialEq)]
enum Pause {
    Done,
    /// The buffer has reached the limit.
    Full,
}

impl Cursor {
    fn new(at: usize) -> Cursor {
        Cursor {
            i: at,
            kinds: Kinds::default(),
            open: 0,
            key: false,
        }
    }

    /// Prints until the document ends or `out` holds `limit` bytes. `CHECK` finds repeated names;
    /// a second pass over a checked document leaves that out.
    #[inline(always)]
    fn print<const CHECK: bool>(
        &mut self,
        out: &mut Vec<u8>,
        dup: &mut Dup,
        d: &[u8],
        limit: usize,
    ) -> Option<Pause> {
        let mut i = self.i;
        loop {
            if self.key {
                if *d.get(i)? != b'"' {
                    return None;
                }
                let (end, escaped) = skip_str(d, i)?;
                if CHECK {
                    let depth = self.open - 1;
                    let new = match escaped {
                        true => dup.add_escaped(depth, d, i + 1, end - 1),
                        false => dup.add(depth, d, i + 1, end - 1),
                    };
                    if !new {
                        return None;
                    }
                }
                push_str(out, d, Span { start: i, end }, escaped, false);
                out.extend_from_slice(b": ");
                i = skip_ws(d, end);
                if *d.get(i)? != b':' {
                    return None;
                }
                i = skip_ws(d, i + 1);
            }
            match *d.get(i)? {
                b'"' => {
                    let (end, escaped) = skip_str(d, i)?;
                    push_str(out, d, Span { start: i, end }, escaped, false);
                    i = end;
                }
                c @ (b'{' | b'[') => {
                    if self.open >= MAX_DEPTH {
                        return None;
                    }
                    i = skip_ws(d, i + 1);
                    if *d.get(i)? == c + 2 {
                        out.extend_from_slice(&[c, c + 2]);
                        i += 1;
                    } else {
                        self.key = c == b'{';
                        self.kinds.set(self.open, self.key);
                        if CHECK && self.key {
                            dup.push(self.open);
                        }
                        self.open += 1;
                        lead(out, c, self.open);
                        continue;
                    }
                }
                _ => {
                    let end = skip_scalar(d, i, Track::Ignore, false, &mut true)?;
                    let text = &d[i..end];
                    if needs_layout(text) && super::matching::is_number(text[0]) {
                        push_number(out, text);
                    } else {
                        out.extend_from_slice(text);
                    }
                    i = end;
                }
            }
            loop {
                if self.open == 0 {
                    self.i = i;
                    return Some(Pause::Done);
                }
                i = skip_ws(d, i);
                self.key = self.kinds.object(self.open - 1);
                let c = *d.get(i)?;
                i += 1;
                if c == b',' {
                    lead(out, b',', self.open);
                    i = skip_ws(d, i);
                    break;
                }
                if c != if self.key { b'}' } else { b']' } {
                    return None;
                }
                self.open -= 1;
                if CHECK && self.key {
                    dup.pop(self.open);
                }
                newline(out, self.open);
                out.push(c);
            }
            if out.len() >= limit {
                self.i = i;
                return Some(Pause::Full);
            }
        }
    }
}

/// How deep `print_spare` goes, and the room it needs for an item besides its strings.
const SPARE_DEPTH: usize = 32;
const SPARE_ROOM: usize = 4096;

/// The closing quote of a string without escapes.
#[inline(always)]
fn plain_end(d: &[u8], i: usize) -> Option<usize> {
    let stop = stop_at(d, i + 1);
    if d.get(stop) == Some(&b'"') {
        return Some(stop);
    }
    match skip_str(d, i)? {
        (end, false) => Some(end - 1),
        _ => None,
    }
}

/// Copies `d[from..to]` to `w[at..]` and answers the offset after it. A short piece is copied as
/// one or two blocks, which needs no call.
#[inline(always)]
fn put(w: &mut [u8], at: usize, d: &[u8], from: usize, to: usize) -> usize {
    let n = to - from;
    if n <= 32
        && let Some(src) = d.get(from..from + 32)
        && let Some(dst) = w.get_mut(at..at + 32)
    {
        dst[..16].copy_from_slice(&src[..16]);
        if n > 16 {
            dst[16..].copy_from_slice(&src[16..]);
        }
    } else {
        w[at..at + n].copy_from_slice(&d[from..to]);
    }
    at + n
}

/// Copies a pad for a level up to `SPARE_DEPTH`; what lies after its `n` bytes is overwritten.
#[inline(always)]
fn put_pad(w: &mut [u8], at: usize, pad: &[u8; 2 + 2 * SPARE_DEPTH], n: usize) -> usize {
    w[at..at + 16].copy_from_slice(&pad[..16]);
    if n > 16 {
        w[at + 16..at + pad.len()].copy_from_slice(&pad[16..]);
    }
    at + n
}

impl Cursor {
    /// `print` for a checked document, straight into the free part of the output. Answers how
    /// much of `w` is used. It stops before an item that is unusual or does not fit.
    fn print_spare(&mut self, w: &mut [u8], d: &[u8]) -> (usize, bool) {
        let mut done = 0;
        loop {
            let (mut i, mut at) = (self.i, done);
            let room = w.len() - at;
            if room < SPARE_ROOM || self.open > SPARE_DEPTH {
                return (done, false);
            }
            if self.key {
                let Some(stop) = plain_end(d, i).filter(|e| e - i <= room / 8) else {
                    return (done, false);
                };
                at = put(w, at, d, i, stop + 1);
                w[at..at + 2].copy_from_slice(b": ");
                at += 2;
                i = skip_ws(d, skip_ws(d, stop + 1) + 1);
            }
            let Some(&c) = d.get(i) else {
                return (done, false);
            };
            if c == b'"' {
                let Some(stop) = plain_end(d, i).filter(|e| e - i <= room / 8) else {
                    return (done, false);
                };
                at = put(w, at, d, i, stop + 1);
                i = stop + 1;
            } else if c == b'{' || c == b'[' {
                let next = skip_ws(d, i + 1);
                if d.get(next) == Some(&(c + 2)) {
                    w[at..at + 2].copy_from_slice(&[c, c + 2]);
                    at += 2;
                    i = next + 1;
                } else if self.open < SPARE_DEPTH {
                    self.key = c == b'{';
                    self.kinds.set(self.open, self.key);
                    self.open += 1;
                    let pad = if self.key { PADS[2] } else { PADS[3] };
                    done = put_pad(w, at, pad, 2 + 2 * self.open);
                    self.i = next;
                    continue;
                } else {
                    return (done, false);
                }
            } else {
                let mut clean = true;
                let end = skip_scalar(d, i, Track::Clean, false, &mut clean);
                let Some(end) = end.filter(|end| clean && end - i <= room / 8) else {
                    return (done, false);
                };
                at = put(w, at, d, i, end);
                i = end;
            }
            loop {
                if self.open == 0 {
                    self.i = i;
                    return (at, true);
                }
                i = skip_ws(d, i);
                self.key = self.kinds.object(self.open - 1);
                let comma = d[i] == b',';
                i += 1;
                if comma {
                    at = put_pad(w, at, PADS[1], 2 + 2 * self.open);
                    i = skip_ws(d, i);
                    break;
                }
                self.open -= 1;
                at = put_pad(w, at, PADS[0], 1 + 2 * self.open);
                w[at] = if self.key { b'}' } else { b']' };
                at += 1;
            }
            self.i = i;
            done = at;
        }
    }
}

/// Checks and prints a document in one pass, unless its output is large.
pub fn pretty(
    out: &mut Vec<u8>,
    dup: &mut Dup,
    d: &[u8],
    at: usize,
    eof: bool,
    style: Style,
) -> Hit {
    if !matches!(d.get(at)?, b'{' | b'[') {
        return compact(out, dup, d, at, eof, style);
    }
    dup.reset();
    let mut c = Cursor::new(at);
    let limit = out.len() + ONE_PASS_MAX;
    if c.print::<true>(out, dup, d, limit)? == Pause::Full {
        return None;
    }
    if style != Style::Join {
        out.push(b'\n');
    }
    emitted(c.i)
}

/// Checks a whole file that holds one container, then prints it in pieces, so memory stays at
/// the size of the input. Answers false, before any output, when the file is something else.
pub fn pretty_file<E>(
    out: &mut Vec<u8>,
    dup: &mut Dup,
    d: &[u8],
    style: Style,
    mut flush: impl FnMut(&mut Vec<u8>) -> Result<(), E>,
) -> Result<bool, E> {
    let start = skip_ws(d, 0);
    if !matches!(d.get(start), Some(b'{' | b'[')) {
        return Ok(false);
    }
    dup.reset();
    let mut st = WALK;
    let end = skip_val(d, start, 0, Track::Names, &mut st, dup);
    if !st.unique || end.is_none_or(|end| skip_ws(d, end) != d.len()) {
        return Ok(false);
    }
    let mut c = Cursor::new(start);
    let mut used = out.len();
    let mut item = vec![];
    loop {
        // Filled with zeros once per flush, and overwritten.
        out.resize(FLUSH + 2 * SPARE_ROOM, 0);
        let (more, mut done) = c.print_spare(&mut out[used..], d);
        used += more;
        if !done && used < FLUSH {
            item.clear();
            done = c.print::<false>(&mut item, dup, d, 0) == Some(Pause::Done);
            if let Some(w) = out.get_mut(used..used + item.len()) {
                w.copy_from_slice(&item);
            } else {
                out.truncate(used);
                out.extend_from_slice(&item);
            }
            used += item.len();
        }
        if done || used >= FLUSH {
            out.truncate(used);
            if done {
                break;
            }
            flush(out)?;
            used = 0;
        }
    }
    if style != Style::Join {
        out.push(b'\n');
    }
    Ok(true)
}
