//! `pkg/deflate/deflate/encode/dp.blood`.
use super::*;

// --------------------- levels 6-9: 4 KiB backward-DP planner ---------------------
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlanEffort {
    pub(crate) key_dear: u32,
    pub(crate) key_cheap: u32,
    pub(crate) short_dear: u32,
    pub(crate) short_cheap: u32,
    pub(crate) long: u64,
    pub(crate) depth: u64,
    pub(crate) cover: u64,
    pub(crate) apart: u64,
    pub(crate) max_marks: u64,
}

pub(crate) fn plan_effort(level: u8) -> PlanEffort {
    if level <= 6 {
        PlanEffort {
            key_dear: 3,
            key_cheap: 5,
            short_dear: 0,
            short_cheap: 0,
            long: 8,
            depth: 0,
            cover: 8,
            apart: 1_024,
            max_marks: 68,
        }
    } else if level == 7 {
        PlanEffort {
            key_dear: 3,
            key_cheap: 5,
            short_dear: 0,
            short_cheap: 0,
            long: 8,
            depth: 4,
            cover: 16,
            apart: 1_024,
            max_marks: 68,
        }
    } else if level == 8 {
        PlanEffort {
            key_dear: 5,
            key_cheap: 6,
            short_dear: 3,
            short_cheap: 4,
            long: 8,
            depth: 4,
            cover: 16,
            apart: 1_024,
            max_marks: 68,
        }
    } else {
        PlanEffort {
            key_dear: 4,
            key_cheap: 6,
            short_dear: 3,
            short_cheap: 4,
            long: 4,
            depth: 8,
            cover: 32,
            apart: 512,
            max_marks: 132,
        }
    }
}

/// Vectorizable layout mapping `links[i]` to window address `place` and ready-to-emit match
/// tag `(back << 9) | ((dist_sym + 1) << 24)`. Storing `place` avoids per-byte tag unpacking
/// inside `plan_run_long` and `plan_run_both`. Only called on parts that pass `plan_has_matches`.
pub(crate) fn plan_lay_out(from: u64, len: u64, links: &[u16], slab: &mut [u32], out_off: u64) {
    let slen: u64 = slab.len() as u64;
    if len > LINK_PART
        || (links.len() as u64) < len
        || slen < 2u64.wrapping_mul(LINK_PART)
        || slen > (1u64 << 60)
        || out_off > slen.wrapping_sub(2u64.wrapping_mul(LINK_PART))
    {
        return;
    }
    let start: u16 = (from as u16).wrapping_add(0xffff);
    let tag_off: u64 = out_off.wrapping_add(LINK_PART);
    if tag_off < out_off || tag_off > slen.wrapping_sub(LINK_PART) {
        return;
    }
    let mut i: u64 = 0;
    while i < len {
        let prev: u16 = links[i as usize];
        let raw_back: u16 = start.wrapping_add(i as u16).wrapping_sub(prev);
        let back16: u16 = if raw_back < 32_768 { raw_back } else { 0 };
        let back: u32 = back16 as u32;
        let b: u32 = (back << 1u32) | 1;
        let raw: i32 = (((b as i32 as f32).to_bits() >> 22u32) as i32).wrapping_sub(255);
        let di1: u32 = (if raw < 1 { 1i32 } else { raw }) as u32;
        slab[out_off.wrapping_add(i) as usize] =
            (PLAN_HERE.wrapping_sub(9).wrapping_add(i) as u32).wrapping_sub(back);
        slab[tag_off.wrapping_add(i) as usize] = (back << 9u32) | (di1 << 24u32);
        i = i.wrapping_add(1);
    }
}

/// Samples every 15th position directly from `links` to skip layout and DP on incompressible parts.
pub(crate) fn plan_has_matches(win: &[u8], from: u64, links: &[u16]) -> bool {
    if (win.len() as u64) < PLAN_WINDOW || (links.len() as u64) < LINK_PART {
        return true;
    }
    let start: u16 = (from as u16).wrapping_add(0xffff);
    let mut count: u64 = 0;
    let mut i: u64 = 0;
    while i < LINK_PART {
        let prev: u16 = links[i as usize];
        let raw_back: u16 = start.wrapping_add(i as u16).wrapping_sub(prev);
        let back: u64 = if raw_back < 32_768 {
            raw_back as u64
        } else {
            0
        };
        let place: u64 = PLAN_HERE.wrapping_sub(1).wrapping_add(i).wrapping_sub(back) & 65_535;
        let diff: u32 = load_u32_le(win, PLAN_HERE.wrapping_add(i)) ^ load_u32_le(win, place);
        if (diff & 0x00ff_ffff) == 0 {
            count = count.wrapping_add(1);
            if count > 3 {
                return true;
            }
        }
        i = i.wrapping_add(15);
    }
    false
}

