//! Validating scans over raw JSON text, and the duplicate-name table they share.
use super::doc::Member;
use super::plan::{Edge, FastPlan, TrieNode};
use crate::json;
use std::cmp::Ordering;

/// How deep the byte-level paths follow containers before the general parser takes over.
pub const MAX_DEPTH: usize = 128;

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn of(self, d: &[u8]) -> &[u8] {
        &d[self.start..self.end]
    }
    /// The text of a string without its quotes.
    pub fn body(self, d: &[u8]) -> &[u8] {
        &d[self.start + 1..self.end - 1]
    }
}

/// What one walk over an object has found.
#[derive(Clone, Copy)]
pub struct Walk {
    /// One bit per captured slot.
    pub present: u64,
    /// The slots that hold a scalar without escapes.
    pub plain: u64,
    /// The text is already in its compact form.
    pub clean: bool,
    /// No name repeats so far.
    pub unique: bool,
}

pub const WALK: Walk = Walk {
    present: 0,
    plain: 0,
    clean: true,
    unique: true,
};

/// What a walk has to find out besides validity.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Track {
    Ignore,
    /// Only whether names repeat.
    Names,
    Clean,
}

pub fn digit(c: u8) -> bool {
    c.is_ascii_digit()
}

/// The offset of the first string stop in a block: a quote, a backslash, a control byte, or a
/// byte above 127.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn block_stop(b: &[u8; 16]) -> Option<usize> {
    use std::arch::aarch64::*;
    // SAFETY: NEON is part of the aarch64 baseline, and `b` holds the 16 bytes that are loaded.
    let mask = unsafe {
        let x = vld1q_u8(b.as_ptr());
        let odd = vcgeq_u8(vsubq_u8(x, vdupq_n_u8(32)), vdupq_n_u8(96));
        let hit = vorrq_u8(
            odd,
            vorrq_u8(
                vceqq_u8(x, vdupq_n_u8(b'"')),
                vceqq_u8(x, vdupq_n_u8(b'\\')),
            ),
        );
        vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(
            hit,
        ))))
    };
    (mask != 0).then(|| mask.trailing_zeros() as usize / 4)
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn block_stop(b: &[u8; 16]) -> Option<usize> {
    use std::arch::x86_64::*;
    // SAFETY: SSE2 is part of the x86-64 baseline, and `b` holds the 16 bytes that are loaded.
    let mask = unsafe {
        let x = _mm_loadu_si128(b.as_ptr().cast());
        // As signed bytes, both control bytes and bytes above 127 are below 32.
        let odd = _mm_cmplt_epi8(x, _mm_set1_epi8(32));
        let quote = _mm_cmpeq_epi8(x, _mm_set1_epi8(b'"' as i8));
        let slash = _mm_cmpeq_epi8(x, _mm_set1_epi8(b'\\' as i8));
        _mm_movemask_epi8(_mm_or_si128(odd, _mm_or_si128(quote, slash)))
    };
    (mask != 0).then(|| mask.trailing_zeros() as usize)
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
#[inline(always)]
fn block_stop(b: &[u8; 16]) -> Option<usize> {
    b.iter().position(|c| is_stop(*c))
}

fn is_stop(c: u8) -> bool {
    c.wrapping_sub(32) >= 96 || c == b'"' || c == b'\\'
}

#[inline(always)]
pub fn stop_at(d: &[u8], mut i: usize) -> usize {
    while let Some(Ok(b)) = d.get(i..i + 16).map(<&[u8; 16]>::try_from) {
        if let Some(n) = block_stop(b) {
            return i + n;
        }
        i += 16;
    }
    while i < d.len() && !is_stop(d[i]) {
        i += 1;
    }
    i
}

#[inline(always)]
pub fn skip_ws(d: &[u8], i: usize) -> usize {
    if d.get(i).is_some_and(|c| *c > 32) {
        return i;
    }
    skip_ws_run(d, i)
}

fn skip_ws_run(d: &[u8], mut i: usize) -> usize {
    while d.get(i).is_some_and(|c| json::is_ws(*c)) {
        i += 1;
    }
    i
}

/// `skip_ws` that also notes whether there was any.
#[inline(always)]
pub fn skip_ws_track(d: &[u8], i: usize, clean: &mut bool) -> usize {
    if d.get(i).is_some_and(|c| *c > 32) {
        return i;
    }
    let next = skip_ws_run(d, i);
    *clean &= next == i;
    next
}

/// The end of the string at `i`, and whether it holds a backslash. Bad escapes, unpaired
/// surrogates, control bytes, and invalid UTF-8 are refused.
#[inline(always)]
pub fn skip_str(d: &[u8], i: usize) -> Option<(usize, bool)> {
    if d.get(i) != Some(&b'"') {
        return None;
    }
    let stop = stop_at(d, i + 1);
    if d.get(stop) == Some(&b'"') {
        return Some((stop + 1, false));
    }
    skip_str_slow(d, i, stop)
}

#[cold]
fn skip_str_slow(d: &[u8], start: usize, mut i: usize) -> Option<(usize, bool)> {
    let mut escaped = false;
    let mut wide = false;
    loop {
        match *d.get(i)? {
            b'"' => break,
            b'\\' => {
                escaped = true;
                if d.get(i + 1).is_some_and(|c| *c != b'u') {
                    if !json::is_short(d[i + 1]) && d[i + 1] != b'/' {
                        return None;
                    }
                    i += 2;
                } else {
                    i = unicode_escape(d, i)?.1;
                }
            }
            c if c >= 128 => {
                wide = true;
                while d.get(i).is_some_and(|c| *c >= 128) {
                    i += 1;
                }
            }
            _ => return None,
        }
        i = stop_at(d, i);
    }
    if wide {
        std::str::from_utf8(&d[start..i]).ok()?;
    }
    Some((i + 1, escaped))
}

/// The character that the `\u` escape at `i` stands for, and the offset after it.
pub fn unicode_escape(d: &[u8], i: usize) -> Option<(char, usize)> {
    let hex = |at: usize| {
        let b = d.get(at..at + 4)?;
        b.iter()
            .try_fold(0u32, |a, c| Some(a * 16 + char::from(*c).to_digit(16)?))
    };
    let hi = hex(i + 2)?;
    if !(0xd800..0xdc00).contains(&hi) {
        return Some((char::from_u32(hi)?, i + 6));
    }
    if d.get(i + 6..i + 8) != Some(b"\\u") {
        return None;
    }
    let lo = hex(i + 8).filter(|l| (0xdc00..0xe000).contains(l))?;
    let c = 0x10000 + ((hi - 0xd800) << 10) + (lo - 0xdc00);
    Some((char::from_u32(c)?, i + 12))
}

/// Decodes the body of a string that `skip_str` accepted.
pub fn decode_body(d: &[u8], out: &mut Vec<u8>) {
    let mut i = 0;
    while let Some(n) = memchr::memchr(b'\\', &d[i..]) {
        out.extend_from_slice(&d[i..i + n]);
        i += n;
        i = match json::escape(&d[i + 1..], out) {
            Ok(used) => i + 1 + used,
            Err(_) => i + 1,
        };
    }
    out.extend_from_slice(&d[i..]);
}

fn body_eq(d: &[u8], a: Span, escaped: bool, want: &[u8]) -> bool {
    if !escaped {
        return a.of(d) == want;
    }
    let mut own = vec![];
    decode_body(a.of(d), &mut own);
    own == want
}

pub fn cmp_body(d: &[u8], a: Span, escaped: bool, want: &[u8]) -> Ordering {
    if !escaped {
        return a.of(d).cmp(want);
    }
    let mut own = vec![];
    decode_body(a.of(d), &mut own);
    own.as_slice().cmp(want)
}

/// Up to eight bytes at `at`, little-endian, with the rest zero.
#[inline(always)]
pub fn load_name(d: &[u8], at: usize, n: usize) -> u64 {
    if let Some(Ok(w)) = d.get(at..at + 8).map(<[u8; 8]>::try_from) {
        let w = u64::from_le_bytes(w);
        return if n >= 8 { w } else { w & ((1 << (n * 8)) - 1) };
    }
    let mut w = [0; 8];
    let n = n.min(8);
    w[..n].copy_from_slice(&d[at..at + n]);
    u64::from_le_bytes(w)
}

const FEW: usize = 32;
const SEED: u64 = 0x9e37_79b9_7f4a_7c15;
const MIX: u64 = 0xbf58_476d_1ce4_e5b9;
const MIX2: u64 = 0x94d0_49bb_1331_11eb;

#[inline(always)]
fn hash(d: &[u8], at: usize, end: usize) -> u64 {
    let n = end - at;
    if n > 8 || n == 0 {
        return hash_long(d, at, end);
    }
    let h = (load_name(d, at, n) ^ (n as u64).wrapping_mul(SEED)).wrapping_mul(MIX);
    h ^ (h >> 27)
}

fn hash_long(d: &[u8], at: usize, end: usize) -> u64 {
    let n = end - at;
    let seed = (n as u64).wrapping_mul(SEED);
    if n == 0 {
        return MIX;
    }
    let h = if n <= 16 {
        let a = (load_name(d, at, 8) ^ seed).wrapping_mul(MIX);
        a ^ load_name(d, end - 8, 8).wrapping_mul(MIX2)
    } else {
        d[at..end].chunks(8).fold(seed ^ MIX2, |h, c| {
            (h ^ load_name(c, 0, c.len())).wrapping_mul(MIX)
        })
    };
    h ^ (h >> 27)
}

/// Two bits of a 64-bit filter.
fn bloom(h: u64) -> u64 {
    (1 << (h & 63)) | (1 << ((h >> 6) & 63))
}

/// The names of one open object, up to `FEW` of them.
#[derive(Clone)]
struct Level {
    count: usize,
    bloom: [u64; 2],
    hash: [u64; FEW],
    name: [(usize, usize, bool); FEW],
}

/// Finds repeated names without allocating per object. An object with more than `FEW` names
/// moves to the hash table, which one open object at a time can use.
#[derive(Default)]
pub struct Dup {
    levels: Vec<Level>,
    wide: Vec<(u64, Span, bool)>,
    owner: Option<usize>,
    /// Open addressing; an entry is `(epoch, index into wide)`.
    table: Vec<(u32, u32)>,
    epoch: u32,
    /// Scratch rows for sorted output, one per depth.
    rows: Vec<Vec<Member>>,
}

impl Dup {
    pub fn row(&mut self, depth: usize) -> &mut Vec<Member> {
        if depth >= self.rows.len() {
            self.rows.resize(depth + 1, vec![]);
        }
        &mut self.rows[depth]
    }

    #[inline(always)]
    pub fn reset(&mut self) {
        self.owner = None;
    }

    #[inline(always)]
    pub fn push(&mut self, depth: usize) {
        if depth >= self.levels.len() {
            self.grow(depth);
        }
        let l = &mut self.levels[depth];
        l.count = 0;
        l.bloom = [0; 2];
    }

    #[cold]
    fn grow(&mut self, depth: usize) {
        let empty = Level {
            count: 0,
            bloom: [0; 2],
            hash: [0; FEW],
            name: [(0, 0, false); FEW],
        };
        let n = [8, 32].into_iter().find(|n| *n > depth);
        self.levels.resize(n.unwrap_or(MAX_DEPTH + 1), empty);
    }

    #[inline(always)]
    pub fn pop(&mut self, depth: usize) {
        if self.owner == Some(depth) {
            self.owner = None;
        }
    }

    /// Adds the name between the quotes; false when it repeats.
    #[inline(always)]
    pub fn add(&mut self, depth: usize, d: &[u8], at: usize, end: usize) -> bool {
        self.insert(depth, d, Span { start: at, end }, None, hash(d, at, end))
    }

    /// `add` for a name with escapes.
    #[cold]
    pub fn add_escaped(&mut self, depth: usize, d: &[u8], at: usize, end: usize) -> bool {
        let mut own = vec![];
        decode_body(&d[at..end], &mut own);
        let h = hash(&own, 0, own.len());
        self.insert(depth, d, Span { start: at, end }, Some(&own), h)
    }

    #[inline(always)]
    fn insert(&mut self, depth: usize, d: &[u8], at: Span, own: Option<&[u8]>, h: u64) -> bool {
        let l = &mut self.levels[depth];
        let n = l.count;
        if n >= FEW {
            return self.insert_wide(depth, d, at, own, h);
        }
        let m = [bloom(h), bloom(h >> 12)];
        if l.bloom[0] & m[0] == m[0] && l.bloom[1] & m[1] == m[1] && l.has(d, at, own, h) {
            return false;
        }
        l.count = n + 1;
        l.bloom[0] |= m[0];
        l.bloom[1] |= m[1];
        l.hash[n] = h;
        l.name[n] = (at.start, at.end, own.is_some());
        true
    }

    #[cold]
    fn insert_wide(
        &mut self,
        depth: usize,
        d: &[u8],
        at: Span,
        own: Option<&[u8]>,
        h: u64,
    ) -> bool {
        if self.owner != Some(depth) {
            if self.owner.is_some() {
                return false;
            }
            self.owner = Some(depth);
            let l = &self.levels[depth];
            let names = l.hash.iter().zip(&l.name);
            self.wide.clear();
            self.wide.extend(names.map(|(h, (start, end, e))| {
                let (start, end) = (*start, *end);
                (*h, Span { start, end }, *e)
            }));
            self.rehash(self.table.len().max(256));
        }
        if (self.wide.len() + 1) * 2 > self.table.len() {
            self.rehash(self.table.len() * 4);
        }
        let mask = self.table.len() - 1;
        let mut slot = h as usize & mask;
        let want = own.unwrap_or(at.of(d));
        while self.table[slot].0 == self.epoch {
            let (h2, other, e) = self.wide[self.table[slot].1 as usize];
            if h2 == h && body_eq(d, other, e, want) {
                return false;
            }
            slot = (slot + 1) & mask;
        }
        self.table[slot] = (self.epoch, self.wide.len() as u32);
        self.wide.push((h, at, own.is_some()));
        true
    }

    fn rehash(&mut self, size: usize) {
        self.table.resize(size, (0, 0));
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            self.table.fill((0, 0));
            self.epoch = 1;
        }
        let mask = size - 1;
        for (i, (h, _, _)) in self.wide.iter().enumerate() {
            let mut slot = *h as usize & mask;
            while self.table[slot].0 == self.epoch {
                slot = (slot + 1) & mask;
            }
            self.table[slot] = (self.epoch, i as u32);
        }
    }

    /// The names of the object at depth 0, in document order.
    pub fn names(&self) -> Vec<Span> {
        if self.owner == Some(0) {
            return self.wide.iter().map(|w| w.1).collect();
        }
        let l = &self.levels[0];
        let names = l.name[..l.count].iter();
        names
            .map(|(start, end, _)| Span {
                start: *start,
                end: *end,
            })
            .collect()
    }
}

