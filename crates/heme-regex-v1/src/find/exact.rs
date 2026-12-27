//! Exact-lead and rare-pair SIMD scanning plus `find_all_dfa_into` for
//! `pkg/regex/match/find.blood`.
use crate::*;

/// Fast exact equality of `d[cand..cand + lit.len]` against `lit` using overlapping `u64`/`u32`
/// loads for `lit.len <= 16` (avoiding a `memcmp` call on every candidate match).
// Runs for every candidate. With a mere hint, rustc makes it a call and saves a dozen registers.
#[inline(always)]
pub(crate) fn lead_exact_eq(d: &[u8], cand: usize, lit: &[u8]) -> bool {
    assert!(cand <= d.len() && d.len().wrapping_sub(cand) >= lit.len());
    let n = lit.len();
    if n >= 8 {
        if load_u64_le(d, cand) != load_u64_le(lit, 0) {
            return false;
        }
        if n <= 16 {
            return load_u64_le(d, cand.wrapping_add(n).wrapping_sub(8))
                == load_u64_le(lit, n.wrapping_sub(8));
        }
        return d[cand.wrapping_add(8)..cand.wrapping_add(n)] == lit[8..n];
    }
    if n >= 4 {
        return load_u32_le(d, cand) == load_u32_le(lit, 0)
            && load_u32_le(d, cand.wrapping_add(n).wrapping_sub(4))
                == load_u32_le(lit, n.wrapping_sub(4));
    }
    let mut k: usize = 0;
    while k < n {
        if d[cand.wrapping_add(k)] != lit[k] {
            return false;
        }
        k = k.wrapping_add(1);
    }
    true
}

/// Earliest occurrence of `lit` (`lit.len >= 2`) at or after `from` in `d`, probing the rarest byte
/// `b1 = lit[o1]` via `std.bytes.find_byte` and verifying `b2 = lit[o2]` before `lead_exact_eq`.
/// Falls back to `std.bytes.find` once `false_hits` reaches 32 so adversarial haystacks dense in
/// `b1` never degenerate.
#[inline]
pub(crate) fn lead_exact_find_rare(
    d: &[u8],
    from: usize,
    lit: &[u8],
    o1: usize,
    b1: u8,
    o2: usize,
    b2: u8,
    false_hits: &mut usize,
) -> usize {
    assert!(from <= d.len() && lit.len() >= 2 && o1 < lit.len() && o2 < lit.len());
    let n = lit.len();
    if d.len().wrapping_sub(from) < n {
        return d.len();
    }
    if *false_hits >= 32 {
        let hit = find_run(d, from, d.len(), lit);
        if hit < d.len() {
            *false_hits >>= 1;
        }
        return hit;
    }
    let lim = d.len().wrapping_sub(n.wrapping_sub(o1)).wrapping_add(1);
    let mut at = from;
    while at.wrapping_add(o1) < lim {
        let hit = find_byte(d, at.wrapping_add(o1), lim, b1);
        if hit >= lim {
            return d.len();
        }
        let cand = hit.wrapping_sub(o1);
        if d[cand.wrapping_add(o2)] == b2 && lead_exact_eq(d, cand, lit) {
            if *false_hits > 0 {
                *false_hits >>= 1;
            }
            return cand;
        }
        *false_hits = (*false_hits).wrapping_add(1);
        at = cand.wrapping_add(1);
        if *false_hits >= 32 {
            let fb = find_run(d, at, d.len(), lit);
            if fb < d.len() {
                *false_hits >>= 1;
            }
            return fb;
        }
    }
    d.len()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LeadPrestep {
    pub(crate) st: u32,
    pub(crate) e: u32,
    pub(crate) bail: bool,
}

pub(crate) fn lead_prestep_state(
    m: &Matcher,
    trans: &[u32],
    tmask: usize,
    shift: u32,
    lit: &[u8],
    init_st: u32,
) -> LeadPrestep {
    let mut st = init_st.wrapping_shl(shift as u32) & STATE_MASK;
    let mut last_e: u32 = 0;
    let mut k: usize = 0;
    while k < lit.len() {
        let lb = lit[k];
        if lb >= 128 {
            return LeadPrestep {
                st: 0,
                e: 0,
                bail: true,
            };
        }
        let e = trans[((st as usize).wrapping_add(m.alphabet.ascii[lb as usize] as usize)) & tmask];
        if e == 0 {
            return LeadPrestep {
                st: 0,
                e: 0,
                bail: false,
            };
        }
        if k.wrapping_add(1) < lit.len() && e >= PURE_MATCH_BIT {
            return LeadPrestep {
                st: 0,
                e: 0,
                bail: true,
            };
        }
        last_e = e;
        st = e & STATE_MASK;
        k = k.wrapping_add(1);
    }
    LeadPrestep {
        st,
        e: last_e,
        bail: false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LeadExactStep {
    pub(crate) status: u8,
    pub(crate) next: usize,
}

/// Verify one exact-lead candidate with the pre-stepped post-prefix DFA state and either emit its
/// leftmost-longest span (`status = 1`), report no match and advance by one byte (`status = 0`,
/// `next = cand + 1`), or bail out to resume at the candidate (`status = 2`, `next = cand`) when
/// speculative scanning exceeds the 256-byte budget. The flat DFA is leftmost-longest regardless
/// of alternative order; ordered leftmost-first lives in Pike.
#[inline(always)]
pub(crate) fn lead_exact_step(
    m: &Matcher,
    d: &[u8],
    cand: usize,
    lit_len: usize,
    has_w: bool,
    ps1: &LeadPrestep,
    ps2: &LeadPrestep,
    shift: u32,
    trans: &[u32],
    accepts: &[usize],
    tmask: usize,
    amask: usize,
    out: &mut Vec<Span>,
) -> LeadExactStep {
    let use_w = has_w && cand > 0 && match_prev_word_bytes(m, d, cand);
    let mut st: u32 = if use_w { ps2.st } else { ps1.st };
    if st == 0 {
        return LeadExactStep {
            status: 0,
            next: cand.wrapping_add(1),
        };
    }
    let le: u32 = if use_w { ps2.e } else { ps1.e };
    let mut p = cand.wrapping_add(lit_len);
    let mut best: Option<usize> = if (le & PURE_MATCH_BIT) != 0 {
        Some(p)
    } else if le >= PURE_MATCH_BIT {
        let lidx = st.wrapping_shr(shift as u32) as usize & amask;
        if match_accept(m, accepts[lidx], lidx, false, d, p) {
            Some(p)
        } else {
            None
        }
    } else {
        None
    };
    let mut spec_base = p;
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
                    return LeadExactStep {
                        status: 2,
                        next: cand,
                    };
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
                return LeadExactStep {
                    status: 2,
                    next: cand,
                };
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
                return LeadExactStep {
                    status: 2,
                    next: cand,
                };
            }
        }
    }
    if let Some(hi) = best {
        out.push(Span { lo: cand, hi });
        return LeadExactStep {
            status: 1,
            next: hi,
        };
    }
    LeadExactStep {
        status: 0,
        next: cand.wrapping_add(1),
    }
}

#[inline(always)]
pub(crate) fn lead_exact_drain_hits(
    m: &Matcher,
    d: &[u8],
    lit: &[u8],
    lit_len: usize,
    has_w: bool,
    o2: usize,
    b2: u8,
    ps1: &LeadPrestep,
    ps2: &LeadPrestep,
    shift: u32,
    trans: &[u32],
    accepts: &[usize],
    tmask: usize,
    amask: usize,
    base: usize,
    hits_in: usize,
    min_start: &mut usize,
    out: &mut Vec<Span>,
) -> Option<usize> {
    let mut hits = hits_in;
    while hits != 0 {
        let cand = base.wrapping_add(hits.trailing_zeros() as usize);
        hits = hits & hits.wrapping_sub(1);
        if cand < *min_start {
            continue;
        }
        if d[cand.wrapping_add(o2)] == b2 && lead_exact_eq(d, cand, lit) {
            let stp = lead_exact_step(
                m, d, cand, lit_len, has_w, ps1, ps2, shift, trans, accepts, tmask, amask, out,
            );
            if stp.status == 2 {
                return Some(cand);
            }
            *min_start = stp.next;
        }
    }
    None
}