/// Trim `plan_longest`'s backward span when a short-period repeat (`dist = 1..=8`) covers a long
/// contiguous stretch inside `[ii - bh, ii)`. Retains `MAX_MATCH - 1` (`257`) bytes ahead of the
/// trimmed boundary so the far match bridges the discontinuity at length `258` (zero extra length
/// bits) while the preceding run stays on the short-distance code.
#[inline(never)]
pub(crate) fn plan_trim_periodic(
    win: &[u8],
    ii: u64,
    best: u64,
    len: u64,
    bh: u64,
) -> (u64, u64, u64) {
    let wlen: u64 = win.len() as u64;
    if best < 32
        || bh < 260
        || ii >= LINK_PART
        || bh > ii
        || wlen < PLAN_WINDOW
        || wlen > (1u64 << 60)
    {
        return (best, len, bh);
    }
    let first: u64 = ii.wrapping_sub(bh);
    let need: u64 = if best >= 512 { 256 } else { 384 };
    let mut k: u64 = ii.wrapping_sub(8);
    while k >= first.wrapping_add(16) {
        let at_k: u64 = PLAN_HERE.wrapping_add(k);
        let w: u64 = load_u64_le(win, at_k & 65_535);
        let mut d: u64 = 0;
        if load_u64_le(win, at_k.wrapping_sub(1) & 65_535) == w {
            d = 1;
        } else if load_u64_le(win, at_k.wrapping_sub(2) & 65_535) == w {
            d = 2;
        } else if load_u64_le(win, at_k.wrapping_sub(4) & 65_535) == w {
            d = 4;
        } else if load_u64_le(win, at_k.wrapping_sub(3) & 65_535) == w {
            d = 3;
        } else if load_u64_le(win, at_k.wrapping_sub(6) & 65_535) == w {
            d = 6;
        } else if load_u64_le(win, at_k.wrapping_sub(8) & 65_535) == w {
            d = 8;
        } else if load_u64_le(win, at_k.wrapping_sub(5) & 65_535) == w {
            d = 5;
        } else if load_u64_le(win, at_k.wrapping_sub(7) & 65_535) == w {
            d = 7;
        }
        if d > 0 {
            let ref_k: u64 = at_k.wrapping_sub(d);
            if load_u64_le(win, at_k.wrapping_sub(8) & 65_535)
                == load_u64_le(win, ref_k.wrapping_sub(8) & 65_535)
            {
                let mut fwd: u64 = 8;
                let fmax: u64 = ii.wrapping_sub(k);
                while fwd.wrapping_add(8) <= fmax {
                    let df: u64 = load_u64_le(win, at_k.wrapping_add(fwd) & 65_535)
                        ^ load_u64_le(win, ref_k.wrapping_add(fwd) & 65_535);
                    if df != 0 {
                        fwd = fwd.wrapping_add(df.trailing_zeros() as u64 >> 3u64);
                        break;
                    }
                    fwd = fwd.wrapping_add(8);
                }
                while fwd < fmax
                    && win[(at_k.wrapping_add(fwd) & 65_535) as usize]
                        == win[(ref_k.wrapping_add(fwd) & 65_535) as usize]
                {
                    fwd = fwd.wrapping_add(1);
                }
                let bmax: u64 = k.wrapping_sub(first).wrapping_sub(d);
                let mut back: u64 = 8;
                while back.wrapping_add(8) <= bmax && back.wrapping_add(fwd) < need {
                    let db: u64 =
                        load_u64_le(win, at_k.wrapping_sub(back).wrapping_sub(8) & 65_535)
                            ^ load_u64_le(win, ref_k.wrapping_sub(back).wrapping_sub(8) & 65_535);
                    if db != 0 {
                        back = back.wrapping_add(db.leading_zeros() as u64 >> 3u64);
                        break;
                    }
                    back = back.wrapping_add(8);
                }
                while back < bmax
                    && back.wrapping_add(fwd) < need
                    && win[(at_k.wrapping_sub(1).wrapping_sub(back) & 65_535) as usize]
                        == win[(ref_k.wrapping_sub(1).wrapping_sub(back) & 65_535) as usize]
                {
                    back = back.wrapping_add(1);
                }
                if back.wrapping_add(fwd) >= need
                    && k.wrapping_add(fwd) > first.wrapping_add(MAX_MATCH.wrapping_sub(1))
                {
                    return (
                        best,
                        len,
                        ii.wrapping_sub(
                            k.wrapping_add(fwd).wrapping_sub(MAX_MATCH.wrapping_sub(1)),
                        ),
                    );
                }
            }
        }
        if k < first.wrapping_add(80) {
            break;
        }
        k = k.wrapping_sub(64);
    }
    (best, len, bh)
}

#[inline(always)]
pub(crate) fn plan_longest_body(
    win: &[u8],
    from: u64,
    i: u64,
    init_back: u64,
    init_len: u64,
    depth: u64,
    earlier: &[u16],
    pmask: u64,
) -> (u64, u64, u64) {
    let wlen: u64 = win.len() as u64;
    if wlen < PLAN_WINDOW || wlen > (1u64 << 60) || i >= LINK_PART || pmask >= earlier.len() as u64
    {
        return (init_back & 0x7fff, init_len, 0);
    }
    let at: u64 = PLAN_HERE.wrapping_add(i);
    let mut best: u64 = init_back & 0x7fff;
    let il: u64 = if init_len > MAX_MATCH {
        MAX_MATCH
    } else {
        init_len
    };
    let init_from: u64 = at.wrapping_sub(1).wrapping_sub(best);
    let start_l: u64 = if il == 8 {
        let d8: u64 =
            load_u64_le(win, at.wrapping_add(8)) ^ load_u64_le(win, init_from.wrapping_add(8));
        if d8 != 0 {
            8u64.wrapping_add((d8.trailing_zeros() as u64 >> 3u64))
        } else {
            16
        }
    } else if il == 4 {
        let d4: u64 =
            load_u64_le(win, at.wrapping_add(4)) ^ load_u64_le(win, init_from.wrapping_add(4));
        if d4 != 0 {
            4u64.wrapping_add((d4.trailing_zeros() as u64 >> 3u64))
        } else {
            12
        }
    } else {
        il
    };
    let mut len: u64 = if (il == 8 && start_l < 16) || (il == 4 && start_l < 12) {
        start_l
    } else {
        extend_match(win, at, init_from, start_l, MAX_MATCH)
    };
    if depth > 0 && len < MAX_MATCH && len >= 4 {
        let here: u64 = (from & 0xffff).wrapping_add(i);
        let here_m1: u64 = here.wrapping_add(0xffff);
        let mut place: u64 = here;
        let mut nearest: u64 = 0;
        let mut left: u64 = depth;
        let mut tail_val: u32 = load_u32_le(win, at.wrapping_add(len).wrapping_sub(3) & 65_535);
        let mut cmp_off: u64 = at.wrapping_add(len).wrapping_sub(4);
        let pmask_eff: u64 = pmask;
        while left > 0 {
            place = earlier[(place & pmask_eff) as usize] as u64;
            let back: u64 = here_m1.wrapping_sub(place) & 0xffff;
            if back < nearest || back >= WINDOW {
                break;
            }
            if tail_val == load_u32_le(win, cmp_off.wrapping_sub(back) & 65_535) {
                let found: u64 = extend_match(
                    win,
                    at,
                    at.wrapping_sub(1).wrapping_sub(back) & 65_535,
                    0,
                    MAX_MATCH,
                );
                if found > len {
                    best = back & 0x7fff;
                    len = found;
                    if len >= MAX_MATCH {
                        break;
                    }
                    tail_val = load_u32_le(win, at.wrapping_add(len).wrapping_sub(3) & 65_535);
                    cmp_off = at.wrapping_add(len).wrapping_sub(4);
                }
            }
            nearest = back.wrapping_add(1);
            left = left.wrapping_sub(1);
        }
    }
    if len > MAX_MATCH {
        len = MAX_MATCH;
    }
    if i == 0 {
        return (best, len, 0);
    }
    let d0: u64 = load_u64_le(win, at.wrapping_sub(8) & 65_535)
        ^ load_u64_le(win, at.wrapping_sub(9).wrapping_sub(best) & 65_535);
    if d0 != 0 {
        let b0: u64 = d0.leading_zeros() as u64 >> 3u64;
        return (best, len, if b0 < i { b0 } else { i });
    }
    let mut behind: u64 = 8;
    while behind < i {
        let diff: u64 = load_u64_le(win, at.wrapping_sub(8).wrapping_sub(behind) & 65_535)
            ^ load_u64_le(
                win,
                at.wrapping_sub(9).wrapping_sub(behind).wrapping_sub(best) & 65_535,
            );
        if diff != 0 {
            behind = behind.wrapping_add(diff.leading_zeros() as u64 >> 3u64);
            break;
        }
        behind = behind.wrapping_add(8);
    }
    if behind > i {
        behind = i;
    }
    if behind >= 260 && best >= 32 {
        return plan_trim_periodic(win, i, best, len, behind);
    }
    (best, len, behind)
}