impl Level {
    #[cold]
    fn has(&self, d: &[u8], at: Span, own: Option<&[u8]>, h: u64) -> bool {
        let want = own.unwrap_or(at.of(d));
        self.hash[..self.count]
            .iter()
            .zip(&self.name)
            .any(|(h2, (start, end, e))| {
                let other = Span {
                    start: *start,
                    end: *end,
                };
                *h2 == h && body_eq(d, other, *e, want)
            })
    }
}

/// Whether the text of an accepted string is already what the writer would produce.
pub fn is_canonical(body: &[u8]) -> bool {
    let mut i = 0;
    while let Some(n) = memchr::memchr2(b'\\', 127, &body[i..]) {
        i += n;
        if body[i] == 127 {
            return false;
        }
        if json::is_short(body[i + 1]) {
            i += 2;
            continue;
        }
        let Some(hex) = body.get(i + 2..i + 6).filter(|_| body[i + 1] == b'u') else {
            return false;
        };
        let lower = hex.iter().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'));
        // The writer spells only these control characters with digits.
        let digits = match unicode_escape(body, i) {
            Some((c, _)) => c == '\x7f' || (c < ' ' && !"\x08\t\n\x0c\r".contains(c)),
            None => false,
        };
        if !lower || !digits {
            return false;
        }
        i += 6;
    }
    true
}