/// Fused `find_all` for an unanchored flat-DFA `Matcher` with a mandatory exact ASCII prefix
/// `m.prog.lead_lit` (`len >= 2`), including word-boundary patterns (`word_start == 2`, keeping
/// separate pre-stepped post-prefix states for non-word- and word-preceded positions).
/// Hoists the rarest-byte SIMD slices and `u8x32` splats once across the whole haystack and
/// verifies each exact-lead hit inline.
/// Returns `d.len + 1` when complete, or a candidate offset to resume in `search_at` whenever
/// speculative scanning advances 256 bytes past the most recent accepting endpoint (or
/// post-prefix start) without committing a new acceptance.
pub(crate) fn find_all_lead_exact_into(
    m: &Matcher,
    d: &[u8],
    o1: usize,
    b1: u8,
    o2: usize,
    b2: u8,
    out: &mut Vec<Span>,
) -> usize {
    let lit = m.prog.lead_lit.as_bytes();
    let lit_len = lit.len();
    let need: usize = if m.prog.min_bytes > lit_len {
        m.prog.min_bytes
    } else {
        lit_len
    };
    if lit_len < 2 || d.len() < need {
        return d.len().wrapping_add(1);
    }
    if o1 >= lit_len || o2 >= lit_len {
        return 0;
    }
    let trans = &m.fwd.trans[..];
    let accepts = &m.fwd.accepts[..];
    let tmask = trans.len().wrapping_sub(1);
    let amask = accepts.len().wrapping_sub(1);
    if trans.is_empty()
        || accepts.len() < 2
        || (trans.len() & tmask) != 0
        || (accepts.len() & amask) != 0
    {
        return 0;
    }
    let has_w = m.word_start != 1;
    if has_w && (m.word_start != 2 || accepts.len() < 3) {
        return 0;
    }
    if accepts[1 & amask] != 0 || (has_w && accepts[2 & amask] != 0) {
        return 0;
    }
    let shift = m.fwd.shift as u32 & 31;
    let ps1 = lead_prestep_state(m, trans, tmask, shift, lit, 1);
    if ps1.bail {
        return 0;
    }
    let ps2 = if has_w {
        lead_prestep_state(m, trans, tmask, shift, lit, 2)
    } else {
        ps1
    };
    if ps2.bail {
        return 0;
    }
    if ps1.st == 0 && (!has_w || ps2.st == 0) {
        return 0;
    }
    let mut at: usize = 0;
    let mut min_start: usize = 0;
    let stop = d.len().wrapping_sub(need);
    let starts = stop.wrapping_add(1);
    let mut false_hits: usize = 0;
    if starts >= 64 {
        let s1 = &d[o1..o1.wrapping_add(starts)];
        let s2 = &d[o2..o2.wrapping_add(starts)];
        if s1.len() == starts && s2.len() == starts {
            let vb1 = U8x32::splat(b1);
            let vb2 = U8x32::splat(b2);
            if starts >= 128 {
                let lim128 = starts.wrapping_sub(128);
                while at <= lim128 {
                    let c0 = U8x32::load(s1, at).eq(vb1);
                    let c1 = U8x32::load(s1, at.wrapping_add(32)).eq(vb1);
                    let c2 = U8x32::load(s1, at.wrapping_add(64)).eq(vb1);
                    let c3 = U8x32::load(s1, at.wrapping_add(96)).eq(vb1);
                    if ((c0 | c1) | (c2 | c3)).any() {
                        let ha = (c0 & U8x32::load(s2, at).eq(vb2)).bitmask() as usize
                            | (((c1 & U8x32::load(s2, at.wrapping_add(32)).eq(vb2)).bitmask()
                                as usize)
                                << 32);
                        if ha != 0
                            && let Some(bail) = lead_exact_drain_hits(
                                m,
                                d,
                                lit,
                                lit_len,
                                has_w,
                                o2,
                                b2,
                                &ps1,
                                &ps2,
                                shift,
                                trans,
                                accepts,
                                tmask,
                                amask,
                                at,
                                ha,
                                &mut min_start,
                                out,
                            )
                        {
                            return bail;
                        }
                        if min_start < at.wrapping_add(128) {
                            let hb = (c2 & U8x32::load(s2, at.wrapping_add(64)).eq(vb2)).bitmask()
                                as usize
                                | (((c3 & U8x32::load(s2, at.wrapping_add(96)).eq(vb2)).bitmask()
                                    as usize)
                                    << 32);
                            if hb != 0
                                && let Some(bail) = lead_exact_drain_hits(
                                    m,
                                    d,
                                    lit,
                                    lit_len,
                                    has_w,
                                    o2,
                                    b2,
                                    &ps1,
                                    &ps2,
                                    shift,
                                    trans,
                                    accepts,
                                    tmask,
                                    amask,
                                    at.wrapping_add(64),
                                    hb,
                                    &mut min_start,
                                    out,
                                )
                            {
                                return bail;
                            }
                        }
                        if min_start > at.wrapping_add(128) {
                            at = min_start.wrapping_sub(128);
                        }
                    }
                    at = at.wrapping_add(128);
                }
            }
            if at.wrapping_add(64) <= starts {
                let c0 = U8x32::load(s1, at).eq(vb1);
                let c1 = U8x32::load(s1, at.wrapping_add(32)).eq(vb1);
                if (c0 | c1).any() {
                    let h0: usize = if c0.any() {
                        (c0 & U8x32::load(s2, at).eq(vb2)).bitmask() as usize
                    } else {
                        0
                    };
                    let h1: usize = if c1.any() {
                        (c1 & U8x32::load(s2, at.wrapping_add(32)).eq(vb2)).bitmask() as usize
                    } else {
                        0
                    };
                    let h = h0 | (h1 << 32);
                    if h != 0
                        && let Some(bail) = lead_exact_drain_hits(
                            m,
                            d,
                            lit,
                            lit_len,
                            has_w,
                            o2,
                            b2,
                            &ps1,
                            &ps2,
                            shift,
                            trans,
                            accepts,
                            tmask,
                            amask,
                            at,
                            h,
                            &mut min_start,
                            out,
                        )
                    {
                        return bail;
                    }
                }
                at = if min_start > at.wrapping_add(64) {
                    min_start
                } else {
                    at.wrapping_add(64)
                };
            }
        }
    }
    let mut tail: usize = if min_start > at { min_start } else { at };
    while tail <= stop {
        let cand = lead_exact_find_rare(d, tail, lit, o1, b1, o2, b2, &mut false_hits);
        if cand > stop {
            return d.len().wrapping_add(1);
        }
        let stp = lead_exact_step(
            m, d, cand, lit_len, has_w, &ps1, &ps2, shift, trans, accepts, tmask, amask, out,
        );
        if stp.status == 2 {
            return cand;
        }
        tail = stp.next;
    }
    d.len().wrapping_add(1)
}

#[cold]
pub(crate) fn exact_first_in_mask(d: &[u8], lit: &[u8], base: usize, hits_in: usize) -> usize {
    assert!(base <= d.len() && lit.len() >= 2);
    let n = lit.len();
    let mut h = hits_in;
    while h != 0 {
        let cand = base.wrapping_add(h.trailing_zeros() as usize);
        if cand <= d.len().wrapping_sub(n) && lead_exact_eq(d, cand, lit) {
            return cand;
        }
        h = h & h.wrapping_sub(1);
    }
    d.len()
}

#[inline(always)]
pub(crate) fn exact_drain_hits(
    d: &[u8],
    lit: &[u8],
    base: usize,
    hits_in: usize,
    min_start: &mut usize,
    out: &mut Vec<Span>,
) {
    assert!(base <= d.len() && lit.len() >= 2);
    let n = lit.len();
    let mut hits = hits_in;
    while hits != 0 {
        let cand = base.wrapping_add(hits.trailing_zeros() as usize);
        if cand >= *min_start && cand <= d.len().wrapping_sub(n) && lead_exact_eq(d, cand, lit) {
            out.push(Span {
                lo: cand,
                hi: cand.wrapping_add(n),
            });
            *min_start = cand.wrapping_add(n);
        }
        hits = hits & hits.wrapping_sub(1);
    }
}

