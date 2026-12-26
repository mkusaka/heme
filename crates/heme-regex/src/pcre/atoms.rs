//! Single-atom VM matchers (UTF-8 decoding, `PcreSet` membership, case folding, `\X`
//! grapheme clusters, anchors, word boundaries, and backreferences) for `regex_pcre.blood`.
use crate::*;

/// Decode one valid UTF-8 scalar at `hay[pos..]`, returning `(scalar, byte_width)` or `(0, 0)` on ill-formed bytes.
#[inline]
pub(crate) fn pcre_decode_utf8(hay: &[u8], pos: usize) -> (usize, usize) {
    if pos >= hay.len() {
        return (0, 0);
    }
    let b = hay[pos];
    if b < 128 {
        return (b as usize, 1);
    }
    let w = match_utf8(hay, pos);
    if w < 2 {
        return (0, 0);
    }
    let c1 = (hay[pos.wrapping_add(1)] & 63) as usize;
    let sc: usize = if w == 2 {
        (((b & 31) as usize) << 6) | c1
    } else if w == 3 {
        (((b & 15) as usize) << 12) | (c1 << 6) | (hay[pos.wrapping_add(2)] & 63) as usize
    } else {
        (((b & 7) as usize) << 18)
            | (c1 << 12)
            | (((hay[pos.wrapping_add(2)] & 63) as usize) << 6)
            | (hay[pos.wrapping_add(3)] & 63) as usize
    };
    (sc, w)
}

/// Step backward one valid UTF-8 scalar ending at `pos`, or `None` at byte 0 / ill-formed bytes.
#[inline]
pub(crate) fn pcre_prev_scalar(hay: &[u8], pos: usize) -> Option<usize> {
    if pos == 0 {
        return None;
    }
    let mut p = pos - 1;
    let mut back: usize = 0;
    while p > 0 && back < 3 && (hay[p] & 192) == 128 {
        p -= 1;
        back += 1;
    }
    let w = match_utf8(hay, p);
    if w > 0 && p + w == pos { Some(p) } else { None }
}

/// Test whether `PcreSet` holds scalar `c`.
#[inline]
pub(crate) fn pcre_set_holds(s: &PcreSet, c: usize) -> bool {
    if c < 64 {
        ((s.ascii_lo >> c) & 1) != 0
    } else if c < 128 {
        ((s.ascii_hi >> (c - 64)) & 1) != 0
    } else {
        let mut lo: usize = 0;
        let mut hi = s.wide.len();
        while lo < hi {
            let mid = (lo + hi) >> 1;
            let r = s.wide[mid];
            if c < r.lo {
                hi = mid;
            } else if c >= r.hi {
                lo = mid + 1;
            } else {
                return true;
            }
        }
        false
    }
}

/// Whether every unit `s` matches is exactly one byte: its wide ranges all lie inside the raw
/// band `PAT_RAW_BASE..PAT_RAW_END`, so a greedy repetition backtracks one byte, never one
/// decoded scalar. An ASCII-only class needs no flag: the scalar path already steps one byte.
#[inline]
pub(crate) fn pcre_set_byte_units(s: &PcreSet) -> bool {
    let n = s.wide.len();
    if n == 0 {
        return false;
    }
    s.wide[0].lo >= PAT_RAW_BASE && s.wide[n - 1].hi <= PAT_RAW_END
}

/// Width in bytes of the one unit `s` matches at `pos`: one raw byte for a byte-mode `(?-u)`
/// set (its class is the virtual code `PAT_RAW_BASE + b - 128`), else one decoded UTF-8 scalar.
/// `0` where `s` matches nothing, or where an ill-formed byte names no scalar.
#[inline(always)]
pub(crate) fn pcre_set_unit(s: &PcreSet, hay: &[u8], pos: usize) -> usize {
    if pos >= hay.len() {
        return 0;
    }
    let b = hay[pos];
    if b < 128 {
        if pcre_set_holds_ascii(s, b) { 1 } else { 0 }
    } else if s.wide.is_empty() {
        0
    } else if pcre_set_holds(s, PAT_RAW_BASE + b as usize - 128) {
        1
    } else {
        let (sc_val, w) = pcre_decode_utf8(hay, pos);
        if w > 0 && pcre_set_holds(s, sc_val) {
            w
        } else {
            0
        }
    }
}

