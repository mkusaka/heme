//! Kernel: match_un_plain_direct_bool steps 4 bytes per iteration with speculative masked direct-DFA loads before falling back to scalar.
//! Reference: pkg/regex/find/forward.blood#pike_search
//! Test: pkg/regex/l2_regex_fast_tests.blood#match_un_plain_direct_bool 4x unroll handles all lane alignments and special transitions
//! Anchored and unanchored flat-DFA scan loops accelerated by range, skip, Teddy, and lead/inner prefilters.
use crate::*;

/// Start index of the idle-checking tail inside a haystack of `len` bytes for a pattern needing at
/// least `min_bytes` bytes. The tail is empty when `min_bytes <= 1` (EOF acceptance is handled
/// separately); from this index onward only an in-flight match can finish, and by
/// `match_unanchored`'s invariant an idle start state holds no partial match.
#[inline(always)]
pub(crate) fn un_tail_stop(len: usize, min_bytes: usize) -> usize {
    assert!(min_bytes <= len);
    if min_bytes > 1 {
        len.wrapping_sub(min_bytes).wrapping_add(1)
    } else {
        len
    }
}

pub(crate) fn match_un_plain_direct_bool(m: &Matcher, d: &[u8], from: usize) -> bool {
    let dtrans = &m.un.direct[..];
    let accepts = &m.un.accepts[..];
    let dmask = dtrans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    if !un_direct_ok(dtrans, accepts, dmask, amask, 2) {
        return false;
    }
    let min_bytes = m.prog.min_bytes;
    if from > d.len() || d.len().wrapping_sub(from) < min_bytes {
        return false;
    }
    let two_starts = m.word_mask != 0 && accepts.len() > 2;
    let init = un_init_direct(m, d, from, two_starts);
    if accepts[init & amask] != 0 && match_accept(m, accepts[init & amask], init, true, d, from) {
        return true;
    }
    let idle_lim: usize = if two_starts { 512 } else { 256 };
    let stop = un_tail_stop(d.len(), min_bytes);
    // Slice once so the unrolled loop needs no per-byte `i < d.len()` check. On the first special
    // transition (match, dead, conditional accept, or wide UTF-8) or trailing < 4 bytes, fall
    // straight through to the flat scalar loop over full `d` so multi-byte scalars starting before
    // `stop` can decode past it and break-heavy inputs (such as `$` or dense non-ASCII) neither
    // re-probe speculatively nor incur nested-loop register spills.
    let head = &d[..stop];
    let mut s = init << 8;
    let mut i = from;
    let mut win_lo = from;
    if i < head.len() && head[i] < 128 {
        while head.len().wrapping_sub(i) >= 4 {
            let e0 = dtrans[s.wrapping_add(head[i] as usize) & dmask] as u32;
            let e1 = dtrans[((e0 as usize).wrapping_add(head[i.wrapping_add(1)] as usize)) & dmask]
                as u32;
            let e2 = dtrans[((e1 as usize).wrapping_add(head[i.wrapping_add(2)] as usize)) & dmask]
                as u32;
            let e3 = dtrans[((e2 as usize).wrapping_add(head[i.wrapping_add(3)] as usize)) & dmask]
                as u32;
            if (e0 | e1 | e2 | e3) >= DPURE_MATCH_BIT {
                break;
            }
            s = e3 as usize;
            i = i.wrapping_add(4);
        }
    }
    while i < stop {
        match match_un_direct_step(
            m,
            d,
            dtrans,
            dmask,
            accepts,
            amask,
            idle_lim,
            two_starts,
            false,
            &mut s,
            &mut i,
            &mut win_lo,
        ) {
            UnStep::Cont => {}
            UnStep::Matched(_) => {
                return true;
            }
            UnStep::Dead => {
                return false;
            }
        }
    }
    while i < d.len() {
        if s <= idle_lim {
            return false;
        }
        match match_un_direct_step(
            m,
            d,
            dtrans,
            dmask,
            accepts,
            amask,
            idle_lim,
            two_starts,
            false,
            &mut s,
            &mut i,
            &mut win_lo,
        ) {
            UnStep::Cont => {}
            UnStep::Matched(_) => {
                return true;
            }
            UnStep::Dead => {
                return false;
            }
        }
    }
    un_eof_accepts(m, accepts, s >> 8, amask)
}

