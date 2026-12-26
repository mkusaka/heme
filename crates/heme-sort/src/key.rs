//! Which bytes of a record a key covers: GNU's `begfield` and `limfield`.
use crate::cli::{Flags, Key};
use crate::simd;

/// GNU's blank class: `\v`, `\f` and `\r` are not blank.
#[inline(always)]
pub fn is_blank(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n')
}

pub fn skip_blanks(s: &[u8]) -> &[u8] {
    let n = s.iter().take_while(|b| is_blank(**b)).count();
    &s[n..]
}

/// The first non-blank position in `data[at..eol]`.
#[inline(always)]
pub fn after_blanks(data: &[u8], mut at: usize, eol: usize) -> usize {
    while at < eol && is_blank(data[at]) {
        at += 1;
    }
    at
}

const fn filter_table(dictionary: bool, fold: bool) -> [u8; 256] {
    let mut table = [0; 256];
    let mut i = 0;
    while i < 256 {
        let b = i as u8;
        let keep = if dictionary {
            matches!(b, b' ' | b'\t' | b'\n') || b.is_ascii_alphanumeric()
        } else {
            matches!(b, 32..=126)
        };
        if keep {
            table[i] = if fold { b.to_ascii_uppercase() } else { b };
        }
        i += 1;
    }
    table
}

/// What `-d` (first) or `-i` make of each byte, without and with `-f`. Zero
/// means dropped, which both options do to a NUL.
static FILTERS: [[[u8; 256]; 2]; 2] = [
    [filter_table(true, false), filter_table(true, true)],
    [filter_table(false, false), filter_table(false, true)],
];

/// The table for flags with `-d` or `-i`.
#[inline]
pub fn filter(f: Flags) -> &'static [u8; 256] {
    &FILTERS[usize::from(!f.dictionary)][usize::from(f.fold)]
}

/// The bytes that `-d`, `-i` and `-f` leave of `s`.
pub fn normalize(s: &[u8], f: Flags, out: &mut Vec<u8>) {
    out.clear();
    if f.filters() {
        let table = filter(f);
        out.extend(s.iter().map(|b| table[usize::from(*b)]).filter(|b| *b != 0));
    } else {
        out.extend(s.iter().map(u8::to_ascii_uppercase));
    }
}

/// Calls `f` with the bytes that `-d`, `-i` and `-f` leave of `s`. Only fields of
/// more than 128 bytes allocate.
#[inline]
pub fn with_normalized<T>(s: &[u8], flags: Flags, f: impl FnOnce(&[u8]) -> T) -> T {
    let mut short = [0; 128];
    if s.len() > short.len() {
        let mut long = Vec::with_capacity(s.len());
        normalize(s, flags, &mut long);
        return f(&long);
    }
    let table = flags.filters().then(|| filter(flags));
    let mut n = 0;
    for b in s {
        let b = match table {
            Some(table) => table[usize::from(*b)],
            None => b.to_ascii_uppercase(),
        };
        short[n] = b;
        n += usize::from(b != 0 || table.is_none());
    }
    f(&short[..n])
}

/// `at` advanced past `count` separators; stops at `eol`.
#[inline]
fn skip_seps(data: &[u8], mut at: usize, eol: usize, count: usize, sep: u8) -> usize {
    for _ in 0..count {
        if at >= eol {
            break;
        }
        at = (simd::find(data, at, eol, sep) + 1).min(eol);
    }
    at
}

/// `at` advanced past `count` fields, each a run of blanks and then of others.
#[inline]
fn skip_blank_fields(data: &[u8], mut at: usize, eol: usize, count: usize) -> usize {
    for _ in 0..count {
        if at >= eol {
            break;
        }
        at = after_blanks(data, at, eol);
        while at < eol && !is_blank(data[at]) {
            at += 1;
        }
    }
    at
}

pub type Span = (usize, usize);

impl Key {
    /// `-t SEP -kF,F` without offsets or `-b`: two separator searches suffice.
    #[inline]
    pub fn is_sep_field(&self, sep: Option<u8>) -> bool {
        sep.is_some() && self.is_whole_field() && !self.flags.blanks_start
    }