/// Writes an accepted string the way the writer spells it, or without quotes and escapes.
pub fn push_str(out: &mut Vec<u8>, d: &[u8], at: Span, escaped: bool, raw: bool) {
    if raw {
        if escaped {
            decode_body(at.body(d), out);
        } else {
            out.extend_from_slice(at.body(d));
        }
    } else if !escaped || is_canonical(at.body(d)) {
        out.extend_from_slice(at.of(d));
    } else {
        let mut own = vec![];
        decode_body(at.body(d), &mut own);
        // `skip_str` checked the text.
        crate::write::string(out, &String::from_utf8_lossy(&own), false);
    }
}

/// Whether a number is written differently from its text: it has an exponent, or it is a tiny
/// plain fraction.
#[inline]
pub fn needs_layout(n: &[u8]) -> bool {
    if n.len() < 3 {
        return false;
    }
    let p = usize::from(n[0] == b'-');
    let tiny = n.len() - p >= 9 && n[p..].starts_with(b"0.000000");
    tiny || memchr::memchr2(b'e', b'E', &n[1..n.len() - 1]).is_some()
}

pub fn push_number(out: &mut Vec<u8>, n: &[u8]) {
    crate::num::push_literal(out, &String::from_utf8_lossy(n));
}

fn is_delim(c: u8) -> bool {
    matches!(c, b',' | b'}' | b']' | b' ' | b'\n' | b'\r' | b'\t')
}