#[inline(always)]
pub(crate) fn match_un_plain_direct_win(
    m: &Matcher,
    d: &[u8],
    from: usize,
    two_starts: bool,
) -> FwdStep {
    let dtrans = &m.un.direct[..];
    let accepts = &m.un.accepts[..];
    let dmask = dtrans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    let min_accepts: usize = if two_starts { 3 } else { 2 };
    if !un_direct_ok(dtrans, accepts, dmask, amask, min_accepts) {
        return FwdStep::Overflow;
    }
    let init = un_init_direct(m, d, from, two_starts);
    if accepts[init & amask] != 0 && match_accept(m, accepts[init & amask], init, true, d, from) {
        return FwdStep::Match(from);
    }
    let idle_lim: usize = if two_starts { 512 } else { 256 };
    let mut s = init << 8;
    let mut win_lo = from;
    let mut i = from;
    while i < d.len() {
        match match_un_direct_step(
            m,
            d,
            dtrans,
            dmask,
            accepts,
            amask,
            idle_lim,
            two_starts,
            true,
            &mut s,
            &mut i,
            &mut win_lo,
        ) {
            UnStep::Cont => {}
            UnStep::Matched(pos) => {
                return FwdStep::Match(pos);
            }
            UnStep::Dead => {
                return FwdStep::NoMatch;
            }
        }
    }
    FwdStep::NoMatch
}

pub(crate) fn match_un_plain_direct_win1(m: &Matcher, d: &[u8], from: usize) -> FwdStep {
    match_un_plain_direct_win(m, d, from, false)
}

pub(crate) fn match_un_plain_direct_win2(m: &Matcher, d: &[u8], from: usize) -> FwdStep {
    match_un_plain_direct_win(m, d, from, true)
}

/// Anchored flat-DFA membership test (compact frame keeps `trans`/`tmask` in hardware registers).
pub(crate) fn match_run_anchored(m: &Matcher, d: &[u8]) -> bool {
    let trans = &m.fwd.trans[..];
    let accepts = &m.fwd.accepts[..];
    let tmask = trans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    if trans.is_empty()
        || accepts.len() < 2
        || (trans.len() & tmask) != 0
        || (accepts.len() & amask) != 0
    {
        return false;
    }
    if accepts[1] != 0 && match_accept(m, accepts[1], 1, false, d, 0) {
        return true;
    }
    let dtrans = &m.fwd.direct[..];
    let dmask = dtrans.len().wrapping_sub(1);
    if dtrans.len() >= 512 && dtrans.len() <= DIRECT_MAX_ENTRIES && (dtrans.len() & dmask) == 0 {
        let mut ds: usize = 256;
        let mut di: usize = 0;
        while di < d.len() {
            let e = dtrans[ds.wrapping_add(d[di] as usize) & dmask] as u32;
            if e < DPURE_MATCH_BIT {
                ds = e as usize;
                di = di.wrapping_add(1);
                continue;
            }
            if e >= DDEAD_U32 {
                if e == DDEAD_U32 {
                    return false;
                }
                let wr = match_fwd_direct_wide(m, d, di, ds >> 8);
                if wr.e == 0 {
                    return false;
                }
                ds = wr.st;
                di = wr.i;
                if wr.e >= PURE_MATCH_BIT
                    && ((wr.e & PURE_MATCH_BIT) != 0
                        || match_accept(m, accepts[(ds >> 8) & amask], ds >> 8, false, d, di))
                {
                    return true;
                }
                continue;
            }
            ds = (e & DSTATE_MASK) as usize;
            di = di.wrapping_add(1);
            if (e & DPURE_MATCH_BIT) != 0
                || match_accept(m, accepts[(ds >> 8) & amask], ds >> 8, false, d, di)
            {
                return true;
            }
        }
        return (accepts[(ds >> 8) & amask] & (1usize.wrapping_shl((m.stride & 63) as u32))) != 0;
    }
    let shift = m.fwd.shift as u32 & 31;
    let mut s = 1u32.wrapping_shl(shift as u32) & STATE_MASK;
    let mut i: usize = 0;
    while i < d.len() {
        let b = d[i];
        if b < 128 {
            let e =
                trans[((s as usize).wrapping_add(m.alphabet.ascii[b as usize] as usize)) & tmask];
            if e == 0 {
                return false;
            }
            if e < PURE_MATCH_BIT {
                s = e;
                i = i.wrapping_add(1);
                continue;
            }
            s = e & STATE_MASK;
            if (e & PURE_MATCH_BIT) != 0
                || match_accept(
                    m,
                    accepts[s.wrapping_shr(shift as u32) as usize & amask],
                    s.wrapping_shr(shift as u32) as usize,
                    false,
                    d,
                    i.wrapping_add(1),
                )
            {
                return true;
            }
            i = i.wrapping_add(1);
        } else {
            let ws = match_wide_step(m, d, i);
            if ws.width == 0 {
                return false;
            }
            let e = trans[((s as usize).wrapping_add(ws.cls)) & tmask];
            if e == 0 {
                return false;
            }
            s = e & STATE_MASK;
            if e >= PURE_MATCH_BIT
                && ((e & PURE_MATCH_BIT) != 0
                    || match_accept(
                        m,
                        accepts[s.wrapping_shr(shift as u32) as usize & amask],
                        s.wrapping_shr(shift as u32) as usize,
                        false,
                        d,
                        i.wrapping_add(ws.width),
                    ))
            {
                return true;
            }
            i = i.wrapping_add(ws.width);
        }
    }
    (accepts[s.wrapping_shr(shift as u32) as usize & amask]
        & (1usize.wrapping_shl((m.stride & 63) as u32)))
        != 0
}

