//! Terminal output: SGR styles, grapheme-aware wrapping, nested quote and list prefixes, and
//! column-fitted tables.
use crate::Flavor;
use crate::blocks::*;
use crate::bytes::*;
use crate::ctl::escape_end;
use crate::html::push_number;
use crate::inline::*;
use crate::simd::{V16, is_utf8, load16, load32, tz};
use crate::stage::Stage;
use crate::unicode::{Cluster, cluster_at};

/// Nesting never narrows the text below this many columns.
const MIN_NEST_WIDTH: usize = 20;
/// Prefixes deeper than this are not drawn, so lazy lines cannot expand by the nesting depth.
const PREFIX_LIMIT: usize = 32;
const RULE_WIDTH: usize = 60;

const BOLD: &[u8] = b"\x1b[1m";
const DIM: &[u8] = b"\x1b[2m";
const NORMAL: &[u8] = b"\x1b[22m";
const UNDERLINE: &[u8] = b"\x1b[4m";
const NO_UNDERLINE: &[u8] = b"\x1b[24m";
const RESET: &[u8] = b"\x1b[0m";
/// SGR 22 also clears bold, so an enclosing bold span is turned on again.
const NORMAL_BOLD: &[u8] = b"\x1b[22m\x1b[1m";
const CODE: &[u8] = b"\x1b[36m";
const END_CODE: &[u8] = b"\x1b[39m";

fn nest_width(width: usize, step: usize) -> usize {
    if width <= MIN_NEST_WIDTH {
        width
    } else {
        (width - step).max(MIN_NEST_WIDTH)
    }
}

/// Nesting depth of each attribute, so that inner spans never clear an outer one.
#[derive(Clone, Copy, Default)]
pub struct Style {
    pub bold: usize,
    pub italic: usize,
    pub underline: usize,
    pub strike: usize,
}

impl Style {
    #[inline(always)]
    fn depth(&mut self, tag: Tag) -> &mut usize {
        match tag {
            Tag::Em => &mut self.italic,
            Tag::Strong => &mut self.bold,
            Tag::Del => &mut self.strike,
        }
    }

    /// Sequence that turns the attribute of `tag` on, unless an outer span already has it.
    #[inline(always)]
    fn open(&mut self, tag: Tag) -> Option<&'static [u8]> {
        let depth = self.depth(tag);
        *depth += 1;
        (*depth == 1).then_some(match tag {
            Tag::Em => b"\x1b[3m",
            Tag::Strong => BOLD,
            Tag::Del => b"\x1b[9m",
        })
    }

    #[inline(always)]
    fn close(&mut self, tag: Tag) -> Option<&'static [u8]> {
        let depth = self.depth(tag);
        if *depth == 0 {
            return None;
        }
        *depth -= 1;
        (*depth == 0).then_some(match tag {
            Tag::Em => b"\x1b[23m",
            Tag::Strong => NORMAL,
            Tag::Del => b"\x1b[29m",
        })
    }

    fn leave_dim(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(if self.bold > 0 { NORMAL_BOLD } else { NORMAL });
    }
}

/// Appends `s` without escape sequences, control characters other than tab, line separators and
/// bidi controls, so a document cannot drive the terminal or spoof text order.
fn push_clean(out: &mut Vec<u8>, s: &[u8]) {
    let (mut seg, mut i) = (0, 0);
    loop {
        i = find_unclean(s, i, false);
        let Some(b) = s.get(i) else { break };
        let end = match (b, s.get(i + 1), s.get(i + 2)) {
            (0x1b | 0xc2, ..) if escape_end(s, i) > i => escape_end(s, i),
            (0xd8, Some(0x9c), _) => i + 2,
            (0xe2, Some(0x80), Some(0x8e | 0x8f | 0xa8..=0xae))
            | (0xe2, Some(0x81), Some(0xa6..=0xa9)) => i + 3,
            (0..32 | 127, ..) => i + 1,
            _ => {
                i += 1;
                continue;
            }
        };
        out.extend_from_slice(&s[seg..i]);
        seg = end;
        i = end;
    }
    out.extend_from_slice(&s[seg..]);
}

/// Width of common scalars that never join a neighbour, or 0 for all others.
#[inline(always)]
fn plain_width(cp: u32) -> usize {
    match cp {
        0xa0..=0xa8
        | 0xaa..=0xac
        | 0xaf..=0x2ff
        | 0x400..=0x482
        | 0x48a..=0x52f
        | 0x2010..=0x2027
        | 0x2030..=0x203b
        | 0x20ac => 1,
        0x3000..=0x3029
        | 0x3041..=0x3096
        | 0x30a1..=0x30fa
        | 0x30fc
        | 0x4e00..=0x9fff
        | 0xff01..=0xff60 => 2,
        _ => 0,
    }
}

/// `plain_width` of the two- or three-byte scalar at `at`, with the offset after it.
#[inline(always)]
fn plain_scalar(s: &[u8], at: usize) -> (usize, usize) {
    let low = |b: u8| u32::from(b & 0x3f);
    match s[at..] {
        [a @ 0xc2..=0xdf, b @ 0x80..=0xbf, ..] => {
            (at + 2, plain_width(u32::from(a & 0x1f) << 6 | low(b)))
        }
        [a @ 0xe0..=0xef, b @ 0x80..=0xbf, c @ 0x80..=0xbf, ..] => {
            let cp = u32::from(a & 0xf) << 12 | low(b) << 6 | low(c);
            if cp < 0x800 {
                return (at, 0);
            }
            (at + 3, plain_width(cp))
        }
        _ => (at, 0),
    }
}

