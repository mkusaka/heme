//! regex.matcher.scan: the flat byte-DFA loops a search runs, one per kind of prefilter.
//!
//! `match_run_anchored` and the `match_un_*` family step the power-of-two tables a `Matcher`
//! builds, jumping over bytes that cannot start or continue a match with a `SkipKind`, a
//! `LeadSkip`, an `InnerSkip`, or a `Teddy` multi-literal filter. Each returns the earliest start
//! the idle state held, so `search` can extend it to the longest end.
use crate::*;

mod loops;

pub(crate) use loops::*;

/// Whether DFA state `st` accepts immediately before an ill-formed UTF-8 byte.
#[inline]
pub(crate) fn inv_allows(inv: &[usize], st: usize) -> bool {
    let w = st >> 6;
    w < inv.len() && ((inv[w].wrapping_shr((st & 63) as u32)) & 1) != 0
}

/// Outcome of one unanchored flat-DFA transition step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnStep {
    Cont,
    Matched(usize),
    Dead,
}

/// Outcome of a cold non-ASCII step in an unanchored flat-DFA scanner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnWideStep {
    Cont { s: usize, i: usize, win_lo: usize },
    Matched(usize),
    Dead,
}

#[inline(always)]
pub(crate) fn un_direct_ok(
    dtrans: &[u16],
    accepts: &[usize],
    dmask: usize,
    amask: usize,
    min_accepts: usize,
) -> bool {
    dtrans.len() >= 512
        && dtrans.len() <= DIRECT_MAX_ENTRIES
        && accepts.len() >= min_accepts
        && (dtrans.len() & dmask) == 0
        && (accepts.len() & amask) == 0
}

#[inline(always)]
pub(crate) fn un_compact_ok(trans: &[u32], accepts: &[usize], tmask: usize, amask: usize) -> bool {
    !trans.is_empty()
        && accepts.len() >= 2
        && (trans.len() & tmask) == 0
        && (accepts.len() & amask) == 0
}

#[inline(always)]
pub(crate) fn un_bad_table(is_bool: bool) -> FwdStep {
    if is_bool {
        FwdStep::NoMatch
    } else {
        FwdStep::Overflow
    }
}

#[inline(always)]
pub(crate) fn un_start_word(m: &Matcher, accepts: &[usize], shift: u32, start: u32) -> u32 {
    if m.word_mask != 0 && accepts.len() > 2 {
        2u32.wrapping_shl(shift as u32) & STATE_MASK
    } else {
        start
    }
}

#[inline(always)]
pub(crate) fn un_init_compact(m: &Matcher, d: &[u8], pos: usize, start: u32, start_w: u32) -> u32 {
    if start_w != start && pos > 0 && match_prev_word_bytes(m, d, pos) {
        start_w
    } else {
        start
    }
}

#[inline(always)]
pub(crate) fn un_init_direct(m: &Matcher, d: &[u8], pos: usize, two_starts: bool) -> usize {
    if two_starts && pos > 0 && match_prev_word_bytes(m, d, pos) {
        2
    } else {
        1
    }
}

#[inline(always)]
pub(crate) fn un_jump_compact(
    m: &Matcher,
    d: &[u8],
    hit: usize,
    start: u32,
    start_w: u32,
    s: &mut u32,
    i: &mut usize,
    win_lo: &mut usize,
) {
    *i = hit;
    *win_lo = hit;
    if start_w != start {
        *s = if match_prev_word_bytes(m, d, hit) {
            start_w
        } else {
            start
        };
    }
}

#[inline(always)]
pub(crate) fn un_jump_direct(
    m: &Matcher,
    d: &[u8],
    hit: usize,
    two_starts: bool,
    s: &mut usize,
    i: &mut usize,
    win_lo: &mut usize,
) {
    *i = hit;
    *win_lo = hit;
    if two_starts {
        *s = if match_prev_word_bytes(m, d, hit) {
            512
        } else {
            256
        };
    }
}