/// Width in bytes of the one unit `s` matches ending at `pos`, mirroring `pcre_set_unit`: one raw
/// byte for a byte-mode `(?-u)` set, else the UTF-8 scalar that ends at `pos`. `0` where `s`
/// matches nothing, at byte 0, or where an ill-formed byte ends no scalar.
#[inline]
pub(crate) fn pcre_set_prev_unit(s: &PcreSet, hay: &[u8], pos: usize) -> usize {
    if pos == 0 {
        return 0;
    }
    let b = hay[pos - 1];
    if b < 128 {
        if pcre_set_holds_ascii(s, b) { 1 } else { 0 }
    } else if s.wide.is_empty() {
        0
    } else if pcre_set_holds(s, PAT_RAW_BASE + b as usize - 128) {
        1
    } else {
        match pcre_prev_scalar(hay, pos) {
            Some(prev) => {
                let (sc_val, w) = pcre_decode_utf8(hay, prev);
                if w > 0 && pcre_set_holds(s, sc_val) {
                    w
                } else {
                    0
                }
            }
            None => 0,
        }
    }
}

/// The one raw byte `s` names (`0x80..=0xFF` held as a `PAT_RAW_BASE` virtual code), else `.None`.
/// `literal_scalar` has already claimed every single ASCII or wide scalar, so this reads the raw
/// band alone: a byte-mode `\xff` becomes one `Byte` instruction this way.
pub(crate) fn pcre_raw_byte(s: &Set) -> Option<u8> {
    if s.ranges.len() != 1 {
        return None;
    }
    let r = s.ranges[0];
    if r.hi != r.lo + 1 {
        return None;
    }
    pat_raw_code_to_byte(r.lo)
}

/// Map `c` to its canonical simple case-folded scalar via sorted `folds`.
pub(crate) fn pcre_fold_scalar(folds: &[Fold], c: usize) -> usize {
    if c < 128 {
        return ascii_lower(c as u8) as usize;
    }
    let mut lo: usize = 0;
    let mut hi = folds.len();
    while lo < hi {
        let mid = (lo + hi) >> 1;
        let f = folds[mid];
        if c < f.plain {
            hi = mid;
        } else if c > f.plain {
            lo = mid + 1;
        } else {
            return f.folded;
        }
    }
    c
}

/// Advance past one UAX #29 extended grapheme cluster (`\X`) starting at `hay[pos..]`, or `Miss`
/// on EOF / ill-formed UTF-8. Under `(?-u)` a cluster is one raw byte `0x00..=0xFF`, including
/// `0x80..=0xFF`, except that a CR LF pair is one cluster. Every scalar the walk reads charges one
/// instruction, and a backtracking attempt also charges one step per `PCRE_UNIT_STEP` scalars, so
/// a `\X` over a multi-megabyte run of combining marks cannot spend unbudgeted UCD lookups;
/// `OverBudget` reports that a budget stopped the walk.
#[inline]
pub(crate) fn pcre_grapheme_end(
    hay: &[u8],
    pos: usize,
    unicode: bool,
    in_bt: bool,
    sc: &mut PcreScratch,
) -> ScanStep {
    if pos >= hay.len() {
        return ScanStep::Miss;
    }
    let b0 = hay[pos];
    if !unicode {
        if b0 == 13 && pos + 1 < hay.len() && hay[pos + 1] == 10 {
            return ScanStep::Hit { end: pos + 2 };
        }
        return ScanStep::Hit { end: pos + 1 };
    }
    if b0 < 128 {
        if b0 == 13 {
            if pos + 1 < hay.len() && hay[pos + 1] == 10 {
                return ScanStep::Hit { end: pos + 2 };
            }
            return ScanStep::Hit { end: pos + 1 };
        }
        if b0 == 10 || b0 < 32 || b0 == 127 {
            return ScanStep::Hit { end: pos + 1 };
        }
        if pos + 1 >= hay.len() || hay[pos + 1] < 128 {
            return ScanStep::Hit { end: pos + 1 };
        }
    }
    let (c0, w0) = pcre_decode_utf8(hay, pos);
    if w0 == 0 {
        return ScanStep::Miss;
    }
    let g0 = gcb_kind(c0 as u32);
    if g0 == 1 {
        if pos + 1 < hay.len() && hay[pos + 1] == 10 {
            return ScanStep::Hit { end: pos + 2 };
        }
        return ScanStep::Hit { end: pos + 1 };
    }
    if g0 == 2 || g0 == 3 {
        return ScanStep::Hit { end: pos + w0 };
    }
    let mut cur = pos + w0;
    let mut prev = g0;
    let mut ri_odd = g0 == 5;
    // UAX #29 GB11 needs exactly `ExtPict Extend* ZWJ` before an `ExtPict`, so two booleans track
    // the chain: `ep_chain` holds `ExtPict Extend*` and `ep_zwj` holds that plus a ZWJ. A second
    // ZWJ or an Extend after the ZWJ clears `ep_zwj`, and neither may be folded into one flag.
    let mut ep_chain = g0 == 14;
    let mut ep_zwj = false;
    let mut scanned: usize = 0;
    // UAX #29 GB9c: a consonant, then linkers and extenders, then another consonant is one
    // cluster, so `\X` reads a Devanagari conjunct as a single grapheme.
    let mut conj_cons = incb_kind(c0 as u32) == 1;
    let mut conj_linker = false;
    while cur < hay.len() {
        if !pcre_charge_scan(sc, scanned, in_bt) {
            return ScanStep::OverBudget;
        }
        scanned += 1;
        let (c, w) = pcre_decode_utf8(hay, cur);
        if w == 0 {
            break;
        }
        let g = gcb_kind(c as u32);
        if g == 1 || g == 2 || g == 3 {
            break;
        }
        let incb = incb_kind(c as u32);
        let keep = if incb == 1 && conj_cons && conj_linker {
            true
        } else if prev == 9 && (g == 9 || g == 10 || g == 12 || g == 13) {
            true
        } else if (prev == 12 || prev == 10) && (g == 10 || g == 11) {
            true
        } else if (prev == 13 || prev == 11) && g == 11 {
            true
        } else if g == 6 || g == 4 || g == 7 {
            true
        } else if prev == 8 {
            true
        } else if ep_zwj && g == 14 {
            true
        } else {
            prev == 5 && ri_odd && g == 5
        };
        if !keep {
            break;
        }
        if incb == 1 {
            conj_cons = true;
            conj_linker = false;
        } else if incb == 2 {
            if conj_cons {
                conj_linker = true;
            }
        } else if incb != 3 {
            conj_cons = false;
            conj_linker = false;
        }
        ep_zwj = ep_chain && g == 4;
        ep_chain = g == 14 || (ep_chain && g == 6);
        ri_odd = if g == 5 { !ri_odd } else { false };
        prev = g;
        cur += w;
    }
    ScanStep::Hit { end: cur }
}