/// Unanchored flat-DFA membership test dispatching to compact 4-arg loops (zero register spills,
/// local `tmask`/`amask` lets LLVM eliminate every inner-loop bounds check).
pub(crate) fn match_run_unanchored(m: &Matcher, d: &[u8], from: usize) -> bool {
    if let Some(td) = &m.teddy {
        return matches!(match_un_teddy(m, td, d, from, true), FwdStep::Match(_));
    }
    if inner_ready(m.inner, d, from) {
        let hit = inner_find_hit(m.inner, d, from);
        if hit >= d.len() {
            return false;
        }
        let floor = inner_start_floor(m.inner, d, from, hit);
        let step = if m.un.direct.len() >= 512 {
            match_un_inner_seeded_direct(m, d, floor, hit, true)
        } else {
            match_un_inner_seeded(m, d, floor, hit, true)
        };
        return matches!(step, FwdStep::Match(_));
    }
    if matches!(m.lead, LeadSkip::Exact { .. })
        && m.word_mask == 0
        && !m.ill_prev_word
        && !m.word_uni
        && m.prog.lead_lit.len() >= 2
    {
        return match_un_lead_exact_bool(m, d, from);
    }
    if !matches!(m.lead, LeadSkip::None) {
        return matches!(match_un_lead(m, d, from, true), FwdStep::Match(_));
    }
    if !matches!(m.skip, SkipKind::None) {
        return matches!(match_un_skip(m, d, from, true), FwdStep::Match(_));
    }
    if m.un.direct.len() >= 512 {
        return match_un_plain_direct_bool(m, d, from);
    }
    matches!(match_un_plain(m, d, from, true), FwdStep::Match(_))
}

/// Plain unanchored flat-DFA loop (no prefilter). Local `tmask`/`amask` proves zero bounds checks.
pub(crate) fn match_un_plain(m: &Matcher, d: &[u8], from: usize, is_bool: bool) -> FwdStep {
    if m.un.direct.len() >= 512 {
        if is_bool {
            return if match_un_plain_direct_bool(m, d, from) {
                FwdStep::Match(from)
            } else {
                FwdStep::NoMatch
            };
        }
        if m.word_mask == 0 || m.un.accepts.len() <= 2 {
            return match_un_plain_direct_win1(m, d, from);
        }
        return match_un_plain_direct_win2(m, d, from);
    }
    let trans = &m.un.trans[..];
    let accepts = &m.un.accepts[..];
    let tmask = trans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    if !un_compact_ok(trans, accepts, tmask, amask) {
        return un_bad_table(is_bool);
    }
    let min_bytes = m.prog.min_bytes;
    if is_bool && (from > d.len() || d.len().wrapping_sub(from) < min_bytes) {
        return FwdStep::NoMatch;
    }
    let shift = m.un.shift as u32 & 31;
    let start = 1u32.wrapping_shl(shift as u32) & STATE_MASK;
    let start_w = un_start_word(m, accepts, shift, start);
    let init: usize = if start_w != start && from > 0 && match_prev_word_bytes(m, d, from) {
        2
    } else {
        1
    };
    if accepts[init & amask] != 0 && match_accept(m, accepts[init & amask], init, true, d, from) {
        return FwdStep::Match(from);
    }
    let mut s: u32 = if init == 2 { start_w } else { start };
    let mut i = from;
    let mut win_lo = from;
    if is_bool {
        let stop = un_tail_stop(d.len(), min_bytes);
        while i < stop {
            match match_un_compact_step(
                m,
                d,
                trans,
                tmask,
                accepts,
                amask,
                shift,
                start,
                start_w,
                false,
                &mut s,
                &mut i,
                &mut win_lo,
            ) {
                UnStep::Cont => {}
                UnStep::Matched(_) => {
                    return FwdStep::Match(from);
                }
                UnStep::Dead => {
                    return FwdStep::NoMatch;
                }
            }
        }
        while i < d.len() {
            if s <= start_w {
                return FwdStep::NoMatch;
            }
            match match_un_compact_step(
                m,
                d,
                trans,
                tmask,
                accepts,
                amask,
                shift,
                start,
                start_w,
                false,
                &mut s,
                &mut i,
                &mut win_lo,
            ) {
                UnStep::Cont => {}
                UnStep::Matched(_) => {
                    return FwdStep::Match(from);
                }
                UnStep::Dead => {
                    return FwdStep::NoMatch;
                }
            }
        }
        return un_eof_step(
            m,
            accepts,
            s.wrapping_shr(shift as u32) as usize,
            amask,
            from,
            true,
        );
    }
    while i < d.len() {
        match match_un_compact_step(
            m,
            d,
            trans,
            tmask,
            accepts,
            amask,
            shift,
            start,
            start_w,
            true,
            &mut s,
            &mut i,
            &mut win_lo,
        ) {
            UnStep::Cont => {}
            UnStep::Matched(pos) => {
                return FwdStep::Match(pos);
            }
            UnStep::Dead => {
                return FwdStep::NoMatch;
            }
        }
    }
    FwdStep::NoMatch
}