/// Whether nothing at `at` can extend the cluster before it.
#[inline(always)]
fn starts_apart(s: &[u8], at: usize) -> bool {
    s.get(at).is_none_or(|b| *b < 128) || plain_scalar(s, at).1 != 0
}

/// Next run of printable ASCII from `low` up, or one grapheme cluster. The last character of a
/// run stays back when the scalar after it could join it.
#[inline]
fn advance(s: &[u8], at: usize, low: u8) -> Cluster {
    if (low..127).contains(&s[at]) {
        let mut end = ascii_end(s, at, low);
        if !starts_apart(s, end) {
            end -= 1;
        }
        if end > at {
            return Cluster {
                end,
                width: end - at,
            };
        }
    } else if s[at] >= 128 {
        let (end, width) = plain_scalar(s, at);
        if width != 0 && starts_apart(s, end) {
            return Cluster { end, width };
        }
    }
    cluster_at(s, at)
}

fn width_of(s: &[u8]) -> usize {
    let (mut n, mut i) = (0, 0);
    while i < s.len() {
        if matches!(s[i], 0x1b | 0xc2) {
            let end = escape_end(s, i);
            if end > i {
                i = end;
                continue;
            }
        }
        let c = advance(s, i, 32);
        n += c.width;
        i = c.end;
    }
    n
}

/// (byte length, width) of the longest prefix within `width` columns, or `None` at a byte that
/// needs whole grapheme clusters.
fn fit_plain(s: &[u8], width: usize) -> Option<(usize, usize)> {
    let (mut n, mut i) = (0, 0);
    while i < s.len() {
        match s[i] {
            0x1b => {
                let end = escape_end(s, i);
                if end == i {
                    return None;
                }
                i = end;
            }
            32..=126 => {
                let mut end = ascii_end(s, i, 32);
                if !starts_apart(s, end) {
                    end -= 1;
                    if end == i {
                        return None;
                    }
                }
                let take = (end - i).min(width - n);
                i += take;
                n += take;
                if i < end {
                    break;
                }
            }
            128.. => {
                let (end, cols) = plain_scalar(s, i);
                if cols == 0 || !starts_apart(s, end) {
                    return None;
                }
                if n + cols > width {
                    break;
                }
                n += cols;
                i = end;
            }
            _ => return None,
        }
    }
    Some((i, n))
}

/// `fit_plain` for any text.
fn fit_prefix(s: &[u8], width: usize) -> (usize, usize) {
    if let Some(fit) = fit_plain(s, width) {
        return fit;
    }
    let (mut n, mut i) = (0, 0);
    while i < s.len() {
        let end = escape_end(s, i);
        if end > i {
            i = end;
            continue;
        }
        let c = cluster_at(s, i);
        if n + c.width > width {
            break;
        }
        n += c.width;
        i = c.end;
    }
    (i, n)
}

/// Position of the word wrap: `seg` starts the current output line, `space` and `space_col` are
/// the offset and column of the last space that can become a line break.
struct Wrap {
    width: usize,
    seg: usize,
    col: usize,
    space: usize,
    space_col: usize,
    have_space: bool,
}

impl Wrap {
    fn new(width: usize) -> Self {
        Wrap {
            width,
            seg: 0,
            col: 0,
            space: 0,
            space_col: 0,
            have_space: false,
        }
    }

    #[inline(always)]
    fn note_space(&mut self, at: usize, col: usize) {
        self.space = at;
        self.space_col = col;
        self.have_space = true;
    }

    #[inline(always)]
    fn line_feed(&mut self) {
        self.col = 0;
        self.have_space = false;
    }

    /// Whether `width` more columns call for a break at the last space.
    #[inline(always)]
    fn breaks(&self, width: usize) -> bool {
        self.col.saturating_add(width) > self.width && self.have_space && self.space_col > 0
    }

    /// Ends the output line at the last space. Returns the line.
    #[inline(always)]
    fn cut<'a>(&mut self, s: &'a [u8]) -> &'a [u8] {
        let line = &s[self.seg..self.space];
        self.seg = self.space + 1;
        self.col -= self.space_col + 1;
        self.have_space = false;
        line
    }

    /// Moves over a vector of `step` bytes that fits the line whole. `bad` flags bytes that are
    /// not printable ASCII and `spaces` the spaces. Returns the new offset, or `None` at a byte
    /// the ASCII loop cannot handle.
    #[inline(always)]
    fn vector(
        &mut self,
        s: &[u8],
        at: usize,
        bad: u32,
        spaces: u32,
        step: usize,
        stop_at_lf: bool,
    ) -> Option<usize> {
        let (run, spaces) = if bad == 0 {
            (step, spaces)
        } else {
            (tz(bad), spaces & ((1 << tz(bad)) - 1))
        };
        if spaces != 0 {
            let last = 31 - spaces.leading_zeros() as usize;
            self.note_space(at + last, self.col + last);
        }
        self.col += run;
        let at = at + run;
        if bad == 0 {
            return Some(at);
        }
        match s[at] {
            b'\n' if !stop_at_lf => {
                self.line_feed();
                Some(at + 1)
            }
            0x1b => Some(escape_end(s, at)).filter(|end| *end > at),
            _ => None,
        }
    }
}