#[inline(always)]
pub(crate) fn un_eof_accepts(
    m: &Matcher,
    accepts: &[usize],
    state_idx: usize,
    amask: usize,
) -> bool {
    (accepts[state_idx & amask] & (1usize.wrapping_shl((m.stride & 63) as u32))) != 0
}

#[inline(always)]
pub(crate) fn un_eof_step(
    m: &Matcher,
    accepts: &[usize],
    state_idx: usize,
    amask: usize,
    win_lo: usize,
    is_bool: bool,
) -> FwdStep {
    if is_bool && un_eof_accepts(m, accepts, state_idx, amask) {
        FwdStep::Match(win_lo)
    } else {
        FwdStep::NoMatch
    }
}

/// 16B scalar lead-in followed by 64B AVX2 `skip_range` for `SkipKind.Range` scanners.
#[inline(always)]
pub(crate) fn un_range_hit(d: &[u8], i: usize, lo: u8, span: u8) -> usize {
    let mut p = i.wrapping_add(1);
    if d.len().wrapping_sub(p) >= 32 {
        let pm = (U8x32::load(d, p) - U8x32::splat(lo)).le(span).bitmask();
        if pm != 0 {
            return p.wrapping_add((pm as usize).trailing_zeros() as usize);
        }
        return skip_range(d, p.wrapping_add(32), lo, span);
    }
    while p < d.len() && d[p].wrapping_sub(lo) > span {
        p = p.wrapping_add(1);
    }
    p
}

#[inline(always)]
pub(crate) fn un_lead_exact_hit(
    d: &[u8],
    i: usize,
    lit: &[u8],
    o1: usize,
    c1: u8,
    o2: usize,
    c2: u8,
) -> usize {
    assert!(i <= d.len() && lit.len() >= 2 && o1 < lit.len() && o2 < lit.len());
    let rem = d.len().wrapping_sub(i);
    if rem < lit.len() {
        d.len()
    } else if d[i.wrapping_add(o1)] == c1 && d[i.wrapping_add(o2)] == c2 && lead_exact_eq(d, i, lit)
    {
        i
    } else if rem.wrapping_sub(lit.len()) >= 64 {
        find_exact_rare_simd(d, i.wrapping_add(1), lit, o1, c1, o2, c2)
    } else {
        lead_exact_hit(
            d,
            i.wrapping_add(1),
            lit,
            lit[0],
            lit[1],
            lit[lit.len().wrapping_sub(1)],
        )
    }
}

pub(crate) fn match_un_direct_wide(
    m: &Matcher,
    d: &[u8],
    i: usize,
    s_idx: usize,
    win_lo: usize,
    two_starts: bool,
    accepts: &[usize],
) -> UnWideStep {
    let amask = accepts.len().wrapping_sub(1);
    let ws = match_wide_step(m, d, i);
    if ws.width == 0 {
        let pw = if m.ill_prev_word {
            true
        } else if m.word_uni {
            match_prev_word_bytes(m, d, i.wrapping_add(1))
        } else {
            false
        };
        let ridx: usize = if pw && two_starts { 2 } else { 1 };
        let ni = i.wrapping_add(1);
        if accepts[ridx & amask] != 0 && match_accept(m, accepts[ridx & amask], ridx, true, d, ni) {
            return UnWideStep::Matched(ni);
        }
        return UnWideStep::Cont {
            s: ridx << 8,
            i: ni,
            win_lo: ni,
        };
    }
    let trans = &m.un.trans[..];
    let tmask = trans.len().wrapping_sub(1);
    if trans.is_empty() || (trans.len() & tmask) != 0 {
        return UnWideStep::Dead;
    }
    let shift = m.un.shift as u32 & 31;
    let we = trans[((s_idx.wrapping_shl((shift as usize) as u32)).wrapping_add(ws.cls)) & tmask];
    if we == 0 {
        return UnWideStep::Dead;
    }
    let nidx = ((we & STATE_MASK).wrapping_shr(shift as u32)) as usize;
    let ns = nidx << 8;
    let ni = i.wrapping_add(ws.width);
    let idle_lim: usize = if two_starts { 512 } else { 256 };
    let nw: usize = if ns <= idle_lim { ni } else { win_lo };
    if we >= PURE_MATCH_BIT
        && ((we & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[nidx & amask], nidx, true, d, ni))
    {
        return UnWideStep::Matched(nw);
    }
    UnWideStep::Cont {
        s: ns,
        i: ni,
        win_lo: nw,
    }
}

