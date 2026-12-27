//! POSIX bracket classes, character-class matching, and path-segment and leaf helpers.

use super::ClassStep;
use crate::walk::CaseMode;

/// The POSIX bracket classes of the C locale, one bit set per ASCII byte.
/// Bits 0..=13: alnum, alpha, ascii, blank, cntrl, digit, graph, lower, print, punct, space,
/// upper, word, xdigit.
#[rustfmt::skip]
pub(crate) const POSIX_LUT: [u16; 128] = [
    0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x041c, 0x0414, 0x0414, 0x0414, 0x0414, 0x0014, 0x0014,
    0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014,
    0x050c, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344,
    0x3165, 0x3165, 0x3165, 0x3165, 0x3165, 0x3165, 0x3165, 0x3165, 0x3165, 0x3165, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344,
    0x0344, 0x3947, 0x3947, 0x3947, 0x3947, 0x3947, 0x3947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947,
    0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x0344, 0x0344, 0x0344, 0x0344, 0x1344,
    0x0344, 0x31c7, 0x31c7, 0x31c7, 0x31c7, 0x31c7, 0x31c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7,
    0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x0344, 0x0344, 0x0344, 0x0344, 0x0014,
];

/// The `POSIX_LUT` bits of the class `name`, or 0 for an unknown name. Folding case widens
/// `[:lower:]` and `[:upper:]` to both; every other class is the same for both cases.
#[inline]
pub(crate) fn posix_class_mask(name: &[u8], case_mode: CaseMode) -> u16 {
    let mask: u16 = match name {
        b"alnum" => 0x0001,
        b"alpha" => 0x0002,
        b"ascii" => 0x0004,
        b"blank" => 0x0008,
        b"cntrl" => 0x0010,
        b"digit" => 0x0020,
        b"graph" => 0x0040,
        b"lower" => 0x0080,
        b"print" => 0x0100,
        b"punct" => 0x0200,
        b"space" => 0x0400,
        b"upper" => 0x0800,
        b"word" => 0x1000,
        b"xdigit" => 0x2000,
        _ => 0,
    };
    if case_mode.is_fold() && (mask == 0x0080 || mask == 0x0800) {
        0x0880
    } else {
        mask
    }
}

/// The end of the name of a `[:name:]` token whose name starts at `from`, or `None` when no `:]`
/// ends it before `pe`. The token itself ends two bytes later.
fn posix_class_end(pat: &[u8], from: usize, pe: usize) -> Option<usize> {
    let mut j = from;
    while j + 1 < pe {
        if pat[j] == b':' && pat[j + 1] == b']' {
            return Some(j);
        }
        if pat[j] == b']' {
            return None;
        }
        j += 1;
    }
    None
}

/// The index just past the `]` that closes the class at `open`, or `open + 1` when `s[open..end]`
/// does not close it. A `[:name:]` token is stepped over whole, so `[[:alpha:]]` closes at its
/// second `]`.
pub(crate) fn skip_class(s: &[u8], open: usize, end: usize) -> usize {
    let mut i = open + 1;
    if i >= end {
        return open + 1;
    }
    if s[i] == b'!' || s[i] == b'^' {
        i += 1;
    }
    let mut first = true;
    while i < end {
        if s[i] == b'['
            && i + 1 < end
            && s[i + 1] == b':'
            && let Some(name_end) = posix_class_end(s, i + 2, end)
        {
            i = name_end + 2;
            first = false;
            continue;
        }
        let b = s[i];
        if !first && b == b']' {
            return i + 1;
        }
        first = false;
        i += if b == b'\\' && i + 1 < end { 2 } else { 1 };
        // As in `match_class`: the end of a range such as `[0-[:alpha:]]` takes its `[` literally
        // and does not start a class name.
        if i + 1 < end && s[i] == b'-' && s[i + 1] != b']' {
            i += 1;
            i += if s[i] == b'\\' && i + 1 < end { 2 } else { 1 };
        }
    }
    open + 1
}

/// Whether `pat[ps..pe]` ends with an odd number of `\`, that is, with an unescaped one.
#[inline]
pub(crate) fn trailing_bs_odd(pat: &[u8], ps: usize, pe: usize) -> bool {
    let mut k = pe;
    while k > ps && pat[k - 1] == b'\\' {
        k -= 1;
    }
    (pe - k) & 1 == 1
}