/// The end of the scalar at `at`, which is not a string. At the end of a partial chunk it could
/// still grow, so without `eof` it needs a delimiter.
#[inline(always)]
pub fn skip_scalar(
    d: &[u8],
    at: usize,
    track: Track,
    eof: bool,
    clean: &mut bool,
) -> Option<usize> {
    let c = *d.get(at)?;
    let first = at + usize::from(c == b'-');
    if d.get(first).is_some_and(|c| (b'1'..=b'9').contains(c)) {
        let mut p = first + 1;
        while d.get(p).is_some_and(|c| digit(*c)) {
            p += 1;
        }
        match d.get(p) {
            Some(e) if is_delim(*e) => return Some(p),
            Some(b'.') if d.get(p + 1).is_some_and(|c| digit(*c)) => {
                p += 2;
                while d.get(p).is_some_and(|c| digit(*c)) {
                    p += 1;
                }
                if d.get(p).is_some_and(|c| is_delim(*c)) {
                    return Some(p);
                }
            }
            None if eof => return Some(p),
            _ => {}
        }
        return skip_scalar_slow(d, at, track, eof, clean);
    }
    let word = |w: &[u8]| {
        let end = at + w.len();
        (d.get(at..end) == Some(w) && d.get(end).is_some_and(|c| is_delim(*c))).then_some(end)
    };
    let hit = match c {
        b't' => word(b"true"),
        b'f' => word(b"false"),
        b'n' => word(b"null"),
        _ => None,
    };
    if hit.is_some() {
        return hit;
    }
    skip_scalar_slow(d, at, track, eof, clean)
}