#[cold]
pub(crate) fn match_un_wide(
    m: &Matcher,
    d: &[u8],
    i: usize,
    s: u32,
    win_lo: usize,
    start: u32,
    start_w: u32,
    shift: u32,
    trans: &[u32],
    tmask: usize,
    accepts: &[usize],
    amask: usize,
    track_win: bool,
) -> UnWideStep {
    let ws = match_wide_step(m, d, i);
    if ws.width == 0 {
        let pw = if m.ill_prev_word {
            true
        } else if m.word_uni {
            match_prev_word_bytes(m, d, i.wrapping_add(1))
        } else {
            false
        };
        let rst: u32 = if pw { start_w } else { start };
        let ridx: usize = if pw && accepts.len() > 2 { 2 } else { 1 };
        let ni = i.wrapping_add(1);
        if accepts[ridx] != 0 && match_accept(m, accepts[ridx], ridx, true, d, ni) {
            return UnWideStep::Matched(ni);
        }
        return UnWideStep::Cont {
            s: rst as usize,
            i: ni,
            win_lo: ni,
        };
    }
    let e = trans[((s as usize).wrapping_add(ws.cls)) & tmask];
    if e == 0 {
        return UnWideStep::Dead;
    }
    let ns = e & STATE_MASK;
    let ni = i.wrapping_add(ws.width);
    let nw: usize = if track_win && ns <= start_w {
        ni
    } else {
        win_lo
    };
    let idx = ns.wrapping_shr(shift as u32) as usize;
    if e >= PURE_MATCH_BIT
        && ((e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[idx & amask], idx, true, d, ni))
    {
        return UnWideStep::Matched(nw);
    }
    UnWideStep::Cont {
        s: ns as usize,
        i: ni,
        win_lo: nw,
    }
}

#[inline(always)]
pub(crate) fn match_un_direct_step(
    m: &Matcher,
    d: &[u8],
    dtrans: &[u16],
    dmask: usize,
    accepts: &[usize],
    amask: usize,
    idle_lim: usize,
    two_starts: bool,
    track_win: bool,
    s: &mut usize,
    i: &mut usize,
    win_lo: &mut usize,
) -> UnStep {
    assert!(*i < d.len());
    let e = dtrans[((*s).wrapping_add(d[*i] as usize)) & dmask] as u32;
    if e < DPURE_MATCH_BIT {
        *s = e as usize;
        *i = (*i).wrapping_add(1);
        if track_win && *s <= idle_lim {
            *win_lo = *i;
        }
        return UnStep::Cont;
    }
    if e >= DDEAD_U32 {
        if e == DDEAD_U32 {
            return UnStep::Dead;
        }
        return match match_un_direct_wide(m, d, *i, *s >> 8, *win_lo, two_starts, accepts) {
            UnWideStep::Matched(pos) => UnStep::Matched(pos),
            UnWideStep::Dead => UnStep::Dead,
            UnWideStep::Cont {
                s: ns,
                i: ni,
                win_lo: nw,
            } => {
                *s = ns;
                *i = ni;
                if track_win {
                    *win_lo = nw;
                }
                UnStep::Cont
            }
        };
    }
    *s = (e & DSTATE_MASK) as usize;
    *i = (*i).wrapping_add(1);
    if track_win && *s <= idle_lim {
        *win_lo = *i;
    }
    let idx = *s >> 8;
    if (e & DPURE_MATCH_BIT) != 0 || match_accept(m, accepts[idx & amask], idx, true, d, *i) {
        return UnStep::Matched(*win_lo);
    }
    UnStep::Cont
}