/// Unanchored flat-DFA scan for `SkipKind.Range` (zero per-byte enum dispatch; 16B scalar lead-in
/// stays at ~1 cyc/B on dense ranges like `a..o` while jumping to 64B AVX2 `skip_range` on sparse runs).
pub(crate) fn match_un_range_direct(
    m: &Matcher,
    d: &[u8],
    from: usize,
    lo: u8,
    span: u8,
    is_bool: bool,
) -> FwdStep {
    let dtrans = &m.un.direct[..];
    let accepts = &m.un.accepts[..];
    let dmask = dtrans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    if !un_direct_ok(dtrans, accepts, dmask, amask, 2) {
        return un_bad_table(is_bool);
    }
    let two_starts = m.word_mask != 0 && accepts.len() > 2;
    let start_w: usize = if two_starts { 512 } else { 256 };
    let mut s = un_init_direct(m, d, from, two_starts) << 8;
    let mut win_lo = from;
    let mut i = from;
    let track_win = !is_bool;
    while i < d.len() {
        if s <= start_w && d[i].wrapping_sub(lo) > span {
            let hit = un_range_hit(d, i, lo, span);
            if hit >= d.len() {
                return FwdStep::NoMatch;
            }
            un_jump_direct(m, d, hit, two_starts, &mut s, &mut i, &mut win_lo);
        }
        match match_un_direct_step(
            m,
            d,
            dtrans,
            dmask,
            accepts,
            amask,
            start_w,
            two_starts,
            track_win,
            &mut s,
            &mut i,
            &mut win_lo,
        ) {
            UnStep::Cont => {}
            UnStep::Matched(pos) => {
                return FwdStep::Match(pos);
            }
            UnStep::Dead => {
                return FwdStep::NoMatch;
            }
        }
    }
    un_eof_step(m, accepts, s >> 8, amask, win_lo, is_bool)
}

pub(crate) fn match_un_range(
    m: &Matcher,
    d: &[u8],
    from: usize,
    lo: u8,
    span: u8,
    is_bool: bool,
) -> FwdStep {
    if m.un.direct.len() >= 512 {
        return match_un_range_direct(m, d, from, lo, span, is_bool);
    }
    let trans = &m.un.trans[..];
    let accepts = &m.un.accepts[..];
    let tmask = trans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    if !un_compact_ok(trans, accepts, tmask, amask) {
        return un_bad_table(is_bool);
    }
    let shift = m.un.shift as u32 & 31;
    let start = 1u32.wrapping_shl(shift as u32) & STATE_MASK;
    let start_w = un_start_word(m, accepts, shift, start);
    let mut s = un_init_compact(m, d, from, start, start_w);
    let mut win_lo = from;
    let mut i = from;
    let track_win = !is_bool;
    while i < d.len() {
        if s <= start_w && d[i].wrapping_sub(lo) > span {
            let hit = un_range_hit(d, i, lo, span);
            if hit >= d.len() {
                return FwdStep::NoMatch;
            }
            un_jump_compact(m, d, hit, start, start_w, &mut s, &mut i, &mut win_lo);
        }
        match match_un_compact_step(
            m,
            d,
            trans,
            tmask,
            accepts,
            amask,
            shift,
            start,
            start_w,
            track_win,
            &mut s,
            &mut i,
            &mut win_lo,
        ) {
            UnStep::Cont => {}
            UnStep::Matched(pos) => {
                return FwdStep::Match(pos);
            }
            UnStep::Dead => {
                return FwdStep::NoMatch;
            }
        }
    }
    un_eof_step(
        m,
        accepts,
        s.wrapping_shr(shift as u32) as usize,
        amask,
        win_lo,
        is_bool,
    )
}