/// Where the pattern segment holding `from` ends: a `/` outside a closed `[...]` class, stepping
/// over escapes of anything but `/`, or the end of the pattern.
pub(crate) fn pat_seg_end(pat: &[u8], from: usize) -> usize {
    let mut i = from;
    let n = pat.len();
    while i < n {
        match pat[i] {
            b'/' => return i,
            b'[' => i = skip_class(pat, i, n),
            b'\\' if i + 1 < n && pat[i + 1] != b'/' => i += 2,
            _ => i += 1,
        }
    }
    n
}

/// Where the last pattern segment starts, ignoring a `/` inside a closed `[...]`.
pub(crate) fn pat_leaf_start(pat: &[u8], from: usize) -> usize {
    let mut seg = from;
    let n = pat.len();
    while seg < n {
        let end = pat_seg_end(pat, seg);
        if end >= n {
            return seg;
        }
        seg = end + 1;
    }
    seg
}

#[inline]
pub(crate) fn seg_end_bytes(s: &[u8], from: usize) -> usize {
    let n = s.len();
    if from <= n && n - from >= 32 {
        return memchr::memchr(b'/', &s[from..]).map_or(n, |at| from + at);
    }
    let mut i = from;
    while i < n && s[i] != b'/' {
        i += 1;
    }
    i
}

#[inline]
pub(crate) fn byte_eq(tb: u8, pb: u8, case_mode: CaseMode) -> bool {
    if case_mode.is_fold() {
        tb.eq_ignore_ascii_case(&pb)
    } else {
        tb == pb
    }
}

#[inline]
fn in_range(tb: u8, lo: u8, hi: u8, case_mode: CaseMode) -> bool {
    if (lo..=hi).contains(&tb) {
        return true;
    }
    case_mode.is_fold() && tb.is_ascii_alphabetic() && (lo..=hi).contains(&(tb ^ 32))
}

/// Tests the `[...]` class at `open` against the byte `tb`: `[!...]`, `[^...]`, a literal leading
/// `]`, ranges, POSIX `[:alpha:]` classes, literal leading and trailing `-`, and `\` escapes. An
/// unclosed `[` is `Literal`; an inverted range such as `[z-a]` never matches.
pub(crate) fn match_class(
    pat: &[u8],
    open: usize,
    pe: usize,
    tb: u8,
    case_mode: CaseMode,
    allow_slash: bool,
) -> ClassStep {
    let mut i = open + 1;
    if i >= pe {
        return ClassStep::Literal;
    }
    let negate = pat[i] == b'!' || pat[i] == b'^';
    if negate {
        i += 1;
    }
    let mut first = true;
    let mut found = false;
    let mut bad_range = false;
    while i < pe {
        if !first && pat[i] == b']' {
            let ok = !bad_range && (allow_slash || tb != b'/') && found != negate;
            return if ok {
                ClassStep::Matched { next: i + 1 }
            } else {
                ClassStep::NoMatch
            };
        }
        first = false;
        if pat[i] == b'['
            && i + 1 < pe
            && pat[i + 1] == b':'
            && let Some(name_end) = posix_class_end(pat, i + 2, pe)
        {
            if !found && tb < 128 {
                let mask = posix_class_mask(&pat[i + 2..name_end], case_mode);
                found = POSIX_LUT[tb as usize] & mask != 0;
            }
            i = name_end + 2;
            continue;
        }
        let (lo, next) = class_byte(pat, i, pe);
        i = next;
        if i + 1 < pe && pat[i] == b'-' && pat[i + 1] != b']' {
            let (hi, next) = class_byte(pat, i + 1, pe);
            i = next;
            if lo > hi {
                bad_range = true;
            } else if in_range(tb, lo, hi, case_mode) {
                found = true;
            }
        } else if byte_eq(tb, lo, case_mode) {
            found = true;
        }
    }
    ClassStep::Literal
}

/// The class member at `i`, with a `\` escape resolved, and the index after it.
#[inline]
fn class_byte(pat: &[u8], i: usize, pe: usize) -> (u8, usize) {
    if pat[i] == b'\\' && i + 1 < pe {
        (pat[i + 1], i + 2)
    } else {
        (pat[i], i + 1)
    }
}

