//! Unicode case-fold detection, UTF-8 scalar decoding, and `FoldNeedle` construction.
use crate::*;

/// The only ASCII bytes whose simple Unicode case-folding equivalence class crosses above 0x7F:
/// `S`/`s` <-> `ſ` (U+017F) and `K`/`k` <-> `K` (U+212A).
#[inline]
pub fn is_uni_fold_ascii(b: u8) -> bool {
    b == 115 || b == 83 || b == 107 || b == 75
}

/// Whether case-insensitive matching of `needle` can differ between ASCII and Unicode simple folding.
pub fn needs_uni_fold(needle: &[u8]) -> bool {
    for i in 0..needle.len() {
        let b = needle[i];
        if b >= 128 || is_uni_fold_ascii(b) {
            return true;
        }
    }
    false
}

/// Whether ASCII `needle` contains `s`/`S` (can fold to `ſ`, `C5 BF`) and/or `k`/`K` (`K`, `E2 84 AA`).
pub fn needle_sk_flags(needle: &[u8]) -> (bool, bool) {
    let mut has_s = false;
    let mut has_k = false;
    for i in 0..needle.len() {
        let b = needle[i];
        if b == 115 || b == 83 {
            has_s = true;
        } else if b == 107 || b == 75 {
            has_k = true;
        }
    }
    (has_s, has_k)
}

/// Next `ſ` (`C5 BF`, when `want_s`) or `K` (`E2 84 AA`, when `want_k`) in `data[from..to]`, via AVX2.
pub fn next_ascii_fold_twin_for(
    data: &[u8],
    from: usize,
    to: usize,
    want_s: bool,
    want_k: bool,
) -> usize {
    if (!want_s && !want_k) || to > data.len() {
        return if to <= data.len() { to } else { data.len() };
    }
    let mut at: usize = if from < 1 { 1 } else { from };
    while at < to {
        let p: usize = if want_s && want_k {
            find_byte2(data, at, to, 0xBF, 0xAA)
        } else if want_s {
            find_byte(data, at, to, 0xBF)
        } else {
            find_byte(data, at, to, 0xAA)
        };
        if p >= to {
            return to;
        }
        if (want_s && data[p] == 0xBF && data[p - 1] == 0xC5)
            || (want_k && data[p] == 0xAA && p >= 2 && data[p - 1] == 0x84 && data[p - 2] == 0xE2)
        {
            return p;
        }
        at = p + 1;
    }
    to
}

pub fn next_ascii_fold_twin(data: &[u8], from: usize, to: usize) -> usize {
    next_ascii_fold_twin_for(data, from, to, true, true)
}

/// Whether `data` holds `ſ` (U+017F, `C5 BF`) or `K` (U+212A, `E2 84 AA`), the only non-ASCII
/// scalars whose simple Unicode case fold is ASCII.
pub fn data_has_ascii_fold_twin(data: &[u8]) -> bool {
    next_ascii_fold_twin_for(data, 1, data.len(), true, true) < data.len()
}

/// Whether any needle in `needles` needs Unicode simple folding under `-i`.
pub fn any_needs_uni_fold(needles: &[Vec<u8>]) -> bool {
    for i in 0..needles.len() {
        if needs_uni_fold(&needles[i][..]) {
            return true;
        }
    }
    false
}

/// Whether every needle in `needles` contains only ASCII bytes.
pub fn all_needles_ascii(needles: &[Vec<u8>]) -> bool {
    for i in 0..needles.len() {
        if !is_ascii(&needles[i][..]) {
            return false;
        }
    }
    true
}

/// One decoded UTF-8 scalar and its byte width (`width == 0` when ill-formed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodedScalar {
    pub scalar: u32,
    pub width: usize,
}

/// Decode the valid UTF-8 scalar at `d[at..]`, returning `width == 0` on ill-formed bytes.
#[inline]
pub fn decode_utf8_at(d: &[u8], at: usize) -> DecodedScalar {
    let dec = match bytes::decode_utf8_at(d, at) {
        Ok(v) => v,
        Err(_) => {
            return DecodedScalar {
                scalar: 0,
                width: 0,
            };
        }
    };
    DecodedScalar {
        scalar: dec.c,
        width: dec.len,
    }
}

/// Decode the valid UTF-8 scalar ending immediately before byte `end` (`width == 0` if ill-formed).
#[inline]
pub fn decode_utf8_before(d: &[u8], end: usize) -> DecodedScalar {
    if end == 0 {
        return DecodedScalar {
            scalar: 0,
            width: 0,
        };
    }
    let last = d[end - 1];
    if last < 128 {
        return DecodedScalar {
            scalar: last as u32,
            width: 1,
        };
    }
    let mut start = end - 1;
    let mut back: usize = 0;
    while start > 0 && back < 3 && (d[start] & 192) == 128 {
        start -= 1;
        back += 1;
    }
    let dec = decode_utf8_at(d, start);
    if dec.width > 0 && start + dec.width == end {
        dec
    } else {
        DecodedScalar {
            scalar: 0,
            width: 0,
        }
    }
}

