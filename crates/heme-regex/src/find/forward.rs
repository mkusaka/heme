//! Forward extension, dead-tail caching, and search fallback helpers for
//! `pkg/regex/match/find.blood`.
use crate::*;

/// Result of a bounded flat-DFA scan or forward extension: a matched byte offset, a definite
/// miss, or a table/budget overflow instructing the caller to fall back to the general engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FwdStep {
    NoMatch,
    Overflow,
    Match(usize),
}

#[inline(always)]
pub(crate) fn fwd_step_of(best: Option<usize>) -> FwdStep {
    match best {
        Some(pos) => FwdStep::Match(pos),
        None => FwdStep::NoMatch,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WideStep {
    pub(crate) width: usize,
    pub(crate) cls: usize,
}

/// Whether DFA state `st` (with accept mask `acc`) ends a match at byte `at`.
/// `is_un` selects `m.un.inv` vs `m.inv` only on the cold ill-formed UTF-8 branch.
#[inline]
pub(crate) fn match_accept(
    m: &Matcher,
    acc: usize,
    st: usize,
    is_un: bool,
    d: &[u8],
    at: usize,
) -> bool {
    if at >= d.len() {
        return (acc & (1usize.wrapping_shl((m.stride & 63) as u32))) != 0;
    }
    let b = d[at];
    if b < 128 {
        return (acc & (1usize.wrapping_shl((m.alphabet.ascii[b as usize] as usize & 63) as u32)))
            != 0;
    }
    let ws = match_wide_step(m, d, at);
    if ws.width != 0 {
        (acc & (1usize.wrapping_shl((ws.cls & 63) as u32))) != 0
    } else if is_un {
        inv_allows(&m.un.inv, st)
    } else {
        inv_allows(&m.inv, st)
    }
}

/// Whether the scalar before byte `pos` in raw bytes `d` puts `m` into its word-preceded lane.
/// A Unicode `\b`/`\B` reads the scalar `regex-automata`'s `decode_last` decides: walk back over
/// up to three continuation bytes and decode from the lead byte there, so `abc\x80` still has
/// `c` before it. An ASCII `\b` calls the stray byte non-word instead. `m.ill_prev_word` (`-w`
/// and a Unicode `\b{start-half}`) refuses a start beside ill-formed UTF-8, so it answers
/// word-preceded for every broken edge.
#[cold]
pub(crate) fn match_prev_word_wide(m: &Matcher, d: &[u8], pos: usize) -> bool {
    let mut p = pos.wrapping_sub(1);
    let mut back: usize = 0;
    while p > 0 && back < 3 && (d[p] & 192) == 128 {
        p = p.wrapping_sub(1);
        back = back.wrapping_add(1);
    }
    let b = d[p];
    if b < 128 {
        if p.wrapping_add(1) != pos {
            if m.ill_prev_word {
                return true;
            }
            if !m.word_uni {
                return false;
            }
        }
        ((m.word_mask
            .wrapping_shr((m.alphabet.ascii[b as usize] as usize & 63) as u32))
            & 1)
            != 0
    } else {
        let ws = match_wide_step(m, d, p);
        if ws.width == 0 || p.wrapping_add(ws.width) > pos {
            return m.ill_prev_word;
        }
        if p.wrapping_add(ws.width) != pos {
            if m.ill_prev_word {
                return true;
            }
            if !m.word_uni {
                return false;
            }
        }
        ((m.word_mask.wrapping_shr((ws.cls & 63) as u32)) & 1) != 0
    }
}

#[inline(always)]
pub(crate) fn match_prev_word_bytes(m: &Matcher, d: &[u8], pos: usize) -> bool {
    if pos == 0 || m.word_mask == 0 || pos > d.len() {
        return false;
    }
    let b = d[pos.wrapping_sub(1)];
    if b < 128 {
        return ((m
            .word_mask
            .wrapping_shr((m.alphabet.ascii[b as usize] as usize & 63) as u32))
            & 1)
            != 0;
    }
    match_prev_word_wide(m, d, pos)
}

#[cold]
pub(crate) fn align_utf8_ceil_slow(d: &[u8], from: usize) -> usize {
    assert!(from > 0 && from < d.len());
    let mut p = from - 1;
    let mut back: usize = 0;
    while p > 0 && back < 2 && (d[p] & 192) == 128 {
        p -= 1;
        back += 1;
    }
    let w = match_utf8(d, p);
    if w > from - p { p + w } else { from }
}

/// Advance `from` past an enclosing valid UTF-8 scalar when `from` lands on one of its
/// continuation bytes. Leaves scalar boundaries and stray ill-formed bytes untouched.
#[inline(always)]
pub(crate) fn align_utf8_ceil(d: &[u8], from: usize) -> usize {
    assert!(from <= d.len());
    if from == 0 || from >= d.len() || (d[from] & 192) != 128 {
        return from;
    }
    align_utf8_ceil_slow(d, from)
}

/// Byte width of the UTF-8 scalar at `d[at..]`, or 0 when ill-formed.
#[inline]
pub(crate) fn match_utf8(d: &[u8], at: usize) -> usize {
    let b = d[at];
    if b < 128 {
        return 1;
    }
    if !(194..=244).contains(&b) {
        return 0;
    }
    let width: usize = if b < 224 {
        2
    } else if b < 240 {
        3
    } else {
        4
    };
    if width > d.len().wrapping_sub(at) {
        return 0;
    }
    let c = d[at.wrapping_add(1)];
    let lo: u8 = if b == 224 {
        160
    } else if b == 240 {
        144
    } else {
        128
    };
    let hi: u8 = if b == 237 {
        159
    } else if b == 244 {
        143
    } else {
        191
    };
    if c < lo || c > hi {
        return 0;
    }
    if width >= 3 && (d[at.wrapping_add(2)] & 192) != 128 {
        return 0;
    }
    if width == 4 && (d[at.wrapping_add(3)] & 192) != 128 {
        return 0;
    }
    width
}

/// Decode and classify the non-ASCII UTF-8 scalar at `d[at..]`; `width == 0` when ill-formed.
pub(crate) fn match_wide_step(m: &Matcher, d: &[u8], at: usize) -> WideStep {
    let b0 = d[at];
    if (194..=223).contains(&b0) && at.wrapping_add(1) < d.len() {
        let b1 = d[at.wrapping_add(1)];
        if (b1 & 192) == 128 {
            if m.alphabet.pages.is_empty() {
                return WideStep {
                    width: 2,
                    cls: m.alphabet.cells[0] as usize,
                };
            }
            let sc = (((b0 & 31) as usize) << 6) | (b1 & 63) as usize;
            return WideStep {
                width: 2,
                cls: m.alphabet.cells[((m.alphabet.pages[sc >> 8] as usize) << 8) | (sc & 255)]
                    as usize,
            };
        }
    }
    let width = match_utf8(d, at);
    if width < 2 {
        if !m.alphabet.raw_ill {
            return WideStep { width: 0, cls: 0 };
        }
        if m.alphabet.pages.is_empty() {
            return WideStep {
                width: 1,
                cls: m.alphabet.cells[0] as usize,
            };
        }
        let sc = (d[at] as usize).wrapping_add(0xdc00);
        return WideStep {
            width: 1,
            cls: m.alphabet.cells[((m.alphabet.pages[sc >> 8] as usize) << 8) | (sc & 255)]
                as usize,
        };
    }
    if m.alphabet.pages.is_empty() {
        return WideStep {
            width,
            cls: m.alphabet.cells[0] as usize,
        };
    }
    let b = d[at];
    let c1 = (d[at.wrapping_add(1)] & 63) as usize;
    let sc: usize = if width == 2 {
        (((b & 31) as usize) << 6) | c1
    } else if width == 3 {
        (((b & 15) as usize) << 12) | (c1 << 6) | (d[at.wrapping_add(2)] & 63) as usize
    } else {
        (((b & 7) as usize) << 18)
            | (c1 << 12)
            | (((d[at.wrapping_add(2)] & 63) as usize) << 6)
            | (d[at.wrapping_add(3)] & 63) as usize
    };
    WideStep {
        width,
        cls: m.alphabet.cells[((m.alphabet.pages[sc >> 8] as usize) << 8) | (sc & 255)] as usize,
    }
}

/// Direct-mapped stack checkpoint cache recording `(pos, fwd_state)` pairs verified to have no
/// accepting transition at any offset `> pos`, bounding `find_all` on long speculative tails
/// (e.g. `ab([ab]*Z)?` without `Z`) with zero heap allocations. Each non-zero slot packs
/// `((pos >> ck_shift) + 1) << 24 | st` (`0` = empty; `st < 2^24`, `pos >> ck_shift < 2^40 - 1`),
/// so 1024 slots occupy 8 KiB on `find_all_dfa_cached_tail`'s cold stack frame.
pub(crate) const DEAD_CK_SLOTS: usize = 1024;

pub(crate) const DEAD_CK_MASK: usize = 1023;

pub(crate) const DEAD_CK_MIN_SHIFT: u32 = 4;

pub(crate) const DEAD_CK_MAX_SHIFT: u32 = 20;

pub(crate) const DEAD_CK_ST_BITS: usize = 24;

pub(crate) const DEAD_CK_ST_LIMIT: u32 = 1 << 24;

pub(crate) const DEAD_CK_POS_LIMIT: usize = (1 << 40) - 1;

pub(crate) const DEAD_CK_TRIGGER: usize = 512;

#[cold]
pub(crate) fn dead_tail_record(
    m: &Matcher,
    d: &[u8],
    lo: usize,
    best: usize,
    ck_shift: u32,
    dead_ck: &mut [usize],
) {
    if dead_ck.len() != DEAD_CK_SLOTS {
        return;
    }
    let trans = &m.fwd.trans[..];
    let tmask = trans.len().wrapping_sub(1);
    if trans.is_empty() || (trans.len() & tmask) != 0 {
        return;
    }
    let stride_shift = ck_shift as usize & 31;
    let stride_mask = 1usize.wrapping_shl(stride_shift as u32).wrapping_sub(1);
    let shift = m.fwd.shift as u32 & 31;
    let init: usize = if m.word_start != 1 && match_prev_word_bytes(m, d, lo) {
        m.word_start
    } else {
        1
    };
    let mut st = ((init as u32).wrapping_shl(shift as u32)) & STATE_MASK;
    let mut p = lo;
    while p < d.len() {
        if p >= best && (p & stride_mask) == 0 {
            let p_key = p.wrapping_shr(stride_shift as u32);
            if st < DEAD_CK_ST_LIMIT && p_key < DEAD_CK_POS_LIMIT {
                dead_ck[p_key & DEAD_CK_MASK] =
                    (p_key.wrapping_add(1) << DEAD_CK_ST_BITS) | st as usize;
            }
        }
        let b = d[p];
        if b < 128 {
            let e =
                trans[((st as usize).wrapping_add(m.alphabet.ascii[b as usize] as usize)) & tmask];
            if e == 0 {
                return;
            }
            st = e & STATE_MASK;
            p = p.wrapping_add(1);
        } else {
            let ws = match_wide_step(m, d, p);
            if ws.width == 0 {
                return;
            }
            let e = trans[((st as usize).wrapping_add(ws.cls)) & tmask];
            if e == 0 {
                return;
            }
            st = e & STATE_MASK;
            p = p.wrapping_add(ws.width);
        }
    }
}

/// Forward longest-match scan with stack dead-tail checkpoint pruning for `find_all`.
/// Sets `saw_dead = true` when a dead tail past `best` warrants recording into `dead_ck`.
pub(crate) fn str_fwd_longest_cached(
    m: &Matcher,
    d: &[u8],
    lo: usize,
    dead_ck: &[usize],
    ck_shift: u32,
    saw_dead: &mut bool,
) -> FwdStep {
    let trans = &m.fwd.trans[..];
    let accepts = &m.fwd.accepts[..];
    let tmask = trans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    if trans.is_empty()
        || accepts.len() < 2
        || (trans.len() & tmask) != 0
        || (accepts.len() & amask) != 0
    {
        return FwdStep::Overflow;
    }
    let shift = m.fwd.shift as u32 & 31;
    let init: usize = if m.word_start != 1 && match_prev_word_bytes(m, d, lo) {
        m.word_start
    } else {
        1
    };
    let mut best: Option<usize> = if accepts[init & amask] != 0
        && match_accept(m, accepts[init & amask], init, false, d, lo)
    {
        Some(lo)
    } else {
        None
    };
    if dead_ck.len() != DEAD_CK_SLOTS {
        let dtrans = &m.fwd.direct[..];
        let dmask = dtrans.len().wrapping_sub(1);
        if dtrans.len() >= 512 && dtrans.len() <= DIRECT_MAX_ENTRIES && (dtrans.len() & dmask) == 0
        {
            let mut dst = init << 8;
            let mut dp = lo;
            while dp < d.len() {
                let e = dtrans[dst.wrapping_add(d[dp] as usize) & dmask] as u32;
                if e < DPURE_MATCH_BIT {
                    dst = e as usize;
                    dp = dp.wrapping_add(1);
                    continue;
                }
                if e >= DDEAD_U32 {
                    if e == DDEAD_U32 {
                        break;
                    }
                    let wr = match_fwd_direct_wide(m, d, dp, dst >> 8);
                    if wr.e == 0 {
                        break;
                    }
                    dst = wr.st;
                    dp = wr.i;
                    if wr.e >= PURE_MATCH_BIT
                        && ((wr.e & PURE_MATCH_BIT) != 0
                            || match_accept(m, accepts[(dst >> 8) & amask], dst >> 8, false, d, dp))
                    {
                        best = Some(dp);
                    }
                    continue;
                }
                dst = (e & DSTATE_MASK) as usize;
                dp = dp.wrapping_add(1);
                if (e & DPURE_MATCH_BIT) != 0
                    || match_accept(m, accepts[(dst >> 8) & amask], dst >> 8, false, d, dp)
                {
                    best = Some(dp);
                }
            }
            if let Some(hi) = best {
                if dp.wrapping_sub(hi) >= DEAD_CK_TRIGGER {
                    *saw_dead = true;
                }
                return FwdStep::Match(hi);
            }
            return FwdStep::NoMatch;
        }
    }
    let mut st = ((init as u32).wrapping_shl(shift as u32)) & STATE_MASK;
    let mut p = lo;
    if dead_ck.len() == DEAD_CK_SLOTS {
        let stride_shift = ck_shift as usize & 31;
        let stride = 1usize.wrapping_shl(stride_shift as u32);
        let stride_mask = stride.wrapping_sub(1);
        while p < d.len() {
            if (p & stride_mask) == 0 {
                let p_key = p.wrapping_shr(stride_shift as u32);
                if st < DEAD_CK_ST_LIMIT && p_key < DEAD_CK_POS_LIMIT {
                    let want = (p_key.wrapping_add(1) << DEAD_CK_ST_BITS) | st as usize;
                    if dead_ck[p_key & DEAD_CK_MASK] == want {
                        return fwd_step_of(best);
                    }
                }
            }
            let b = d[p];
            if b < 128 {
                let e = trans
                    [((st as usize).wrapping_add(m.alphabet.ascii[b as usize] as usize)) & tmask];
                if e == 0 {
                    break;
                }
                p = p.wrapping_add(1);
                if e < PURE_MATCH_BIT {
                    st = e;
                    continue;
                }
                st = e & STATE_MASK;
                if (e & PURE_MATCH_BIT) != 0
                    || match_accept(
                        m,
                        accepts[st.wrapping_shr(shift as u32) as usize & amask],
                        st.wrapping_shr(shift as u32) as usize,
                        false,
                        d,
                        p,
                    )
                {
                    best = Some(p);
                }
            } else {
                let ws = match_wide_step(m, d, p);
                if ws.width == 0 {
                    break;
                }
                let e = trans[((st as usize).wrapping_add(ws.cls)) & tmask];
                if e == 0 {
                    break;
                }
                st = e & STATE_MASK;
                p = p.wrapping_add(ws.width);
                if e >= PURE_MATCH_BIT
                    && ((e & PURE_MATCH_BIT) != 0
                        || match_accept(
                            m,
                            accepts[st.wrapping_shr(shift as u32) as usize & amask],
                            st.wrapping_shr(shift as u32) as usize,
                            false,
                            d,
                            p,
                        ))
                {
                    best = Some(p);
                }
            }
        }
        let rec_thresh: usize = if stride > DEAD_CK_TRIGGER {
            stride
        } else {
            DEAD_CK_TRIGGER
        };
        if let Some(hi) = best {
            if p.wrapping_sub(hi) >= rec_thresh {
                *saw_dead = true;
            }
            return FwdStep::Match(hi);
        }
        return FwdStep::NoMatch;
    }
    while p < d.len() {
        let b = d[p];
        if b < 128 {
            let e =
                trans[((st as usize).wrapping_add(m.alphabet.ascii[b as usize] as usize)) & tmask];
            if e == 0 {
                break;
            }
            p = p.wrapping_add(1);
            if e < PURE_MATCH_BIT {
                st = e;
                continue;
            }
            st = e & STATE_MASK;
            if (e & PURE_MATCH_BIT) != 0
                || match_accept(
                    m,
                    accepts[st.wrapping_shr(shift as u32) as usize & amask],
                    st.wrapping_shr(shift as u32) as usize,
                    false,
                    d,
                    p,
                )
            {
                best = Some(p);
            }
        } else {
            let ws = match_wide_step(m, d, p);
            if ws.width == 0 {
                break;
            }
            let e = trans[((st as usize).wrapping_add(ws.cls)) & tmask];
            if e == 0 {
                break;
            }
            st = e & STATE_MASK;
            p = p.wrapping_add(ws.width);
            if e >= PURE_MATCH_BIT
                && ((e & PURE_MATCH_BIT) != 0
                    || match_accept(
                        m,
                        accepts[st.wrapping_shr(shift as u32) as usize & amask],
                        st.wrapping_shr(shift as u32) as usize,
                        false,
                        d,
                        p,
                    ))
            {
                best = Some(p);
            }
        }
    }
    if let Some(hi) = best {
        if p.wrapping_sub(hi) >= DEAD_CK_TRIGGER {
            *saw_dead = true;
        }
        return FwdStep::Match(hi);
    }
    FwdStep::NoMatch
}

/// Bounded forward verification of a single Teddy prefilter candidate `cand` (caller verified that
/// start state(s) cannot accept empty). Returns `.NoMatch` on miss, `.Match(best)` (`best > cand`)
/// on match, or `.Overflow` once speculative scanning reaches 256 bytes past the last acceptance.
pub(crate) fn teddy_pf_verify_fwd(m: &Matcher, d: &[u8], cand: usize) -> FwdStep {
    let accepts = &m.fwd.accepts[..];
    let amask = accepts.len().wrapping_sub(1);
    if accepts.len() < 2 || (accepts.len() & amask) != 0 {
        return FwdStep::Overflow;
    }
    let init: usize = if m.word_start != 1 && cand > 0 && match_prev_word_bytes(m, d, cand) {
        m.word_start
    } else {
        1
    };
    let mut best: Option<usize> = None;
    let mut spec_base = cand;
    let dtrans = &m.fwd.direct[..];
    let dmask = dtrans.len().wrapping_sub(1);
    if dtrans.len() >= 512 && dtrans.len() <= DIRECT_MAX_ENTRIES && (dtrans.len() & dmask) == 0 {
        let mut st = init << 8;
        let mut p = cand;
        while p < d.len() {
            let e = dtrans[st.wrapping_add(d[p] as usize) & dmask] as u32;
            if e < DPURE_MATCH_BIT {
                st = e as usize;
                p = p.wrapping_add(1);
                if p.wrapping_sub(spec_base) >= 256 {
                    return FwdStep::Overflow;
                }
                continue;
            }
            if e >= DDEAD_U32 {
                if e == DDEAD_U32 {
                    break;
                }
                let wr = match_fwd_direct_wide(m, d, p, st >> 8);
                if wr.e == 0 {
                    break;
                }
                st = wr.st;
                p = wr.i;
                if wr.e >= PURE_MATCH_BIT
                    && ((wr.e & PURE_MATCH_BIT) != 0
                        || match_accept(m, accepts[(st >> 8) & amask], st >> 8, false, d, p))
                {
                    best = Some(p);
                    spec_base = p;
                } else if p.wrapping_sub(spec_base) >= 256 {
                    return FwdStep::Overflow;
                }
                continue;
            }
            st = (e & DSTATE_MASK) as usize;
            p = p.wrapping_add(1);
            if (e & DPURE_MATCH_BIT) != 0
                || match_accept(m, accepts[(st >> 8) & amask], st >> 8, false, d, p)
            {
                best = Some(p);
                spec_base = p;
            } else if p.wrapping_sub(spec_base) >= 256 {
                return FwdStep::Overflow;
            }
        }
        return fwd_step_of(best);
    }
    let trans = &m.fwd.trans[..];
    let tmask = trans.len().wrapping_sub(1);
    if trans.is_empty() || (trans.len() & tmask) != 0 {
        return FwdStep::Overflow;
    }
    let shift = m.fwd.shift as u32 & 31;
    let mut st = ((init as u32).wrapping_shl(shift as u32)) & STATE_MASK;
    let mut p = cand;
    while p < d.len() {
        let b = d[p];
        if b < 128 {
            let e =
                trans[((st as usize).wrapping_add(m.alphabet.ascii[b as usize] as usize)) & tmask];
            if e == 0 {
                break;
            }
            p = p.wrapping_add(1);
            if e < PURE_MATCH_BIT {
                st = e;
                if p.wrapping_sub(spec_base) >= 256 {
                    return FwdStep::Overflow;
                }
                continue;
            }
            st = e & STATE_MASK;
            if (e & PURE_MATCH_BIT) != 0
                || match_accept(
                    m,
                    accepts[st.wrapping_shr(shift as u32) as usize & amask],
                    st.wrapping_shr(shift as u32) as usize,
                    false,
                    d,
                    p,
                )
            {
                best = Some(p);
                spec_base = p;
            } else if p.wrapping_sub(spec_base) >= 256 {
                return FwdStep::Overflow;
            }
        } else {
            let ws = match_wide_step(m, d, p);
            if ws.width == 0 {
                break;
            }
            let e = trans[((st as usize).wrapping_add(ws.cls)) & tmask];
            if e == 0 {
                break;
            }
            st = e & STATE_MASK;
            p = p.wrapping_add(ws.width);
            if e >= PURE_MATCH_BIT
                && ((e & PURE_MATCH_BIT) != 0
                    || match_accept(
                        m,
                        accepts[st.wrapping_shr(shift as u32) as usize & amask],
                        st.wrapping_shr(shift as u32) as usize,
                        false,
                        d,
                        p,
                    ))
            {
                best = Some(p);
                spec_base = p;
            } else if p.wrapping_sub(spec_base) >= 256 {
                return FwdStep::Overflow;
            }
        }
    }
    fwd_step_of(best)
}

/// Longest valid UTF-8 match end of `m.fwd` starting at `lo`, `.NoMatch` if none, or `.Overflow`.
pub(crate) fn str_fwd_longest(m: &Matcher, d: &[u8], lo: usize, budget: usize) -> FwdStep {
    let trans = &m.fwd.trans[..];
    let accepts = &m.fwd.accepts[..];
    let tmask = trans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    if trans.is_empty()
        || accepts.len() < 2
        || (trans.len() & tmask) != 0
        || (accepts.len() & amask) != 0
    {
        return FwdStep::Overflow;
    }
    let shift = m.fwd.shift as u32 & 31;
    let init: usize = if m.word_start != 1 && match_prev_word_bytes(m, d, lo) {
        m.word_start
    } else {
        1
    };
    let mut best: Option<usize> = if accepts[init & amask] != 0
        && match_accept(m, accepts[init & amask], init, false, d, lo)
    {
        Some(lo)
    } else {
        None
    };
    if budget == usize::MAX {
        let dtrans = &m.fwd.direct[..];
        let dmask = dtrans.len().wrapping_sub(1);
        if dtrans.len() >= 512 && dtrans.len() <= DIRECT_MAX_ENTRIES && (dtrans.len() & dmask) == 0
        {
            let mut dst = init << 8;
            let mut dp = lo;
            while dp < d.len() {
                let e = dtrans[dst.wrapping_add(d[dp] as usize) & dmask] as u32;
                if e < DPURE_MATCH_BIT {
                    dst = e as usize;
                    dp = dp.wrapping_add(1);
                    continue;
                }
                if e >= DDEAD_U32 {
                    if e == DDEAD_U32 {
                        break;
                    }
                    let wr = match_fwd_direct_wide(m, d, dp, dst >> 8);
                    if wr.e == 0 {
                        break;
                    }
                    dst = wr.st;
                    dp = wr.i;
                    if wr.e >= PURE_MATCH_BIT
                        && ((wr.e & PURE_MATCH_BIT) != 0
                            || match_accept(m, accepts[(dst >> 8) & amask], dst >> 8, false, d, dp))
                    {
                        best = Some(dp);
                    }
                    continue;
                }
                dst = (e & DSTATE_MASK) as usize;
                dp = dp.wrapping_add(1);
                if (e & DPURE_MATCH_BIT) != 0
                    || match_accept(m, accepts[(dst >> 8) & amask], dst >> 8, false, d, dp)
                {
                    best = Some(dp);
                }
            }
            return fwd_step_of(best);
        }
    }
    let mut st = ((init as u32).wrapping_shl(shift as u32)) & STATE_MASK;
    let mut p = lo;
    if budget == usize::MAX {
        while p < d.len() {
            let b = d[p];
            if b < 128 {
                let e = trans
                    [((st as usize).wrapping_add(m.alphabet.ascii[b as usize] as usize)) & tmask];
                if e == 0 {
                    break;
                }
                p = p.wrapping_add(1);
                if e < PURE_MATCH_BIT {
                    st = e;
                    continue;
                }
                st = e & STATE_MASK;
                if (e & PURE_MATCH_BIT) != 0
                    || match_accept(
                        m,
                        accepts[st.wrapping_shr(shift as u32) as usize & amask],
                        st.wrapping_shr(shift as u32) as usize,
                        false,
                        d,
                        p,
                    )
                {
                    best = Some(p);
                }
            } else {
                let ws = match_wide_step(m, d, p);
                if ws.width == 0 {
                    break;
                }
                let e = trans[((st as usize).wrapping_add(ws.cls)) & tmask];
                if e == 0 {
                    break;
                }
                st = e & STATE_MASK;
                p = p.wrapping_add(ws.width);
                if e >= PURE_MATCH_BIT
                    && ((e & PURE_MATCH_BIT) != 0
                        || match_accept(
                            m,
                            accepts[st.wrapping_shr(shift as u32) as usize & amask],
                            st.wrapping_shr(shift as u32) as usize,
                            false,
                            d,
                            p,
                        ))
                {
                    best = Some(p);
                }
            }
        }
        return fwd_step_of(best);
    }
    let mut steps: usize = 0;
    while p < d.len() {
        if best.is_none() && steps >= budget {
            return FwdStep::Overflow;
        }
        steps = steps.wrapping_add(1);
        let b = d[p];
        if b < 128 {
            let e =
                trans[((st as usize).wrapping_add(m.alphabet.ascii[b as usize] as usize)) & tmask];
            if e == 0 {
                break;
            }
            p = p.wrapping_add(1);
            if e < PURE_MATCH_BIT {
                st = e;
                continue;
            }
            st = e & STATE_MASK;
            if (e & PURE_MATCH_BIT) != 0
                || match_accept(
                    m,
                    accepts[st.wrapping_shr(shift as u32) as usize & amask],
                    st.wrapping_shr(shift as u32) as usize,
                    false,
                    d,
                    p,
                )
            {
                best = Some(p);
            }
        } else {
            let ws = match_wide_step(m, d, p);
            if ws.width == 0 {
                break;
            }
            let e = trans[((st as usize).wrapping_add(ws.cls)) & tmask];
            if e == 0 {
                break;
            }
            st = e & STATE_MASK;
            p = p.wrapping_add(ws.width);
            if e >= PURE_MATCH_BIT
                && ((e & PURE_MATCH_BIT) != 0
                    || match_accept(
                        m,
                        accepts[st.wrapping_shr(shift as u32) as usize & amask],
                        st.wrapping_shr(shift as u32) as usize,
                        false,
                        d,
                        p,
                    ))
            {
                best = Some(p);
            }
        }
    }
    fwd_step_of(best)
}

/// Leftmost-longest valid UTF-8 match starting at or after byte `from`, moving `from` up to the
/// next scalar boundary first (a `str` is addressed in scalars).
#[inline]
pub(crate) fn search(m: &Matcher, d: &[u8], from: usize) -> Option<Span> {
    if needs_unicode_pike(m, d) {
        return pike_search(m, d, from);
    }
    search_at(m, d, from, false)
}

pub(crate) fn pike_search_with(
    m: &Matcher,
    d: &[u8],
    from: usize,
    w: &mut PikeWork,
) -> Option<Span> {
    if from > d.len() || (m.anchored && from > 0) || d.len() - from < m.prog.min_bytes {
        return None;
    }
    pike_find_first_bytes(&m.prog, &m.alphabet, w, d, from)
}

pub(crate) fn pike_search(m: &Matcher, d: &[u8], from: usize) -> Option<Span> {
    if from > d.len() || (m.anchored && from > 0) || d.len() - from < m.prog.min_bytes {
        return None;
    }
    let mut w = pike_work_for(&m.prog);
    pike_find_first_bytes(&m.prog, &m.alphabet, &mut w, d, from)
}

/// The caller has ruled out a Unicode `\B` on non-ASCII input. A raw search keeps `from`
/// even on a continuation byte, so an empty match can land there (rg's bytes mode).
pub(crate) fn search_at(m: &Matcher, d: &[u8], from: usize, raw: bool) -> Option<Span> {
    if let Some(run) = &m.prog.run {
        return run_find(
            run,
            &m.alphabet,
            d,
            from,
            if m.longest {
                RunQuery::Longest
            } else {
                RunQuery::First
            },
        );
    }
    if from > d.len() {
        return None;
    }
    if m.anchored {
        if from > 0 {
            return None;
        }
        if !m.fwd.trans.is_empty() {
            return match str_fwd_longest(m, d, 0, usize::MAX) {
                FwdStep::NoMatch => None,
                FwdStep::Overflow => bytes_search_slow(m, d, 0),
                FwdStep::Match(hi) => Some(Span { lo: 0, hi }),
            };
        }
    }
    let start: usize = if (raw && !m.alphabet.raw_ill) || m.prog.byte_mode {
        from
    } else {
        align_utf8_ceil(d, from)
    };
    if d.len() - start < m.prog.min_bytes {
        return None;
    }
    // A wide literal alternation is one Aho–Corasick pass: no DFA, no per-arm stepping.
    if !m.anchored
        && let Some(ac) = &m.wide
    {
        return ac.find_at_mode(m, d, start, m.longest);
    }
    if !m.anchored
        && !m.use_pike
        && let Some(td) = &m.teddy
    {
        if m.teddy_full {
            return td.find_longest_at(d, start).map(|mm| Span {
                lo: mm.lo,
                hi: mm.hi,
            });
        }
        if !m.fwd.trans.is_empty() && !m.un.trans.is_empty() {
            return search_fast(m, d, start);
        }
        if !m.fwd.trans.is_empty() {
            return search_teddy_fwd(m, td, d, start);
        }
    }
    if !m.anchored && !m.fwd.trans.is_empty() && !m.un.trans.is_empty() {
        return search_fast(m, d, start);
    }
    if m.use_pike {
        let mut w = pike_work_for(&m.prog);
        return if raw {
            pike_find_first_raw_bytes(&m.prog, &m.alphabet, &mut w, d, start)
        } else {
            pike_find_first_bytes(&m.prog, &m.alphabet, &mut w, d, start)
        };
    }
    if !m.fwd.trans.is_empty() {
        return search_forward_only(m, d, start);
    }
    bytes_search_slow(m, d, start)
}

/// A forward DFA can outlive its unanchored table. Try its first possible start once,
/// using the same required bytes as Pike. After a miss use a single concurrent scan.
pub(crate) fn search_forward_only(m: &Matcher, d: &[u8], from: usize) -> Option<Span> {
    if m.accepts.len() <= 64 {
        return bytes_search_fwd64(m, d, from);
    }
    if m.prog.min_bytes == 0 {
        return bytes_search_slow(m, d, from);
    }

    let lo = if inner_ready(m.prog.inner, d, from) {
        let hit = inner_find_hit(m.prog.inner, d, from);
        if hit >= d.len() {
            return None;
        }
        inner_start_floor(m.prog.inner, d, from, hit)
    } else if !matches!(m.prog.lead, LeadSkip::None) {
        lead_next(m.prog.lead, m.prog.lead_lit.as_bytes(), d, from)
    } else {
        skip_next(m.prog.skip, d, from)
    };
    if lo >= d.len() || d.len() - lo < m.prog.min_bytes {
        return None;
    }
    match str_fwd_longest(m, d, lo, usize::MAX) {
        FwdStep::Overflow => {
            return bytes_search_slow(m, d, lo);
        }
        FwdStep::Match(hi) => {
            return Some(Span { lo, hi });
        }
        FwdStep::NoMatch => {}
    }
    bytes_search_slow(m, d, lo + 1.max(match_utf8(d, lo)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LiveStart {
    pub(crate) state: usize,
    pub(crate) lo: usize,
}

/// Maintain the earliest start at each state in increasing start order. A DFA step has
/// at most one successor, so the frontier compacts in place. `seen` is stamped with the
/// exclusive byte end: a dead or sparse frontier never sweeps the rest of the table.
pub(crate) fn bytes_search_slow(m: &Matcher, d: &[u8], from: usize) -> Option<Span> {
    if from > d.len() || (m.anchored && from > 0) {
        return None;
    }
    let states = m.accepts.len();
    let mut live = vec![LiveStart { state: 0, lo: 0 }; states];
    let mut seen = vec![0; states];
    bytes_search_slow_with(m, d, from, 1, &mut live, &mut seen, false, &[0; 32], 0, &[])
}

/// `first128` is ignored when `!use_ft` (len != 128); when `use_ft`, holds pre-shifted tagged state-1 transitions for ASCII `0..128`.
pub(crate) fn bytes_search_slow_with(
    m: &Matcher,
    d: &[u8],
    from: usize,
    seen_base: usize,
    live: &mut [LiveStart],
    seen: &mut [usize],
    use_nib: bool,
    nib_lo: &[u8; 32],
    wb: u8,
    first128: &[u32],
) -> Option<Span> {
    if from > d.len() || (m.anchored && from > 0) {
        return None;
    }
    let mut count: usize = 0;
    let mut hit: Option<Span> = None;
    let mut prev_w = m.word_start != 1 && match_prev_word_bytes(m, d, from);
    let stride = m.stride;
    let next_sl = &m.next[..];
    let acc_sl = &m.accepts[..];
    let idle_ok = m.word_start == 1
        && !m.anchored
        && acc_sl.len() > 1
        && acc_sl[1] == 0
        && !inv_allows(&m.inv, 1);
    let ftrans = &m.fwd.trans[..];
    let fmask = ftrans.len().wrapping_sub(1);
    let fshift = m.fwd.shift as u32 & 31;
    let use_ft = first128.len() == 128 && !ftrans.is_empty() && (ftrans.len() & fmask) == 0;
    let lv = U8x32::from_array(*nib_lo);
    let hv = U8x32::from_array(ASCII_NIB_HI);
    let m0f = U8x32::splat(15);
    let sh4 = U8x32::splat(4);
    let z = U8x32::splat(0);
    let wbv = U8x32::splat(wb);
    let mut at = from;
    while at < d.len() {
        if idle_ok && hit.is_none() && count == 0 {
            while use_nib && d.len().wrapping_sub(at) >= 32 {
                let v = U8x32::load(d, at);
                let pm =
                    (!((lv.swizzle(v & m0f) & hv.swizzle(v >> sh4)) | (v & wbv)).eq(z)).bitmask();
                if pm != 0 {
                    at = at.wrapping_add((pm as usize).trailing_zeros() as usize);
                    break;
                }
                at = at.wrapping_add(32);
            }
            if at >= d.len() {
                break;
            }
            let b0 = d[at];
            if use_ft && b0 < 128 {
                let e0 = first128[b0 as usize];
                if e0 == 0 {
                    at = at.wrapping_add(1);
                    continue;
                }
                let mut s1 = e0 & STATE_MASK;
                let mut lo1 = at;
                at = at.wrapping_add(1);
                if e0 >= PURE_MATCH_BIT
                    && ((e0 & PURE_MATCH_BIT) != 0
                        || match_accept(
                            m,
                            acc_sl[s1.wrapping_shr(fshift as u32) as usize],
                            s1.wrapping_shr(fshift as u32) as usize,
                            false,
                            d,
                            at,
                        ))
                {
                    hit = Some(Span { lo: lo1, hi: at });
                    live[0] = LiveStart {
                        state: s1.wrapping_shr(fshift as u32) as usize,
                        lo: lo1,
                    };
                    count = 1;
                    continue;
                }
                let mut s2: u32 = 0;
                let mut lo2: usize = 0;
                while at < d.len() {
                    let b1 = d[at];
                    if b1 >= 128 {
                        break;
                    }
                    let c1 = m.alphabet.ascii[b1 as usize] as usize;
                    let fe = first128[b1 as usize];
                    let e1 = ftrans[((s1 as usize).wrapping_add(c1)) & fmask];
                    let n1 = e1 & STATE_MASK;
                    let nf = fe & STATE_MASK;
                    let mut r1: u32 = 0;
                    let mut l1: usize = 0;
                    let mut r2: u32 = 0;
                    let mut l2: usize = 0;
                    let mut tags = e1 | fe;
                    if s2 == 0 {
                        if n1 != 0 {
                            r1 = n1;
                            l1 = lo1;
                            if nf != 0 && nf != n1 {
                                r2 = nf;
                                l2 = at;
                            }
                        } else {
                            r1 = nf;
                            l1 = at;
                        }
                    } else {
                        let e2 = ftrans[((s2 as usize).wrapping_add(c1)) & fmask];
                        let n2 = e2 & STATE_MASK;
                        tags |= e2;
                        if n1 != 0 {
                            r1 = n1;
                            l1 = lo1;
                        }
                        if n2 != 0 && n2 != r1 {
                            if r1 == 0 {
                                r1 = n2;
                                l1 = lo2;
                            } else {
                                r2 = n2;
                                l2 = lo2;
                            }
                        }
                        if nf != 0 && nf != r1 && nf != r2 {
                            if r1 == 0 {
                                r1 = nf;
                                l1 = at;
                            } else if r2 == 0 {
                                r2 = nf;
                                l2 = at;
                            } else {
                                break;
                            }
                        }
                    }
                    at = at.wrapping_add(1);
                    s1 = r1;
                    lo1 = l1;
                    s2 = r2;
                    lo2 = l2;
                    if s1 == 0 {
                        break;
                    }
                    if tags >= PURE_MATCH_BIT {
                        let u1 = s1.wrapping_shr(fshift as u32) as usize;
                        if acc_sl[u1] != 0 && match_accept(m, acc_sl[u1], u1, false, d, at) {
                            hit = Some(Span { lo: lo1, hi: at });
                            s2 = 0;
                            break;
                        }
                        if s2 != 0 {
                            let u2 = s2.wrapping_shr(fshift as u32) as usize;
                            if acc_sl[u2] != 0 && match_accept(m, acc_sl[u2], u2, false, d, at) {
                                hit = Some(Span { lo: lo2, hi: at });
                                break;
                            }
                        }
                    }
                }
                if s1 != 0 {
                    live[0] = LiveStart {
                        state: s1.wrapping_shr(fshift as u32) as usize,
                        lo: lo1,
                    };
                    count = 1;
                    if s2 != 0 {
                        live[1] = LiveStart {
                            state: s2.wrapping_shr(fshift as u32) as usize,
                            lo: lo2,
                        };
                        count = 2;
                    }
                }
                continue;
            } else if b0 < 128 {
                let mut s1 =
                    next_sl[stride.wrapping_add(m.alphabet.ascii[b0 as usize] as usize)] as usize;
                let mut lo1 = at;
                at = at.wrapping_add(1);
                while s1 != 0 {
                    if acc_sl[s1] != 0 && match_accept(m, acc_sl[s1], s1, false, d, at) {
                        hit = Some(Span { lo: lo1, hi: at });
                        break;
                    }
                    if at >= d.len() || d[at] >= 128 {
                        break;
                    }
                    let c1 = m.alphabet.ascii[d[at] as usize] as usize;
                    let ns = next_sl[s1.wrapping_mul(stride).wrapping_add(c1)] as usize;
                    let fs = next_sl[stride.wrapping_add(c1)] as usize;
                    if fs != 0 && ns != 0 && fs != ns {
                        break;
                    }
                    at = at.wrapping_add(1);
                    if ns == 0 {
                        if fs == 0 {
                            s1 = 0;
                            break;
                        }
                        s1 = fs;
                        lo1 = at.wrapping_sub(1);
                    } else {
                        s1 = ns;
                    }
                }
                if s1 != 0 {
                    live[0] = LiveStart { state: s1, lo: lo1 };
                    count = 1;
                }
                continue;
            }
        }
        let b = d[at];
        let step = if b < 128 {
            WideStep {
                width: 1,
                cls: m.alphabet.ascii[b as usize] as usize,
            }
        } else {
            match_wide_step(m, d, at)
        };
        let init: usize = if prev_w { m.word_start } else { 1 };
        let fresh = (at == from || !m.anchored) && hit.is_none();
        if step.width == 0 {
            if fresh && inv_allows(&m.inv, init) {
                return Some(Span { lo: at, hi: at });
            }
            if m.anchored || hit.is_some() {
                return hit;
            }
            count = 0;
            at = at.wrapping_add(1);
            prev_w = m.ill_prev_word || (m.word_uni && match_prev_word_bytes(m, d, at));
            continue;
        }
        if fresh {
            if (m.accepts[init].wrapping_shr(step.cls as u32) & 1) != 0 {
                hit = Some(Span { lo: at, hi: at });
            }
            // One entry per non-dead state leaves one spare row for a new start.
            live[count] = LiveStart {
                state: init,
                lo: at,
            };
            count = count.wrapping_add(1);
        }
        at = at.wrapping_add(step.width);
        let mut kept: usize = 0;
        for i in 0..count {
            let item = live[i];
            let state = next_sl[item.state.wrapping_mul(stride).wrapping_add(step.cls)] as usize;
            let stamp = seen_base.wrapping_add(at);
            if state == 0 || seen[state] == stamp {
                continue;
            }
            seen[state] = stamp;
            live[kept] = LiveStart { state, lo: item.lo };
            kept = kept.wrapping_add(1);
            let acc = acc_sl[state];
            if acc != 0 && match_accept(m, acc, state, false, d, at) {
                hit = Some(Span {
                    lo: item.lo,
                    hi: at,
                });
                // Later starts can no longer win. Keep this one to extend it greedily.
                break;
            }
        }
        count = kept;
        if count == 0 && (m.anchored || hit.is_some()) {
            return hit;
        }
        prev_w = m.word_start != 1 && (m.word_mask.wrapping_shr(step.cls as u32) & 1) != 0;
    }
    if hit.is_none() && (!m.anchored || d.is_empty()) {
        let init: usize = if prev_w { m.word_start } else { 1 };
        if (m.accepts[init].wrapping_shr(m.stride as u32) & 1) != 0 {
            return Some(Span {
                lo: d.len(),
                hi: d.len(),
            });
        }
    }
    hit
}

/// Single-allocation `find_all` loop for oversized forward-only DFAs (`states > 64`).
pub(crate) fn find_all_slow_into(m: &Matcher, d: &[u8], byte_step: bool, out: &mut Vec<Span>) {
    let states = m.accepts.len();
    let mut live = vec![LiveStart { state: 0, lo: 0 }; states];
    let mut seen = vec![0; states];
    let mut nib_lo: [u8; 32] = [0; 32];
    let mut first128: [u32; 128] = [0; 128];
    let mut use_nib = false;
    let mut use_f128 = false;
    let mut wb: u8 = 0;
    if m.word_start == 1 && states > 1 && m.accepts[1] == 0 && m.stride > 0 && d.len() >= 64 {
        let ft_len = m.fwd.trans.len();
        let fsh = (m.fwd.shift & 31) as usize;
        use_f128 = ft_len > 0 && (ft_len & ft_len.wrapping_sub(1)) == 0;
        let mut esc: usize = 0;
        for b in 0..128 {
            let c = m.alphabet.ascii[b] as usize;
            if use_f128 {
                first128[b] = m.fwd.trans
                    [(1usize.wrapping_shl(fsh as u32).wrapping_add(c)) & ft_len.wrapping_sub(1)];
            }
            if m.next[m.stride.wrapping_add(c)] != 0 {
                ascii_nib_add(&mut nib_lo, b as u8);
                esc = esc.wrapping_add(1);
            }
        }
        if !m.alphabet.pages.is_empty()
            || m.alphabet.cells.len() != 1
            || ((m.alphabet.cells[0] as usize) < m.stride
                && m.next[m.stride.wrapping_add(m.alphabet.cells[0] as usize)] != 0)
        {
            wb = 128;
        }
        use_nib = esc <= 32;
    }
    let bs = (byte_step && !m.alphabet.raw_ill) || m.prog.byte_mode;
    let step_bs = byte_step || m.prog.byte_mode;
    let mut at: usize = 0;
    let mut seen_base: usize = 1;
    let mut last_end: Option<usize> = None;
    let span_w = d.len().wrapping_add(1);
    while at <= d.len() {
        let start: usize = if bs { at } else { align_utf8_ceil(d, at) };
        if d.len().wrapping_sub(start) < m.prog.min_bytes {
            break;
        }
        let fsl = if use_f128 {
            &first128[..128]
        } else {
            &first128[..0]
        };
        let res = bytes_search_slow_with(
            m, d, start, seen_base, &mut live, &mut seen, use_nib, &nib_lo, wb, fsl,
        );
        let rem_stamp = usize::MAX.wrapping_sub(seen_base);
        if rem_stamp < span_w || rem_stamp.wrapping_sub(span_w) < d.len() {
            seen.fill(0);
            seen_base = 1;
        } else {
            seen_base = seen_base.wrapping_add(span_w);
        }
        match res {
            Some(sp) => {
                if sp.lo == sp.hi && last_end == Some(sp.hi) {
                    at = pike_step_empty_mode(d, sp.lo, step_bs);
                } else {
                    out.push(sp);
                    last_end = Some(sp.hi);
                    at = pike_advance_mode(d, sp, step_bs);
                }
            }
            None => {
                break;
            }
        }
    }
}

/// `best`, or `cand` when it starts earlier, or as early and ends later.
pub(crate) fn better(best: Option<Span>, cand: Span) -> Option<Span> {
    if let Some(old) = best {
        if cand.lo < old.lo || (cand.lo == old.lo && cand.hi > old.hi) {
            Some(cand)
        } else {
            best
        }
    } else {
        Some(cand)
    }
}