#[inline(always)]
pub(crate) fn match_un_compact_step(
    m: &Matcher,
    d: &[u8],
    trans: &[u32],
    tmask: usize,
    accepts: &[usize],
    amask: usize,
    shift: u32,
    start: u32,
    start_w: u32,
    track_win: bool,
    s: &mut u32,
    i: &mut usize,
    win_lo: &mut usize,
) -> UnStep {
    assert!(*i < d.len());
    let b = d[*i];
    if b < 128 {
        let e = trans[((*s as usize).wrapping_add(m.alphabet.ascii[b as usize] as usize)) & tmask];
        if e == 0 {
            return UnStep::Dead;
        }
        if e < PURE_MATCH_BIT {
            *s = e;
            *i = (*i).wrapping_add(1);
            if track_win && *s <= start_w {
                *win_lo = *i;
            }
            return UnStep::Cont;
        }
        *s = e & STATE_MASK;
        *i = (*i).wrapping_add(1);
        if track_win && *s <= start_w {
            *win_lo = *i;
        }
        let idx = ((*s).wrapping_shr(shift as u32)) as usize;
        if (e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[idx & amask], idx, true, d, *i) {
            return UnStep::Matched(*win_lo);
        }
        return UnStep::Cont;
    }
    match match_un_wide(
        m, d, *i, *s, *win_lo, start, start_w, shift, trans, tmask, accepts, amask, track_win,
    ) {
        UnWideStep::Matched(pos) => UnStep::Matched(pos),
        UnWideStep::Dead => UnStep::Dead,
        UnWideStep::Cont {
            s: ns,
            i: ni,
            win_lo: nw,
        } => {
            *s = ns as u32;
            *i = ni;
            *win_lo = nw;
            UnStep::Cont
        }
    }
}

/// Latest position `win_lo` where `m.un` held idle state before its first valid UTF-8 accept in
/// `d[from..]`, `.NoMatch` if nothing matches, or `.Overflow` if the flat table is unusable.
pub(crate) fn str_un_window(m: &Matcher, d: &[u8], from: usize) -> FwdStep {
    if from > d.len() {
        return FwdStep::NoMatch;
    }
    if let Some(td) = &m.teddy {
        return match_un_teddy(m, td, d, from, false);
    }
    if inner_ready(m.inner, d, from) {
        let hit = inner_find_hit(m.inner, d, from);
        if hit >= d.len() {
            return FwdStep::NoMatch;
        }
        let floor = inner_start_floor(m.inner, d, from, hit);
        return if m.un.direct.len() >= 512 {
            match_un_inner_seeded_direct(m, d, floor, hit, false)
        } else {
            match_un_inner_seeded(m, d, floor, hit, false)
        };
    }
    if !matches!(m.lead, LeadSkip::None) {
        return match_un_lead(m, d, from, false);
    }
    if !matches!(m.skip, SkipKind::None) {
        return match_un_skip(m, d, from, false);
    }
    if m.un.direct.len() >= 512 {
        return if m.word_mask == 0 || m.un.accepts.len() <= 2 {
            match_un_plain_direct_win1(m, d, from)
        } else {
            match_un_plain_direct_win2(m, d, from)
        };
    }
    match_un_plain(m, d, from, false)
}