    /// `-kF,F` without `-t` and offsets.
    #[inline]
    pub fn is_blank_field(&self, sep: Option<u8>) -> bool {
        sep.is_none() && self.is_whole_field()
    }

    fn is_whole_field(&self) -> bool {
        self.start_field == self.end_field && self.start_char <= 1 && self.end_char == 0
    }
}

/// The range that `key` selects in the record `data[lo..eol]`, clamped to it.
pub fn extract(data: &[u8], lo: usize, eol: usize, key: &Key, sep: Option<u8>) -> Span {
    if let Some(s) = sep
        && key.is_sep_field(sep)
    {
        return sep_field(data, lo, eol, key.start_field, s);
    }
    if key.is_blank_field(sep) {
        return blank_field(data, lo, eol, key.start_field, key.flags.blanks_start);
    }
    let skip = |from: usize, n: usize| match sep {
        Some(s) => skip_seps(data, from, eol, n, s),
        None => skip_blank_fields(data, from, eol, n),
    };
    let first = key.start_field - 1;
    let field = skip(lo, first);
    let mut start = field;
    if key.flags.blanks_start {
        start = after_blanks(data, start, eol);
    }
    start = start
        .saturating_add(key.start_char.saturating_sub(1))
        .min(eol);
    let end = if key.end_field == 0 {
        eol
    } else if key.end_char == 0 {
        // Continue from the start field when the end does not precede it.
        let (from, done) = if key.end_field > first {
            (field, first)
        } else {
            (lo, 0)
        };
        match sep {
            Some(s) => simd::find(data, skip(from, key.end_field - 1 - done), eol, s),
            None => skip(from, key.end_field - done),
        }
    } else {
        let mut at = skip(lo, key.end_field - 1);
        if key.flags.blanks_end {
            at = after_blanks(data, at, eol);
        }
        at.saturating_add(key.end_char).min(eol)
    };
    (start, end.max(start))
}

/// Set in a stored 32-byte mask that was really loaded.
pub const LOADED: u64 = 1 << 32;

/// Separator mask of the 32 bytes at `lo`, or 0 when fewer remain in `data`.
#[inline(always)]
pub fn sep_mask(data: &[u8], lo: usize, sep: u8) -> u64 {
    match data.get(lo..).and_then(|s| s.first_chunk()) {
        Some(b) => u64::from(simd::eq32(b, sep)) | LOADED,
        None => 0,
    }
}

/// Blank mask of the 32 bytes at `lo`, or 0 when fewer remain in `data`.
#[inline(always)]
pub fn blank_mask(data: &[u8], lo: usize) -> u64 {
    match data.get(lo..).and_then(|s| s.first_chunk()) {
        Some(b) => u64::from(simd::blank32(b)) | LOADED,
        None => 0,
    }
}

/// Field `n` (1..=4) from a separator mask, unless it may reach further.
#[inline(always)]
pub fn decode_sep(lo: usize, eol: usize, n: usize, mask: u64) -> Option<Span> {
    if mask == 0 || n > 4 {
        return None;
    }
    let len = eol - lo;
    let short = len < 32;
    let mut m = mask as u32;
    if short {
        m &= (1 << len) - 1;
    }
    let mut start = lo;
    for _ in 1..n {
        if m == 0 {
            return short.then_some((eol, eol));
        }
        start = lo + m.trailing_zeros() as usize + 1;
        m &= m - 1;
    }
    if m != 0 {
        Some((start, lo + m.trailing_zeros() as usize))
    } else {
        short.then_some((start, eol))
    }
}

/// Field `n` of a `-t` record from a mask of its first bytes.
#[inline(always)]
pub fn sep_field_at(data: &[u8], lo: usize, eol: usize, n: usize, sep: u8, mask: u64) -> Span {
    decode_sep(lo, eol, n, mask).unwrap_or_else(|| sep_field_slow(data, lo, eol, n, sep))
}

#[inline(always)]
pub fn sep_field(data: &[u8], lo: usize, eol: usize, n: usize, sep: u8) -> Span {
    sep_field_at(data, lo, eol, n, sep, sep_mask(data, lo, sep))
}