pub(crate) fn plan_longest(
    win: &[u8],
    from: u64,
    i: u64,
    init_back: u64,
    init_len: u64,
    depth: u64,
    earlier: &[u16],
    pmask: u64,
) -> (u64, u64, u64) {
    plan_longest_body(win, from, i, init_back, init_len, depth, earlier, pmask)
}

#[cold]
pub(crate) fn plan_longest_cold(
    win: &[u8],
    from: u64,
    i: u64,
    init_back: u64,
    init_len: u64,
    depth: u64,
    earlier: &[u16],
    pmask: u64,
) -> (u64, u64, u64) {
    plan_longest_body(win, from, i, init_back, init_len, depth, earlier, pmask)
}

#[inline(always)]
pub(crate) fn plan_cover(first: u64, last: u64, end: u64, price: u64, table: &mut [u64]) {
    if last >= LINK_PART
        || first > last
        || last > end
        || end > last.wrapping_add(MAX_MATCH)
        || (table.len() as u64) < PLAN_TABLE
    {
        return;
    }
    let whole: u64 = if end > first.wrapping_add(MAX_MATCH) {
        end.wrapping_sub(MAX_MATCH)
    } else {
        first
    };
    let rest: u64 = table[PLAN_COSTS.wrapping_add(end) as usize].wrapping_add(price);
    let mut j: u64 = whole;
    while j <= last {
        let jj: u64 = j & LINK_PART.wrapping_sub(1);
        let best: u64 = table
            [PLAN_DOWN.wrapping_add((MAX_MATCH.wrapping_add(jj).wrapping_sub(end) & 511)) as usize]
            .wrapping_add(rest);
        table[PLAN_COSTS.wrapping_add(jj) as usize] = best & PLAN_HIGH;
        table[PLAN_STEPS.wrapping_add(jj) as usize] = best;
        j = j.wrapping_add(1);
    }
    let step: u64 = table[PLAN_DOWN as usize].wrapping_add(price);
    let step_hi: u64 = step & PLAN_HIGH;
    j = whole;
    while j > first {
        j = j.wrapping_sub(1);
        let jj: u64 = j & LINK_PART.wrapping_sub(1);
        table[PLAN_COSTS.wrapping_add(jj) as usize] = table
            [PLAN_COSTS.wrapping_add(jj).wrapping_add(MAX_MATCH) as usize]
            .wrapping_add(step_hi);
        table[PLAN_STEPS.wrapping_add(jj) as usize] = step;
    }
}

#[inline]
pub(crate) fn plan_priced(tag: u32, table: &[u64]) -> u64 {
    table[PLAN_CLASSES.wrapping_add((tag >> 24) as u8 as u64) as usize].wrapping_add(tag as u64)
}

#[inline]
pub(crate) fn plan_min(a: u64, b: u64) -> u64 {
    if a < b { a } else { b }
}