#[cold]
fn skip_scalar_slow(
    d: &[u8],
    at: usize,
    track: Track,
    eof: bool,
    clean: &mut bool,
) -> Option<usize> {
    let run = |mut i: usize| {
        while d.get(i).is_some_and(|c| digit(*c)) {
            i += 1;
        }
        i
    };
    let rest = &d[at..];
    let word = [&b"true"[..], b"false", b"null"]
        .into_iter()
        .find(|w| rest.starts_with(w));
    let end = match word {
        Some(w) => at + w.len(),
        None => {
            let first = at + usize::from(d[at] == b'-');
            let mut i = run(first);
            if i == first || (i - first > 1 && d[first] == b'0') {
                return None;
            }
            if d.get(i) == Some(&b'.') {
                let from = i + 1;
                i = run(from);
                if i == from {
                    return None;
                }
            }
            if matches!(d.get(i), Some(b'e' | b'E')) {
                let from = i + 1 + usize::from(matches!(d.get(i + 1), Some(b'+' | b'-')));
                i = run(from);
                if i == from {
                    return None;
                }
            }
            if track == Track::Clean && needs_layout(&d[at..i]) {
                *clean = false;
            }
            i
        }
    };
    match d.get(end) {
        // An adjacent container or string starts the next document.
        Some(c) if is_delim(*c) || matches!(c, b'{' | b'[' | b'"') => Some(end),
        None if eof => Some(end),
        _ => None,
    }
}