/// Earliest occurrence of exact literal `lit` (`lit.len >= 2`) at or after `from`, scanning the
/// rarest byte `b1` at 128 B/iter with hoisted `u8x32` vectors and ANDing with `b2` only on
/// non-zero chunks (eliminating per-hit `find_byte` calls and dense-`b1` false-positive stalls).
pub(crate) fn find_exact_rare_simd(
    d: &[u8],
    from: usize,
    lit: &[u8],
    o1: usize,
    b1: u8,
    o2: usize,
    b2: u8,
) -> usize {
    assert!(from <= d.len() && lit.len() >= 2 && o1 < lit.len() && o2 < lit.len());
    let n = lit.len();
    if d.len().wrapping_sub(from) < n {
        return d.len();
    }
    let starts = d.len().wrapping_sub(from).wrapping_sub(n).wrapping_add(1);
    let mut at: usize = 0;
    if starts >= 64 {
        let s1 = &d[from.wrapping_add(o1)..from.wrapping_add(o1).wrapping_add(starts)];
        let s2 = &d[from.wrapping_add(o2)..from.wrapping_add(o2).wrapping_add(starts)];
        if s1.len() == starts && s2.len() == starts {
            let vb1 = U8x32::splat(b1);
            let vb2 = U8x32::splat(b2);
            if starts >= 128 {
                let lim128 = starts.wrapping_sub(128);
                while at <= lim128 {
                    let c0 = U8x32::load(s1, at).eq(vb1);
                    let c1 = U8x32::load(s1, at.wrapping_add(32)).eq(vb1);
                    let c2 = U8x32::load(s1, at.wrapping_add(64)).eq(vb1);
                    let c3 = U8x32::load(s1, at.wrapping_add(96)).eq(vb1);
                    if ((c0 | c1) | (c2 | c3)).any() {
                        let ha = (c0 & U8x32::load(s2, at).eq(vb2)).bitmask() as usize
                            | (((c1 & U8x32::load(s2, at.wrapping_add(32)).eq(vb2)).bitmask()
                                as usize)
                                << 32);
                        if ha != 0 {
                            let hit = exact_first_in_mask(d, lit, from.wrapping_add(at), ha);
                            if hit < d.len() {
                                return hit;
                            }
                        }
                        let hb = (c2 & U8x32::load(s2, at.wrapping_add(64)).eq(vb2)).bitmask()
                            as usize
                            | (((c3 & U8x32::load(s2, at.wrapping_add(96)).eq(vb2)).bitmask()
                                as usize)
                                << 32);
                        if hb != 0 {
                            let hit = exact_first_in_mask(
                                d,
                                lit,
                                from.wrapping_add(at).wrapping_add(64),
                                hb,
                            );
                            if hit < d.len() {
                                return hit;
                            }
                        }
                    }
                    at = at.wrapping_add(128);
                }
            }
            if at >= starts {
                return d.len();
            }
            if starts.wrapping_sub(at) >= 64 {
                let c0 = U8x32::load(s1, at).eq(vb1);
                let c1 = U8x32::load(s1, at.wrapping_add(32)).eq(vb1);
                if (c0 | c1).any() {
                    let h = (c0 & U8x32::load(s2, at).eq(vb2)).bitmask() as usize
                        | (((c1 & U8x32::load(s2, at.wrapping_add(32)).eq(vb2)).bitmask()
                            as usize)
                            << 32);
                    if h != 0 {
                        let hit = exact_first_in_mask(d, lit, from.wrapping_add(at), h);
                        if hit < d.len() {
                            return hit;
                        }
                    }
                }
                at = at.wrapping_add(64);
                if at >= starts {
                    return d.len();
                }
            }
            if starts.wrapping_sub(at) > 0 {
                let base32 = starts.wrapping_sub(32);
                if starts.wrapping_sub(at) > 32 {
                    let c0 = U8x32::load(s1, at).eq(vb1);
                    if c0.any() {
                        let h = (c0 & U8x32::load(s2, at).eq(vb2)).bitmask() as usize;
                        if h != 0 {
                            let hit = exact_first_in_mask(d, lit, from.wrapping_add(at), h);
                            if hit < d.len() {
                                return hit;
                            }
                        }
                    }
                }
                let ct = U8x32::load(s1, base32).eq(vb1);
                if ct.any() {
                    let h = (ct & U8x32::load(s2, base32).eq(vb2)).bitmask() as usize;
                    if h != 0 {
                        let hit = exact_first_in_mask(d, lit, from.wrapping_add(base32), h);
                        if hit < d.len() {
                            return hit;
                        }
                    }
                }
                return d.len();
            }
        }
    }
    let mut fh: usize = 0;
    lead_exact_find_rare(d, from.wrapping_add(at), lit, o1, b1, o2, b2, &mut fh)
}

/// Fused 128 B/iter SIMD `find_all` for an exact literal `lit` (`lit.len >= 2`): scans the rarest
/// byte `b1` with hoisted `u8x32` vectors and ANDs with `b2` only on non-zero chunks.
pub(crate) fn find_all_exact_rare_into(
    d: &[u8],
    lit: &[u8],
    o1: usize,
    b1: u8,
    o2: usize,
    b2: u8,
    out: &mut Vec<Span>,
) {
    assert!(lit.len() >= 2 && lit.len() <= d.len() && o1 < lit.len() && o2 < lit.len());
    let n = lit.len();
    let starts = d.len().wrapping_sub(n).wrapping_add(1);
    let stop = d.len().wrapping_sub(n);
    let mut at: usize = 0;
    let mut min_start: usize = 0;
    if starts >= 64 {
        let s1 = &d[o1..o1.wrapping_add(starts)];
        let s2 = &d[o2..o2.wrapping_add(starts)];
        if s1.len() == starts && s2.len() == starts {
            let vb1 = U8x32::splat(b1);
            let vb2 = U8x32::splat(b2);
            if starts >= 128 {
                let lim128 = starts.wrapping_sub(128);
                while at <= lim128 {
                    let c0 = U8x32::load(s1, at).eq(vb1);
                    let c1 = U8x32::load(s1, at.wrapping_add(32)).eq(vb1);
                    let c2 = U8x32::load(s1, at.wrapping_add(64)).eq(vb1);
                    let c3 = U8x32::load(s1, at.wrapping_add(96)).eq(vb1);
                    if ((c0 | c1) | (c2 | c3)).any() {
                        let ha = (c0 & U8x32::load(s2, at).eq(vb2)).bitmask() as usize
                            | (((c1 & U8x32::load(s2, at.wrapping_add(32)).eq(vb2)).bitmask()
                                as usize)
                                << 32);
                        if ha != 0 {
                            exact_drain_hits(d, lit, at, ha, &mut min_start, out);
                        }
                        if min_start < at.wrapping_add(128) {
                            let hb = (c2 & U8x32::load(s2, at.wrapping_add(64)).eq(vb2)).bitmask()
                                as usize
                                | (((c3 & U8x32::load(s2, at.wrapping_add(96)).eq(vb2)).bitmask()
                                    as usize)
                                    << 32);
                            if hb != 0 {
                                exact_drain_hits(
                                    d,
                                    lit,
                                    at.wrapping_add(64),
                                    hb,
                                    &mut min_start,
                                    out,
                                );
                            }
                        }
                        if min_start > at.wrapping_add(128) {
                            at = min_start.wrapping_sub(128);
                        }
                    }
                    at = at.wrapping_add(128);
                }
            }
            if at >= starts {
                return;
            }
            if starts.wrapping_sub(at) >= 64 {
                let c0 = U8x32::load(s1, at).eq(vb1);
                let c1 = U8x32::load(s1, at.wrapping_add(32)).eq(vb1);
                if (c0 | c1).any() {
                    let h = (c0 & U8x32::load(s2, at).eq(vb2)).bitmask() as usize
                        | (((c1 & U8x32::load(s2, at.wrapping_add(32)).eq(vb2)).bitmask()
                            as usize)
                            << 32);
                    if h != 0 {
                        exact_drain_hits(d, lit, at, h, &mut min_start, out);
                    }
                }
                at = at.wrapping_add(64);
                if at >= starts {
                    return;
                }
            }
        }
    }
    let mut tail: usize = if min_start > at { min_start } else { at };
    let mut false_hits: usize = 0;
    while tail <= stop {
        let hit = lead_exact_find_rare(d, tail, lit, o1, b1, o2, b2, &mut false_hits);
        if hit > stop {
            break;
        }
        out.push(Span {
            lo: hit,
            hi: hit.wrapping_add(n),
        });
        tail = hit.wrapping_add(n);
    }
}

pub(crate) static ASCII_NIB_HI: [u8; 32] = [
    1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0,
    0, 0, 0, 0,
];

#[inline]
pub(crate) fn ascii_nib_add(lo: &mut [u8; 32], b: u8) {
    if b >= 128 {
        return;
    }
    let idx = (b & 15) as usize;
    let bit = 1u8.wrapping_shl((b >> 4) as u32);
    lo[idx] |= bit;
    lo[idx.wrapping_add(16)] |= bit;
}