#[cold]
pub fn sep_field_slow(data: &[u8], lo: usize, eol: usize, n: usize, sep: u8) -> Span {
    let start = skip_seps(data, lo, eol, n - 1, sep);
    (start, simd::find(data, start, eol, sep))
}

/// Field `n` (1..=4) from a blank mask, unless it may reach further.
#[inline(always)]
pub fn decode_blank(lo: usize, eol: usize, n: usize, skip: bool, mask: u64) -> Option<Span> {
    if mask == 0 || n > 4 {
        return None;
    }
    let (len, blank) = (eol - lo, mask as u32);
    let short = len < 32;
    let limit = if short { len as u32 } else { 32 };
    // The next byte at or after `p` whose bit is set in `m`; 32 if none.
    let next = |m: u32, p: u32| (m & (u32::MAX.checked_shl(p).unwrap_or(0))).trailing_zeros();
    let mut p = 0;
    for _ in 1..n {
        p = next(blank, next(!blank, p));
        if p >= limit {
            return short.then_some((eol, eol));
        }
    }
    let text = next(!blank, p);
    let end = next(blank, text);
    if text >= limit || end >= limit {
        let start = if skip { text } else { p }.min(limit);
        return short.then_some((lo + start as usize, eol));
    }
    let start = if skip { text } else { p };
    Some((lo + start as usize, lo + end as usize))
}

/// Blank-separated field `n` from a mask of the record's first bytes.
#[inline(always)]
pub fn blank_field_at(data: &[u8], lo: usize, eol: usize, n: usize, skip: bool, mask: u64) -> Span {
    decode_blank(lo, eol, n, skip, mask).unwrap_or_else(|| blank_field_slow(data, lo, eol, n, skip))
}

#[inline(always)]
pub fn blank_field(data: &[u8], lo: usize, eol: usize, n: usize, skip: bool) -> Span {
    blank_field_at(data, lo, eol, n, skip, blank_mask(data, lo))
}

#[cold]
pub fn blank_field_slow(data: &[u8], lo: usize, eol: usize, n: usize, skip: bool) -> Span {
    let field = skip_blank_fields(data, lo, eol, n - 1);
    let end = skip_blank_fields(data, field, eol, 1);
    let start = if skip {
        after_blanks(data, field, eol)
    } else {
        field
    };
    (start, end.max(start))
}

/// Value of `n` ASCII digits (1..=8) in the low bytes of `w`, all at once.
#[inline(always)]
pub fn parse8(w: u64, n: usize) -> Option<u64> {
    const LOW: u64 = 0x0F0F_0F0F_0F0F_0F0F;
    const ZEROS: u64 = 0x3030_3030_3030_3030;
    let w = if n == 8 {
        w
    } else {
        (w << (64 - 8 * n)) | (ZEROS >> (8 * n))
    };
    let digits = w & LOW;
    if w & !LOW != ZEROS || (digits + 0x0606_0606_0606_0606) & 0x1010_1010_1010_1010 != 0 {
        return None;
    }
    let pairs = digits.wrapping_mul(2561) >> 8;
    let fours = (pairs & 0x00FF_00FF_00FF_00FF).wrapping_mul(6_553_601) >> 16;
    Some((fours & 0x0000_FFFF_0000_FFFF).wrapping_mul(42_949_672_960_001) >> 32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(5_000))]

        #[test]
        fn masks_find_the_fields_that_a_scan_finds(
            line in prop::collection::vec(prop::sample::select(&b" \t\n,,abc"[..]), 0..70),
            tail in 0..80usize, n in 1..7usize, skip: bool,
        ) {
            let eol = line.len();
            let data = [&line[..], &vec![b','; tail]].concat();
            prop_assert_eq!(sep_field(&data, 0, eol, n, b','), sep_field_slow(&data, 0, eol, n, b','));
            let data = [&line[..], &vec![b' '; tail]].concat();
            prop_assert_eq!(blank_field(&data, 0, eol, n, skip), blank_field_slow(&data, 0, eol, n, skip));
        }
    }
}