pub fn skip_val(
    d: &[u8],
    at: usize,
    depth: usize,
    track: Track,
    st: &mut Walk,
    dup: &mut Dup,
) -> Option<usize> {
    match *d.get(at)? {
        b'"' => {
            let (end, escaped) = skip_str(d, at)?;
            st.clean &= !escaped;
            Some(end)
        }
        b'{' => skip_object(d, at, depth, track, st, dup),
        b'[' => skip_array(d, at, depth, track, st, dup),
        _ => skip_scalar(d, at, track, false, &mut st.clean),
    }
}

pub fn skip_object(
    d: &[u8],
    at: usize,
    depth: usize,
    track: Track,
    st: &mut Walk,
    dup: &mut Dup,
) -> Option<usize> {
    let names = track != Track::Ignore && st.unique;
    let end = object_members(d, at, depth, track, st, dup, names);
    if names {
        dup.pop(depth);
    }
    end
}

/// Checks a name and records it; answers the offset after its quote and whether it is escaped.
#[inline(always)]
fn name(
    d: &[u8],
    at: usize,
    depth: usize,
    track: Track,
    st: &mut Walk,
    dup: &mut Dup,
    names: bool,
) -> Option<(usize, bool)> {
    if d[at] != b'"' {
        return None;
    }
    let (end, escaped) = skip_str(d, at)?;
    st.clean &= !escaped;
    if names && st.unique {
        let new = match escaped {
            false => dup.add(depth, d, at + 1, end - 1),
            true => track == Track::Names && dup.add_escaped(depth, d, at + 1, end - 1),
        };
        st.unique = new;
        st.clean &= new;
    }
    Some((end, escaped))
}

/// Steps over `:` to the value.
#[inline(always)]
fn colon(d: &[u8], at: usize, clean: &mut bool) -> Option<usize> {
    let i = skip_ws_track(d, at, clean);
    if *d.get(i)? != b':' {
        return None;
    }
    let i = skip_ws_track(d, i + 1, clean);
    (i < d.len()).then_some(i)
}

/// After an element: the offset of the next one, or the end of the container.
#[inline(always)]
fn more(d: &[u8], at: usize, close: u8, clean: &mut bool) -> Option<Result<usize, usize>> {
    let i = skip_ws_track(d, at, clean);
    let c = *d.get(i)?;
    if c == close {
        return Some(Err(i + 1));
    }
    if c != b',' {
        return None;
    }
    let i = skip_ws_track(d, i + 1, clean);
    (i < d.len()).then_some(Ok(i))
}