/// Unanchored flat-DFA scan accelerated by `m.skip` (`Byte`/`Byte2`/`Byte3`/`Fold2`/`Fold3`/`Range`).
pub(crate) fn match_un_skip(m: &Matcher, d: &[u8], from: usize, is_bool: bool) -> FwdStep {
    if let SkipKind::Range { lo, span } = m.skip {
        if m.un.direct.len() >= 512 {
            return match_un_range_direct(m, d, from, lo, span, is_bool);
        }
        return match_un_range(m, d, from, lo, span, is_bool);
    }
    let trans = &m.un.trans[..];
    let accepts = &m.un.accepts[..];
    let tmask = trans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    if !un_compact_ok(trans, accepts, tmask, amask) {
        return un_bad_table(is_bool);
    }
    let shift = m.un.shift as u32 & 31;
    let start = 1u32.wrapping_shl(shift as u32) & STATE_MASK;
    let start_w = un_start_word(m, accepts, shift, start);
    let mut is_single = false;
    let mut is_fold = false;
    let mut ka: u8 = 0;
    let mut kb: u8 = 0;
    let mut kc: u8 = 0;
    match m.skip {
        SkipKind::Byte { b } => {
            is_single = true;
            ka = b;
            kb = b;
            kc = b;
        }
        SkipKind::Byte2 { a, b } => {
            ka = a;
            kb = b;
            kc = b;
        }
        SkipKind::Byte3 { a, b, c } => {
            ka = a;
            kb = b;
            kc = c;
        }
        SkipKind::Fold2 { a, b } => {
            is_fold = true;
            ka = a;
            kb = b;
            kc = b;
        }
        SkipKind::Fold3 { a, b, c } => {
            is_fold = true;
            ka = a;
            kb = b;
            kc = c;
        }
        _ => {}
    }
    let fmask: u8 = if is_fold { 32 } else { 0 };
    let mut s = un_init_compact(m, d, from, start, start_w);
    let mut win_lo = from;
    let mut i = from;
    let track_win = !is_bool;
    while i < d.len() {
        if s <= start_w {
            let v = d[i] | fmask;
            if v != ka && v != kb && v != kc {
                let hit: usize = if is_single {
                    find_byte(d, i.wrapping_add(1), d.len(), ka)
                } else if is_fold {
                    skip_fold3(d, i.wrapping_add(1), ka, kb, kc)
                } else {
                    find_byte3(d, i.wrapping_add(1), d.len(), ka, kb, kc)
                };
                if hit >= d.len() {
                    return FwdStep::NoMatch;
                }
                un_jump_compact(m, d, hit, start, start_w, &mut s, &mut i, &mut win_lo);
            }
        }
        match match_un_compact_step(
            m,
            d,
            trans,
            tmask,
            accepts,
            amask,
            shift,
            start,
            start_w,
            track_win,
            &mut s,
            &mut i,
            &mut win_lo,
        ) {
            UnStep::Cont => {}
            UnStep::Matched(pos) => {
                return FwdStep::Match(pos);
            }
            UnStep::Dead => {
                return FwdStep::NoMatch;
            }
        }
    }
    un_eof_step(
        m,
        accepts,
        s.wrapping_shr(shift as u32) as usize,
        amask,
        win_lo,
        is_bool,
    )
}

/// Unanchored flat-DFA scan accelerated by multi-literal SIMD `Teddy` prefilter.
pub(crate) fn match_un_teddy(
    m: &Matcher,
    td: &Teddy,
    d: &[u8],
    from: usize,
    is_bool: bool,
) -> FwdStep {
    let trans = &m.un.trans[..];
    let accepts = &m.un.accepts[..];
    let tmask = trans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    if !un_compact_ok(trans, accepts, tmask, amask) {
        return un_bad_table(is_bool);
    }
    let shift = m.un.shift as u32 & 31;
    let start = 1u32.wrapping_shl(shift as u32) & STATE_MASK;
    let start_w = un_start_word(m, accepts, shift, start);
    let mut s = un_init_compact(m, d, from, start, start_w);
    let mut win_lo = from;
    let mut i = from;
    let track_win = !is_bool;
    while i < d.len() {
        if s <= start_w {
            let hit = td.find_candidate_at(d, i);
            if hit >= d.len() {
                return FwdStep::NoMatch;
            }
            if hit > i {
                un_jump_compact(m, d, hit, start, start_w, &mut s, &mut i, &mut win_lo);
            }
        }
        match match_un_compact_step(
            m,
            d,
            trans,
            tmask,
            accepts,
            amask,
            shift,
            start,
            start_w,
            track_win,
            &mut s,
            &mut i,
            &mut win_lo,
        ) {
            UnStep::Cont => {}
            UnStep::Matched(pos) => {
                return FwdStep::Match(pos);
            }
            UnStep::Dead => {
                return FwdStep::NoMatch;
            }
        }
    }
    un_eof_step(
        m,
        accepts,
        s.wrapping_shr(shift as u32) as usize,
        amask,
        win_lo,
        is_bool,
    )
}

