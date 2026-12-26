//! Fixed strings: exact, without case, as whole words, and at line edges.
use crate::buf::Buf;
use crate::needle::{FAST_SPARE_LIMIT, Needle, Patch, spare_max};
use crate::replace::{Scratch, StreamRes, is_ident};
use crate::simd::{self, Padded, copy_wild};
use heme_regex::{Span, is_word_scalar, utf8_step};

pub struct Fixed {
    pub needle: Needle,
    pub repl: Vec<u8>,
    pub whole_word: bool,
}

pub struct LineLit {
    pub needle: Needle,
    pub repl: Vec<u8>,
    pub start: bool,
    pub end: bool,
}

/// What a match has to stand between.
#[derive(Clone, Copy)]
pub enum WordEdge {
    Any,
    /// `prev_word` tells whether a word character came before the text at hand.
    Boundary {
        prev_word: bool,
    },
}

/// How far a chunk may be used while more input can follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// Matches begin before this.
    pub starts: usize,
    /// The text is written up to here at least.
    pub flush_min: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkStep {
    pub count: u64,
    pub emitted_to: usize,
}

/// Whether the character at `at` is a word character, and its width. `None` if it is ill-formed.
fn word_char(d: &[u8], at: usize) -> Option<(bool, usize)> {
    let width = utf8_step(d, at).ok()?;
    let c = std::str::from_utf8(&d[at..at + width])
        .ok()?
        .chars()
        .next()?;
    Some((is_word_scalar(c.into()), width))
}

/// Whether `\b` sees a word character just before `pos`. Like the regex engine, it decodes from
/// the nearest lead byte at most four bytes back, so up to three stray continuation bytes count
/// with the character before them: `foo` in `abc\x80foo` starts no word.
pub fn is_word_at_prev(d: &[u8], pos: usize) -> bool {
    if pos == 0 {
        return false;
    }
    if d[pos - 1].is_ascii() {
        return is_ident(d[pos - 1]);
    }
    let mut lo = pos - 1;
    while lo > 0 && pos - lo < 4 && d[lo] & 0xc0 == 0x80 {
        lo -= 1;
    }
    match word_char(d, lo) {
        Some((word, width)) => lo + width <= pos && word,
        None => false,
    }
}

#[cold]
fn is_word_at_next(d: &[u8], pos: usize) -> bool {
    word_char(d, pos).is_some_and(|(word, _)| word)
}

#[cold]
fn is_word_at_prev_non_ascii(d: &[u8], pos: usize) -> bool {
    is_word_at_prev(d, pos)
}

impl WordEdge {
    pub fn new(whole_word: bool, prev_word: bool) -> Self {
        if whole_word {
            Self::Boundary { prev_word }
        } else {
            Self::Any
        }
    }

    #[inline(always)]
    fn accepts(self, d: &[u8], hit: usize, end: usize) -> bool {
        let Self::Boundary { prev_word } = self else {
            return true;
        };
        let left = match hit.checked_sub(1).map(|p| d[p]) {
            None => prev_word,
            Some(b) if b.is_ascii() => is_ident(b),
            Some(_) => is_word_at_prev_non_ascii(d, hit),
        };
        !left
            && match d.get(end) {
                None => true,
                Some(b) if b.is_ascii() => !is_ident(*b),
                Some(_) => !is_word_at_next(d, end),
            }
    }
}

/// Replaces one byte by another everywhere and counts. `fold` is 32 to ignore the case of `pat`.
fn fast_byte_replace_inplace(d: &mut [u8], pat: u8, fold: u8, rep: u8) -> u64 {
    let mut count = 0;
    for block in d.chunks_mut(64) {
        let mut hits = 0u8;
        for b in block {
            let hit = *b | fold == pat;
            hits += u8::from(hit);
            *b = if hit { rep } else { *b };
        }
        count += u64::from(hits);
    }
    count
}

/// How many positions a match in `n` bytes can start at.
fn starts_in(n: usize, m: usize) -> usize {
    (n + 1).saturating_sub(m)
}

impl Fixed {
    pub fn new(needle: &[u8], repl: &[u8], whole_word: bool, ignore_case: bool) -> Self {
        Self {
            needle: Needle::new(needle, ignore_case),
            repl: repl.to_vec(),
            whole_word,
        }
    }

    pub fn same_length(&self) -> bool {
        !self.needle.is_empty() && self.needle.len() == self.repl.len()
    }

    fn collect_hits(
        &self,
        d: &[u8],
        starts: usize,
        edge: WordEdge,
        max: u64,
        hits: &mut Vec<usize>,
    ) {
        collect(&self.needle, d, starts, max, hits, |c, end| {
            edge.accepts(d, c, end)
        });
    }