/// Evaluate zero-width anchor `kind` at byte offset `pos` in `hay`.
pub(crate) fn pcre_check_anchor(
    kind: PcreAnchor,
    hay: &[u8],
    pos: usize,
    search_start: usize,
) -> bool {
    match kind {
        PcreAnchor::StartText => pos == 0,
        PcreAnchor::StartSearch => pos == search_start,
        PcreAnchor::EndText => pos == hay.len(),
        PcreAnchor::EndTextOptNl { crlf } => {
            pos == hay.len()
                || (pos + 1 == hay.len()
                    && ((hay[pos] == b'\n' && !(crlf && pos > 0 && hay[pos - 1] == b'\r'))
                        || (crlf && hay[pos] == b'\r')))
                || (crlf && pos + 2 == hay.len() && hay[pos] == b'\r' && hay[pos + 1] == b'\n')
        }
        PcreAnchor::StartLine => pos == 0 || hay[pos - 1] == b'\n',
        PcreAnchor::EndLine => pos == hay.len() || hay[pos] == b'\n',
        PcreAnchor::StartLineCrlf => {
            pos == 0
                || hay[pos - 1] == b'\n'
                || (hay[pos - 1] == b'\r' && (pos == hay.len() || hay[pos] != b'\n'))
        }
        PcreAnchor::EndLineCrlf => {
            pos == hay.len()
                || hay[pos] == b'\r'
                || (hay[pos] == b'\n' && (pos == 0 || hay[pos - 1] != b'\r'))
        }
    }
}

/// Fast ASCII-byte membership test on `PcreSet` (caller guarantees `b < 128`).
#[inline]
pub(crate) fn pcre_set_holds_ascii(s: &PcreSet, b: u8) -> bool {
    let c = b as usize;
    if c < 64 {
        ((s.ascii_lo >> c) & 1) != 0
    } else {
        ((s.ascii_hi >> (c - 64)) & 1) != 0
    }
}