/// Wraps printable ASCII with escape sequences, taking whole vectors while they fit the line.
/// Each finished line goes to `emit`, which may refuse it. Returns false, with nothing useful
/// emitted, for any other text. With `stop_at_lf` a line feed counts as other text.
#[inline(always)]
fn wrap_ascii(
    s: &[u8],
    width: usize,
    stop_at_lf: bool,
    mut emit: impl FnMut(&[u8], bool) -> bool,
) -> bool {
    let n = s.len();
    let mut w = Wrap::new(width);
    let mut i = 0;
    let (space, low) = (V16::splat(b' '), 32);
    while i < n {
        let room = width.saturating_sub(w.col).min(n - i);
        if room >= 16 {
            let (bad, spaces, step) = if room >= 32 {
                let v = load32(s, i);
                let bad = v.map(|v| not_ascii(v, low)).mask();
                (bad, v.map(|v| v.eq(space)).mask(), 32)
            } else {
                let v = load16(s, i);
                (not_ascii(v, low).mask(), v.eq(space).mask(), 16)
            };
            match w.vector(s, i, bad, spaces, step, stop_at_lf) {
                Some(next) => i = next,
                None => return false,
            }
            continue;
        }
        match s[i] {
            33..=126 => {
                let end = ascii_end(s, i, 33);
                if s.get(end).is_some_and(|b| *b >= 128) {
                    return false;
                }
                if w.breaks(end - i) && !emit(w.cut(s), false) {
                    return false;
                }
                w.col += end - i;
                i = end;
            }
            b' ' => {
                w.note_space(i, w.col);
                w.col += 1;
                i += 1;
            }
            b'\n' if !stop_at_lf => {
                w.line_feed();
                i += 1;
            }
            0x1b => {
                let end = escape_end(s, i);
                if end == i {
                    return false;
                }
                i = end;
            }
            _ => return false,
        }
    }
    emit(&s[w.seg..], true)
}

/// Copies styled text, breaking at the last space before a word would pass `width`.
fn wrap_into(out: &mut Vec<u8>, s: &[u8], width: usize) {
    if !wrap_ascii_into(out, s, width) {
        wrap_clusters(out, s, width);
    }
}

/// `wrap_into` for printable ASCII and escape sequences. Leaves `out` alone and returns false for
/// anything else.
fn wrap_ascii_into(out: &mut Vec<u8>, s: &[u8], width: usize) -> bool {
    let mark = out.len();
    out.reserve(s.len());
    let ascii = wrap_ascii(s, width, false, |line, last| {
        out.extend_from_slice(line);
        if !last {
            out.push(b'\n');
        }
        true
    });
    if !ascii {
        out.truncate(mark);
    }
    ascii
}

/// `wrap_into` for any text. Common scalars that stand alone need one decode each: looking at
/// the next one also decodes it for the next step. The first anything else goes to
/// `wrap_rest`.
fn wrap_clusters(out: &mut Vec<u8>, s: &[u8], width: usize) {
    let mut w = Wrap::new(width);
    let mut i = 0;
    // Start, end and width of a scalar that is already decoded.
    let mut peeked = (usize::MAX, 0, 0);
    while i < s.len() {
        let (end, cols) = match s[i] {
            b' ' => {
                w.note_space(i, w.col);
                w.col += 1;
                i += 1;
                continue;
            }
            b'\n' => {
                w.line_feed();
                i += 1;
                continue;
            }
            0x1b => {
                let end = escape_end(s, i);
                if end == i {
                    break;
                }
                i = end;
                continue;
            }
            33..=126 => {
                let end = ascii_end(s, i, 33);
                (end, end - i)
            }
            128.. if peeked.0 == i => (peeked.1, peeked.2),
            128.. => plain_scalar(s, i),
            _ => break,
        };
        if cols == 0 {
            break;
        }
        if s.get(end).is_some_and(|b| *b >= 128) {
            let (next, next_cols) = plain_scalar(s, end);
            if next_cols == 0 {
                break;
            }
            peeked = (end, next, next_cols);
        }
        if w.breaks(cols) {
            out.extend_from_slice(w.cut(s));
            out.push(b'\n');
        }
        w.col += cols;
        i = end;
    }
    if i < s.len() {
        wrap_rest(out, s, &mut w, &mut i);
    } else {
        out.extend_from_slice(&s[w.seg..]);
    }
}

/// Continues `wrap_clusters` at `i` by whole grapheme clusters.
#[cold]
fn wrap_rest(out: &mut Vec<u8>, s: &[u8], w: &mut Wrap, i: &mut usize) {
    while *i < s.len() {
        match s[*i] {
            b' ' => {
                w.note_space(*i, w.col);
                w.col += 1;
                *i += 1;
                continue;
            }
            b'\n' => {
                w.line_feed();
                *i += 1;
                continue;
            }
            0x1b | 0xc2 => {
                let end = escape_end(s, *i);
                if end > *i {
                    *i = end;
                    continue;
                }
            }
            _ => {}
        }
        let c = advance(s, *i, 33);
        if c.width > 0 && w.breaks(c.width) {
            out.extend_from_slice(w.cut(s));
            out.push(b'\n');
        }
        w.col += c.width;
        *i = c.end;
    }
    out.extend_from_slice(&s[w.seg..]);
}

fn code_text(out: &mut Vec<u8>, raw: &[u8]) {
    let mut s = code_span(raw);
    while let Some(k) = memchr::memchr(b'\n', s) {
        push_clean(out, &s[..k]);
        out.push(b' ');
        s = &s[k + 1..];
    }
    push_clean(out, s);
}