#[inline]
pub(crate) fn ascii_nib_hit(lo: &[u8; 32], b: u8) -> bool {
    b < 128 && (lo[(b & 15) as usize] & (1u8.wrapping_shl((b >> 4) as u32))) != 0
}

/// First offset `>= from` matching exact ASCII nibble set `lo` or `>= 128`, or `d.len`.
pub(crate) fn skip_idle_nib_wide(d: &[u8], from: usize, lo: &[u8; 32]) -> usize {
    assert!(from <= d.len());
    let mut p = from;
    if d.len().wrapping_sub(p) >= 32 {
        let lv = U8x32::from_array(*lo);
        let hv = U8x32::from_array(ASCII_NIB_HI);
        let m0f = U8x32::splat(15);
        let sh4 = U8x32::splat(4);
        let z = U8x32::splat(0);
        let wb = U8x32::splat(128);
        while d.len().wrapping_sub(p) >= 32 {
            let v = U8x32::load(d, p);
            let pm = (!((lv.swizzle(v & m0f) & hv.swizzle(v >> sh4)) | (v & wb)).eq(z)).bitmask();
            if pm != 0 {
                return p.wrapping_add((pm as usize).trailing_zeros() as usize);
            }
            p = p.wrapping_add(32);
        }
    }
    while p < d.len() && d[p] < 128 && !ascii_nib_hit(lo, d[p]) {
        p = p.wrapping_add(1);
    }
    p
}

/// Exact SIMD 32-byte bitmask scanner for unanchored ASCII `[A][B]*` runs of length in `min_run..=max_run`.
/// Returns `d.len + 1` on completion, or the open start (or offset) on a byte `>= 128` when `hi_bail`.
/// Inlined so pure-ASCII callers constant-fold `from == 0`, `max_run == MAX`, and `hi_bail == false`.
#[inline(always)]
pub(crate) fn find_all_ascii_run_range_into(
    d: &[u8],
    from: usize,
    lo_a: &[u8; 32],
    lo_b: &[u8; 32],
    same_ab: bool,
    min_run: usize,
    max_run: usize,
    hi_bail: bool,
    out: &mut Vec<Span>,
) -> usize {
    assert!(from <= d.len() && min_run >= 1);
    let mut open = usize::MAX;
    let mut at = from;
    if d.len().wrapping_sub(at) >= 32 {
        let la = U8x32::from_array(*lo_a);
        let lb = U8x32::from_array(*lo_b);
        let hv = U8x32::from_array(ASCII_NIB_HI);
        let wb = U8x32::splat(128);
        let m0f = U8x32::splat(15);
        let sh4 = U8x32::splat(4);
        let z = U8x32::splat(0);
        let lim32 = d.len().wrapping_sub(32);
        while at <= lim32 {
            let v = U8x32::load(d, at);
            if hi_bail && (!(v & wb).eq(z)).any() {
                return if open != usize::MAX { open } else { at };
            }
            let ln = v & m0f;
            let hb = hv.swizzle(v >> sh4);
            let mut ma = (!(la.swizzle(ln) & hb).eq(z)).bitmask() as usize;
            let mb: usize = if same_ab {
                ma
            } else {
                (!(lb.swizzle(ln) & hb).eq(z)).bitmask() as usize
            };
            let not_b = (!mb) & 0xffff_ffff;
            if open != usize::MAX {
                if not_b == 0 {
                    at = at.wrapping_add(32);
                    continue;
                }
                let end = not_b.trailing_zeros() as usize;
                let rlen = at.wrapping_add(end).wrapping_sub(open);
                if rlen >= min_run && rlen <= max_run {
                    out.push(Span {
                        lo: open,
                        hi: at.wrapping_add(end),
                    });
                }
                open = usize::MAX;
                ma &= 0xffff_ffffusize.wrapping_shl(end as u32);
            }
            while ma != 0 {
                let tz = ma.trailing_zeros() as usize;
                let tail_nb = not_b & (0xffff_ffffusize.wrapping_shl(tz.wrapping_add(1) as u32));
                if tail_nb == 0 {
                    open = at.wrapping_add(tz);
                    break;
                }
                let end = tail_nb.trailing_zeros() as usize;
                let rlen = end.wrapping_sub(tz);
                if rlen >= min_run && rlen <= max_run {
                    out.push(Span {
                        lo: at.wrapping_add(tz),
                        hi: at.wrapping_add(end),
                    });
                }
                ma &= 0xffff_ffffusize.wrapping_shl(end as u32);
            }
            at = at.wrapping_add(32);
        }
    }
    while at < d.len() {
        let b = d[at];
        if hi_bail && b >= 128 {
            return if open != usize::MAX { open } else { at };
        }
        let in_a = ascii_nib_hit(lo_a, b);
        let in_b = if same_ab {
            in_a
        } else {
            ascii_nib_hit(lo_b, b)
        };
        if open != usize::MAX {
            if !in_b {
                let rlen = at.wrapping_sub(open);
                if rlen >= min_run && rlen <= max_run {
                    out.push(Span { lo: open, hi: at });
                }
                open = if in_a { at } else { usize::MAX };
            }
        } else if in_a {
            open = at;
        }
        at = at.wrapping_add(1);
    }
    if open != usize::MAX
        && d.len().wrapping_sub(open) >= min_run
        && d.len().wrapping_sub(open) <= max_run
    {
        out.push(Span {
            lo: open,
            hi: d.len(),
        });
    }
    d.len().wrapping_add(1)
}

/// Exact SIMD 32-byte bitmask scanner for unanchored pure-ASCII `[A][B]*` runs of length `>= min_run`.
pub(crate) fn find_all_ascii_run_masks_into(
    d: &[u8],
    lo_a: &[u8; 32],
    lo_b: &[u8; 32],
    same_ab: bool,
    min_run: usize,
    out: &mut Vec<Span>,
) {
    assert!(d.len() >= 32 && min_run >= 1);
    let _ =
        find_all_ascii_run_range_into(d, 0, lo_a, lo_b, same_ab, min_run, usize::MAX, false, out);
}

/// Drive `find_all_ascii_run_range_into` across ASCII chunks, using `search_at` across UTF-8; returns
/// `d.len + 1` or a resume offset after repeated short bails when `can_direct` (so direct DFA finishes).
pub(crate) fn run_ascii_simd_into(
    m: &Matcher,
    d: &[u8],
    lo_a: &[u8; 32],
    lo_b: &[u8; 32],
    same_ab: bool,
    min_run: usize,
    max_run: usize,
    hi_bail: bool,
    can_direct: bool,
    byte_step: bool,
    out: &mut Vec<Span>,
) -> usize {
    assert!(d.len() >= 32 && min_run >= 1);
    if !hi_bail && max_run == usize::MAX {
        find_all_ascii_run_masks_into(d, lo_a, lo_b, same_ab, min_run, out);
        return d.len().wrapping_add(1);
    }
    let mut at: usize = 0;
    let mut simd_after: usize = 0;
    let mut bails: usize = 0;
    while at < d.len() {
        let nxt = find_all_ascii_run_range_into(
            d, at, lo_a, lo_b, same_ab, min_run, max_run, hi_bail, out,
        );
        if nxt > d.len() {
            return nxt;
        }
        if nxt.wrapping_sub(at) < 64 {
            bails = bails.wrapping_add(1);
            if can_direct && bails >= 2 {
                return nxt;
            }
            simd_after = nxt.wrapping_add(128);
        } else {
            bails = 0;
        }
        at = nxt;
        while at < d.len() {
            let Some(sp) = search_at(m, d, at, byte_step) else {
                return d.len().wrapping_add(1);
            };
            out.push(sp);
            at = sp.hi;
            if at >= simd_after
                && at < d.len()
                && d[at] < 128
                && !ascii_nib_hit(lo_a, d[at])
                && (same_ab || !ascii_nib_hit(lo_b, d[at]))
                && d.len().wrapping_sub(at) > 64
            {
                at = at.wrapping_add(1);
                break;
            }
        }
    }
    d.len().wrapping_add(1)
}