/// Evaluate `\b` / `\B` word boundary against word set `s` at byte offset `pos`.
/// Under Unicode (`s.wide.len() > 0`), `\B` fails whenever both sides fail UTF-8 decoding (e.g.
/// inside a multi-byte scalar like `xßy` byte 2 or between two stray bytes `\x80|\x80`), matching
/// PCRE2 / `rg 16.0.0 -P`.
#[inline(always)]
pub(crate) fn pcre_check_word_bound(s: &PcreSet, negate: bool, hay: &[u8], pos: usize) -> bool {
    let unicode = !s.wide.is_empty();
    let mut left_valid = true;
    let left_word = if pos == 0 {
        false
    } else {
        let lb = hay[pos - 1];
        if lb < 128 {
            pcre_set_holds_ascii(s, lb)
        } else if !unicode {
            false
        } else {
            match pcre_prev_scalar(hay, pos) {
                Some(prev) => {
                    let (sc, w) = pcre_decode_utf8(hay, prev);
                    if w > 0 {
                        pcre_set_holds(s, sc)
                    } else {
                        left_valid = false;
                        false
                    }
                }
                None => {
                    left_valid = false;
                    false
                }
            }
        }
    };
    let mut right_valid = true;
    let right_word = if pos >= hay.len() {
        false
    } else {
        let rb = hay[pos];
        if rb < 128 {
            pcre_set_holds_ascii(s, rb)
        } else if !unicode {
            false
        } else {
            let (sc, w) = pcre_decode_utf8(hay, pos);
            if w > 0 {
                pcre_set_holds(s, sc)
            } else {
                right_valid = false;
                false
            }
        }
    };
    let bound = left_word != right_word;
    if negate {
        (!unicode || left_valid || right_valid) && !bound
    } else {
        bound
    }
}

/// Match backreference `hay[lo..hi]` at `pos`, returning the new byte offset on a hit.
///
/// Every byte or scalar compared is charged by `pcre_charge_scan`, so `(a+)(?:(?=\1)a)+z` over a
/// few thousand `a`s cannot compare its growing `\1` at every offset unbudgeted.
#[inline]
pub(crate) fn pcre_match_backref(
    m: &PcreMatcher,
    hay: &[u8],
    pos: usize,
    lo_opt: Option<usize>,
    hi_opt: Option<usize>,
    icase: bool,
    unicode: bool,
    in_bt: bool,
    sc: &mut PcreScratch,
) -> ScanStep {
    let Some(lo) = lo_opt else {
        return ScanStep::Miss;
    };
    let Some(hi) = hi_opt else {
        return ScanStep::Miss;
    };
    if hi < lo {
        return ScanStep::Miss;
    }
    let len = hi - lo;
    if !icase {
        if pos + len > hay.len() {
            return ScanStep::Miss;
        }
        for k in 0..len {
            if !pcre_charge_scan(sc, k, in_bt) {
                return ScanStep::OverBudget;
            }
            if hay[lo + k] != hay[pos + k] {
                return ScanStep::Miss;
            }
        }
        return ScanStep::Hit { end: pos + len };
    }
    if !unicode {
        if pos + len > hay.len() {
            return ScanStep::Miss;
        }
        for k in 0..len {
            if !pcre_charge_scan(sc, k, in_bt) {
                return ScanStep::OverBudget;
            }
            if ascii_lower(hay[lo + k]) != ascii_lower(hay[pos + k]) {
                return ScanStep::Miss;
            }
        }
        return ScanStep::Hit { end: pos + len };
    }
    let mut p1 = lo;
    let mut p2 = pos;
    let mut work: usize = 0;
    while p1 < hi {
        if !pcre_charge_scan(sc, work, in_bt) {
            return ScanStep::OverBudget;
        }
        work += 1;
        if p2 >= hay.len() {
            return ScanStep::Miss;
        }
        let b1 = hay[p1];
        let b2 = hay[p2];
        if b1 < 128 && b2 < 128 {
            if ascii_lower(b1) != ascii_lower(b2) {
                return ScanStep::Miss;
            }
            p1 += 1;
            p2 += 1;
        } else {
            let (c1, w1) = pcre_decode_utf8(hay, p1);
            let (c2, w2) = pcre_decode_utf8(hay, p2);
            if w1 == 0 || w2 == 0 || p1 + w1 > hi {
                return ScanStep::Miss;
            }
            if pcre_fold_scalar(&m.folds, c1) != pcre_fold_scalar(&m.folds, c2) {
                return ScanStep::Miss;
            }
            p1 += w1;
            p2 += w2;
        }
    }
    ScanStep::Hit { end: p2 }
}

/// Charge one scanned unit (a `\X` cluster scalar or a backreference comparison) and report
/// whether the scan may go on. Every unit costs one instruction, and a live backtracking attempt
/// also pays one step per `PCRE_UNIT_STEP` units.
#[inline]
pub(crate) fn pcre_charge_scan(sc: &mut PcreScratch, work: usize, in_bt: bool) -> bool {
    sc.insns += 1;
    if sc.insns >= PCRE_INSN_BUDGET {
        return false;
    }
    if in_bt && (work & PCRE_UNIT_MASK) == PCRE_UNIT_MASK {
        sc.steps += 1;
        if sc.steps >= PCRE_STEP_BUDGET {
            return false;
        }
    }
    true
}