/// Single-link backward-DP pass specialized for levels 6-7 (`long_th = 8`, no short link).
/// Packed `u64` `(cost << 32) | ready_match_token` keeps the hot loop branchless and spill-free.
/// Reads precomputed window `place` entries from `leads[0..LINK_PART]` laid out by `plan_lay_out`.
pub(crate) fn plan_run_long(
    win: &[u8],
    from: u64,
    len: u64,
    depth: u64,
    cover_th: u64,
    earlier: &[u16],
    pmask: u64,
    leads: &[u32],
    table: &mut [u64],
) {
    if (win.len() as u64) < PLAN_WINDOW
        || len > LINK_PART
        || (leads.len() as u64) < 2u64.wrapping_mul(LINK_PART)
        || (table.len() as u64) < PLAN_TABLE
    {
        return;
    }
    let z_base: u64 = PLAN_COSTS.wrapping_add(len);
    for k in 0..259u64 {
        table[z_base.wrapping_add(k) as usize] = 0;
    }
    let mut held: u32 = 0;
    let mut i: u64 = len;
    let mut price: u64 = 0;
    let mut rest: u64 = 0;
    while i > 0 {
        let ii: u64 = i.wrapping_sub(1) & LINK_PART.wrapping_sub(1);
        let place: u64 = (leads[ii as usize] & 0xffff) as u64;
        let bytes: u64 = load_u64_le(win, PLAN_HERE.wrapping_add(ii));
        let tag: u32 = leads[LINK_PART.wrapping_add(ii) as usize];
        let ahead: u32 =
            (load_u64_le(win, place.wrapping_add(8)) ^ bytes).trailing_zeros() as u64 as u32;
        let behind: u32 = (load_u64_le(win, place)
            ^ load_u64_le(win, PLAN_HERE.wrapping_add(ii).wrapping_sub(8)))
        .leading_zeros() as u64 as u32;
        let found: u32 = (ahead << 20) | behind;
        let own: u64 = plan_priced(tag, table);
        held = if (held & 0xffff8) != 0 {
            held.wrapping_add((8u32 << 20).wrapping_sub(8))
        } else {
            0
        };
        if held < found {
            price = own;
            held = found;
        }
        let mut ml: u64 = (held >> 23) as u64;
        if ml == 8 {
            let (lback, ah, bh_raw) = plan_longest_cold(
                win,
                from,
                ii,
                (price >> 9) & 0x7fff,
                8,
                depth,
                earlier,
                pmask,
            );
            let bh: u64 = if bh_raw <= ii { bh_raw } else { ii };
            let di1: u64 = back_dist_index(lback & 0x7fff).wrapping_add(1);
            let ltag: u32 = (((lback & 0x7fff) << 9) | (di1 << 24)) as u32;
            price = plan_priced(ltag, table);
            if bh > cover_th || ah.wrapping_add(bh) > MAX_MATCH {
                plan_cover(ii.wrapping_sub(bh), ii, ii.wrapping_add(ah), price, table);
                i = ii.wrapping_sub(bh);
                if i == 0 {
                    return;
                }
                held = 0;
                rest = table[PLAN_COSTS.wrapping_add(i) as usize];
                continue;
            }
            held = ((ah as u32) << 23) | ((bh as u32) << 3);
            ml = ah & 511;
        }
        let bc: u64 = PLAN_COSTS.wrapping_add(ii).wrapping_add(ml);
        let c0: u64 =
            table[bc as usize].wrapping_add(table[PLAN_LENGTHS.wrapping_add(ml) as usize]);
        let c1: u64 = table[bc.wrapping_sub(1) as usize]
            .wrapping_add(table[PLAN_LENGTHS.wrapping_add(ml).wrapping_sub(1) as usize]);
        let best: u64 = plan_min(
            plan_min(c0, c1).wrapping_add(price),
            rest.wrapping_add(table[(bytes & 255) as usize]),
        );
        let step: u64 = best & 0xffff_ffff;
        rest = best.wrapping_sub(step);
        table[PLAN_COSTS.wrapping_add(ii) as usize] = rest;
        table[PLAN_STEPS.wrapping_add(ii) as usize] = step;
        i = i.wrapping_sub(1);
    }
}

/// Dual-link backward-DP pass specialized for `long_th == 4` (level 9).
/// Using 32-bit XOR + `trailing_zeros` yields `32` (`4` bytes) on a full 4-byte match without a
/// live `1 << 32` limit register or `long_th` register, keeping `leads` and `bytes` in registers.
pub(crate) fn plan_run_both_4(
    win: &[u8],
    from: u64,
    len: u64,
    depth: u64,
    cover_th: u64,
    earlier: &[u16],
    pmask: u64,
    leads: &[u32],
    table: &mut [u64],
) {
    plan_run_both(
        win, from, len, 4, depth, cover_th, earlier, pmask, leads, table,
    );
}