    /// Overwrites the matches that start before `starts` with a replacement of the same length.
    /// Returns the end of the last one as well, or 0.
    pub fn patch_chunk(
        &self,
        d: &mut [u8],
        Bounds { starts, flush_min }: Bounds,
        edge: WordEdge,
        max: u64,
    ) -> (ChunkStep, usize) {
        let m = self.needle.len();
        let (mut count, mut last_end) = (0, 0);
        if self.same_length() && starts > 0 && m <= d.len() && starts - 1 <= d.len() - m {
            if m == 1 && max == 0 && matches!(edge, WordEdge::Any) {
                let ([pat, _], [fold, _]) = (self.needle.bytes, self.needle.folds);
                count = fast_byte_replace_inplace(&mut d[..starts], pat, fold, self.repl[0]);
                let last_end = if count > 0 { starts } else { 0 };
                let emitted_to = flush_min;
                return (ChunkStep { count, emitted_to }, last_end);
            }
            let patch = Patch::new(&self.repl);
            if matches!(edge, WordEdge::Any) {
                self.needle.walk(&mut *d, 0, starts, |d, c| {
                    patch.store(d, c);
                    count += 1;
                    last_end = c + m;
                    (count != max).then_some(last_end)
                });
            } else {
                // The edges are judged before anything next to them changes.
                let mut hits = vec![];
                self.collect_hits(d, starts, edge, max, &mut hits);
                hits.iter().for_each(|c| patch.store(d, *c));
                count = hits.len() as u64;
                last_end = hits.last().map_or(0, |c| c + m);
            }
        }
        let emitted_to = flush_min.max(last_end);
        (ChunkStep { count, emitted_to }, last_end)
    }

    /// Writes the text up to `flush_min`, or to the end of a match reaching past it, with the
    /// matches that start before `starts` replaced. Without a match `out` keeps what it had.
    pub fn replace_chunk(
        &self,
        d: &[u8],
        Bounds { starts, flush_min }: Bounds,
        edge: WordEdge,
        max: u64,
        hits: &mut Vec<usize>,
        out: &mut Buf,
    ) -> ChunkStep {
        let m = self.needle.len();
        let none = ChunkStep {
            count: 0,
            emitted_to: flush_min,
        };
        if starts == 0 || m == 0 || starts + m - 1 > d.len() {
            return none;
        }
        if matches!(edge, WordEdge::Any) && max == 0 && self.repl.len() <= 32 {
            let Some(hit) = self.needle.find(d, 0, starts) else {
                return none;
            };
            if let Some(room) = spare_max(d.len(), starts, hit, m, self.repl.len()) {
                let dst = out.room(room);
                let (step, len) = if m == 1 && self.repl.is_empty() && starts == flush_min {
                    fast_byte_delete_out(d, starts, hit, &self.needle, dst)
                } else {
                    self.fast_replace(d, starts, flush_min, hit, dst)
                };
                out.filled(len);
                return step;
            }
        }
        self.collect_hits(d, starts, edge, max, hits);
        let Some(last) = hits.last() else { return none };
        let emitted_to = flush_min.max(last + m);
        emit_hits(d, emitted_to, m, &self.repl, hits, out);
        ChunkStep {
            count: hits.len() as u64,
            emitted_to,
        }
    }

    fn fast_replace(
        &self,
        d: &[u8],
        starts: usize,
        flush_min: usize,
        hit: usize,
        dst: &mut [u8],
    ) -> (ChunkStep, usize) {
        let (m, repl) = (self.needle.len(), Padded::new(&self.repl));
        let (mut count, mut pos, mut op) = (0, 0, 0);
        let mut emit = |c: usize| {
            op = copy_wild(dst, op, d, pos, c - pos);
            op = repl.emit(dst, op);
            pos = c + m;
            count += 1;
            pos
        };
        if m == 1 && self.needle.folds[0] == 0 {
            simd::each_byte(&d[..starts], hit, self.needle.bytes[0], |c| {
                emit(c);
            });
        } else {
            self.needle.walk(d, hit, starts, |_, c| Some(emit(c)));
        }
        let emitted_to = flush_min.max(pos);
        op = copy_wild(dst, op, d, pos, emitted_to - pos);
        (ChunkStep { count, emitted_to }, op)
    }

    /// Patches a whole input. `None` when the replacement has another length.
    pub fn patch(&self, d: &mut [u8], max: u64) -> Option<u64> {
        let (n, edge) = (d.len(), WordEdge::new(self.whole_word, false));
        self.same_length().then(|| {
            self.patch_chunk(d, Bounds::whole(n, self.needle.len()), edge, max)
                .0
                .count
        })
    }