/// Simple Unicode case fold (`CaseFolding.txt` C/S) for a valid scalar `c`.
#[inline]
pub fn fold_u32(c: u32) -> u32 {
    if (65..=90).contains(&c) {
        c + 32
    } else if c < 128 {
        c
    } else if c < 1114112 && !(55296..=57343).contains(&c) {
        text::fold_char(c)
    } else {
        c
    }
}

/// Pre-folded scalar sequence for Unicode `-i` literal matching, paired with the rarest sound
/// 1- or 2-byte UTF-8 anchor (`{anchor_b0, anchor_b1}` within `[anchor_min_off..=anchor_max_off]`)
/// and, when every scalar has fixed UTF-8 width with at most one single-bit varying byte column,
/// exact masked bytes `(x | exact_mask[i]) == exact_val[i]` for zero-decode verification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldNeedle {
    pub scalars: Vec<u32>,
    pub ascii: Vec<u8>,
    pub exact_val: Vec<u8>,
    pub exact_mask: Vec<u8>,
    pub anchor_b0: u8,
    pub anchor_b1: u8,
    pub anchor_min_off: usize,
    pub anchor_max_off: usize,
    pub sec_b0: u8,
    pub sec_b1: u8,
    pub sec_off: usize,
    pub min_len: usize,
    pub pair_first: usize,
    pub pair_second: usize,
    pub has_pair: bool,
    pub has_sec: bool,
    pub has_anchor: bool,
}

pub fn anchor_byte_score(b: u8) -> usize {
    if b < 128 {
        return heme_regex::BYTE_FREQ[b as usize] as usize * 8;
    }
    if b < 192 {
        return 1;
    }
    if b == 194 || b == 195 || b == 226 {
        return 4;
    }
    2
}

pub fn fold_class_members(fc: u32, folds: &[heme_regex::Fold]) -> Vec<u32> {
    let mut out = Vec::with_capacity(4);
    out.push(fc);
    if fc < 128 {
        if (97..=122).contains(&fc) {
            out.push(fc - 32);
        }
        if fc == 115 {
            out.push(0x017F);
        }
        if fc == 107 {
            out.push(0x212A);
        }
        return out;
    }
    let key = fc as usize;
    for i in 0..folds.len() {
        let f = folds[i];
        if f.folded == key && f.plain != key {
            let p = f.plain as u32;
            let dup = 'scan: {
                for k in 0..out.len() {
                    if out[k] == p {
                        break 'scan true;
                    }
                }
                false
            };
            if !dup {
                out.push(p);
            }
        }
    }
    out
}