/// Dual-link backward-DP pass specialized for levels 8-9 (checks `mlen - 2` and short link).
/// Reads precomputed long and short window `place` entries from `leads`.
#[inline(always)]
pub(crate) fn plan_run_both(
    win: &[u8],
    from: u64,
    len: u64,
    long_th: u64,
    depth: u64,
    cover_th: u64,
    earlier: &[u16],
    pmask: u64,
    leads: &[u32],
    table: &mut [u64],
) {
    let wlen: u64 = win.len() as u64;
    if wlen < PLAN_WINDOW
        || wlen > (1u64 << 60)
        || len > LINK_PART
        || (leads.len() as u64) < 4u64.wrapping_mul(LINK_PART)
        || (table.len() as u64) < PLAN_TABLE
    {
        return;
    }
    let limit: u64 = if long_th < 8 {
        1u64 << (8u64.wrapping_mul(long_th) & 63)
    } else {
        0
    };
    let z_base: u64 = PLAN_COSTS.wrapping_add(len);
    for k in 0..259u64 {
        table[z_base.wrapping_add(k) as usize] = 0;
    }
    let mut held: u32 = 0;
    let mut i: u64 = len;
    let mut price: u64 = 0;
    let mut rest: u64 = 0;
    while i > 0 {
        let ii: u64 = i.wrapping_sub(1) & LINK_PART.wrapping_sub(1);
        let place: u64 = (leads[ii as usize] & 0xffff) as u64;
        let bytes: u64 = load_u64_le(win, PLAN_HERE.wrapping_add(ii));
        let tag: u32 = leads[LINK_PART.wrapping_add(ii) as usize];
        let ahead: u32 = if long_th == 4 {
            (load_u32_le(win, place.wrapping_add(8)) ^ bytes as u32).trailing_zeros() as u32
        } else {
            (((load_u64_le(win, place.wrapping_add(8)) ^ bytes) | limit).trailing_zeros() as u64)
                as u32
        };
        let behind: u32 = (load_u64_le(win, place)
            ^ load_u64_le(win, PLAN_HERE.wrapping_add(ii).wrapping_sub(8)))
        .leading_zeros() as u64 as u32;
        let found: u32 = (ahead << 20) | behind;
        let own: u64 = plan_priced(tag, table);
        held = if (held & 0xffff8) != 0 {
            held.wrapping_add((8u32 << 20).wrapping_sub(8))
        } else {
            0
        };
        if held < found {
            price = own;
            held = found;
        }
        let mut ml: u64 = (held >> 23) as u64;
        if ml == long_th {
            let (lback, ah, bh_raw) = plan_longest(
                win,
                from,
                ii,
                (price >> 9) & 0x7fff,
                long_th,
                depth,
                earlier,
                pmask,
            );
            let bh: u64 = if bh_raw <= ii { bh_raw } else { ii };
            let di1: u64 = back_dist_index(lback & 0x7fff).wrapping_add(1);
            let ltag: u32 = (((lback & 0x7fff) << 9) | (di1 << 24)) as u32;
            price = plan_priced(ltag, table);
            if bh > cover_th || ah.wrapping_add(bh) > MAX_MATCH {
                plan_cover(ii.wrapping_sub(bh), ii, ii.wrapping_add(ah), price, table);
                i = ii.wrapping_sub(bh);
                if i == 0 {
                    return;
                }
                held = 0;
                rest = table[PLAN_COSTS.wrapping_add(i) as usize];
                continue;
            }
            held = ((ah as u32) << 23) | ((bh as u32) << 3);
            ml = ah & 511;
        }
        let c0: u64 = table[PLAN_COSTS.wrapping_add(ii).wrapping_add(ml) as usize]
            .wrapping_add(table[PLAN_LENGTHS.wrapping_add(ml) as usize]);
        let c1: u64 = table[PLAN_COSTS.wrapping_sub(1).wrapping_add(ii).wrapping_add(ml) as usize]
            .wrapping_add(table[PLAN_LENGTHS.wrapping_sub(1).wrapping_add(ml) as usize]);
        let c2: u64 = table[PLAN_COSTS.wrapping_sub(2).wrapping_add(ii).wrapping_add(ml) as usize]
            .wrapping_add(table[PLAN_LENGTHS.wrapping_sub(2).wrapping_add(ml) as usize]);
        let mut best: u64 = plan_min(plan_min(c0, c1), c2).wrapping_add(price);
        let splace: u64 = ((leads[2u64.wrapping_mul(LINK_PART).wrapping_add(ii) as usize] & 0xffff)
            as u64)
            .wrapping_add(8);
        let stag: u32 = leads[3u64.wrapping_mul(LINK_PART).wrapping_add(ii) as usize];
        let slen: u64 = match8(win, PLAN_HERE.wrapping_add(ii), splace) & 15;
        let sc0: u64 = table[PLAN_COSTS.wrapping_add(ii).wrapping_add(slen) as usize]
            .wrapping_add(table[PLAN_LENGTHS.wrapping_add(slen) as usize]);
        let sc1: u64 = table[PLAN_COSTS
            .wrapping_sub(1)
            .wrapping_add(ii)
            .wrapping_add(slen) as usize]
            .wrapping_add(table[PLAN_LENGTHS.wrapping_sub(1).wrapping_add(slen) as usize]);
        let sbest: u64 = plan_min(sc0, sc1).wrapping_add(plan_priced(stag, table));
        best = plan_min(
            plan_min(best, sbest),
            rest.wrapping_add(table[(bytes & 255) as usize]),
        );
        let step: u64 = best & 0xffff_ffff;
        rest = best.wrapping_sub(step);
        table[PLAN_COSTS.wrapping_add(ii) as usize] = rest;
        table[PLAN_STEPS.wrapping_add(ii) as usize] = step;
        i = i.wrapping_sub(1);
    }
}

/// Ultra-lean branchless step emitter for direct-window parts: both literal (`0..=255`) and
/// match (`>= 256`) DP steps are already packed RFC 1951 tokens, so no input load is needed.
/// Literals have `(step >> 24) == 0`, routing their distance increment to padding slot 319,
/// which is saved and restored on exit so `seen[319]` stays untouched.
pub(crate) fn plan_hurry_direct(
    from: u64,
    at_in: u64,
    stop: u64,
    steps: &[u64],
    slab: &mut [u32],
    cnt_in: u64,
    seen: &mut [u32; 320],
) -> (u64, u64) {
    let off: u64 = at_in.wrapping_sub(from);
    let stop_off: u64 = stop.wrapping_sub(from);
    if from < PLAN_HERE
        || from > at_in
        || at_in >= stop
        || stop_off > LINK_PART
        || (steps.len() as u64) < LINK_PART
    {
        return (at_in, cnt_in);
    }
    let slen: u64 = slab.len() as u64;
    if cnt_in > slen || stop_off.wrapping_sub(off) > slen.wrapping_sub(cnt_in) {
        return (at_in, cnt_in);
    }
    let saved_pad: u32 = seen[319];
    let mut cur: u64 = off;
    let mut cnt: u64 = cnt_in;
    while cur < stop_off && slen >= 1_024 && cnt <= slen.wrapping_sub(1_024) {
        let base_cnt: u64 = cnt;
        let rem: u64 = stop_off.wrapping_sub(cur);
        let cstop: u64 = cur.wrapping_add((if rem < 1_024 { rem } else { 1_024 }));
        if cstop > LINK_PART {
            break;
        }
        let mut lcnt: u64 = 0;
        while cur < cstop {
            let step: u32 = steps[(cur & 4095) as usize] as u32;
            slab[base_cnt.wrapping_add((lcnt & 1_023)) as usize] = step;
            let lo: u64 = (step & 511) as u64;
            let mlen: u64 = (lo & 255).wrapping_add(3);
            let is_m: bool = lo >= 256;
            let fs: u64 = sel_u64(
                is_m,
                257u64.wrapping_add((LEN_SYM[mlen as usize] as u64 & 31)),
                lo & 255,
            );
            let adv: u64 = sel_u64(is_m, mlen, 1);
            seen[fs as usize] = seen[fs as usize].wrapping_add(1);
            seen[SYM_DIST.wrapping_add(((step >> 24).wrapping_sub(1) & 31) as u64) as usize] = seen
                [SYM_DIST.wrapping_add(((step >> 24).wrapping_sub(1) & 31) as u64) as usize]
                .wrapping_add(1);
            lcnt = lcnt.wrapping_add(1);
            cur = cur.wrapping_add(adv);
        }
        cnt = base_cnt.wrapping_add(lcnt);
    }
    while cur < stop_off && cnt < slen {
        let step: u32 = steps[(cur & 4095) as usize] as u32;
        slab[cnt as usize] = step;
        let lo: u64 = (step & 511) as u64;
        let mlen: u64 = (lo & 255).wrapping_add(3);
        let is_m: bool = lo >= 256;
        let fs: u64 = sel_u64(
            is_m,
            257u64.wrapping_add((LEN_SYM[mlen as usize] as u64 & 31)),
            lo & 255,
        );
        let adv: u64 = sel_u64(is_m, mlen, 1);
        seen[fs as usize] = seen[fs as usize].wrapping_add(1);
        seen[SYM_DIST.wrapping_add(((step >> 24).wrapping_sub(1) & 31) as u64) as usize] = seen
            [SYM_DIST.wrapping_add(((step >> 24).wrapping_sub(1) & 31) as u64) as usize]
            .wrapping_add(1);
        cnt = cnt.wrapping_add(1);
        cur = cur.wrapping_add(adv);
    }
    seen[319] = saved_pad;
    (from.wrapping_add(cur), cnt)
}