/// Whether the path segment `text[ts..te]` matches the pattern segment `pat[ps..pe]`: `*` is any
/// run inside it, `**` the same as one `*`, `?` one byte, `[...]` a class, `\` a literal. One star
/// is remembered and retried a byte further on a mismatch, so a segment with many stars costs the
/// pattern times the text.
#[inline]
pub(crate) fn seg_match(
    pat: &[u8],
    ps: usize,
    pe: usize,
    text: &[u8],
    ts: usize,
    te: usize,
    case_mode: CaseMode,
) -> bool {
    seg_match_impl(pat, ps, pe, text, ts, te, case_mode, false)
}

#[expect(clippy::too_many_arguments)]
pub(crate) fn seg_match_impl(
    pat: &[u8],
    ps: usize,
    pe: usize,
    text: &[u8],
    ts: usize,
    te: usize,
    case_mode: CaseMode,
    allow_slash: bool,
) -> bool {
    let fold = case_mode.is_fold();
    let mut p = ps;
    let mut t = ts;
    let mut star_next = pe + 1;
    let mut at = ts;
    loop {
        if p < pe && pat[p] == b'*' {
            p += 1;
            while p < pe && pat[p] == b'*' {
                p += 1;
            }
            if p >= pe {
                return true;
            }
            star_next = p;
            at = t;
            let next = pat[p];
            if !matches!(next, b'?' | b'[' | b'\\') {
                t = find_byte_ci(text, t, te, next, fold);
                if t >= te {
                    return false;
                }
                at = t;
                p += 1;
                t += 1;
            }
            continue;
        }
        if p < pe && t < te {
            let c = pat[p];
            let tb = text[t];
            match c {
                b'?' => {
                    p += 1;
                    t += 1;
                    continue;
                }
                b'\\' => {
                    if p + 1 >= pe {
                        return false;
                    }
                    if byte_eq(tb, pat[p + 1], case_mode) {
                        p += 2;
                        t += 1;
                        continue;
                    }
                }
                b'[' => match match_class(pat, p, pe, tb, case_mode, allow_slash) {
                    ClassStep::Matched { next } => {
                        p = next;
                        t += 1;
                        continue;
                    }
                    ClassStep::Literal if tb == b'[' => {
                        p += 1;
                        t += 1;
                        continue;
                    }
                    ClassStep::Literal | ClassStep::NoMatch => {}
                },
                _ if byte_eq(tb, c, case_mode) => {
                    p += 1;
                    t += 1;
                    continue;
                }
                _ => {}
            }
        }
        if p >= pe && t >= te {
            return true;
        }
        if star_next > pe || at >= te {
            return false;
        }
        at += 1;
        p = star_next;
        let after_star = pat[p];
        if matches!(after_star, b'?' | b'[' | b'\\') {
            t = at;
        } else {
            at = find_byte_ci(text, at, te, after_star, fold);
            if at >= te {
                return false;
            }
            t = at + 1;
            p += 1;
        }
    }
}

/// Finds `c` in `s[from..to]`, folding ASCII case when `fold` is set. A miss is `to`.
#[inline]
pub(crate) fn find_byte_ci(s: &[u8], from: usize, to: usize, c: u8, fold: bool) -> usize {
    if from >= to || to > s.len() {
        return to;
    }
    let window = &s[from..to];
    let lo = c | 32;
    let hit = if !fold || !lo.is_ascii_lowercase() {
        if window.len() >= 32 {
            memchr::memchr(c, window)
        } else {
            window.iter().position(|&b| b == c)
        }
    } else if window.len() > 16 {
        memchr::memchr2(lo, lo ^ 32, window)
    } else {
        window.iter().position(|&b| b | 32 == lo)
    };
    hit.map_or(to, |at| from + at)
}

/// Where the leaf name of `rel` starts, searching no earlier than `sub`.
#[inline]
pub(crate) fn leaf_start_bytes(rel: &[u8], sub: usize) -> usize {
    let mut k = rel.len();
    while k > sub && rel[k - 1] != b'/' {
        k -= 1;
    }
    k
}