/// Zero-allocation leftmost-longest search using the flat DFAs, falling back to `bytes_search_slow`.
pub(crate) fn search_fast(m: &Matcher, d: &[u8], from: usize) -> Option<Span> {
    if from > d.len() {
        return None;
    }
    if m.anchored {
        return match str_fwd_longest(m, d, 0, usize::MAX) {
            FwdStep::NoMatch => None,
            FwdStep::Overflow => bytes_search_slow(m, d, 0),
            FwdStep::Match(hi) => Some(Span { lo: 0, hi }),
        };
    }
    match m.lead {
        LeadSkip::Exact {
            full: true,
            o1,
            c1,
            o2,
            c2,
        } => {
            let lit = m.prog.lead_lit.as_bytes();
            let hit: usize =
                if lit.len() >= 2 && d.len() - from >= 128 && o1 < lit.len() && o2 < lit.len() {
                    find_exact_rare_simd(d, from, lit, o1, c1, o2, c2)
                } else {
                    find_run(d, from, d.len(), lit)
                };
            return if hit < d.len() {
                Some(Span {
                    lo: hit,
                    hi: hit + lit.len(),
                })
            } else {
                None
            };
        }
        LeadSkip::Fold {
            full: true,
            o1,
            c1,
            m1,
            o2,
            c2,
            m2,
            fmask,
        } => {
            let hit = lead_fold_next(
                d,
                from,
                m.prog.lead_lit.as_bytes(),
                o1,
                c1,
                m1,
                o2,
                c2,
                m2,
                fmask,
            );
            return if hit < d.len() {
                Some(Span {
                    lo: hit,
                    hi: hit + m.prog.lead_lit.len(),
                })
            } else {
                None
            };
        }
        _ => {}
    }
    let win_lo: usize = match str_un_window(m, d, from) {
        FwdStep::NoMatch => {
            return None;
        }
        FwdStep::Overflow => {
            return bytes_search_slow(m, d, from);
        }
        FwdStep::Match(pos) => pos,
    };
    let mut lo = win_lo;
    let mut tries: usize = 0;
    while lo <= d.len() {
        if tries >= 16 {
            return bytes_search_slow(m, d, win_lo);
        }
        tries += 1;
        // The first candidate gets one full forward pass. Limit later retries, so a
        // long match need not allocate and overlapping misses still have a linear budget.
        match str_fwd_longest(m, d, lo, if tries == 1 { usize::MAX } else { 64 }) {
            FwdStep::Overflow => {
                return bytes_search_slow(m, d, win_lo);
            }
            FwdStep::Match(hi) => {
                return Some(Span { lo, hi });
            }
            FwdStep::NoMatch => {}
        }
        if lo >= d.len() {
            break;
        }
        let w = match_utf8(d, lo);
        lo += if w == 0 { 1 } else { w };
    }
    None
}

/// Like `search_fast` for unanchored flat-DFA `find_all`, pruning repeated long dead forward
/// tails via a caller-owned stack checkpoint slice `dead_ck`.
pub(crate) fn search_fast_cached(
    m: &Matcher,
    d: &[u8],
    from: usize,
    dead_ck: &[usize],
    ck_shift: u32,
    saw_dead: &mut bool,
) -> Option<Span> {
    if from > d.len() {
        return None;
    }
    let win_lo: usize = match str_un_window(m, d, from) {
        FwdStep::NoMatch => {
            return None;
        }
        FwdStep::Overflow => {
            return bytes_search_slow(m, d, from);
        }
        FwdStep::Match(pos) => pos,
    };
    let mut lo = win_lo;
    let mut tries: usize = 0;
    while lo <= d.len() {
        if tries >= 16 {
            return bytes_search_slow(m, d, win_lo);
        }
        tries += 1;
        let step = if tries == 1 && d.len() - lo >= DEAD_CK_TRIGGER {
            str_fwd_longest_cached(m, d, lo, dead_ck, ck_shift, saw_dead)
        } else {
            str_fwd_longest(m, d, lo, if tries == 1 { usize::MAX } else { 64 })
        };
        match step {
            FwdStep::Overflow => {
                return bytes_search_slow(m, d, win_lo);
            }
            FwdStep::Match(hi) => {
                return Some(Span { lo, hi });
            }
            FwdStep::NoMatch => {}
        }
        if lo >= d.len() {
            break;
        }
        let w = match_utf8(d, lo);
        lo += if w == 0 { 1 } else { w };
    }
    None
}