/// Ultra-lean branchless step emitter for edge-copied parts (4 KiB / 32 KiB chunks and boundaries).
/// Breaks to `plan_follow` only if a match step reaches before 0 or past `n`.
pub(crate) fn plan_hurry_edge(
    n: u64,
    from: u64,
    at_in: u64,
    stop: u64,
    steps: &[u64],
    slab: &mut [u32],
    cnt_in: u64,
    seen: &mut [u32; 320],
) -> (u64, u64) {
    let off: u64 = at_in.wrapping_sub(from);
    let stop_off: u64 = stop.wrapping_sub(from);
    if from > at_in
        || at_in >= stop
        || stop > n
        || stop_off > LINK_PART
        || (steps.len() as u64) < LINK_PART
    {
        return (at_in, cnt_in);
    }
    let slen: u64 = slab.len() as u64;
    if cnt_in > slen || stop_off.wrapping_sub(off) > slen.wrapping_sub(cnt_in) {
        return (at_in, cnt_in);
    }
    let saved_pad: u32 = seen[319];
    let mut cur: u64 = off;
    let mut cnt: u64 = cnt_in;
    while cur < stop_off && cnt < slen {
        let step: u32 = steps[(cur & 4095) as usize] as u32;
        let lo: u64 = (step & 511) as u64;
        let mlen: u64 = (lo & 255).wrapping_add(3);
        let is_m: bool = lo >= 256;
        let dist: u64 = (((step >> 9) & 0x7fff) as u64).wrapping_add(1);
        let abs: u64 = from.wrapping_add(cur);
        if is_m && (dist > abs || mlen > n.wrapping_sub(abs)) {
            break;
        }
        slab[cnt as usize] = step;
        let fs: u64 = sel_u64(
            is_m,
            257u64.wrapping_add((LEN_SYM[mlen as usize] as u64 & 31)),
            lo & 255,
        );
        let adv: u64 = sel_u64(is_m, mlen, 1);
        seen[fs as usize] = seen[fs as usize].wrapping_add(1);
        seen[SYM_DIST.wrapping_add(((step >> 24).wrapping_sub(1) & 31) as u64) as usize] = seen
            [SYM_DIST.wrapping_add(((step >> 24).wrapping_sub(1) & 31) as u64) as usize]
            .wrapping_add(1);
        cnt = cnt.wrapping_add(1);
        cur = cur.wrapping_add(adv);
    }
    seen[319] = saved_pad;
    (from.wrapping_add(cur), cnt)
}

pub(crate) fn plan_follow(
    data: &[u8],
    from: u64,
    at_in: u64,
    stop: u64,
    steps: &[u64],
    slab: &mut [u32],
    ts: &mut TokStream,
) -> u64 {
    let n: u64 = data.len() as u64;
    if from > at_in
        || at_in >= stop
        || stop > n
        || (steps.len() as u64) < stop.wrapping_sub(from)
        || ts.count.wrapping_add(stop.wrapping_sub(at_in)) > slab.len() as u64
    {
        return at_in;
    }
    let mut at: u64 = at_in;
    while at < stop {
        let step: u32 = steps[at.wrapping_sub(from) as usize] as u32;
        if (step & 256) != 0 {
            let mlen: u64 = ((step & 255) as u64).wrapping_add(3);
            let dist: u64 = (((step >> 9) & 0x7fff) as u64).wrapping_add(1);
            if dist <= at {
                let left: u64 = n.wrapping_sub(at);
                let cap: u64 = if mlen < left { mlen } else { left };
                let cap2: u64 = if cap > MAX_MATCH { MAX_MATCH } else { cap };
                let ok: u64 = extend_match(data, at, at.wrapping_sub(dist), 0, cap2);
                if ok >= 3 {
                    ts_match(slab, ts, dist, ok);
                    at = at.wrapping_add(ok);
                    continue;
                }
            }
        }
        ts_literal(slab, ts, data[at as usize]);
        at = at.wrapping_add(1);
    }
    at
}