fn object_members(
    d: &[u8],
    at: usize,
    depth: usize,
    track: Track,
    st: &mut Walk,
    dup: &mut Dup,
    names: bool,
) -> Option<usize> {
    if depth >= MAX_DEPTH {
        return None;
    }
    let mut i = skip_ws_track(d, at + 1, &mut st.clean);
    if *d.get(i)? == b'}' {
        return Some(i + 1);
    }
    if names {
        dup.push(depth);
    }
    loop {
        let (end, _) = name(d, i, depth, track, st, dup, names)?;
        i = colon(d, end, &mut st.clean)?;
        i = skip_val(d, i, depth + 1, track, st, dup)?;
        match more(d, i, b'}', &mut st.clean)? {
            Ok(next) => i = next,
            Err(end) => return Some(end),
        }
    }
}

pub fn skip_array(
    d: &[u8],
    at: usize,
    depth: usize,
    track: Track,
    st: &mut Walk,
    dup: &mut Dup,
) -> Option<usize> {
    if depth >= MAX_DEPTH {
        return None;
    }
    let mut i = skip_ws_track(d, at + 1, &mut st.clean);
    if *d.get(i)? == b']' {
        return Some(i + 1);
    }
    loop {
        i = skip_val(d, i, depth + 1, track, st, dup)?;
        match more(d, i, b']', &mut st.clean)? {
            Ok(next) => i = next,
            Err(end) => return Some(end),
        }
    }
}

/// `skip_val` without recursion or duplicate checks.
pub fn skip_deep(d: &[u8], at: usize, depth: usize) -> Option<usize> {
    if d.get(at) == Some(&b'"') {
        return Some(skip_str(d, at)?.0);
    }
    if !matches!(d.get(at)?, b'{' | b'[') {
        return skip_scalar(d, at, Track::Ignore, false, &mut true);
    }
    let mut kinds = Kinds::default();
    let (mut i, mut open) = (at, 0);
    // Whether the next token is a member name.
    let mut key = false;
    loop {
        if key {
            if d.get(i) != Some(&b'"') {
                return None;
            }
            i = colon(d, skip_str(d, i)?.0, &mut true)?;
        }
        match *d.get(i)? {
            b'"' => i = skip_str(d, i)?.0,
            c @ (b'{' | b'[') => {
                if depth + open >= MAX_DEPTH {
                    return None;
                }
                let next = skip_ws(d, i + 1);
                if *d.get(next)? == c + 2 {
                    i = next + 1;
                } else {
                    key = c == b'{';
                    kinds.set(open, key);
                    open += 1;
                    i = next;
                    continue;
                }
            }
            _ => i = skip_scalar(d, i, Track::Ignore, false, &mut true)?,
        }
        loop {
            if open == 0 {
                return Some(i);
            }
            key = kinds.object(open - 1);
            match more(d, i, if key { b'}' } else { b']' }, &mut true)? {
                Ok(next) => {
                    i = next;
                    break;
                }
                Err(end) => {
                    i = end;
                    open -= 1;
                }
            }
        }
    }
}

/// One bit per open container: whether it is an object.
#[derive(Clone, Copy, Default)]
pub struct Kinds(u128);

impl Kinds {
    #[inline(always)]
    pub fn set(&mut self, depth: usize, object: bool) {
        let bit = 1 << (depth & 127);
        self.0 = if object { self.0 | bit } else { self.0 & !bit };
    }
    #[inline(always)]
    pub fn object(self, depth: usize) -> bool {
        self.0 >> (depth & 127) & 1 == 1
    }
}