/// Earliest offset `>= at` where an idle `m.fwd` scan may restart, using the same sound
/// prefilter precedence as `search_forward_only` and the PikeVM (Teddy, inner anchor, lead
/// literal, idle skip byte). `(has_hit, next_hit)` carries the inner-anchor watermark so a
/// long line of idle bytes after one hit does not re-scan to the anchor from every position.
#[inline]
pub(crate) fn fwd64_prefilter(
    m: &Matcher,
    d: &[u8],
    at: usize,
    use_inner: bool,
    use_lead: bool,
    use_skip: bool,
    min_b: usize,
    has_hit: &mut bool,
    next_hit: &mut usize,
) -> usize {
    assert!(at <= d.len());
    if let Some(td) = &m.teddy {
        return td.find_candidate_at(d, at);
    }
    if let Some(td) = &m.prog.teddy {
        return td.find_candidate_at(d, at);
    }
    if use_inner {
        if !*has_hit || at.wrapping_add(min_b) > *next_hit {
            let hit = inner_find_hit(m.prog.inner, d, at);
            if hit >= d.len() {
                return d.len();
            }
            *has_hit = true;
            *next_hit = hit;
            return inner_start_floor(m.prog.inner, d, at, hit);
        }
        return at;
    }
    if use_lead {
        return lead_next(m.prog.lead, m.prog.lead_lit.as_bytes(), d, at);
    }
    if use_skip && at < d.len() && !skip_hits_byte(m.prog.skip, d[at]) {
        return skip_next(m.prog.skip, d, at.wrapping_add(1));
    }
    at
}