#[inline(never)]
pub(crate) fn plan_rle_skip(
    data: &[u8],
    from: u64,
    at_in: u64,
    b0: u8,
    w0: u64,
    eff: PlanEffort,
    has_short: bool,
    is_dear_in: bool,
    uslab: &mut [u16],
    lm: &mut LinksMeta,
    sm: &mut LinksMeta,
    slab: &mut [u32],
    ts: &mut TokStream,
    counts: &mut Counts,
    w: &mut BitWriter,
    out: &mut Vec<u8>,
) -> (u64, u64, bool) {
    let n: u64 = data.len() as u64;
    let mut run_end: u64 = from.wrapping_add(4u64.wrapping_mul(LINK_PART));
    while run_end.wrapping_add(LINK_PART) <= n {
        if load_u64_le(data, run_end) != w0 || !is_all_byte_simd(data, run_end, LINK_PART, b0) {
            break;
        }
        run_end = run_end.wrapping_add(LINK_PART);
    }
    if run_end < n && is_all_byte_simd(data, run_end, n.wrapping_sub(run_end), b0) {
        run_end = n;
    }
    let mut is_dear: bool = is_dear_in;
    let was_d: bool = is_dear;
    if (from & 4u64.wrapping_mul(LINK_PART).wrapping_sub(1)) == 2u64.wrapping_mul(LINK_PART) {
        let reset: bool = (from & 64u64.wrapping_mul(LINK_PART).wrapping_sub(1))
            == 2u64.wrapping_mul(LINK_PART)
            && counts_doubt(counts);
        is_dear = reset || counts_are_dear(counts, was_d);
    }
    if from == 0 {
        uslab[lm.earlier_off as usize] = 0;
        if has_short {
            uslab[sm.earlier_off as usize] = 0;
        }
    }
    let rmax: u64 = if n > 8 { n.wrapping_sub(8) } else { 0 };
    let rlink_to: u64 = if run_end < rmax { run_end } else { rmax };
    let rlink_from: u64 = if rlink_to > 16 {
        rlink_to.wrapping_sub(16)
    } else {
        0
    };
    let lk: u32 = if is_dear { eff.key_dear } else { eff.key_cheap };
    let sk: u32 = if is_dear {
        eff.short_dear
    } else {
        eff.short_cheap
    };
    links_add(uslab, lm, data, rlink_from, rlink_to, lk);
    if has_short {
        links_add(uslab, sm, data, rlink_from, rlink_to, sk);
    }
    lm.next = rlink_to;
    sm.next = rlink_to;
    let mut at: u64 = at_in;
    if at < run_end {
        if at == 0 || data[at.wrapping_sub(1) as usize] != b0 {
            ts_reserve(slab, ts, w, out, data, at, 2);
            ts_literal(slab, ts, b0);
            at = at.wrapping_add(1);
        }
        while at.wrapping_add(3) <= run_end {
            let batch_bytes: u64 = if run_end.wrapping_sub(at) < 16u64.wrapping_mul(LINK_PART) {
                run_end.wrapping_sub(at)
            } else {
                16u64.wrapping_mul(LINK_PART)
            };
            ts_reserve(
                slab,
                ts,
                w,
                out,
                data,
                at,
                (batch_bytes / MAX_MATCH).wrapping_add(4),
            );
            let b_end: u64 = at.wrapping_add(batch_bytes);
            while at.wrapping_add(3) <= b_end {
                let r: u64 = run_end.wrapping_sub(at);
                let ml: u64 = if r > MAX_MATCH { MAX_MATCH } else { r };
                ts_match(slab, ts, 1, ml);
                at = at.wrapping_add(ml);
            }
        }
        if at < run_end {
            ts_reserve(slab, ts, w, out, data, at, run_end.wrapping_sub(at));
            while at < run_end {
                ts_literal(slab, ts, b0);
                at = at.wrapping_add(1);
            }
        }
    }
    if run_end < n {
        counts_learn(counts, ts.seen);
    }
    (run_end, at, is_dear)
}

/// Collision-entropy check over 512 odd-stride-7 samples of one `LINK_PART` (4 KiB) slice.
/// Odd stride covers both lanes of 16-bit data so low-entropy image planes are not skipped.
/// Uniform random bytes average `sum(c^2) = 1_534` (`p99.9 ~ 1_682`); by Jensen's inequality
/// `H_2 <= H_1`, so a low sum guarantees near-8-bit literal entropy.
#[inline]
pub(crate) fn plan_part_high_entropy(data: &[u8], from: u64, limit: u32) -> bool {
    let dlen: u64 = data.len() as u64;
    if dlen < LINK_PART || from > dlen.wrapping_sub(LINK_PART) {
        return false;
    }
    let ch = &data[from as usize..from.wrapping_add(LINK_PART) as usize];
    let mut hist = [0u16; 256];
    let mut i: u64 = 0;
    while i <= 3_556 {
        hist[ch[i as usize] as u64 as usize] = hist[ch[i as usize] as u64 as usize].wrapping_add(1);
        hist[ch[i.wrapping_add(7) as usize] as u64 as usize] =
            hist[ch[i.wrapping_add(7) as usize] as u64 as usize].wrapping_add(1);
        hist[ch[i.wrapping_add(14) as usize] as u64 as usize] =
            hist[ch[i.wrapping_add(14) as usize] as u64 as usize].wrapping_add(1);
        hist[ch[i.wrapping_add(21) as usize] as u64 as usize] =
            hist[ch[i.wrapping_add(21) as usize] as u64 as usize].wrapping_add(1);
        i = i.wrapping_add(28);
    }
    let mut s2: u32 = 0;
    for j in 0u64..256 {
        let c: u32 = hist[j as usize] as u32;
        s2 = s2.wrapping_add(c.wrapping_mul(c));
    }
    s2 < limit
}

/// Pairwise-coprime candidate probe strides (all coprime to seed stride 16, max product 899 < 4096)
/// cycled by 4 KiB part index so unaligned repeated blocks across distinct parts still collide.
pub(crate) const SKIP_PROBE_STRIDES: [u64; 8] = [13, 17, 19, 23, 11, 15, 29, 31];