    pub fn replace_into(&self, d: &[u8], max: u64, hits: &mut Vec<usize>, out: &mut Buf) -> u64 {
        let bounds = Bounds::whole(d.len(), self.needle.len());
        let edge = WordEdge::new(self.whole_word, false);
        self.replace_chunk(d, bounds, edge, max, hits, out).count
    }

    pub fn spans(&self, d: &[u8], max: u64) -> Vec<Span> {
        let (m, mut hits) = (self.needle.len(), vec![]);
        let edge = WordEdge::new(self.whole_word, false);
        self.collect_hits(d, starts_in(d.len(), m), edge, max, &mut hits);
        to_spans(&hits, m)
    }

    /// One step of a stream. Text that a longer read could still complete to a match stays.
    pub fn step(&self, d: &mut [u8], eof: bool, max: u64, work: &mut Scratch) -> StreamRes {
        let (n, m, ww) = (d.len(), self.needle.len(), self.whole_word);
        if m == 0 {
            return StreamRes::passed(0, if eof { n } else { 0 });
        }
        let bounds = fixed_chunk_bounds(d, eof, m, ww);
        let flush_min = bounds.flush_min;
        if n == 0 || !eof && flush_min == 0 {
            return StreamRes::default();
        }
        let edge = WordEdge::new(ww, work.prev_word);
        let carry = ww && !eof;
        if self.same_length() {
            let before = carry && is_word_at_prev(d, flush_min);
            let (step, last_end) = self.patch_chunk(d, bounds, edge, max);
            let mut consumed = step.emitted_to.min(n);
            if carry {
                if step.count > 0 && consumed > flush_min {
                    consumed = skip_trailing_cont(d, consumed);
                }
                work.prev_word = if step.count > 0 && last_end >= flush_min {
                    is_ident(self.needle.text[m - 1])
                } else {
                    before
                };
            }
            return StreamRes::passed(step.count, consumed);
        }
        let step = self.replace_chunk(d, bounds, edge, max, &mut work.hits, &mut work.buf);
        let mut consumed = step.emitted_to.min(n);
        if carry {
            if step.count > 0 && consumed > flush_min {
                let end = skip_trailing_cont(d, consumed);
                work.buf.push(&d[consumed..end]);
                consumed = end;
            }
            work.prev_word = is_word_at_prev(d, consumed);
        }
        StreamRes::written(step.count, consumed)
    }
}

/// Collects the starts of matches that `accept(start, end)` lets pass.
#[inline(always)]
fn collect(
    needle: &Needle,
    d: &[u8],
    starts: usize,
    max: u64,
    hits: &mut Vec<usize>,
    accept: impl Fn(usize, usize) -> bool,
) {
    hits.clear();
    needle.walk(d, 0, starts, |_, c| {
        let end = c + needle.len();
        if !accept(c, end) {
            return Some(c + 1);
        }
        hits.push(c);
        (hits.len() as u64 != max).then_some(end)
    });
}

fn to_spans(hits: &[usize], m: usize) -> Vec<Span> {
    let span = |&lo: &usize| Span { lo, hi: lo + m };
    hits.iter().map(span).collect()
}

fn emit_hits(d: &[u8], end: usize, m: usize, repl: &[u8], hits: &[usize], out: &mut Buf) {
    let need = end - hits.len() * m + hits.len() * repl.len();
    if need <= FAST_SPARE_LIMIT && repl.len() <= 32 {
        let (dst, repl) = (out.room(need), Padded::new(repl));
        let (mut at, mut op) = (0, 0);
        for &hit in hits {
            op = copy_wild(dst, op, d, at, hit - at);
            op = repl.emit(dst, op);
            at = hit + m;
        }
        op = copy_wild(dst, op, d, at, end - at);
        out.filled(op);
        return;
    }
    out.clear();
    out.reserve(need);
    let mut at = 0;
    for &hit in hits {
        out.push(&d[at..hit]);
        out.push(repl);
        at = hit + m;
    }
    out.push(&d[at..end]);
}

/// Copies `d[..starts]` without one byte value, whose first use is at `hit`.
fn fast_byte_delete_out(
    d: &[u8],
    starts: usize,
    hit: usize,
    needle: &Needle,
    dst: &mut [u8],
) -> (ChunkStep, usize) {
    let (byte, fold) = (needle.bytes[0], needle.folds[0]);
    dst[..hit].copy_from_slice(&d[..hit]);
    let (mut at, mut op) = (hit, hit);
    while let Some(b) = simd::block(&d[..starts], at) {
        let drop = simd::pair(b, b, [byte; 2], [fold; 2]);
        if drop == 0 {
            dst[op..op + 64].copy_from_slice(b);
            op += 64;
        } else {
            op = simd::delete(b, drop, dst, op);
        }
        at += 64;
    }
    for &b in &d[at..starts] {
        dst[op] = b;
        op += usize::from(b | fold != byte);
    }
    let step = ChunkStep {
        count: (starts - op) as u64,
        emitted_to: starts,
    };
    (step, op)
}