/// Zero-allocation bitmask simulation over `m.fwd` when `states <= 64` and `m.un` overflowed
/// (e.g. `[a-z_][a-z0-9_]{12,}`): avoids per-match heap buffers and skips idle bytes with the
/// same SIMD prefilters as the fast path. The two 64-slot arrays are declared only after an
/// initial prefilter jump so a no-match call pays no 1 KiB initialization.
pub(crate) fn bytes_search_fwd64(m: &Matcher, d: &[u8], from: usize) -> Option<Span> {
    if from > d.len() {
        return None;
    }
    let trans = &m.fwd.trans[..];
    let accepts = &m.fwd.accepts[..];
    let tmask = trans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    let states = m.accepts.len();
    if trans.is_empty()
        || accepts.len() < 2
        || states > 64
        || (trans.len() & tmask) != 0
        || (accepts.len() & amask) != 0
    {
        return bytes_search_slow(m, d, from);
    }
    let shift = m.fwd.shift as u32 & 31;
    let has_wb = m.word_start != 1;
    let init1_acc = accepts[1];
    let idle_acc_ok = init1_acc == 0 && (!has_wb || accepts[m.word_start & amask] == 0);
    let use_inner = !m.anchored && inner_ready(m.prog.inner, d, from);
    let use_lead = !m.anchored && !use_inner && !matches!(m.prog.lead, LeadSkip::None);
    let use_skip = !m.anchored && !use_inner && !use_lead && !matches!(m.prog.skip, SkipKind::None);
    let has_teddy = m.teddy.is_some() || m.prog.teddy.is_some();
    let can_jump = !m.anchored && idle_acc_ok && (use_inner || use_lead || use_skip || has_teddy);
    let min_b = inner_min_before(m.prog.inner);
    let mut has_hit = false;
    let mut next_hit: usize = 0;
    let mut at = from;
    if can_jump {
        let j = fwd64_prefilter(
            m,
            d,
            at,
            use_inner,
            use_lead,
            use_skip,
            min_b,
            &mut has_hit,
            &mut next_hit,
        );
        if j >= d.len() {
            return None;
        }
        if j > at {
            at = j;
        }
    }
    let mut live: [usize; 64] = [0; 64];
    let mut next: [usize; 64] = [0; 64];
    let mut live_mask: usize = 0;
    let mut hit: Option<Span> = None;
    let mut best = usize::MAX;
    let mut prev_w = m.word_start != 1 && match_prev_word_bytes(m, d, at);
    let mut first_pass = true;
    while at < d.len() {
        if can_jump && live_mask == 0 && !first_pass {
            let jump = fwd64_prefilter(
                m,
                d,
                at,
                use_inner,
                use_lead,
                use_skip,
                min_b,
                &mut has_hit,
                &mut next_hit,
            );
            if jump >= d.len() {
                return hit;
            }
            if jump > at {
                at = jump;
                prev_w = has_wb && match_prev_word_bytes(m, d, at);
            }
        }
        first_pass = false;
        let b = d[at];
        let mut width: usize = 1;
        let cls: usize;
        if b < 128 {
            cls = m.alphabet.ascii[b as usize] as usize;
            // Fast idle skip: no live thread, no empty match here, and init state goes dead.
            if live_mask == 0 && !has_wb && idle_acc_ok && !m.anchored {
                let row1 = 1usize.wrapping_shl((shift as usize) as u32);
                let e0 = trans[row1.wrapping_add(cls) & tmask];
                if e0 == 0 {
                    at = at.wrapping_add(1);
                    continue;
                }
                let to0 = ((e0 & STATE_MASK).wrapping_shr(shift as u32)) as usize & 63;
                let stop0 = at.wrapping_add(1);
                if e0 >= PURE_MATCH_BIT
                    && ((e0 & PURE_MATCH_BIT) != 0
                        || match_accept(m, accepts[to0 & amask], to0, false, d, stop0))
                {
                    hit = better(hit, Span { lo: at, hi: stop0 });
                    if at < best {
                        best = at;
                    }
                }
                live[to0] = at;
                live_mask = 1usize.wrapping_shl(to0 as u32);
                at = stop0;
                continue;
            }
        } else {
            let ws = match_wide_step(m, d, at);
            width = ws.width;
            cls = ws.cls;
        }
        let init: usize = if prev_w { m.word_start } else { 1 };
        let fresh = at == from || !m.anchored;
        if width == 0 {
            if fresh && inv_allows(&m.inv, init) {
                hit = better(hit, Span { lo: at, hi: at });
                if at < best {
                    best = at;
                }
            }
            if m.anchored || best != usize::MAX {
                return hit;
            }
            live_mask = 0;
            prev_w = if m.ill_prev_word {
                true
            } else if m.word_uni {
                match_prev_word_bytes(m, d, at.wrapping_add(1))
            } else {
                false
            };
            at = at.wrapping_add(1);
            continue;
        }
        if fresh && (accepts[init & amask] & (1usize.wrapping_shl((cls & 63) as u32))) != 0 {
            hit = better(hit, Span { lo: at, hi: at });
            if at < best {
                best = at;
            }
        }
        let mut next_mask: usize = 0;
        let mut lm = live_mask;
        while lm != 0 {
            let st = lm.trailing_zeros() as usize;
            lm &= lm.wrapping_sub(1);
            let lo = live[st];
            let e = trans[((st.wrapping_shl((shift as usize) as u32)).wrapping_add(cls)) & tmask];
            if e != 0 {
                let to = ((e & STATE_MASK).wrapping_shr(shift as u32)) as usize & 63;
                let bit = 1usize.wrapping_shl(to as u32);
                if (next_mask & bit) == 0 {
                    next[to] = lo;
                    next_mask |= bit;
                } else if lo < next[to] {
                    next[to] = lo;
                }
            }
        }
        if fresh {
            let e = trans[((init.wrapping_shl((shift as usize) as u32)).wrapping_add(cls)) & tmask];
            if e != 0 {
                let to = ((e & STATE_MASK).wrapping_shr(shift as u32)) as usize & 63;
                let bit = 1usize.wrapping_shl(to as u32);
                if (next_mask & bit) == 0 {
                    next[to] = at;
                    next_mask |= bit;
                } else if at < next[to] {
                    next[to] = at;
                }
            }
        }
        let stop = at.wrapping_add(width);
        let mut low = usize::MAX;
        let mut nm = next_mask;
        while nm != 0 {
            let st = nm.trailing_zeros() as usize;
            nm &= nm.wrapping_sub(1);
            let lo = next[st];
            live[st] = lo;
            if lo < low {
                low = lo;
            }
            let acc = accepts[st & amask];
            if acc != 0 && match_accept(m, acc, st, false, d, stop) {
                hit = better(hit, Span { lo, hi: stop });
                if lo < best {
                    best = lo;
                }
            }
        }
        live_mask = next_mask;
        prev_w = has_wb && (m.word_mask.wrapping_shr(cls as u32) & 1) != 0;
        if low > best {
            return hit;
        }
        at = stop;
    }
    if !m.anchored || (from == 0 && d.is_empty()) {
        let init_eof: usize = if prev_w { m.word_start } else { 1 };
        if (accepts[init_eof & amask] & (1usize.wrapping_shl((m.stride & 63) as u32))) != 0 {
            hit = better(
                hit,
                Span {
                    lo: d.len(),
                    hi: d.len(),
                },
            );
        }
    }
    hit
}