/// Fast stored-block skip for sustained high-entropy runs in `deflate_planned` (`from >= PLAN_HERE`).
/// Verifies both near-8-bit collision entropy and a tagged 4-byte match probe (seeded at stride 16
/// from the preceding 32 KiB window, probed with `SKIP_PROBE_STRIDES`) on every 4 KiB part before
/// flushing via `emit_stored_multi`. Returns `(run_end, finished)` where `finished` is true iff the
/// final block reached `data.len()`, avoiding a trailing empty stored block.
#[inline(never)]
pub(crate) fn plan_stored_skip(
    data: &[u8],
    from: u64,
    has_short: bool,
    lm: &mut LinksMeta,
    sm: &mut LinksMeta,
    slab: &mut [u32],
    ts: &mut TokStream,
    w: &mut BitWriter,
    out: &mut Vec<u8>,
) -> (u64, bool) {
    let n: u64 = data.len() as u64;
    if n > (1u64 << 60) || n < LINK_PART || from > n.wrapping_sub(LINK_PART) {
        return (from, false);
    }
    let mut probe = [0u32; 2_048];
    let seed_from: u64 = if from > WINDOW {
        from.wrapping_sub(WINDOW)
    } else {
        0
    };
    let mut si: u64 = seed_from;
    while si.wrapping_add(4) <= from {
        let sw: u32 = load_u32_le(data, si);
        let sh: u64 = (sw.wrapping_mul(0x9e37_79b1) >> 21u32) as u64 & 2_047;
        probe[sh as usize] = ((sw ^ (sw >> 16u32)) << 16u32) | (si as u32 & 0xffff);
        si = si.wrapping_add(16);
    }
    let mut run_end: u64 = from;
    while run_end <= n.wrapping_sub(LINK_PART) {
        if !plan_part_high_entropy(data, run_end, 1_720) {
            break;
        }
        let ch = &data[run_end as usize..run_end.wrapping_add(LINK_PART) as usize];
        let stride: u64 = SKIP_PROBE_STRIDES[((run_end >> 12u64) & 7) as usize];
        let mut hit: bool = false;
        let mut i: u64 = 0;
        while i <= LINK_PART.wrapping_sub(4) {
            let pw: u32 = load_u32_le(ch, i);
            let tag: u32 = (pw ^ (pw >> 16u32)) << 16u32;
            let ph: u64 = (pw.wrapping_mul(0x9e37_79b1) >> 21u32) as u64 & 2_047;
            let prev: u32 = probe[ph as usize];
            let pos: u64 = run_end.wrapping_add(i);
            probe[ph as usize] = tag | (pos as u32 & 0xffff);
            if (prev ^ tag) < 65_536 {
                let dist: u64 = ((pos as u32).wrapping_sub(prev) & 0xffff) as u64;
                if dist > 0
                    && dist <= WINDOW
                    && dist <= pos
                    && pos.wrapping_sub(dist) <= n.wrapping_sub(4)
                    && load_u32_le(data, pos.wrapping_sub(dist)) == pw
                {
                    hit = true;
                    break;
                }
            }
            i = i.wrapping_add(stride);
        }
        if hit {
            break;
        }
        run_end = run_end.wrapping_add(LINK_PART);
    }
    if run_end == from {
        return (from, false);
    }
    if n.wrapping_sub(run_end) <= 8 {
        run_end = n;
    }
    if ts.apart < ts.cap && ts.mark_count > 1 {
        ts_write_front(slab, ts, w, out, data, from);
    }
    ts_write_all(slab, ts, w, out, data, from, false);
    let span: u64 = run_end.wrapping_sub(from);
    rt::vec_::reserve_u8(
        out,
        span.wrapping_add(stored_block_count(span).wrapping_mul(5))
            .wrapping_add(1),
    );
    let is_final: bool = run_end == n;
    emit_stored_multi(w, out, data, from, run_end, is_final);
    if is_final {
        return (n, true);
    }
    ts.from = run_end;
    ts.mark_byte[0] = run_end;
    let reseed: u64 = if run_end > WINDOW {
        run_end.wrapping_sub(WINDOW)
    } else {
        0
    };
    lm.next = reseed;
    if has_short {
        sm.next = reseed;
    }
    (run_end, false)
}

// --------------------- small stack-only tiers (<= 1024 B) ---------------------
#[inline]
pub(crate) fn small_find_u16(
    input: &[u8],
    at: u64,
    head_c: u16,
    prev: &[u16],
    limit: u64,
) -> (u64, u64) {
    let n: u64 = input.len() as u64;
    let maxlen: u64 = if n.wrapping_sub(at) > MAX_MATCH {
        MAX_MATCH
    } else {
        n.wrapping_sub(at)
    };
    if maxlen < 3 || head_c == 0xffff {
        return (0, 0);
    }
    let mut best: u64 = 2;
    let mut best_dist: u64 = 0;
    let mut c: u16 = head_c;
    let mut rem: u64 = limit;
    while c != 0xffff && rem > 0 {
        let cu: u64 = c as u64;
        let next_c: u16 = prev[cu as usize];
        if cu < at
            && input[cu.wrapping_add(best) as usize] == input[at.wrapping_add(best) as usize]
            && input[cu as usize] == input[at as usize]
            && input[cu.wrapping_add(1) as usize] == input[at.wrapping_add(1) as usize]
            && input[cu.wrapping_add(2) as usize] == input[at.wrapping_add(2) as usize]
        {
            let l: u64 = extend_match(input, at, cu, 3, maxlen);
            if l > best {
                best = l;
                best_dist = at.wrapping_sub(cu);
                if best == maxlen {
                    break;
                }
            }
        }
        c = next_c;
        rem = rem.wrapping_sub(1);
    }
    if best >= 3 { (best, best_dist) } else { (0, 0) }
}

/// Emits a final fixed-Huffman block containing only literal bytes from `input`. For
/// `input.len() <= 3`, no 3-byte LZ77 match can exist and fixed-Huffman (2..=5 bytes) is strictly
/// smaller than a stored block (5..=8 bytes), avoiding the LZ77 tables completely.
pub(crate) fn emit_tiny_fixed_literals(w: &mut BitWriter, out: &mut Vec<u8>, input: &[u8]) {
    put_bits(w, out, 1, 1);
    put_bits(w, out, 1, 2);
    for &b in input.iter() {
        let e = FIXED_ENC_LIT[b as u64 as usize];
        put_bits(w, out, (e >> 4) as u64, (e & 15) as u64);
    }
    put_bits(w, out, 0, 7);
}

pub(crate) fn deflate_small_256(w: &mut BitWriter, out: &mut Vec<u8>, input: &[u8]) {
    let mut head = [0xffffu16; 256];
    let mut prev = [0xffffu16; 256];
    let mut toks = [0u32; 256];
    encode_small_u16(w, out, input, 8, &mut head, &mut prev, &mut toks);
}

pub(crate) fn deflate_small_1024(w: &mut BitWriter, out: &mut Vec<u8>, input: &[u8]) {
    let mut head = [0xffffu16; 1_024];
    let mut prev = [0xffffu16; 1_024];
    let mut toks = [0u32; 1_024];
    encode_small_u16(w, out, input, 10, &mut head, &mut prev, &mut toks);
}