/// Verify `f_dtrans[st*256..]` matches `lo` -> `wt` (and `DDEAD_ENTRY` elsewhere) for `st` in `s0..s1`.
pub(crate) fn ascii_run_chain_ok(
    f_dtrans: &[u16],
    lo: &[u8; 32],
    s0: usize,
    s1: usize,
    first_acc: usize,
    acc_tag: u16,
    e_last: u16,
) -> bool {
    assert!(s1 <= 64 && f_dtrans.len() >= s1.wrapping_mul(256));
    for st in s0..s1 {
        let wt: u16 = if st.wrapping_add(1) < s1 {
            (st.wrapping_add(1) << 8) as u16
                | (if st.wrapping_add(1) >= first_acc {
                    acc_tag
                } else {
                    0
                })
        } else {
            e_last
        };
        for b in 0..128 {
            if f_dtrans[st.wrapping_mul(256).wrapping_add(b)]
                != (if ascii_nib_hit(lo, b as u8) {
                    wt
                } else {
                    DDEAD_ENTRY
                })
            {
                return false;
            }
        }
    }
    true
}

/// Exact SIMD 32-byte scanner for unanchored ASCII/Unicode runs (`[A][B]*`, `[A][B]+`, `[A]{min,}`,
/// `\b\w{min,max}\b`, `\b\w{min,}\b`). Returns `d.len + 1`, a resume offset, or `0` if ineligible.
pub(crate) fn try_find_all_ascii_run_into(
    m: &Matcher,
    d: &[u8],
    f_dtrans: &[u16],
    can_direct: bool,
    byte_step: bool,
    out: &mut Vec<Span>,
) -> usize {
    let ns = m.accepts.len();
    if d.len() < 32
        || !(3..=DIRECT_MAX_STATES).contains(&ns)
        || m.ill_prev_word
        || m.wrap_word
        || m.has_uni_nwb
        || f_dtrans.len() < ns.wrapping_mul(256)
        || m.next.len() < ns.wrapping_mul(m.stride)
        || m.accepts[1] != 0
        || inv_allows(&m.inv, 1)
    {
        return 0;
    }
    let mut lo_a: [u8; 32] = [0; 32];
    let mut lo_b: [u8; 32] = [0; 32];
    if m.word_mask != 0 {
        if m.word_start != 2 || ns < 4 || m.accepts[2] != 0 || inv_allows(&m.inv, 2) {
            return 0;
        }
        let all: usize = if m.stride.wrapping_add(1) >= 64 {
            usize::MAX
        } else {
            (1usize.wrapping_shl(m.stride.wrapping_add(1) as u32)).wrapping_sub(1)
        };
        let want_acc = all ^ (m.word_mask & all);
        let mut first_acc: usize = 0;
        for st in 3..ns {
            let acc = m.accepts[st];
            if first_acc == 0 {
                if acc == 0 {
                    continue;
                }
                first_acc = st;
            }
            if acc != want_acc {
                return 0;
            }
        }
        if first_acc == 0 {
            return 0;
        }
        let mut any = false;
        let mut sample: usize = 0;
        let w3 = 0x0300 | (if first_acc == 3 { 0x8000 } else { 0 });
        for b in 0..128 {
            let is_w = ((m
                .word_mask
                .wrapping_shr((m.alphabet.ascii[b] as usize) as u32))
                & 1)
                != 0;
            if f_dtrans[b.wrapping_add(512)] != DDEAD_ENTRY
                || f_dtrans[b.wrapping_add(256)] != (if is_w { w3 } else { DDEAD_ENTRY })
            {
                return 0;
            }
            if is_w {
                ascii_nib_add(&mut lo_a, b as u8);
                any = true;
                sample = b;
            }
        }
        if !any {
            return 0;
        }
        let e_last = f_dtrans[ns.wrapping_sub(1).wrapping_mul(256).wrapping_add(sample)];
        if (e_last != DDEAD_ENTRY && e_last != (0x8000 | (ns.wrapping_sub(1) << 8) as u16))
            || !ascii_run_chain_ok(f_dtrans, &lo_a, 3, ns, first_acc, 0x8000, e_last)
        {
            return 0;
        }
        return run_ascii_simd_into(
            m,
            d,
            &lo_a,
            &lo_a,
            true,
            first_acc.wrapping_sub(2),
            if e_last == DDEAD_ENTRY {
                ns.wrapping_sub(3)
            } else {
                usize::MAX
            },
            true,
            can_direct,
            byte_step,
            out,
        );
    }
    if m.word_start != 1 {
        return 0;
    }
    for st in 2..ns.wrapping_sub(1) {
        if m.accepts[st] != 0 || inv_allows(&m.inv, st) {
            return 0;
        }
    }
    let mut hi_bail = !m.alphabet.pages.is_empty() || m.alphabet.cells.len() != 1;
    if !hi_bail {
        let wc = m.alphabet.cells[0] as usize;
        if wc < m.stride {
            for st in 1..ns {
                if m.next[st.wrapping_mul(m.stride).wrapping_add(wc)] != 0 {
                    hi_bail = true;
                    break;
                }
            }
        }
    }
    let mut same_ab = true;
    let want_a: u16 = if ns == 3 { 0xc200 } else { 0x0200 };
    if ns <= 4 {
        let want_b: u16 = if ns == 3 { 0xc200 } else { 0xc300 };
        for b in 0..128usize {
            let ea = f_dtrans[b.wrapping_add(256)];
            let eb = f_dtrans[b.wrapping_add(512)];
            if (ea != DDEAD_ENTRY && ea != want_a)
                || (eb != DDEAD_ENTRY && eb != want_b)
                || (ns == 4 && f_dtrans[b.wrapping_add(768)] != eb)
            {
                return 0;
            }
            if (ea == want_a) != (eb == want_b) {
                same_ab = false;
            }
            if ea == want_a {
                ascii_nib_add(&mut lo_a, b as u8);
            }
            if eb == want_b {
                ascii_nib_add(&mut lo_b, b as u8);
            }
        }
    } else {
        for b in 0..128usize {
            let ea = f_dtrans[b.wrapping_add(256)];
            if ea != DDEAD_ENTRY && ea != want_a {
                return 0;
            }
            if ea == want_a {
                ascii_nib_add(&mut lo_a, b as u8);
            }
        }
        if !ascii_run_chain_ok(
            f_dtrans,
            &lo_a,
            2,
            ns,
            ns.wrapping_sub(1),
            0xc000,
            0xc000 | (ns.wrapping_sub(1) << 8) as u16,
        ) {
            return 0;
        }
        lo_b = lo_a;
    }
    run_ascii_simd_into(
        m,
        d,
        &lo_a,
        &lo_b,
        same_ab,
        ns.wrapping_sub(2),
        usize::MAX,
        hi_bail,
        can_direct,
        byte_step,
        out,
    )
}

/// Forward longest-match step over `f_dtrans` from `cand`; emits into `out` and returns next `at`, or `MAX` on bail.
#[inline(always)]
pub(crate) fn fwd_direct_step_cand(
    m: &Matcher,
    d: &[u8],
    f_dtrans: &[u16],
    f_acc: &[usize],
    f_dmask: usize,
    f_amask: usize,
    has_w: bool,
    cand: usize,
    out: &mut Vec<Span>,
) -> usize {
    let mut dst: usize = if has_w && cand > 0 && match_prev_word_bytes(m, d, cand) {
        512
    } else {
        256
    };
    let mut dp = cand;
    let mut best = usize::MAX;
    let mut spec_base = cand;
    while dp < d.len() {
        let fe = f_dtrans[dst.wrapping_add(d[dp] as usize) & f_dmask] as u32;
        if fe < DPURE_MATCH_BIT {
            dst = fe as usize;
            dp = dp.wrapping_add(1);
            if dp.wrapping_sub(spec_base) >= DEAD_CK_TRIGGER {
                return usize::MAX;
            }
            continue;
        }
        if fe >= DDEAD_U32 {
            if fe == DDEAD_U32 {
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
                    || match_accept(m, f_acc[(dst >> 8) & f_amask], dst >> 8, false, d, dp))
            {
                best = dp;
                spec_base = dp;
            } else if dp.wrapping_sub(spec_base) >= DEAD_CK_TRIGGER {
                return usize::MAX;
            }
            continue;
        }
        dst = (fe & DSTATE_MASK) as usize;
        dp = dp.wrapping_add(1);
        if (fe & DPURE_MATCH_BIT) != 0
            || match_accept(m, f_acc[(dst >> 8) & f_amask], dst >> 8, false, d, dp)
        {
            best = dp;
            spec_base = dp;
        } else if dp.wrapping_sub(spec_base) >= DEAD_CK_TRIGGER {
            return usize::MAX;
        }
    }
    if best != usize::MAX && best > cand {
        out.push(Span { lo: cand, hi: best });
        best
    } else {
        cand.wrapping_add(1)
    }
}