/// Teddy prefix-prefiltered forward-DFA search used when `m.un` overflowed while `m.fwd` built,
/// with a strict linear-time work budget falling back to `bytes_search_fwd64` / `bytes_search_slow`.
pub(crate) fn search_teddy_fwd(m: &Matcher, td: &Teddy, d: &[u8], from: usize) -> Option<Span> {
    let mut at = from;
    let mut failed: usize = 0;
    while at < d.len() {
        let lo = td.find_candidate_at(d, at);
        if lo >= d.len() {
            return None;
        }
        match str_fwd_longest(m, d, lo, if failed == 0 { usize::MAX } else { 64 }) {
            FwdStep::Overflow => {
                return if m.accepts.len() <= 64 {
                    bytes_search_fwd64(m, d, lo)
                } else {
                    bytes_search_slow(m, d, lo)
                };
            }
            FwdStep::Match(hi) => {
                return Some(Span { lo, hi });
            }
            FwdStep::NoMatch => {}
        }
        failed = failed.wrapping_add(1);
        if failed >= 32 && failed.wrapping_mul(64) > (lo.wrapping_sub(from).wrapping_add(64)) {
            return if m.accepts.len() <= 64 {
                bytes_search_fwd64(m, d, lo)
            } else {
                bytes_search_slow(m, d, lo)
            };
        }
        let w = match_utf8(d, lo);
        at = lo.wrapping_add(if w == 0 { 1 } else { w });
    }
    None
}

/// Next candidate `>= i` for exact `lit` (`lit.len >= 2`); skips `find` on hits and `<= 64`B tails.
#[inline]
pub(crate) fn lead_exact_hit(d: &[u8], i: usize, lit: &[u8], b0: u8, b1: u8, blast: u8) -> usize {
    assert!(i <= d.len() && lit.len() >= 2);
    let rem = d.len().wrapping_sub(i);
    let loff = lit.len().wrapping_sub(1);
    if rem < lit.len() {
        return d.len();
    }
    if d[i] == b0 && d[i.wrapping_add(1)] == b1 && d[i.wrapping_add(loff)] == blast {
        return i;
    }
    if rem == lit.len() {
        return d.len();
    }
    if rem <= 64 {
        let lim = d.len().wrapping_sub(loff);
        let mut p = i.wrapping_add(1);
        let mut misses: usize = 0;
        while p < lim {
            let hit = find_byte(d, p, lim, b0);
            if hit >= lim {
                return d.len();
            }
            if d[hit.wrapping_add(1)] == b1 && d[hit.wrapping_add(loff)] == blast {
                return hit;
            }
            misses = misses.wrapping_add(1);
            p = hit.wrapping_add(1);
            if misses >= 2 {
                return find_run(d, p, d.len(), lit);
            }
        }
        return d.len();
    }
    find_run(d, i.wrapping_add(1), d.len(), lit)
}

/// Bool-only exact-lead unanchored ASCII DFA scan without word-boundary transitions.
pub(crate) fn match_un_lead_exact_bool(m: &Matcher, d: &[u8], from: usize) -> bool {
    let lit = m.prog.lead_lit.as_bytes();
    if from > d.len() || lit.len() < 2 || d.len().wrapping_sub(from) < lit.len() {
        return false;
    }
    let trans = &m.un.trans[..];
    let accepts = &m.un.accepts[..];
    let tmask = trans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    if !un_compact_ok(trans, accepts, tmask, amask) {
        return false;
    }
    let shift = m.un.shift as u32 & 31;
    let start = 1u32.wrapping_shl(shift as u32) & STATE_MASK;
    let mut o1: usize = 0;
    let mut c1 = lit[0];
    let mut o2: usize = 1;
    let mut c2 = lit[1];
    if let LeadSkip::Exact {
        o1: po1,
        c1: pc1,
        o2: po2,
        c2: pc2,
        ..
    } = m.lead
        && po1 < lit.len()
        && po2 < lit.len()
    {
        o1 = po1;
        c1 = pc1;
        o2 = po2;
        c2 = pc2;
    }
    let mut s = start;
    let mut i = from;
    let mut win = from;
    while i < d.len() {
        if s == start {
            let hit = un_lead_exact_hit(d, i, lit, o1, c1, o2, c2);
            if hit >= d.len() {
                return false;
            }
            i = hit;
            win = hit;
        }
        let b = d[i];
        if b >= 128 {
            return matches!(match_un_lead(m, d, win, true), FwdStep::Match(_));
        }
        let e = trans[((s as usize).wrapping_add(m.alphabet.ascii[b as usize] as usize)) & tmask];
        if e == 0 {
            return false;
        }
        if e < PURE_MATCH_BIT {
            s = e;
            i = i.wrapping_add(1);
            continue;
        }
        s = e & STATE_MASK;
        i = i.wrapping_add(1);
        let idx = s.wrapping_shr(shift as u32) as usize;
        if (e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[idx & amask], idx, true, d, i) {
            return true;
        }
    }
    un_eof_accepts(m, accepts, s.wrapping_shr(shift as u32) as usize, amask)
}