/// The edge for the name `d[at..end]`. The length and first-byte masks reject most other names,
/// and names of up to eight bytes compare as one word.
#[inline(always)]
fn find_edge<'a>(
    d: &[u8],
    at: usize,
    end: usize,
    plan: &'a FastPlan,
    node: &TrieNode,
) -> Option<&'a Edge> {
    let n = end - at;
    let len_ok = if n < 64 {
        node.lens >> n & 1 == 1
    } else {
        node.long
    };
    let first = if n > 0 { d[at] } else { 0 };
    if !len_ok || node.firsts >> (first & 63) & 1 == 0 {
        return None;
    }
    let edges = &plan.edges[node.edges.clone()];
    if n <= 8 {
        let word = load_name(d, at, n);
        return edges.iter().find(|e| e.name.len() == n && e.word == word);
    }
    edges.iter().find(|e| e.name.as_bytes() == &d[at..end])
}

/// Walks an object against the plan's names, checking every byte and keeping the last span of
/// each wanted value.
#[allow(clippy::too_many_arguments)]
pub fn walk_trie(
    d: &[u8],
    at: usize,
    plan: &FastPlan,
    node: usize,
    depth: usize,
    track: Track,
    slots: &mut [Span],
    st: &mut Walk,
    dup: &mut Dup,
) -> Option<usize> {
    let names = track != Track::Ignore && st.unique;
    let end = trie_members(d, at, plan, node, depth, track, slots, st, dup, names);
    if names {
        dup.pop(depth);
    }
    end
}

#[allow(clippy::too_many_arguments)]
fn trie_members(
    d: &[u8],
    at: usize,
    plan: &FastPlan,
    node: usize,
    depth: usize,
    track: Track,
    slots: &mut [Span],
    st: &mut Walk,
    dup: &mut Dup,
    names: bool,
) -> Option<usize> {
    if depth >= MAX_DEPTH || d.get(at) != Some(&b'{') {
        return None;
    }
    let node = &plan.nodes[node];
    let mut i = skip_ws_track(d, at + 1, &mut st.clean);
    if *d.get(i)? == b'}' {
        return Some(i + 1);
    }
    if names {
        dup.push(depth);
    }
    loop {
        let (end, escaped) = name(
            d,
            i,
            depth,
            if track == Track::Names {
                Track::Clean
            } else {
                track
            },
            st,
            dup,
            names,
        )?;
        let edge = if escaped {
            let mut own = vec![];
            decode_body(&d[i + 1..end - 1], &mut own);
            let edges = &plan.edges[node.edges.clone()];
            if edges.iter().any(|e| e.name.as_bytes() == own) {
                return None;
            }
            None
        } else {
            find_edge(d, i + 1, end - 1, plan, node)
        };
        let v = colon(d, end, &mut st.clean)?;
        let c = d[v];
        i = match edge {
            None => skip_val(d, v, depth + 1, track, st, dup)?,
            Some(e) => {
                let mut plain = !matches!(c, b'{' | b'[');
                let end = match e.child {
                    Some(child) => {
                        st.present &= !e.below;
                        match c {
                            b'{' => walk_trie(d, v, plan, child, depth + 1, track, slots, st, dup)?,
                            b'n' => skip_scalar(d, v, Track::Ignore, false, &mut true)?,
                            _ => return None,
                        }
                    }
                    None if c == b'"' => {
                        let (end, escaped) = skip_str(d, v)?;
                        st.clean &= !escaped;
                        plain = !escaped;
                        end
                    }
                    None => skip_val(d, v, depth + 1, track, st, dup)?,
                };
                if let Some(slot) = e.slot {
                    slots[slot] = Span { start: v, end };
                    let bit = 1 << slot;
                    st.present |= bit;
                    st.plain = if plain {
                        st.plain | bit
                    } else {
                        st.plain & !bit
                    };
                }
                end
            }
        };
        match more(d, i, b'}', &mut st.clean)? {
            Ok(next) => i = next,
            Err(end) => return Some(end),
        }
    }
}