/// Cached single-byte (or ASCII-folded single-letter) lead for `find_all_lead_byte_into`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SingleLead {
    None,
    Empty,
    Exact { byte: u8 },
    Fold { lower: u8 },
}

/// Precompute the single-byte lead for a compiled `Matcher` so `find_all` skips rescanning 128 `fwd.direct` entries.
pub(crate) fn match_single_lead(
    alphabet: &Alphabet,
    fwd: &Dfa,
    accepts: &[usize],
    inv: &[usize],
    next: &[u16],
    stride: usize,
    word_start: usize,
    has_uni_nwb: bool,
) -> SingleLead {
    if accepts.len() < 2 || accepts[1] != 0 || inv_allows(inv, 1) {
        return SingleLead::None;
    }
    if !alphabet.pages.is_empty() || alphabet.cells.len() != 1 || has_uni_nwb {
        return SingleLead::None;
    }
    let has_w = word_start != 1;
    if has_w && (word_start != 2 || accepts.len() < 3 || accepts[2] != 0 || inv_allows(inv, 2)) {
        return SingleLead::None;
    }
    let f_dtrans = &fwd.direct[..];
    let f_acc = &fwd.accepts[..];
    if f_dtrans.len() < (if has_w { 768 } else { 512 }) || f_acc.len() < 2 {
        return SingleLead::None;
    }
    let f_dmask = f_dtrans.len() - 1;
    let f_amask = f_acc.len() - 1;
    if !un_direct_ok(f_dtrans, f_acc, f_dmask, f_amask, if has_w { 3 } else { 2 }) {
        return SingleLead::None;
    }
    let wc = alphabet.cells[0] as usize;
    if wc < stride && (next[stride + wc] != 0 || (has_w && next[2 * stride + wc] != 0)) {
        return SingleLead::None;
    }
    let mut cnt: usize = 0;
    let mut b0: u8 = 0;
    let mut b1: u8 = 0;
    for b in 0..128 {
        if f_dtrans[256 + b] != DDEAD_ENTRY || (has_w && f_dtrans[512 + b] != DDEAD_ENTRY) {
            if cnt == 0 {
                b0 = b as u8;
            } else if cnt == 1 {
                b1 = b as u8;
            } else {
                return SingleLead::None;
            }
            cnt += 1;
        }
    }
    if cnt == 0 {
        return SingleLead::Empty;
    }
    if cnt == 1 {
        return SingleLead::Exact { byte: b0 };
    }
    let fold = (b0 ^ b1) == 32 && (b0 | 32) >= b'a' && (b0 | 32) <= b'z';
    if fold {
        SingleLead::Fold { lower: b0 | 32 }
    } else {
        SingleLead::None
    }
}

/// Fused single-byte (or ASCII-folded single-letter) lead `find_all` using `m.fwd.direct` directly (bail at `cand == 0` returns `0`: safe, nothing emitted yet).
pub(crate) fn find_all_lead_byte_into(m: &Matcher, d: &[u8], out: &mut Vec<Span>) -> usize {
    let (needle, fold) = match m.single_lead {
        SingleLead::None => {
            return 0;
        }
        SingleLead::Empty => {
            return d.len().wrapping_add(1);
        }
        SingleLead::Exact { byte } => (byte, false),
        SingleLead::Fold { lower } => (lower, true),
    };
    let has_w = m.word_start != 1;
    let f_dtrans = &m.fwd.direct[..];
    let f_acc = &m.fwd.accepts[..];
    let f_dmask = f_dtrans.len().wrapping_sub(1);
    let f_amask = f_acc.len().wrapping_sub(1);
    if !un_direct_ok(f_dtrans, f_acc, f_dmask, f_amask, if has_w { 3 } else { 2 }) {
        return 0;
    }
    let mut at: usize = 0;
    let need = m.prog.min_bytes;
    while at < d.len() && d.len().wrapping_sub(at) >= need {
        let cand = pf_scan_byte(d, at, d.len(), needle, fold);
        if cand >= d.len() || d.len().wrapping_sub(cand) < need {
            break;
        }
        let nxt = fwd_direct_step_cand(m, d, f_dtrans, f_acc, f_dmask, f_amask, has_w, cand, out);
        if nxt == usize::MAX {
            return cand;
        }
        at = nxt;
    }
    d.len().wrapping_add(1)
}

/// Fused `LeadSkip.Fold { full: false }` `find_all` verifying each candidate via `m.fwd.direct`.
pub(crate) fn find_all_lead_fold_into(
    m: &Matcher,
    d: &[u8],
    o1: usize,
    c1: u8,
    m1: u8,
    o2: usize,
    c2: u8,
    m2: u8,
    fmask: usize,
    out: &mut Vec<Span>,
) -> usize {
    let has_w = m.word_start != 1;
    let f_dtrans = &m.fwd.direct[..];
    let f_acc = &m.fwd.accepts[..];
    let f_dmask = f_dtrans.len().wrapping_sub(1);
    let f_amask = f_acc.len().wrapping_sub(1);
    if !un_direct_ok(f_dtrans, f_acc, f_dmask, f_amask, if has_w { 3 } else { 2 })
        || f_acc[1] != 0
        || (has_w && f_acc[2] != 0)
    {
        return 0;
    }
    let lit = m.prog.lead_lit.as_bytes();
    let need = m.prog.min_bytes;
    let mut at: usize = 0;
    while at < d.len() && d.len().wrapping_sub(at) >= need {
        let cand = lead_fold_next(d, at, lit, o1, c1, m1, o2, c2, m2, fmask);
        if cand >= d.len() || d.len().wrapping_sub(cand) < need {
            break;
        }
        let nxt = fwd_direct_step_cand(m, d, f_dtrans, f_acc, f_dmask, f_amask, has_w, cand, out);
        if nxt == usize::MAX {
            return cand;
        }
        at = nxt;
    }
    d.len().wrapping_add(1)
}