/// Unanchored flat-DFA scan accelerated by `Copy` `m.lead` + borrowed `m.prog.lead_lit` slice.
pub(crate) fn match_un_lead(m: &Matcher, d: &[u8], from: usize, is_bool: bool) -> FwdStep {
    let trans = &m.un.trans[..];
    let accepts = &m.un.accepts[..];
    let tmask = trans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    if !un_compact_ok(trans, accepts, tmask, amask) {
        return un_bad_table(is_bool);
    }
    let shift = m.un.shift as u32 & 31;
    let start = 1u32.wrapping_shl(shift as u32) & STATE_MASK;
    let start_w = un_start_word(m, accepts, shift, start);
    let lead = m.lead;
    let lit = m.prog.lead_lit.as_bytes();
    let mut s = un_init_compact(m, d, from, start, start_w);
    let mut win_lo = from;
    let mut i = from;
    let track_win = !is_bool;
    while i < d.len() {
        if s <= start_w {
            let hit: usize = match lead {
                LeadSkip::Exact { o1, c1, o2, c2, .. } => {
                    if lit.len() >= 2 && o1 < lit.len() && o2 < lit.len() {
                        un_lead_exact_hit(d, i, lit, o1, c1, o2, c2)
                    } else {
                        lead_next(lead, lit, d, i)
                    }
                }
                LeadSkip::Fold {
                    o1,
                    c1,
                    m1,
                    o2,
                    c2,
                    m2,
                    ..
                } => {
                    if d.len().wrapping_sub(i) < lit.len() {
                        d.len()
                    } else if o1 < lit.len() && o2 < lit.len() {
                        if (d[i.wrapping_add(o1)] | m1) == c1 && (d[i.wrapping_add(o2)] | m2) == c2
                        {
                            i
                        } else {
                            lead_next(lead, lit, d, i.wrapping_add(1))
                        }
                    } else {
                        lead_next(lead, lit, d, i)
                    }
                }
                LeadSkip::Byte3 { a, b: b3, c } => {
                    if d[i] == a || d[i] == b3 || d[i] == c {
                        i
                    } else {
                        find_byte3(d, i.wrapping_add(1), d.len(), a, b3, c)
                    }
                }
                LeadSkip::None => i,
            };
            if hit >= d.len() {
                return FwdStep::NoMatch;
            }
            if hit > i {
                un_jump_compact(m, d, hit, start, start_w, &mut s, &mut i, &mut win_lo);
            }
        }
        match match_un_compact_step(
            m,
            d,
            trans,
            tmask,
            accepts,
            amask,
            shift,
            start,
            start_w,
            track_win,
            &mut s,
            &mut i,
            &mut win_lo,
        ) {
            UnStep::Cont => {}
            UnStep::Matched(pos) => {
                return FwdStep::Match(pos);
            }
            UnStep::Dead => {
                return FwdStep::NoMatch;
            }
        }
    }
    un_eof_step(
        m,
        accepts,
        s.wrapping_shr(shift as u32) as usize,
        amask,
        win_lo,
        is_bool,
    )
}