fn alt_token(out: &mut Vec<u8>, s: &[u8], inl: &Inline, tok: Tok) {
    match tok {
        Tok::Text(a, b)
        | Tok::AutoUri(a, b)
        | Tok::AutoEmail(a, b)
        | Tok::AutoAddress(a, b)
        | Tok::AutoWww(a, b) => push_clean(out, &s[a..b]),
        Tok::TextPool(a, b) | Tok::AutoUriPool(a, b) => push_clean(out, &inl.pool[a..b]),
        Tok::Code(a, b) => code_text(out, &s[a..b]),
        Tok::Html(..) | Tok::Open(_) | Tok::Close(_) => {}
        Tok::Break { .. } => out.push(b'\n'),
        Tok::Delim(slot) => {
            let d = &inl.delims[slot];
            out.resize(out.len() + d.literal, d.ch);
        }
    }
}

const STAGE: usize = 256;

fn inline(out: &mut Vec<u8>, s: &[u8], inl: &mut Inline, outer: Style) {
    if s.is_empty() {
        return;
    }
    if !inl.parse(s) {
        return push_clean(out, s);
    }
    let mut style = outer;
    let mut stage = Stage::<STAGE>::new();
    // Up to here the source has nothing to remove and no line feed.
    let mut frontier = 0;
    let mut clean = |st: usize, en: usize| {
        if st >= frontier {
            frontier = find_unclean(s, st, false);
        }
        en <= frontier
    };
    // Where the text of the open link starts, counting staged bytes.
    let mut anchor = None;
    let mut toks = inl.toks.iter().copied();
    while let Some(tok) = toks.next() {
        match tok {
            Tok::Text(a, b) => {
                if clean(a, b) {
                    stage.put(out, &s[a..b]);
                } else {
                    stage.flush(out);
                    push_clean(out, &s[a..b]);
                }
            }
            Tok::TextPool(a, b) => {
                stage.flush(out);
                push_clean(out, &inl.pool[a..b]);
            }
            Tok::Html(a, b) => {
                stage.flush(out);
                push_clean(out, &s[a..b]);
            }
            Tok::Code(a, b) => {
                let text = code_span(&s[a..b]);
                if text.len() <= 128 && clean(a, b) {
                    stage.reserve(out, text.len() + 10);
                    stage.push(CODE);
                    stage.push(text);
                    stage.push(END_CODE);
                } else {
                    stage.flush(out);
                    out.extend_from_slice(CODE);
                    code_text(out, &s[a..b]);
                    out.extend_from_slice(END_CODE);
                }
            }
            Tok::AutoUri(a, b)
            | Tok::AutoEmail(a, b)
            | Tok::AutoAddress(a, b)
            | Tok::AutoWww(a, b) => {
                stage.flush(out);
                underlined(out, &s[a..b], &mut style);
            }
            Tok::AutoUriPool(a, b) => {
                stage.flush(out);
                underlined(out, &inl.pool[a..b], &mut style);
            }
            Tok::Open(slot) if inl.links[slot].image => {
                stage.flush(out);
                out.extend_from_slice(b"\x1b[2m[image: ");
                for t in toks.by_ref() {
                    if matches!(t, Tok::Close(id) if id == slot) {
                        out.push(b']');
                        style.leave_dim(out);
                        break;
                    }
                    alt_token(out, s, inl, t);
                }
            }
            Tok::Open(slot) => {
                if inl.links[slot].target.safe {
                    if style.underline == 0 {
                        stage.put(out, UNDERLINE);
                    }
                    style.underline += 1;
                    anchor = Some(out.len() + stage.len());
                }
            }
            Tok::Close(slot) => {
                if let Some(start) = anchor.take() {
                    let target = &inl.links[slot].target;
                    let raw = inl.dest(s, target);
                    let mut cleaned = vec![];
                    let url = if target.verbatim
                        || (find_unclean(raw, 0, false) == raw.len() && is_utf8(raw))
                    {
                        raw
                    } else {
                        push_clean(&mut cleaned, String::from_utf8_lossy(raw).as_bytes());
                        &cleaned
                    };
                    close_link(out, &mut stage, start, url, &mut style);
                }
            }
            Tok::Break { .. } => stage.byte(out, b'\n'),
            Tok::Delim(slot) => {
                let d = &inl.delims[slot];
                for tag in inl.closes(d) {
                    if let Some(seq) = style.close(tag) {
                        stage.put(out, seq);
                    }
                }
                if d.literal > 0 {
                    stage.flush(out);
                    out.resize(out.len() + d.literal, d.ch);
                }
                for tag in inl.opens(d) {
                    if let Some(seq) = style.open(tag) {
                        stage.put(out, seq);
                    }
                }
            }
        }
    }
    stage.flush(out);
}

fn underlined(out: &mut Vec<u8>, text: &[u8], style: &mut Style) {
    if style.underline == 0 {
        out.extend_from_slice(UNDERLINE);
    }
    push_clean(out, text);
    if style.underline == 0 {
        out.extend_from_slice(NO_UNDERLINE);
    }
}