/// Build a `FoldNeedle` from valid UTF-8 `needle`, or `None` if `needle` is empty or ill-formed.
pub fn build_fold_needle(needle: &[u8]) -> Option<FoldNeedle> {
    if needle.is_empty() {
        return None;
    }
    let mut scalars = Vec::with_capacity(needle.len());
    let mut has_non_ascii = false;
    let mut i: usize = 0;
    while i < needle.len() {
        let dec = decode_utf8_at(needle, i);
        if dec.width == 0 {
            return None;
        }
        let fc = fold_u32(dec.scalar);
        if fc >= 128 {
            has_non_ascii = true;
        }
        scalars.push(fc);
        i += dec.width;
    }
    let folds_buf = if has_non_ascii {
        heme_regex::simple_folds()
    } else {
        Vec::new()
    };
    let folds = &folds_buf[0..folds_buf.len()];
    let mut exact_val = Vec::with_capacity(needle.len());
    let mut exact_mask = Vec::with_capacity(needle.len());
    let mut all_exact = true;
    let mut has_anchor = false;
    let mut anchor_b0: u8 = 0;
    let mut anchor_b1: u8 = 0;
    let mut anchor_min_off: usize = 0;
    let mut anchor_max_off: usize = 0;
    let mut best_score = usize::MAX;
    let mut prefix_min: usize = 0;
    let mut prefix_max: usize = 0;
    for s in 0..scalars.len() {
        let members = fold_class_members(scalars[s], folds);
        let mut min_w: usize = 4;
        let mut max_w: usize = 0;
        for m in 0..members.len() {
            let mut tmp: [u8; 4] = [0; 4];
            let w = match encode_utf8_at(&mut tmp, 0, members[m]) {
                Ok(v) => v,
                Err(_) => {
                    return None;
                }
            };
            if w < min_w {
                min_w = w;
            }
            if w > max_w {
                max_w = w;
            }
        }
        let cols: usize = if min_w == max_w { min_w } else { 1 };
        if min_w != max_w {
            all_exact = false;
        }
        let mut varying: usize = 0;
        for j in 0..cols {
            let mut cnt: usize = 0;
            let mut b0: u8 = 0;
            let mut b1: u8 = 0;
            for m in 0..members.len() {
                let mut tmp: [u8; 4] = [0; 4];
                let _w = match encode_utf8_at(&mut tmp, 0, members[m]) {
                    Ok(v) => v,
                    Err(_) => {
                        return None;
                    }
                };
                let b = tmp[j];
                if cnt == 0 {
                    b0 = b;
                    cnt = 1;
                } else if b != b0 {
                    if cnt == 1 {
                        b1 = b;
                        cnt = 2;
                    } else if b != b1 {
                        cnt = 3;
                        break;
                    }
                }
            }
            if cnt == 1 || cnt == 2 {
                let sb1: u8 = if cnt == 1 { b0 } else { b1 };
                let score =
                    anchor_byte_score(b0) + (if cnt == 2 { anchor_byte_score(b1) } else { 0 });
                let slack = prefix_max - prefix_min;
                let best_slack = anchor_max_off - anchor_min_off;
                if !has_anchor || score < best_score || (score == best_score && slack < best_slack)
                {
                    has_anchor = true;
                    anchor_b0 = b0;
                    anchor_b1 = sb1;
                    anchor_min_off = prefix_min + j;
                    anchor_max_off = prefix_max + j;
                    best_score = score;
                }
            }
            if all_exact {
                if cnt == 1 {
                    exact_val.push(b0);
                    exact_mask.push(0);
                } else if cnt == 2 {
                    let diff = b0 ^ b1;
                    if varying == 0 && (diff & (diff - 1)) == 0 {
                        exact_val.push(b0 | diff);
                        exact_mask.push(diff);
                        varying = 1;
                    } else {
                        all_exact = false;
                    }
                } else {
                    all_exact = false;
                }
            }
        }
        // For width-changing folds (e.g. `ß` C3 9F <-> `ẞ` E1 BA 9E), also evaluate the trailing
        // continuation byte `tmp[w - 1]`, which is far rarer than shared lead bytes like `0xC3`.
        if min_w != max_w && min_w >= 2 {
            let mut tcnt: usize = 0;
            let mut tb0: u8 = 0;
            let mut tb1: u8 = 0;
            for m in 0..members.len() {
                let mut tmp: [u8; 4] = [0; 4];
                let w = match encode_utf8_at(&mut tmp, 0, members[m]) {
                    Ok(v) => v,
                    Err(_) => {
                        return None;
                    }
                };
                let b = tmp[w - 1];
                if tcnt == 0 {
                    tb0 = b;
                    tcnt = 1;
                } else if b != tb0 {
                    if tcnt == 1 {
                        tb1 = b;
                        tcnt = 2;
                    } else if b != tb1 {
                        tcnt = 3;
                        break;
                    }
                }
            }
            if tcnt == 1 || tcnt == 2 {
                let sb1: u8 = if tcnt == 1 { tb0 } else { tb1 };
                let score =
                    anchor_byte_score(tb0) + (if tcnt == 2 { anchor_byte_score(tb1) } else { 0 });
                let lo_off = prefix_min + min_w - 1;
                let hi_off = prefix_max + max_w - 1;
                let slack = hi_off - lo_off;
                let best_slack = anchor_max_off - anchor_min_off;
                if !has_anchor || score < best_score || (score == best_score && slack < best_slack)
                {
                    has_anchor = true;
                    anchor_b0 = tb0;
                    anchor_b1 = sb1;
                    anchor_min_off = lo_off;
                    anchor_max_off = hi_off;
                    best_score = score;
                }
            }
        }
        prefix_min += min_w;
        prefix_max += max_w;
    }
    let min_len = prefix_min;
    let mut has_pair = false;
    let mut pair_first: usize = 0;
    let mut pair_second: usize = 0;
    let mut has_sec = false;
    let mut sec_b0: u8 = 0;
    let mut sec_b1: u8 = 0;
    let mut sec_off: usize = 0;
    if !all_exact {
        exact_val.clear();
        exact_mask.clear();
    } else if has_anchor && exact_val.len() >= 2 {
        let p = anchor_min_off;
        let pv = exact_val[p];
        let pm = exact_mask[p];
        let mut other = exact_val.len();
        let mut obest = usize::MAX;
        for q in 0..exact_val.len() {
            if q == p || (exact_val[q] == pv && exact_mask[q] == pm) {
                continue;
            }
            let qv = exact_val[q];
            let qm = exact_mask[q];
            // Deprioritize the immediate UTF-8 lead byte of a multi-byte continuation anchor
            // (`0xC2`/`0xC3` directly before `0xA9` is nearly correlated, e.g. `résumé` vs `café`).
            let corr = q + 1 == p && (128..192).contains(&pv) && (qv == 194 || qv == 195);
            let base_s = anchor_byte_score(qv)
                + (if qm != 0 {
                    anchor_byte_score(qv ^ qm)
                } else {
                    0
                });
            let sc: usize = if corr { base_s + 100000 } else { base_s };
            if sc < obest {
                obest = sc;
                other = q;
            }
        }
        if other < exact_val.len() {
            has_pair = true;
            if p < other {
                pair_first = p;
                pair_second = other;
            } else {
                pair_first = other;
                pair_second = p;
            }
            has_sec = true;
            sec_off = other;
            sec_b0 = exact_val[other];
            sec_b1 = exact_val[other] ^ exact_mask[other];
        }
    }
    // Also extract a fixed-offset secondary byte column when `all_exact` is false (e.g. Greek
    // `αθήνα`/`μόσχα` with 3-way `θ`/`μ`/`σ` fold classes whose other columns remain fixed-offset).
    if !has_sec && has_anchor && anchor_min_off == anchor_max_off {
        let mut s_min: usize = 0;
        let mut s_max: usize = 0;
        let mut sbest = usize::MAX;
        for s in 0..scalars.len() {
            let members = fold_class_members(scalars[s], folds);
            let mut min_w: usize = 4;
            let mut max_w: usize = 0;
            for m in 0..members.len() {
                let mut tmp: [u8; 4] = [0; 4];
                let w = match encode_utf8_at(&mut tmp, 0, members[m]) {
                    Ok(v) => v,
                    Err(_) => {
                        return None;
                    }
                };
                if w < min_w {
                    min_w = w;
                }
                if w > max_w {
                    max_w = w;
                }
            }
            if s_min == s_max && min_w == max_w {
                for j in 0..min_w {
                    let q = s_min + j;
                    if q == anchor_min_off {
                        continue;
                    }
                    let mut cnt: usize = 0;
                    let mut b0: u8 = 0;
                    let mut b1: u8 = 0;
                    for m in 0..members.len() {
                        let mut tmp: [u8; 4] = [0; 4];
                        let _w = match encode_utf8_at(&mut tmp, 0, members[m]) {
                            Ok(v) => v,
                            Err(_) => {
                                return None;
                            }
                        };
                        let b = tmp[j];
                        if cnt == 0 {
                            b0 = b;
                            cnt = 1;
                        } else if b != b0 {
                            if cnt == 1 {
                                b1 = b;
                                cnt = 2;
                            } else if b != b1 {
                                cnt = 3;
                                break;
                            }
                        }
                    }
                    if cnt == 1 || cnt == 2 {
                        let sb1: u8 = if cnt == 1 { b0 } else { b1 };
                        let same_pair = (b0 == anchor_b0 && sb1 == anchor_b1)
                            || (b0 == anchor_b1 && sb1 == anchor_b0);
                        if same_pair {
                            continue;
                        }
                        let corr = q + 1 == anchor_min_off
                            && (128..192).contains(&anchor_b0)
                            && (b0 == 194 || b0 == 195 || b0 == 206 || b0 == 207);
                        let base_s = anchor_byte_score(b0)
                            + (if cnt == 2 { anchor_byte_score(sb1) } else { 0 });
                        let sc: usize = if corr { base_s + 100000 } else { base_s };
                        if sc < sbest {
                            sbest = sc;
                            has_sec = true;
                            sec_off = q;
                            sec_b0 = b0;
                            sec_b1 = sb1;
                        }
                    }
                }
            }
            s_min += min_w;
            s_max += max_w;
        }
    }
    let mut ascii: Vec<u8> = Vec::new();
    if is_ascii(needle) && find_byte(needle, 0, needle.len(), NL) == needle.len() {
        for k in 0..needle.len() {
            ascii.push(needle[k]);
        }
    }
    Some(FoldNeedle {
        scalars,
        ascii,
        exact_val,
        exact_mask,
        anchor_b0,
        anchor_b1,
        anchor_min_off,
        anchor_max_off,
        sec_b0,
        sec_b1,
        sec_off,
        min_len,
        pair_first,
        pair_second,
        has_pair,
        has_sec,
        has_anchor,
    })
}