/// Unanchored flat-DFA scan accelerated by `m.inner` starting at an already-located `first_hit`.
pub(crate) fn match_un_inner_seeded_direct(
    m: &Matcher,
    d: &[u8],
    from: usize,
    first_hit: usize,
    is_bool: bool,
) -> FwdStep {
    let dtrans = &m.un.direct[..];
    let accepts = &m.un.accepts[..];
    let dmask = dtrans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    if !un_direct_ok(dtrans, accepts, dmask, amask, 2) {
        return un_bad_table(is_bool);
    }
    let two_starts = m.word_mask != 0 && accepts.len() > 2;
    let start_w: usize = if two_starts { 512 } else { 256 };
    let min_b = inner_min_before(m.inner);
    let mut s = un_init_direct(m, d, from, two_starts) << 8;
    let mut win_lo = from;
    let mut i = from;
    if !is_bool {
        let mut scan_lim: usize = if first_hit < min_b {
            0
        } else if first_hit.wrapping_sub(min_b) < d.len() {
            first_hit.wrapping_sub(min_b).wrapping_add(1)
        } else {
            d.len()
        };
        while i < d.len() {
            if s <= start_w && i >= scan_lim {
                let hit = inner_find_hit(m.inner, d, i);
                if hit >= d.len() {
                    return FwdStep::NoMatch;
                }
                scan_lim = if hit < min_b {
                    0
                } else if hit.wrapping_sub(min_b) < d.len() {
                    hit.wrapping_sub(min_b).wrapping_add(1)
                } else {
                    d.len()
                };
                let floor = inner_start_floor(m.inner, d, i, hit);
                if floor > i {
                    un_jump_direct(m, d, floor, two_starts, &mut s, &mut i, &mut win_lo);
                }
            }
            while i < d.len() {
                let e = dtrans[s.wrapping_add(d[i] as usize) & dmask] as u32;
                if e < DPURE_MATCH_BIT {
                    s = e as usize;
                    i = i.wrapping_add(1);
                    if s <= start_w {
                        win_lo = i;
                        if i >= scan_lim {
                            break;
                        }
                    }
                    continue;
                }
                match match_un_direct_step(
                    m,
                    d,
                    dtrans,
                    dmask,
                    accepts,
                    amask,
                    start_w,
                    two_starts,
                    true,
                    &mut s,
                    &mut i,
                    &mut win_lo,
                ) {
                    UnStep::Cont => {
                        if s <= start_w && i >= scan_lim {
                            break;
                        }
                    }
                    UnStep::Matched(pos) => {
                        return FwdStep::Match(pos);
                    }
                    UnStep::Dead => {
                        return FwdStep::NoMatch;
                    }
                }
            }
        }
        return FwdStep::NoMatch;
    }
    let mut next_hit = first_hit;
    let track_win = !is_bool;
    while i < d.len() {
        if s <= start_w && i.wrapping_add(min_b) > next_hit {
            let hit = inner_find_hit(m.inner, d, i);
            if hit >= d.len() {
                return FwdStep::NoMatch;
            }
            next_hit = hit;
            let floor = inner_start_floor(m.inner, d, i, hit);
            if floor > i {
                un_jump_direct(m, d, floor, two_starts, &mut s, &mut i, &mut win_lo);
            }
        }
        match match_un_direct_step(
            m,
            d,
            dtrans,
            dmask,
            accepts,
            amask,
            start_w,
            two_starts,
            track_win,
            &mut s,
            &mut i,
            &mut win_lo,
        ) {
            UnStep::Cont => {}
            UnStep::Matched(pos) => {
                return FwdStep::Match(pos);
            }
            UnStep::Dead => {
                return FwdStep::NoMatch;
            }
        }
    }
    un_eof_step(m, accepts, s >> 8, amask, win_lo, is_bool)
}

pub(crate) fn match_un_inner_seeded(
    m: &Matcher,
    d: &[u8],
    from: usize,
    first_hit: usize,
    is_bool: bool,
) -> FwdStep {
    if m.un.direct.len() >= 512 {
        return match_un_inner_seeded_direct(m, d, from, first_hit, is_bool);
    }
    let trans = &m.un.trans[..];
    let accepts = &m.un.accepts[..];
    let tmask = trans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    if !un_compact_ok(trans, accepts, tmask, amask) {
        return un_bad_table(is_bool);
    }
    let shift = m.un.shift as u32 & 31;
    let start = 1u32.wrapping_shl(shift as u32) & STATE_MASK;
    let start_w = un_start_word(m, accepts, shift, start);
    let min_b = inner_min_before(m.inner);
    let mut s = un_init_compact(m, d, from, start, start_w);
    let mut win_lo = from;
    let mut i = from;
    let mut next_hit = first_hit;
    let track_win = !is_bool;
    while i < d.len() {
        if s <= start_w && i.wrapping_add(min_b) > next_hit {
            let hit = inner_find_hit(m.inner, d, i);
            if hit >= d.len() {
                return FwdStep::NoMatch;
            }
            next_hit = hit;
            let floor = inner_start_floor(m.inner, d, i, hit);
            if floor > i {
                un_jump_compact(m, d, floor, start, start_w, &mut s, &mut i, &mut win_lo);
            }
        }
        match match_un_compact_step(
            m,
            d,
            trans,
            tmask,
            accepts,
            amask,
            shift,
            start,
            start_w,
            track_win,
            &mut s,
            &mut i,
            &mut win_lo,
        ) {
            UnStep::Cont => {}
            UnStep::Matched(pos) => {
                return FwdStep::Match(pos);
            }
            UnStep::Dead => {
                return FwdStep::NoMatch;
            }
        }
    }
    un_eof_step(
        m,
        accepts,
        s.wrapping_shr(shift as u32) as usize,
        amask,
        win_lo,
        is_bool,
    )
}