/// Ends a link whose text began at `start` and appends its URL, unless the text already is the
/// URL or the target is a fragment.
#[inline]
fn close_link(
    out: &mut Vec<u8>,
    stage: &mut Stage<STAGE>,
    start: usize,
    url: &[u8],
    style: &mut Style,
) {
    let show = !matches!(url, [] | [b'#', ..]) && {
        if start < out.len() {
            stage.flush(out);
            out[start..] != *url
        } else {
            stage.since(start - out.len()) != url
        }
    };
    style.underline -= 1;
    if style.underline == 0 {
        stage.put(out, NO_UNDERLINE);
    }
    if !show {
        return;
    }
    let normal = if style.bold > 0 { NORMAL_BOLD } else { NORMAL };
    if url.len() <= 192 {
        stage.reserve(out, 5 + url.len() + normal.len());
        stage.push(b" \x1b[2m");
        stage.push(url);
        stage.push(normal);
    } else {
        stage.flush(out);
        out.extend_from_slice(b" \x1b[2m");
        out.extend_from_slice(url);
        out.extend_from_slice(normal);
    }
}

/// Whether bold and dim are on, as far as the text written so far says.
#[derive(Clone, Copy, Default)]
pub struct Intensity {
    pub bold: bool,
    pub dim: bool,
}

impl Intensity {
    fn apply(&mut self, code: usize) {
        match code {
            0 | 22 => *self = Intensity::default(),
            1 => self.bold = true,
            2 => self.dim = true,
            _ => {}
        }
    }

    fn scan(&mut self, s: &[u8]) {
        let mut i = 0;
        while let Some(k) = memchr::memchr(0x1b, &s[i..]) {
            i += k + 1;
            if s.get(i) != Some(&b'[') {
                continue;
            }
            i += 1;
            let mut code = 0usize;
            while let Some(c) = s.get(i) {
                i += 1;
                match c {
                    b'0'..=b'9' => code = code.wrapping_mul(10).wrapping_add(usize::from(c - b'0')),
                    b';' | b'm' => {
                        self.apply(code);
                        code = 0;
                        if *c == b'm' {
                            break;
                        }
                    }
                    _ => break,
                }
            }
        }
    }

    fn restore(self, out: &mut Vec<u8>) {
        if self.bold {
            out.extend_from_slice(BOLD);
        }
        if self.dim {
            out.extend_from_slice(DIM);
        }
    }
}

/// A line prefix. Consecutive quote bars share one dim span.
#[derive(Default)]
pub struct Prefix {
    pub bytes: Vec<u8>,
    pub ends_dim: bool,
}

impl Prefix {
    fn push_bar(&mut self) {
        if self.ends_dim && self.bytes.len() >= NORMAL.len() {
            self.bytes.truncate(self.bytes.len() - NORMAL.len());
        } else {
            self.bytes.extend_from_slice(DIM);
            self.ends_dim = true;
        }
        self.bytes.extend_from_slice("│ ".as_bytes());
        self.bytes.extend_from_slice(NORMAL);
    }

    fn pop_bar(&mut self, len: usize, ends_dim: bool) {
        if ends_dim && len >= NORMAL.len() {
            self.bytes.truncate(len - NORMAL.len());
            self.bytes.extend_from_slice(NORMAL);
        } else {
            self.bytes.truncate(len);
        }
        self.ends_dim = ends_dim;
    }
}

pub struct Context {
    /// Prefix of the next line only, valid while `at_first`.
    pub lead: Prefix,
    pub cont: Prefix,
    pub at_first: bool,
    pub in_list: bool,
    quote_bars: usize,
}

/// State to restore when a container closes.
struct Saved {
    width: usize,
    first: bool,
    in_list: bool,
    lead: (usize, bool),
    cont: (usize, bool),
}

impl Context {
    fn new() -> Self {
        Context {
            lead: Prefix::default(),
            cont: Prefix::default(),
            at_first: true,
            in_list: false,
            quote_bars: 0,
        }
    }

    fn has_prefix(&self) -> bool {
        (self.at_first && !self.lead.bytes.is_empty()) || !self.cont.bytes.is_empty()
    }

    fn write_prefix(&mut self, out: &mut Vec<u8>) {
        if self.at_first {
            out.append(&mut self.lead.bytes);
            self.lead.ends_dim = false;
            self.at_first = false;
        } else {
            out.extend_from_slice(&self.cont.bytes);
        }
    }

    fn begin_item(&mut self, kind: List, task: Task) {
        if !self.at_first {
            self.lead.bytes.clear();
            self.lead.bytes.extend_from_slice(&self.cont.bytes);
        }
        match kind {
            List::Bullet => {
                let marker = "\x1b[2m• \x1b[22m";
                self.lead.bytes.extend_from_slice(marker.as_bytes());
            }
            List::Ordered(n) => {
                self.lead.bytes.extend_from_slice(DIM);
                push_number(&mut self.lead.bytes, n);
                self.lead.bytes.extend_from_slice(b".\x1b[22m ");
            }
        }
        self.lead.bytes.extend_from_slice(match task {
            Task::Checked => b"[x] ",
            Task::Unchecked => b"[ ] ",
            Task::None => b"",
        });
        self.cont.bytes.extend_from_slice(b"  ");
        self.lead.ends_dim = false;
        self.cont.ends_dim = false;
        self.at_first = true;
        self.in_list = true;
    }

    /// Wraps ASCII text straight into `out`, each line behind its prefix. Returns false, with
    /// nothing written, if the text needs `write_lines`.
    fn wrap_lines(&mut self, out: &mut Vec<u8>, s: &[u8], width: usize) -> bool {
        let mark = out.len();
        out.reserve(s.len() + self.lead.bytes.len() + 4 * self.cont.bytes.len() + 8);
        let mut prefix = if self.at_first {
            &self.lead
        } else {
            &self.cont
        };
        let done = wrap_ascii(s, width, true, |line, _| {
            if line.is_empty() {
                return false;
            }
            out.extend_from_slice(&prefix.bytes);
            prefix = &self.cont;
            out.extend_from_slice(line);
            out.push(b'\n');
            true
        });
        if !done {
            out.truncate(mark);
        } else if self.at_first {
            self.lead.bytes.clear();
            self.lead.ends_dim = false;
            self.at_first = false;
        }
        done
    }