#[inline]
pub(crate) fn candidate_mask64(data: &[u8], at: usize, b: u8, fold: bool) -> usize {
    assert!(at <= data.len() && data.len().wrapping_sub(at) >= 64);
    if fold {
        mask64(data, at, b) | mask64(data, at, b.wrapping_sub(32))
    } else {
        mask64(data, at, b)
    }
}

impl Matcher {
    /// Earliest byte offset in `from..to` that can belong to a match, using the same sound Teddy
    /// and AST prefilters as the DFA. Any match starting inside `from..to` whose required byte sits
    /// at or past `to` spans `to - 1`, so required-byte prefilters scan to `data.len` and report
    /// `hit` when inside `from..to` or `to - 1` when at or past `to`; every match starting inside
    /// `from..to` is answered below `to`, at or before one of its own bytes. The answer may be a false positive,
    /// never a false negative. Line-oriented callers can verify only the records owning these candidates.
    pub fn next_candidate(&self, data: &[u8], from: usize, to: usize) -> usize {
        assert!(from <= to && to <= data.len());
        if from >= to {
            return to;
        }
        if let Some(ac) = &self.wide {
            let hit = ac.find_candidate_at(self, data, from);
            return if hit < to { hit } else { to };
        }
        if let Some(td) = &self.teddy {
            let hit = td.find_candidate_at(data, from);
            return if hit < to { hit } else { to };
        }
        if let Some(td) = &self.prog.teddy {
            let hit = td.find_candidate_at(data, from);
            return if hit < to { hit } else { to };
        }
        match self.prefilter {
            Prefilter::None => from,
            Prefilter::Byte { anchor, .. } => {
                // The required byte sits at least `min_before` bytes inside the match and may sit at
                // or past `to`, so scan to `data.len`: no hit proves no match starts in `from..to`.
                if anchor.min_before > data.len().wrapping_sub(from) {
                    return to;
                }
                let lo = from.wrapping_add(anchor.min_before);
                let hit: usize = if anchor.fold {
                    find_byte2(data, lo, data.len(), anchor.b, anchor.b.wrapping_sub(32))
                } else {
                    find_byte(data, lo, data.len(), anchor.b)
                };
                if hit >= data.len() {
                    return to;
                }
                if hit < to { hit } else { to.wrapping_sub(1) }
            }
            Prefilter::Pair {
                first,
                b2,
                fold2,
                gap,
                ..
            } => {
                // Either partner may sit at or past `to` for a match starting inside `from..to`, so
                // scan to `data.len` with `gap < data.len - at`.
                if first.min_before > data.len().wrapping_sub(from) {
                    return to;
                }
                let mut at = from.wrapping_add(first.min_before);
                while gap < data.len().wrapping_sub(at) {
                    if data.len().wrapping_sub(at).wrapping_sub(gap) >= 64 {
                        let hits = candidate_mask64(data, at, first.b, first.fold)
                            & candidate_mask64(data, at.wrapping_add(gap), b2, fold2);
                        if hits != 0 {
                            let hit = at.wrapping_add(hits.trailing_zeros() as usize);
                            return if hit < to { hit } else { to.wrapping_sub(1) };
                        }
                        at = at.wrapping_add(64);
                    } else {
                        let b1 = data[at];
                        let c2 = data[at.wrapping_add(gap)];
                        let ok1 = if first.fold {
                            (b1 | 32) == first.b
                        } else {
                            b1 == first.b
                        };
                        let ok2 = if fold2 { (c2 | 32) == b2 } else { c2 == b2 };
                        if ok1 && ok2 {
                            return if at < to { at } else { to.wrapping_sub(1) };
                        }
                        at = at.wrapping_add(1);
                    }
                }
                to
            }
        }
    }
}