/// Fused `find_all` when both `m.un.direct` and `m.fwd.direct` are built and `m.prog.min_bytes >= 1`.
/// Hoists both direct transition tables and accept masks once across `d` (plain, `SkipKind.Range`, or
/// `InnerSkip`), avoiding per-match dispatch through `search_fast_cached` / `str_fwd_longest_cached`.
/// Returns `d.len + 1` on completion, or a resume offset on speculative dead tail >= `DEAD_CK_TRIGGER`.
pub(crate) fn find_all_direct_into(
    m: &Matcher,
    d: &[u8],
    start_at: usize,
    out: &mut Vec<Span>,
) -> usize {
    let use_inner = !matches!(m.inner, InnerSkip::None) && inner_ready(m.inner, d, start_at);
    let mut r_lo: u8 = 0;
    let mut r_span: u8 = 0;
    let mut mode: u8;
    if use_inner {
        mode = 2;
    } else if matches!(m.lead, LeadSkip::None) {
        match m.skip {
            SkipKind::None => {
                mode = 0;
            }
            SkipKind::Range { lo, span } => {
                mode = 1;
                r_lo = lo;
                r_span = span;
            }
            _ => {
                return start_at;
            }
        }
    } else {
        return start_at;
    }
    let u_dtrans = &m.un.direct[..];
    let u_acc = &m.un.accepts[..];
    let f_dtrans = &m.fwd.direct[..];
    let f_acc = &m.fwd.accepts[..];
    let u_dmask = u_dtrans.len().wrapping_sub(1);
    let u_amask = u_acc.len().wrapping_sub(1);
    let f_dmask = f_dtrans.len().wrapping_sub(1);
    let f_amask = f_acc.len().wrapping_sub(1);
    let two_starts = m.word_mask != 0 && u_acc.len() > 2;
    let has_w = m.word_start != 1;
    if !un_direct_ok(
        u_dtrans,
        u_acc,
        u_dmask,
        u_amask,
        if two_starts { 3 } else { 2 },
    ) {
        return start_at;
    }
    if !un_direct_ok(f_dtrans, f_acc, f_dmask, f_amask, if has_w { 3 } else { 2 }) {
        return start_at;
    }
    if has_w && m.word_start != 2 {
        return start_at;
    }
    if u_acc[1] != 0 || (two_starts && u_acc[2] != 0) || f_acc[1] != 0 || (has_w && f_acc[2] != 0) {
        return start_at;
    }
    let idle_lim: usize = if two_starts { 512 } else { 256 };
    let mut idle_lo: [u8; 32] = [0; 32];
    if mode == 0 && !two_starts && d.len() >= 64 {
        let mut esc: usize = 0;
        for b in 0..128usize {
            if u_dtrans[b.wrapping_add(256) & u_dmask] != 256 {
                ascii_nib_add(&mut idle_lo, b as u8);
                esc = esc.wrapping_add(1);
            }
        }
        if esc <= 40 {
            mode = 3;
        }
    }
    let min_b: usize = if mode == 2 {
        inner_min_before(m.inner)
    } else {
        0
    };
    let mut scan_lim: usize = 0;
    let mut at = start_at;
    while at < d.len() {
        let mut s = un_init_direct(m, d, at, two_starts) << 8;
        let mut win_lo = at;
        let mut i = at;
        let mut found_win = usize::MAX;
        while i < d.len() {
            if s <= idle_lim {
                if mode == 1 && d[i].wrapping_sub(r_lo) > r_span {
                    let hit = un_range_hit(d, i, r_lo, r_span);
                    if hit >= d.len() {
                        return d.len().wrapping_add(1);
                    }
                    un_jump_direct(m, d, hit, two_starts, &mut s, &mut i, &mut win_lo);
                } else if mode == 2 && i >= scan_lim {
                    let hit = inner_find_hit(m.inner, d, i);
                    if hit >= d.len() {
                        return d.len().wrapping_add(1);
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
                } else if mode == 3 && d[i] < 128 && !ascii_nib_hit(&idle_lo, d[i]) {
                    let p = skip_idle_nib_wide(d, i.wrapping_add(1), &idle_lo);
                    if p >= d.len() {
                        return d.len().wrapping_add(1);
                    }
                    i = p;
                    win_lo = p;
                }
            }
            let e = u_dtrans[s.wrapping_add(d[i] as usize) & u_dmask] as u32;
            if e < DPURE_MATCH_BIT {
                s = e as usize;
                i = i.wrapping_add(1);
                if s <= idle_lim {
                    win_lo = i;
                }
                continue;
            }
            if e >= DDEAD_U32 {
                if e == DDEAD_U32 {
                    return d.len().wrapping_add(1);
                }
                match match_un_direct_wide(m, d, i, s >> 8, win_lo, two_starts, u_acc) {
                    UnWideStep::Matched(pos) => {
                        found_win = pos;
                        break;
                    }
                    UnWideStep::Dead => {
                        return d.len().wrapping_add(1);
                    }
                    UnWideStep::Cont {
                        s: ns,
                        i: ni,
                        win_lo: nw,
                    } => {
                        s = ns;
                        i = ni;
                        win_lo = nw;
                        continue;
                    }
                }
            }
            s = (e & DSTATE_MASK) as usize;
            i = i.wrapping_add(1);
            if s <= idle_lim {
                win_lo = i;
            }
            let idx = s >> 8;
            if (e & DPURE_MATCH_BIT) != 0 || match_accept(m, u_acc[idx & u_amask], idx, true, d, i)
            {
                found_win = win_lo;
                break;
            }
        }
        if found_win == usize::MAX {
            return d.len().wrapping_add(1);
        }
        let mut dst: usize = if has_w && found_win > 0 && match_prev_word_bytes(m, d, found_win) {
            512
        } else {
            256
        };
        let mut dp = found_win;
        let mut best = usize::MAX;
        let mut spec_base = found_win;
        while dp < d.len() {
            let fe = f_dtrans[dst.wrapping_add(d[dp] as usize) & f_dmask] as u32;
            if fe < DPURE_MATCH_BIT {
                dst = fe as usize;
                dp = dp.wrapping_add(1);
                if dp.wrapping_sub(spec_base) >= DEAD_CK_TRIGGER {
                    return found_win;
                }
                continue;
            }
            if fe >= DDEAD_U32 {
                if fe == DDEAD_U32 {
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
                        || match_accept(m, f_acc[(dst >> 8) & f_amask], dst >> 8, false, d, dp))
                {
                    best = dp;
                    spec_base = dp;
                } else if dp.wrapping_sub(spec_base) >= DEAD_CK_TRIGGER {
                    return found_win;
                }
                continue;
            }
            dst = (fe & DSTATE_MASK) as usize;
            dp = dp.wrapping_add(1);
            if (fe & DPURE_MATCH_BIT) != 0
                || match_accept(m, f_acc[(dst >> 8) & f_amask], dst >> 8, false, d, dp)
            {
                best = dp;
                spec_base = dp;
            } else if dp.wrapping_sub(spec_base) >= DEAD_CK_TRIGGER {
                return found_win;
            }
        }
        if best == usize::MAX || best <= found_win {
            return found_win;
        }
        out.push(Span {
            lo: found_win,
            hi: best,
        });
        at = best;
    }
    d.len().wrapping_add(1)
}

pub(crate) fn find_all_dfa_into(m: &Matcher, d: &[u8], byte_step: bool, out: &mut Vec<Span>) {
    if d.len() < m.prog.min_bytes {
        return;
    }
    if !m.anchored
        && !m.use_pike
        && d.len() >= 32
        && let Some(CountedRun {
            atom,
            min,
            max,
            lazy: false,
            ..
        }) = &m.prog.run
        && *min >= 1
        && *max == usize::MAX
    {
        let mut ok_run = false;
        let mut hi_bail = false;
        let mut lo_a: [u8; 32] = [0; 32];
        match atom {
            RunAtom::Bytes { set } => {
                ok_run = true;
                for b in 128..256usize {
                    if set.contains(b as u8) {
                        ok_run = false;
                        break;
                    }
                }
                if ok_run {
                    for b in 0..128usize {
                        if set.contains(b as u8) {
                            ascii_nib_add(&mut lo_a, b as u8);
                        }
                    }
                }
            }
            RunAtom::Scalars { ascii, .. } => {
                ok_run = true;
                hi_bail = true;
                for b in 0..128usize {
                    if ascii.contains(b as u8) {
                        ascii_nib_add(&mut lo_a, b as u8);
                    }
                }
            }
            _ => {}
        }
        if ok_run {
            let _ = run_ascii_simd_into(
                m,
                d,
                &lo_a,
                &lo_a,
                true,
                *min,
                usize::MAX,
                hi_bail,
                false,
                byte_step,
                out,
            );
            return;
        }
    }
    if m.teddy_full
        && let Some(td) = &m.teddy
    {
        teddy_find_all_spans_into(td, d, true, out);
        return;
    }
    let mut resume_at: usize = 0;
    if !m.anchored
        && !m.teddy_full
        && !m.has_uni_nwb
        && m.prog.run.is_none()
        && !m.fwd.trans.is_empty()
        && m.fwd.accepts.len() >= 2
        && let Some(td) = &m.teddy
    {
        resume_at = teddy_find_all_pf_into(m, td, d, out);
        if resume_at > d.len() {
            return;
        }
    }
    // A forward DFA can outlive its unanchored table (matching `search_forward_only` and
    // `bytes_search_fwd64`); reuse `m.prog.lead` when `un` overflowed and start states do not accept.
    let eff_lead = if !matches!(m.lead, LeadSkip::None) {
        m.lead
    } else if !m.anchored
        && !m.use_pike
        && m.un.trans.is_empty()
        && !m.fwd.trans.is_empty()
        && m.fwd.accepts.len() > 1
        && m.fwd.accepts[1] == 0
        && (m.word_start != 2 || (m.fwd.accepts.len() > 2 && m.fwd.accepts[2] == 0))
        && (matches!(m.prog.lead, LeadSkip::Exact { full: false, .. })
            || matches!(m.prog.lead, LeadSkip::Fold { full: false, .. }))
    {
        m.prog.lead
    } else {
        LeadSkip::None
    };
    match eff_lead {
        LeadSkip::Exact {
            full: true,
            o1,
            c1,
            o2,
            c2,
        } => {
            let lit = m.prog.lead_lit.as_bytes();
            let n = lit.len();
            if n == 0 || n > d.len() {
                return;
            }
            let mut at: usize = 0;
            let stop = d.len() - n;
            if n == 1 {
                let b0 = lit[0];
                while at <= stop {
                    let hit = find_byte(d, at, d.len(), b0);
                    if hit > stop {
                        break;
                    }
                    out.push(Span {
                        lo: hit,
                        hi: hit + 1,
                    });
                    at = hit + 1;
                }
            } else if o1 < n && o2 < n {
                if d.len() - n + 1 >= 64 {
                    find_all_exact_rare_into(d, lit, o1, c1, o2, c2, out);
                } else {
                    let mut false_hits: usize = 0;
                    while at <= stop {
                        let hit = lead_exact_find_rare(d, at, lit, o1, c1, o2, c2, &mut false_hits);
                        if hit > stop {
                            break;
                        }
                        out.push(Span {
                            lo: hit,
                            hi: hit + n,
                        });
                        at = hit + n;
                    }
                }
            } else {
                while at <= stop {
                    let hit = find_run(d, at, d.len(), lit);
                    if hit > stop {
                        break;
                    }
                    out.push(Span {
                        lo: hit,
                        hi: hit + n,
                    });
                    at = hit + n;
                }
            }
            return;
        }
        LeadSkip::Exact {
            full: false,
            o1,
            c1,
            o2,
            c2,
        } => {
            if resume_at == 0
                && !m.anchored
                && !m.has_uni_nwb
                && (m.word_start == 1 || (m.word_start == 2 && m.fwd.accepts.len() >= 3))
                && m.prog.run.is_none()
                && m.teddy.is_none()
                && !m.fwd.trans.is_empty()
                && m.fwd.accepts.len() >= 2
                && m.prog.lead_lit.len() >= 2
                && d.len() >= m.prog.lead_lit.len()
            {
                resume_at = find_all_lead_exact_into(m, d, o1, c1, o2, c2, out);
                if resume_at > d.len() {
                    return;
                }
            }
        }
        LeadSkip::Fold {
            full: false,
            o1,
            c1,
            m1,
            o2,
            c2,
            m2,
            fmask,
        } => {
            if resume_at == 0
                && !m.anchored
                && !m.use_pike
                && !m.has_uni_nwb
                && (m.word_start == 1 || (m.word_start == 2 && m.fwd.accepts.len() >= 3))
                && m.prog.run.is_none()
                && m.teddy.is_none()
                && m.wide.is_none()
                && m.prog.min_bytes >= 1
                && m.fwd.direct.len() >= 512
            {
                resume_at = find_all_lead_fold_into(m, d, o1, c1, m1, o2, c2, m2, fmask, out);
                if resume_at > d.len() {
                    return;
                }
            }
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
            let lit = m.prog.lead_lit.as_bytes();
            let n = lit.len();
            let mut at: usize = 0;
            while at <= d.len() {
                let hit = lead_fold_next(d, at, lit, o1, c1, m1, o2, c2, m2, fmask);
                if hit >= d.len() {
                    break;
                }
                out.push(Span {
                    lo: hit,
                    hi: hit + n,
                });
                at = hit + n;
            }
            return;
        }
        _ => {}
    }
    if resume_at == 0
        && !m.anchored
        && !m.use_pike
        && !m.teddy_full
        && m.teddy.is_none()
        && m.prog.run.is_none()
        && m.wide.is_none()
        && m.prog.min_bytes >= 1
        && m.fwd.direct.len() >= 512
    {
        let has_un = m.un.direct.len() >= 512;
        let mut lead_bailed = false;
        if matches!(eff_lead, LeadSkip::None) {
            let can_dir = has_un
                && (matches!(m.skip, SkipKind::None) || matches!(m.skip, SkipKind::Range { .. }));
            if matches!(m.inner, InnerSkip::None) && d.len() >= 32 {
                resume_at =
                    try_find_all_ascii_run_into(m, d, &m.fwd.direct[..], can_dir, byte_step, out);
                if resume_at > d.len() {
                    return;
                }
            }
            if resume_at == 0 && !matches!(m.single_lead, SingleLead::None) {
                // Bailing at cand == 0 returns 0: safe (nothing emitted before 0), at most one redundant 512 B check in find_all_direct_into.
                resume_at = find_all_lead_byte_into(m, d, out);
                if resume_at > d.len() {
                    return;
                }
                lead_bailed = resume_at > 0;
            }
        }
        if has_un && !lead_bailed {
            resume_at = find_all_direct_into(m, d, resume_at, out);
            if resume_at > d.len() {
                return;
            }
        }
    }
    if resume_at == 0
        && !m.anchored
        && !m.use_pike
        && !m.teddy_full
        && m.teddy.is_none()
        && m.prog.run.is_none()
        && m.wide.is_none()
        && matches!(m.lead, LeadSkip::None)
        && matches!(m.inner, InnerSkip::None)
        && m.un.trans.is_empty()
        && m.accepts.len() > 64
    {
        find_all_slow_into(m, d, byte_step, out);
        return;
    }
    let can_cache_dead = !m.anchored
        && !m.use_pike
        && !m.teddy_full
        && m.prog.run.is_none()
        && m.wide.is_none()
        && !m.fwd.trans.is_empty()
        && !m.un.trans.is_empty()
        && d.len() >= DEAD_CK_TRIGGER;
    let empty_ck: &[usize] = &[];
    let mut at = resume_at;
    let mut last_end: Option<usize> = None;
    while at <= d.len() {
        let mut saw_dead = false;
        let found: Option<Span> = if can_cache_dead {
            let start: usize = if (byte_step && !m.alphabet.raw_ill) || m.prog.byte_mode {
                at
            } else {
                align_utf8_ceil(d, at)
            };
            if d.len() - start < m.prog.min_bytes {
                None
            } else {
                search_fast_cached(m, d, start, empty_ck, DEAD_CK_MIN_SHIFT, &mut saw_dead)
            }
        } else {
            search_at(m, d, at, byte_step)
        };
        match found {
            Some(sp) => {
                if sp.lo == sp.hi && last_end == Some(sp.hi) {
                    at = pike_step_empty_mode(d, sp.lo, byte_step || m.prog.byte_mode);
                } else {
                    out.push(sp);
                    last_end = Some(sp.hi);
                    at = pike_advance_mode(d, sp, byte_step || m.prog.byte_mode);
                }
                if saw_dead && at <= d.len() && d.len() - at >= m.prog.min_bytes {
                    find_all_dfa_cached_tail(m, d, byte_step, at, last_end, sp.lo, sp.hi, out);
                    return;
                }
            }
            None => {
                break;
            }
        }
    }
}

/// Cold continuation of `find_all_dfa_into` entered only after a speculative dead tail reaches
/// `DEAD_CK_TRIGGER` bytes. Holds the 8 KiB packed checkpoint table strictly on this cold frame
/// so normal callers keep small frames and `find_all_bytes_into` performs zero heap allocations.
#[cold]
pub(crate) fn find_all_dfa_cached_tail(
    m: &Matcher,
    d: &[u8],
    byte_step: bool,
    start_at: usize,
    start_last_end: Option<usize>,
    first_lo: usize,
    first_best: usize,
    out: &mut Vec<Span>,
) {
    let mut ck_shift = DEAD_CK_MIN_SHIFT;
    while !d.is_empty()
        && ((d.len() - 1) >> ck_shift as usize) >= DEAD_CK_SLOTS
        && ck_shift < DEAD_CK_MAX_SHIFT
    {
        ck_shift += 1;
    }
    let mut dead_ck: [usize; 1024] = [0; 1024];
    dead_tail_record(m, d, first_lo, first_best, ck_shift, &mut dead_ck);
    let mut at = start_at;
    let mut last_end: Option<usize> = start_last_end;
    while at <= d.len() {
        let start: usize = if (byte_step && !m.alphabet.raw_ill) || m.prog.byte_mode {
            at
        } else {
            align_utf8_ceil(d, at)
        };
        if d.len() - start < m.prog.min_bytes {
            break;
        }
        let mut saw_dead = false;
        match search_fast_cached(m, d, start, &dead_ck, ck_shift, &mut saw_dead) {
            Some(sp) => {
                if sp.lo == sp.hi && last_end == Some(sp.hi) {
                    at = pike_step_empty_mode(d, sp.lo, byte_step || m.prog.byte_mode);
                } else {
                    out.push(sp);
                    last_end = Some(sp.hi);
                    at = pike_advance_mode(d, sp, byte_step || m.prog.byte_mode);
                }
                if saw_dead && at <= d.len() && d.len() - at >= m.prog.min_bytes {
                    dead_tail_record(m, d, sp.lo, sp.hi, ck_shift, &mut dead_ck);
                }
            }
            None => {
                break;
            }
        }
    }
}