    /// Writes wrapped lines between `open` and `close`, each behind its prefix. A quote bar ends
    /// with SGR 22, so bold and dim are restored after it.
    fn write_lines(&mut self, out: &mut Vec<u8>, s: &[u8], open: &[u8], close: &[u8]) {
        if !self.has_prefix() {
            out.extend_from_slice(open);
            out.extend_from_slice(s);
            out.extend_from_slice(close);
            out.push(b'\n');
            self.at_first = false;
            return;
        }
        let mut intensity = Intensity::default();
        let mut at = 0;
        loop {
            let first = at == 0;
            let nl = find(s, at, s.len(), b'\n');
            let last = nl == s.len();
            let head: &[u8] = if first { open } else { b"" };
            let tail: &[u8] = if last { close } else { b"" };
            let line = &s[at..nl];
            if !(head.is_empty() && line.is_empty() && tail.is_empty()) {
                self.write_prefix(out);
                if !first && !line.is_empty() && self.quote_bars > 0 {
                    intensity.restore(out);
                }
                for part in [head, line] {
                    out.extend_from_slice(part);
                    if self.quote_bars > 0 && !last {
                        intensity.scan(part);
                    }
                }
                out.extend_from_slice(tail);
                out.push(b'\n');
            } else if !last {
                if self.at_first && self.in_list {
                    self.write_prefix(out);
                }
                out.push(b'\n');
            } else if !self.in_list {
                out.push(b'\n');
            }
            if last {
                return;
            }
            at = nl + 1;
        }
    }
}

fn capped(widths: &[usize], cap: usize) -> usize {
    widths.iter().map(|w| (*w).min(cap)).sum()
}