/// Inserts `repl` before every character and at the end. With `apply` off only the places are
/// collected.
#[cold]
pub fn replace_empty_needle(
    d: &[u8],
    repl: &[u8],
    max: u64,
    out: Option<&mut Buf>,
    spans: &mut Vec<Span>,
) -> u64 {
    let (mut at, mut count) = (0, 0);
    let next = |at: usize| {
        if d[at].is_ascii() {
            at + 1
        } else {
            at + utf8_step(d, at).unwrap_or(1)
        }
    };
    let Some(out) = out else {
        while max == 0 || count < max {
            spans.push(Span { lo: at, hi: at });
            count += 1;
            if at >= d.len() {
                break;
            }
            at = next(at);
        }
        return count;
    };
    if max == 0 && repl.len() <= 32 && d.len() <= 1 << 20 {
        let (dst, repl) = (
            out.room(d.len() + (d.len() + 1) * repl.len()),
            Padded::new(repl),
        );
        let mut op = repl.emit(dst, 0);
        count = 1;
        while at < d.len() {
            let end = next(at);
            dst[op..op + end - at].copy_from_slice(&d[at..end]);
            op = repl.emit(dst, op + end - at);
            at = end;
            count += 1;
        }
        out.filled(op);
        return count;
    }
    out.clear();
    let places = if max > 0 { max as usize } else { usize::MAX }.min(d.len() + 1);
    out.reserve(d.len() + repl.len() * if repl.len() <= 32 { places } else { 4 });
    loop {
        if max > 0 && count >= max {
            out.push(&d[at..]);
            break;
        }
        out.push(repl);
        count += 1;
        if at >= d.len() {
            break;
        }
        let end = next(at);
        out.push(&d[at..end]);
        at = end;
    }
    count
}

fn skip_trailing_cont(d: &[u8], pos: usize) -> usize {
    let rest = d[pos..].iter().take(3);
    pos + rest.take_while(|b| **b & 0xc0 == 0x80).count()
}

impl Bounds {
    /// Everything: no input follows `n` bytes.
    pub fn whole(n: usize, m: usize) -> Self {
        Self {
            starts: starts_in(n, m),
            flush_min: n,
        }
    }
}

/// Holds back what a match, or a character next to a word, may still need.
fn fixed_chunk_bounds(d: &[u8], eof: bool, m: usize, whole_word: bool) -> Bounds {
    if eof {
        return Bounds::whole(d.len(), m);
    }
    let tail = if whole_word { m + 3 } else { m - 1 };
    let mut flush_min = d.len().saturating_sub(tail);
    let mut back = 0;
    while whole_word && flush_min > 0 && back < 3 && d[flush_min] & 0xc0 == 0x80 {
        flush_min -= 1;
        back += 1;
    }
    Bounds {
        starts: flush_min,
        flush_min,
    }
}

/// Whether the text holds `ſ` (U+017F) or `K` (U+212A), the only characters outside ASCII that
/// fold to an ASCII letter.
pub fn has_ks_utf8(d: &[u8]) -> bool {
    memchr::memchr2_iter(0xc5, 0xe2, d)
        .any(|p| d[p..].starts_with(b"\xc5\xbf") || d[p..].starts_with(b"\xe2\x84\xaa"))
}

impl LineLit {
    fn collect_hits(&self, d: &[u8], max: u64, hits: &mut Vec<usize>) {
        let starts = starts_in(d.len(), self.needle.len());
        collect(&self.needle, d, starts, max, hits, |c, end| {
            (!self.start || c == 0 || d[c - 1] == b'\n')
                && (!self.end || end == d.len() || d[end] == b'\n')
        });
    }

    pub fn patch(&self, d: &mut [u8], max: u64, hits: &mut Vec<usize>) -> Option<u64> {
        (self.repl.len() == self.needle.len()).then(|| {
            self.collect_hits(d, max, hits);
            let patch = Patch::new(&self.repl);
            hits.iter().for_each(|c| patch.store(d, *c));
            hits.len() as u64
        })
    }

    pub fn replace_into(&self, d: &[u8], max: u64, hits: &mut Vec<usize>, out: &mut Buf) -> u64 {
        self.collect_hits(d, max, hits);
        if !hits.is_empty() {
            emit_hits(d, d.len(), self.needle.len(), &self.repl, hits, out);
        }
        hits.len() as u64
    }

    pub fn spans(&self, d: &[u8], max: u64) -> Vec<Span> {
        let mut hits = vec![];
        self.collect_hits(d, max, &mut hits);
        to_spans(&hits, self.needle.len())
    }
}