/// Shrinks columns to a common cap (at least 3) until they fit `limit`, handing out what is left
/// one column each from the left.
fn shrink(widths: &mut [usize], limit: usize) {
    let mut hi = widths.iter().copied().max().unwrap_or(0);
    let mut lo = 3;
    let mut rem = 0;
    if hi <= lo {
        return;
    }
    if capped(widths, lo) < limit {
        while lo < hi {
            let mid = lo + (hi - lo).div_ceil(2);
            if capped(widths, mid) <= limit {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        rem = limit - capped(widths, lo);
    }
    for w in widths.iter_mut().filter(|w| **w > lo) {
        let extra = rem.min(1);
        *w = lo + extra;
        rem -= extra;
    }
}

fn dashes(out: &mut Vec<u8>, mut n: usize) {
    const DASHES: &str = "────────────────────────────────────────────────────────────";
    while n > 0 {
        let k = n.min(60);
        out.extend_from_slice(&DASHES.as_bytes()[..3 * k]);
        n -= k;
    }
}

/// A rendered table cell. Plain ones stay in the table's source instead of its pool.
#[derive(Clone, Copy)]
pub struct Cell {
    pub st: usize,
    pub en: usize,
    pub width: usize,
    pub pooled: bool,
}

const EMPTY_CELL: Cell = Cell {
    st: 0,
    en: 0,
    width: 0,
    pooled: false,
};

pub struct Ansi {
    width: usize,
    /// No block was written yet, so no blank line goes before the next one.
    first: bool,
    styled: Vec<u8>,
    wrapped: Vec<u8>,
}

impl Ansi {
    pub fn new(width: usize) -> Self {
        Ansi {
            width,
            first: true,
            styled: vec![],
            wrapped: vec![],
        }
    }

    pub fn reset(&mut self) {
        self.first = true;
    }

    fn write_text(
        &mut self,
        out: &mut Vec<u8>,
        s: &[u8],
        width: usize,
        sgr: (&[u8], &[u8], Style),
        ctx: &mut Context,
        inl: &mut Inline,
    ) {
        let (open, close, outer) = sgr;
        let text = if is_plain_ascii(s, inl.flavor == Flavor::Gfm, true, true) {
            s
        } else {
            self.styled.clear();
            inline(&mut self.styled, s, inl, outer);
            &self.styled
        };
        write_wrapped(out, text, width, (open, close), ctx, &mut self.wrapped);
    }

    /// Writes a top-level paragraph outside of any batch. `plain` text needs no parsing.
    pub fn paragraph(&mut self, out: &mut Vec<u8>, s: &[u8], plain: bool, inl: &mut Inline) {
        if !std::mem::take(&mut self.first) {
            out.push(b'\n');
        }
        let text = if plain {
            s
        } else {
            self.styled.clear();
            inline(&mut self.styled, s, inl, Style::default());
            &self.styled
        };
        if text.len() > self.width {
            wrap_into(out, text, self.width);
        } else {
            out.extend_from_slice(text);
        }
        out.push(b'\n');
    }

    fn leaf(
        &mut self,
        out: &mut Vec<u8>,
        event: &Block,
        b: &Blocks,
        width: usize,
        ctx: &mut Context,
        inl: &mut Inline,
    ) {
        let s = &b.text[..];
        match event {
            Block::Heading { level, text } => {
                let underline = usize::from(*level <= 2);
                let open: &[u8] = if *level <= 2 { b"\x1b[1m\x1b[4m" } else { BOLD };
                let style = Style {
                    bold: 1,
                    underline,
                    ..Style::default()
                };
                let sgr = (open, RESET, style);
                self.write_text(out, &s[text.clone()], width, sgr, ctx, inl);
            }
            Block::Para { text, .. } => {
                let sgr = (&b""[..], &b""[..], Style::default());
                self.write_text(out, &s[text.clone()], width, sgr, ctx, inl);
            }
            Block::Rule => {
                ctx.write_prefix(out);
                out.extend_from_slice(DIM);
                dashes(out, width.min(RULE_WIDTH));
                out.extend_from_slice(NORMAL);
                out.push(b'\n');
            }
            Block::Code { text, .. } | Block::Raw(text) => code_block(out, &s[text.clone()], ctx),
            Block::Table {
                text,
                columns,
                body,
            } => {
                let heads = &b.columns[columns.clone()];
                table(out, &s[text.clone()], *body, heads, width, ctx, inl);
            }
            _ => {}
        }
    }

    pub fn blocks(&mut self, out: &mut Vec<u8>, b: &Blocks, inl: &mut Inline) {
        let mut ctx = Context::new();
        let mut stack: Vec<Saved> = vec![];
        let mut width = self.width;
        for event in &b.events {
            let times = match event {
                Block::Quote(n) | Block::EndQuote(n) => *n,
                Block::EndList { count, .. } => *count,
                _ => 1,
            };
            for _ in 0..times {
                if let Block::EndQuote(_) | Block::EndItem | Block::EndList { .. } = event {
                    let Some(saved) = stack.pop() else { continue };
                    if stack.len() < PREFIX_LIMIT {
                        if let Block::EndQuote(_) = event {
                            if ctx.at_first {
                                ctx.lead.pop_bar(saved.lead.0, saved.lead.1);
                            }
                            ctx.cont.pop_bar(saved.cont.0, saved.cont.1);
                            ctx.quote_bars -= 1;
                        } else {
                            // An item without content still shows its marker.
                            if ctx.at_first {
                                ctx.write_prefix(out);
                                out.push(b'\n');
                            }
                            ctx.cont.bytes.truncate(saved.cont.0);
                            ctx.cont.ends_dim = saved.cont.1;
                        }
                    }
                    ctx.in_list = saved.in_list;
                    self.first = saved.first;
                    width = saved.width;
                    continue;
                }
                let next_item = matches!(
                    event,
                    Block::Item {
                        position: Position::Next,
                        ..
                    }
                );
                if !next_item {
                    if !self.first && !ctx.in_list {
                        out.push(b'\n');
                    }
                    self.first = false;
                }
                if !matches!(event, Block::Quote(_) | Block::Item { .. }) {
                    self.leaf(out, event, b, width, &mut ctx, inl);
                    continue;
                }
                stack.push(Saved {
                    width,
                    first: self.first,
                    in_list: ctx.in_list,
                    lead: (ctx.lead.bytes.len(), ctx.lead.ends_dim),
                    cont: (ctx.cont.bytes.len(), ctx.cont.ends_dim),
                });
                self.first = true;
                if stack.len() > PREFIX_LIMIT {
                    continue;
                }
                if let Block::Item { kind, task, .. } = event {
                    ctx.begin_item(*kind, *task);
                    width = nest_width(width, 2);
                } else {
                    if ctx.at_first {
                        ctx.lead.push_bar();
                    }
                    ctx.cont.push_bar();
                    ctx.quote_bars += 1;
                    width = nest_width(width, 4);
                }
            }
        }
    }
}

/// `code_block` for text with nothing to remove, written through the stage.
fn clean_code_block(out: &mut Vec<u8>, text: &[u8]) {
    let lf = V16::splat(b'\n');
    let mut stage = Stage::<512>::new();
    stage.push(DIM);
    let (mut at, mut base, mut mask) = (0, 0, 0);
    while at < text.len() {
        while mask == 0 && text.len() - base >= 32 {
            mask = load32(text, base).map(|v| v.eq(lf)).mask();
            base += 32;
        }
        let end = if mask != 0 {
            let end = base - 32 + tz(mask);
            mask &= mask - 1;
            end
        } else {
            find(text, at.max(base), text.len(), b'\n')
        };
        stage.put(out, b"  ");
        stage.put(out, &text[at..end]);
        stage.byte(out, b'\n');
        at = end + 1;
    }
    stage.put(out, NORMAL);
    stage.flush(out);
}

/// Writes styled text wrapped to `width`, going through `wrapped` only if the prefixes or styles
/// of the lines call for it.
fn write_wrapped(
    out: &mut Vec<u8>,
    text: &[u8],
    width: usize,
    (open, close): (&[u8], &[u8]),
    ctx: &mut Context,
    wrapped: &mut Vec<u8>,
) {
    let fits = text.len() <= width;
    if !ctx.has_prefix() {
        out.extend_from_slice(open);
        if fits {
            out.extend_from_slice(text);
        } else {
            wrap_into(out, text, width);
        }
        out.extend_from_slice(close);
        out.push(b'\n');
        ctx.at_first = false;
    } else if fits {
        ctx.write_lines(out, text, open, close);
    } else if !(open.is_empty()
        && close.is_empty()
        && ctx.quote_bars == 0
        && ctx.wrap_lines(out, text, width))
    {
        wrapped.clear();
        wrap_into(wrapped, text, width);
        ctx.write_lines(out, wrapped, open, close);
    }
}

fn code_block(out: &mut Vec<u8>, text: &[u8], ctx: &mut Context) {
    let prefix = ctx.has_prefix();
    if !prefix && find_unclean(text, 0, true) == text.len() {
        clean_code_block(out, text);
        ctx.at_first = false;
        return;
    }
    if !prefix {
        out.extend_from_slice(DIM);
        ctx.at_first = false;
    }
    for line in text.split_inclusive(|b| *b == b'\n') {
        if prefix {
            ctx.write_prefix(out);
            out.extend_from_slice(DIM);
        }
        out.extend_from_slice(b"  ");
        push_clean(out, line.strip_suffix(b"\n").unwrap_or(line));
        if prefix {
            out.extend_from_slice(NORMAL);
        }
        out.push(b'\n');
    }
    if !prefix {
        out.extend_from_slice(NORMAL);
    }
}

/// Renders the cell `s[span]` on a single line.
#[inline]
fn render_cell(
    s: &[u8],
    span: &Span,
    pool: &mut Vec<u8>,
    unescaped: &mut Vec<u8>,
    inl: &mut Inline,
    outer: Style,
) -> Cell {
    let raw = &s[span.clone()];
    if raw.is_empty() {
        return EMPTY_CELL;
    }
    if is_plain_ascii(raw, inl.flavor == Flavor::Gfm, false, false) {
        return Cell {
            st: span.start,
            en: span.end,
            width: raw.len(),
            pooled: false,
        };
    }
    let st = pool.len();
    if memchr::memchr(b'\\', raw).is_some() {
        unescaped.clear();
        unescape_pipes(raw, unescaped);
        inline(pool, unescaped, inl, outer);
    } else {
        inline(pool, raw, inl, outer);
    }
    let mut k = st;
    while let Some(hit) = memchr::memchr2(b'\n', b'\t', &pool[k..]) {
        k += hit;
        pool[k] = b' ';
        k += 1;
    }
    Cell {
        st,
        en: pool.len(),
        width: width_of(&pool[st..]),
        pooled: true,
    }
}

#[inline]
fn pad_cell(out: &mut Vec<u8>, s: &[u8], pool: &[u8], cell: Cell, width: usize, align: Align) {
    let text = &(if cell.pooled { pool } else { s })[cell.st..cell.en];
    let cut = cell.width > width;
    let (end, used) = if cut {
        fit_prefix(text, width)
    } else {
        (text.len(), cell.width)
    };
    let pad = width - used;
    let left = match align {
        Align::Right => pad,
        Align::Center => pad / 2,
        Align::Left | Align::None => 0,
    };
    out.resize(out.len() + left, b' ');
    out.extend_from_slice(&text[..end]);
    if cut {
        out.extend_from_slice(RESET);
    }
    out.resize(out.len() + pad - left, b' ');
}

fn table(
    out: &mut Vec<u8>,
    s: &[u8],
    body: usize,
    heads: &[Column],
    width: usize,
    ctx: &mut Context,
    inl: &mut Inline,
) {
    let (mut pool, mut unescaped) = (vec![], vec![]);
    let bold = Style {
        bold: 1,
        ..Style::default()
    };
    let head_cells: Vec<Cell> = heads
        .iter()
        .map(|h| render_cell(s, &h.cell, &mut pool, &mut unescaped, inl, bold))
        .collect();
    let mut widths: Vec<usize> = head_cells.iter().map(|c| c.width).collect();
    let mut cells: Vec<Cell> = vec![];
    // (cells present, columns written) of each row.
    let mut rows = vec![];
    let mut row = vec![];
    let mut padded = 0;
    let escape = find(s, body, s.len(), b'\\');
    let mut at = body;
    while at < s.len() {
        let end = find(s, at, s.len(), b'\n');
        split_row_at(s, at, end, escape < end, &mut row);
        at = end + 1;
        row.truncate(heads.len());
        for (span, w) in row.iter().zip(&mut widths) {
            let cell = render_cell(s, span, &mut pool, &mut unescaped, inl, Style::default());
            *w = cell.width.max(*w);
            cells.push(cell);
        }
        rows.push((
            row.len(),
            row_width(heads.len(), row.len(), at, &mut padded),
        ));
    }
    let gap = (heads.len() - 1) * 3;
    if widths.iter().sum::<usize>() + gap > width {
        shrink(&mut widths, width.saturating_sub(gap));
    }
    ctx.write_prefix(out);
    for (k, cell) in head_cells.iter().enumerate() {
        if k > 0 {
            out.extend_from_slice(" │ ".as_bytes());
        }
        out.extend_from_slice(BOLD);
        pad_cell(out, s, &pool, *cell, widths[k], heads[k].align);
        out.extend_from_slice(NORMAL);
    }
    out.push(b'\n');
    ctx.write_prefix(out);
    for (k, w) in widths.iter().enumerate() {
        if k > 0 {
            out.extend_from_slice("─┼─".as_bytes());
        }
        dashes(out, *w);
    }
    out.push(b'\n');
    let mut cells = &cells[..];
    for (present, cols) in rows {
        let (row, rest) = cells.split_at(present);
        ctx.write_prefix(out);
        for k in 0..cols {
            if k > 0 {
                out.extend_from_slice(" │ ".as_bytes());
            }
            let cell = row.get(k).copied().unwrap_or(EMPTY_CELL);
            pad_cell(out, s, &pool, cell, widths[k], heads[k].align);
        }
        out.push(b'\n');
        cells = rest;
    }
}

#[cfg(test)]
#[path = "tests/ansi_names.rs"]
pub mod testing;
