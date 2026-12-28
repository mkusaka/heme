//! `pkg/deflate/deflate/inflate/fast.blood`.
use super::*;

/// Cursor over a caller-owned `buf<u8>` starting at `base`. Only `base..base + used` is live
/// history for backward matches; `limit` bounds the newly appended bytes `used`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Output {
    pub(crate) base: u64,
    pub(crate) used: u64,
    pub(crate) limit: u64,
    pub(crate) adler: u32,
    pub(crate) adler_pos: u64,
    pub(crate) check_adler: bool,
}

#[inline]
pub(crate) fn flush_adler(buf: &Vec<u8>, out: &mut Output) {
    if out.check_adler && out.used > out.adler_pos {
        out.adler = adler32_from(
            out.adler,
            &buf[(out.base + out.adler_pos) as usize..(out.base + out.used) as usize],
        );
        out.adler_pos = out.used;
    }
}

pub(crate) fn grow_output(
    buf: &mut Vec<u8>,
    base: u64,
    used: u64,
    count: u64,
    limit: u64,
) -> Result<(), Error> {
    if count > limit - used {
        return Err(Error::OutputTooLarge);
    }
    let cur = (buf.len() as u64 - base).min(limit);
    let extra = (limit - cur).min(cur.max(4_096));
    let next = (used + count).max(cur + extra);
    if next > u64::MAX - base {
        return Err(Error::OutputTooLarge);
    }
    if base + next > buf.len() as u64 {
        deflate_grow_u8(buf, base + used, base + next);
    };
    Ok(())
}

/// Out-of-line fixed-source doubling repeat for `1 <= distance <= 31` when at least
/// `COPY_SLACK` (64) bytes of writable slack follow `pos + length`.
#[cold]
pub(crate) fn copy_repeat_32(dst: &mut [u8], pos: u64, distance: u64, length: u64) {
    let dlen = dst.len() as u64;
    if dlen < 328
        || dlen > (1u64 << 60)
        || distance == 0
        || distance > pos
        || length > 258
        || pos > dlen.wrapping_sub(328)
    {
        copy_match(dst, pos, distance, length);
        return;
    }
    let end = pos.wrapping_add(length);
    let src = pos.wrapping_sub(distance);
    let mut at = pos;
    if distance == 1 {
        let lane = U8x32::splat(dst[src as usize]);
        while at < end {
            lane.store(dst, at as usize);
            lane.store(dst, at.wrapping_add(32) as usize);
            at = at.wrapping_add(64);
        }
        return;
    }
    let mut step = distance;
    while step <= 16 && at < end {
        U8x32::load(dst, src as usize).store(dst, at as usize);
        at = at.wrapping_add(step);
        step = step.wrapping_add(step);
    }
    while at < end {
        U8x32::load(dst, src as usize).store(dst, at as usize);
        at = at.wrapping_add(step);
    }
}

/// A full lane can overlap earlier *stores* but never its own source.
/// For short periods seed enough history to read a full lane at a
/// multiple of the period. Only the requested bytes become history.
pub(crate) fn copy_match(dst: &mut [u8], pos: u64, distance: u64, length: u64) {
    let end = pos.wrapping_add(length);
    let mut at = pos;
    let mut stride = distance;
    if distance == 1 && length >= 16 {
        let b = dst[pos.wrapping_sub(1) as usize];
        if length >= 32 {
            let lane32 = U8x32::splat(b);
            while at.wrapping_add(32) <= end {
                lane32.store(dst, at as usize);
                at = at.wrapping_add(32);
            }
        }
        let lane = U8x16::splat(b);
        while at.wrapping_add(16) <= end {
            lane.store(dst, at as usize);
            at = at.wrapping_add(16);
        }
    } else {
        while stride < 16 && at < end {
            let stop = end.min(at.wrapping_add(stride));
            while at < stop {
                dst[at as usize] = dst[at.wrapping_sub(distance) as usize];
                at = at.wrapping_add(1);
            }
            stride = stride.wrapping_mul(2);
        }
        if stride >= 32 {
            while at < end && at.wrapping_add(32) <= dst.len() as u64 {
                let lane = U8x32::load(dst, at.wrapping_sub(stride) as usize);
                lane.store(dst, at as usize);
                at = at.wrapping_add(32);
            }
        }
        while at < end && at.wrapping_add(16) <= dst.len() as u64 {
            let lane = U8x16::load(dst, at.wrapping_sub(stride) as usize);
            lane.store(dst, at as usize);
            at = at.wrapping_add(16);
        }
    }
    while at < end {
        dst[at as usize] = dst[at.wrapping_sub(distance) as usize];
        at = at.wrapping_add(1);
    }
}

/// Steady-state fast inner loop for `main_bits = 12` (`0..4096`) and `back_bits = 10`
/// (`4096..5120`), packed into one combined `(totals, steps)` pair to save two pointer registers.
/// Uses a software-pipelined 2-step loop (prefetched `t1` carried across refill) and recomputes
/// `i1 = buffer & 4095` in-place to keep `pos`, `buffer`, `totals`, and `steps` in registers.
/// When two consecutive fused matches (`len + dex <= 25`) leave `6..=11` live bits, re-reads
/// `(i1, t1)` from the freshly refilled `word` (`prev_count < 12`) without a second refill site,
/// keeping `totals` pinned in a register. Requires `max_window >= WINDOW`, `used >= FAST_STEADY_POS`
/// (`131_072 > 2 * std.u16.MAX`), and `1_056` B slack (4 * std.u8.MAX + 32 + 4), so every backward offset
/// and inline 64-byte `u8x32` split-match copy is discharged with zero runtime traps.
// Kept out of line so ThinLTO does not inline all fast-width loops into `dispatch_fast`.
#[inline(never)]
pub(crate) fn decode_fast_12_steady(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    used: &mut u64,
    dst: &mut [u8],
) -> u8 {
    let in_len = input.len() as u64;
    let dlen = dst.len() as u64;
    if totals.len() < 5120 || steps.len() < 5120 {
        return 0;
    }
    if *used < 131_072
        || in_len < 8
        || in_len > (1u64 << 60)
        || dlen < 1_056
        || dlen > (1u64 << 60)
        || bits.count > 63
    {
        return 0;
    }
    let in_safe = in_len.wrapping_sub(8);
    let dst_safe = dlen.wrapping_sub(1_056);
    let mut at = bits.at;
    let mut buffer = bits.buffer;
    let mut count = bits.count;
    let mut pos = *used;
    if at > in_safe || pos > dst_safe {
        return 0;
    }
    if count < 12 {
        buffer |= load_u64_le(input, at) << (count & 63);
        at = at.wrapping_add((63 ^ (count & 63)) >> 3u64);
        count |= 56;
    }
    let mut t1 = totals[(buffer & 4095) as usize] as u64;
    // Check `pos <= dst_safe` before `at <= in_safe` so `dst_safe` stays folded in a memory
    // operand on the backedge and ThinLTO keeps `totals` pinned in a register across the loop.
    while pos <= dst_safe && at <= in_safe && pos >= 131_072 {
        let prev_count = count;
        let word = buffer | load_u64_le(input, at).wrapping_shl(count as u32);
        at = at.wrapping_add((63 ^ count) >> 3u64);
        count |= 56;
        let mut i1 = buffer & 4095;
        if prev_count < 12 {
            i1 = word & 4095;
            t1 = totals[i1 as usize] as u64;
        }
        if t1 < 128 {
            let w2 = word >> (t1 & 63);
            let i2 = w2 & 4095;
            let t2 = totals[i2 as usize] as u64;
            let s1 = steps[i1 as usize];
            count = count.wrapping_sub(t1);
            let c1 = s1.count as u64;
            let run1 = s1.run as u64;
            let low1 = s1.low as u64;
            let d1 = (s1.base as u64).wrapping_add(((word >> (s1.before as u64 & 63)) & low1));
            let dp1 = pos.wrapping_add(c1);
            let lane1 = U8x32::load(dst, dp1.wrapping_sub(d1) as usize);
            store_u16_le(dst, pos, low1 as u16);
            lane1.store(dst, dp1 as usize);
            pos = dp1.wrapping_add(run1);
            if t2 < 128 {
                let w3 = w2 >> (t2 & 63);
                let t3 = totals[(w3 & 4095) as usize] as u64;
                let s2 = steps[i2 as usize];
                count = count.wrapping_sub(t2);
                let c2 = s2.count as u64;
                let run2 = s2.run as u64;
                let low2 = s2.low as u64;
                let d2 = (s2.base as u64).wrapping_add(((w2 >> (s2.before as u64 & 63)) & low2));
                let dp2 = pos.wrapping_add(c2);
                let lane2 = U8x32::load(dst, dp2.wrapping_sub(d2) as usize);
                store_u16_le(dst, pos, low2 as u16);
                lane2.store(dst, dp2 as usize);
                pos = dp2.wrapping_add(run2);
                buffer = w3;
                t1 = t3;
            } else {
                buffer = w2;
                t1 = t2;
            }
            continue;
        }
        if t1 == 128 {
            buffer = word;
            break;
        }
        let dw = word >> (t1 & 63);
        let bi = 4096u64.wrapping_add((dw & 1023));
        let bt = totals[bi as usize] as u64;
        if bt >= 128 {
            buffer = word;
            break;
        }
        let tot = t1.wrapping_add(bt);
        let wn = word >> (tot & 63);
        let s1 = steps[i1 as usize];
        let length = (s1.base as u64)
            .wrapping_add(((word >> (s1.before as u64 & 63)) & s1.low as u64))
            & 511;
        let bs = steps[bi as usize];
        let dist = (bs.base as u64).wrapping_add(((dw >> (bs.before as u64 & 63)) & bs.low as u64));
        buffer = wn;
        count = count.wrapping_add(128).wrapping_sub(tot);
        t1 = totals[(wn & 4095) as usize] as u64;
        if dist >= 32 {
            let end = pos.wrapping_add(length);
            let mut dst_at = pos;
            let mut src_at = pos.wrapping_sub(dist);
            while dst_at < end && src_at < end {
                let v0 = U8x32::load(dst, src_at as usize);
                v0.store(dst, dst_at as usize);
                let v1 = U8x32::load(dst, src_at.wrapping_add(32) as usize);
                v1.store(dst, dst_at.wrapping_add(32) as usize);
                dst_at = dst_at.wrapping_add(64);
                src_at = src_at.wrapping_add(64);
            }
        } else if dist == 1 {
            let end = pos.wrapping_add(length);
            let mut dst_at = pos;
            let lane = U8x32::splat(dst[pos.wrapping_sub(1) as usize]);
            while dst_at < end {
                lane.store(dst, dst_at as usize);
                lane.store(dst, dst_at.wrapping_add(32) as usize);
                dst_at = dst_at.wrapping_add(64);
            }
        } else if dist >= 16 {
            let end = pos.wrapping_add(length);
            let mut dst_at = pos;
            let mut src_at = pos.wrapping_sub(dist);
            while dst_at < end && src_at < end {
                U8x16::load(dst, src_at as usize).store(dst, dst_at as usize);
                U8x16::load(dst, src_at.wrapping_add(16) as usize)
                    .store(dst, dst_at.wrapping_add(16) as usize);
                dst_at = dst_at.wrapping_add(32);
                src_at = src_at.wrapping_add(32);
            }
        } else {
            copy_repeat_32(&mut dst[..dlen as usize], pos, dist, length);
        }
        pos = pos.wrapping_add(length);
    }
    *bits = Bits { at, buffer, count };
    *used = pos;
    0
}

/// Shared combined-table fast inflate loop specialized into standalone `@inline(never)`
/// 12/11/10-bit entry points via `@inline(always)` so all table masks and thresholds
/// constant-fold.
#[inline(always)]
pub(crate) fn decode_fast_wide(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    need: u64,
    min_used: u64,
    mask: u64,
    boff: u64,
    back_mask: u64,
    recheck_short: bool,
    used: &mut u64,
    dst: &mut [u8],
) -> u8 {
    let in_len = input.len() as u64;
    let dlen = dst.len() as u64;
    if (totals.len() as u64) < need || (steps.len() as u64) < need {
        return 0;
    }
    if *used < min_used
        || in_len < 8
        || in_len > (1u64 << 60)
        || dlen < 1_056
        || dlen > (1u64 << 60)
        || bits.count > 63
    {
        return 0;
    }
    let in_safe = in_len.wrapping_sub(8);
    let dst_safe = dlen.wrapping_sub(1_056);
    let mut at = bits.at;
    let mut buffer = bits.buffer;
    let mut count = bits.count;
    let mut pos = *used;
    if at > in_safe || pos > dst_safe {
        return 0;
    }
    if count < 12 {
        buffer |= load_u64_le(input, at) << (count & 63);
        at = at.wrapping_add((63 ^ (count & 63)) >> 3u64);
        count |= 56;
    }
    let mut i1 = buffer & mask;
    let mut t1 = totals[i1 as usize] as u64;
    while pos <= dst_safe && at <= in_safe {
        let prev_count = count;
        let word = buffer | load_u64_le(input, at).wrapping_shl(count as u32);
        at = at.wrapping_add((63 ^ count) >> 3u64);
        count |= 56;
        if recheck_short && prev_count < 12 {
            i1 = word & mask;
            t1 = totals[i1 as usize] as u64;
        }
        if t1 < 128 {
            let w2 = word >> (t1 & 63);
            let i2 = w2 & mask;
            let t2 = totals[i2 as usize] as u64;
            let s1 = steps[i1 as usize];
            count = count.wrapping_sub(t1);
            let low1 = s1.low as u64;
            let d1 = (s1.base as u64).wrapping_add(((word >> (s1.before as u64 & 63)) & low1));
            if d1 > pos {
                count = count.wrapping_add(t1);
                buffer = word;
                break;
            }
            store_u16_le(dst, pos, low1 as u16);
            let dp1 = pos.wrapping_add(s1.count as u64);
            let lane1 = U8x32::load(dst, dp1.wrapping_sub(d1) as usize);
            lane1.store(dst, dp1 as usize);
            pos = dp1.wrapping_add(s1.run as u64);
            if t2 < 128 {
                let w3 = w2 >> (t2 & 63);
                let i3 = w3 & mask;
                let t3 = totals[i3 as usize] as u64;
                let s2 = steps[i2 as usize];
                count = count.wrapping_sub(t2);
                let low2 = s2.low as u64;
                let d2 = (s2.base as u64).wrapping_add(((w2 >> (s2.before as u64 & 63)) & low2));
                if d2 > pos {
                    count = count.wrapping_add(t2);
                    buffer = w2;
                    break;
                }
                store_u16_le(dst, pos, low2 as u16);
                let dp2 = pos.wrapping_add(s2.count as u64);
                let lane2 = U8x32::load(dst, dp2.wrapping_sub(d2) as usize);
                lane2.store(dst, dp2 as usize);
                pos = dp2.wrapping_add(s2.run as u64);
                buffer = w3;
                i1 = i3;
                t1 = t3;
            } else {
                buffer = w2;
                i1 = i2;
                t1 = t2;
            }
            continue;
        }
        if t1 == 128 {
            buffer = word;
            break;
        }
        let dw = word >> (t1 & 63);
        let bi = boff.wrapping_add((dw & back_mask));
        let bt = totals[bi as usize] as u64;
        if bt >= 128 {
            buffer = word;
            break;
        }
        let tot = t1.wrapping_add(bt);
        let wn = word >> (tot & 63);
        let s1 = steps[i1 as usize];
        let length = (s1.base as u64)
            .wrapping_add(((word >> (s1.before as u64 & 63)) & s1.low as u64))
            & 511;
        let bs = steps[bi as usize];
        let dist = (bs.base as u64).wrapping_add(((dw >> (bs.before as u64 & 63)) & bs.low as u64));
        if dist > pos {
            *used = pos;
            return 2;
        }
        buffer = wn;
        count = count.wrapping_add(128).wrapping_sub(tot);
        i1 = wn & mask;
        t1 = totals[i1 as usize] as u64;
        if dist >= 32 {
            let end = pos.wrapping_add(length);
            let mut dst_at = pos;
            let mut src_at = pos.wrapping_sub(dist);
            while dst_at < end && src_at < end {
                let v0 = U8x32::load(dst, src_at as usize);
                v0.store(dst, dst_at as usize);
                let v1 = U8x32::load(dst, src_at.wrapping_add(32) as usize);
                v1.store(dst, dst_at.wrapping_add(32) as usize);
                dst_at = dst_at.wrapping_add(64);
                src_at = src_at.wrapping_add(64);
            }
        } else if dist == 1 {
            let end = pos.wrapping_add(length);
            let mut dst_at = pos;
            let lane = U8x32::splat(dst[pos.wrapping_sub(1) as usize]);
            while dst_at < end {
                lane.store(dst, dst_at as usize);
                lane.store(dst, dst_at.wrapping_add(32) as usize);
                dst_at = dst_at.wrapping_add(64);
            }
        } else if dist >= 16 {
            let end = pos.wrapping_add(length);
            let mut dst_at = pos;
            let mut src_at = pos.wrapping_sub(dist);
            while dst_at < end && src_at < end {
                U8x16::load(dst, src_at as usize).store(dst, dst_at as usize);
                U8x16::load(dst, src_at.wrapping_add(16) as usize)
                    .store(dst, dst_at.wrapping_add(16) as usize);
                dst_at = dst_at.wrapping_add(32);
                src_at = src_at.wrapping_add(32);
            }
        } else {
            copy_repeat_32(&mut dst[..dlen as usize], pos, dist, length);
        }
        pos = pos.wrapping_add(length);
    }
    *bits = Bits { at, buffer, count };
    *used = pos;
    0
}

/// Shared combined-table tail inflate loop specialized into standalone `@inline(never)`
/// 12/11/10-bit entry points via `@inline(always)` so all table masks and thresholds
/// constant-fold.
#[inline(always)]
pub(crate) fn decode_fast_tail_wide(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    need: u64,
    min_used: u64,
    mask: u64,
    boff: u64,
    back_mask: u64,
    recheck_short: bool,
    used: &mut u64,
    dst: &mut [u8],
) -> u8 {
    let in_len = input.len() as u64;
    let dlen = dst.len() as u64;
    if (totals.len() as u64) < need || (steps.len() as u64) < need {
        return 0;
    }
    if *used < min_used
        || in_len < 8
        || in_len > (1u64 << 60)
        || dlen < 104
        || dlen > (1u64 << 60)
        || bits.count > 63
    {
        return 0;
    }
    let in_safe = in_len.wrapping_sub(8);
    let dst_safe = dlen.wrapping_sub(36);
    let dst_safe2 = dlen.wrapping_sub(104);
    let dst_safe_m = dlen.wrapping_sub(64);
    let mut at = bits.at;
    let mut buffer = bits.buffer;
    let mut count = bits.count;
    let mut pos = *used;
    if at > in_safe || pos > dst_safe {
        return 0;
    }
    if count < 12 {
        buffer |= load_u64_le(input, at) << (count & 63);
        at = at.wrapping_add((63 ^ (count & 63)) >> 3u64);
        count |= 56;
    }
    let mut t1 = totals[(buffer & mask) as usize] as u64;
    while pos <= dst_safe && at <= in_safe {
        let prev_count = count;
        let word = buffer | load_u64_le(input, at).wrapping_shl(count as u32);
        at = at.wrapping_add((63 ^ count) >> 3u64);
        count |= 56;
        let mut i1 = buffer & mask;
        if recheck_short && prev_count < 12 {
            i1 = word & mask;
            t1 = totals[i1 as usize] as u64;
        }
        if t1.wrapping_sub(1) < 56 {
            let w2 = word >> (t1 & 63);
            let i2 = w2 & mask;
            let t2 = totals[i2 as usize] as u64;
            let s1 = steps[i1 as usize];
            count = count.wrapping_sub(t1);
            let c1 = s1.count as u64 & 3;
            let run1 = s1.run as u64 & 63;
            let low1 = s1.low as u64;
            let d1 = (s1.base as u64).wrapping_add(((word >> (s1.before as u64 & 63)) & low1));
            let dp1 = pos.wrapping_add(c1);
            if d1 > dp1 {
                *used = pos;
                return 2;
            }
            let lane1 = U8x32::load(dst, dp1.wrapping_sub(d1) as usize);
            store_u16_le(dst, pos, low1 as u16);
            lane1.store(dst, dp1 as usize);
            pos = dp1.wrapping_add(run1);
            if t2.wrapping_sub(1) < count && pos <= dst_safe2 {
                let w3 = w2 >> (t2 & 63);
                let s2 = steps[i2 as usize];
                count = count.wrapping_sub(t2);
                let c2 = s2.count as u64 & 3;
                let run2 = s2.run as u64 & 63;
                let low2 = s2.low as u64;
                let d2 = (s2.base as u64).wrapping_add(((w2 >> (s2.before as u64 & 63)) & low2));
                let dp2 = pos.wrapping_add(c2);
                if d2 > dp2 {
                    *used = pos;
                    return 2;
                }
                let lane2 = U8x32::load(dst, dp2.wrapping_sub(d2) as usize);
                store_u16_le(dst, pos, low2 as u16);
                lane2.store(dst, dp2 as usize);
                pos = dp2.wrapping_add(run2);
                buffer = w3;
                t1 = totals[(w3 & mask) as usize] as u64;
            } else {
                buffer = w2;
                t1 = t2;
            }
            continue;
        }
        if t1 <= 128 {
            buffer = word;
            break;
        }
        let dw = word >> (t1 & 63);
        let bi = boff.wrapping_add((dw & back_mask));
        let bt = totals[bi as usize] as u64;
        if bt >= 128 {
            buffer = word;
            break;
        }
        let s1 = steps[i1 as usize];
        let length =
            (s1.base as u64).wrapping_add(((word >> (s1.before as u64 & 63)) & s1.low as u64));
        let bs = steps[bi as usize];
        let dist = (bs.base as u64).wrapping_add(((dw >> (bs.before as u64 & 63)) & bs.low as u64));
        if dist == 0 || dist > pos {
            *used = pos;
            return 2;
        }
        if length > 258 {
            *used = pos;
            return 2;
        }
        if pos > dst_safe_m || length > dst_safe_m.wrapping_sub(pos) {
            buffer = word;
            break;
        }
        let end = pos.wrapping_add(length);
        if end > dlen.wrapping_sub(64) {
            buffer = word;
            break;
        }
        let tot = t1.wrapping_add(bt);
        if tot > count.wrapping_add(128) {
            buffer = word;
            break;
        }
        buffer = word >> (tot & 63);
        count = count.wrapping_add(128).wrapping_sub(tot);
        if dist >= 32 {
            t1 = totals[(buffer & mask) as usize] as u64;
            let mut dst_at = pos;
            let mut src_at = pos.wrapping_sub(dist);
            while dst_at < end && src_at < end {
                let v0 = U8x32::load(dst, src_at as usize);
                v0.store(dst, dst_at as usize);
                let v1 = U8x32::load(dst, src_at.wrapping_add(32) as usize);
                v1.store(dst, dst_at.wrapping_add(32) as usize);
                dst_at = dst_at.wrapping_add(64);
                src_at = src_at.wrapping_add(64);
            }
        } else {
            copy_repeat_32(&mut dst[..dlen as usize], pos, dist, length);
            t1 = totals[(buffer & mask) as usize] as u64;
        }
        pos = pos.wrapping_add(length);
    }
    *bits = Bits { at, buffer, count };
    *used = pos;
    0
}

/// Standalone 12-bit/10-bit combined-table fast inflate loop (`5120` entries, `used >= 130`,
/// `dst.len() >= 1_056`). Marked `@inline(never)` to keep each width out of `dispatch_fast`.
#[inline(never)]
pub(crate) fn decode_fast_12(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    used: &mut u64,
    dst: &mut [u8],
) -> u8 {
    decode_fast_wide(
        input, bits, totals, steps, 5120, 130, 4095, 4096, 1023, true, used, dst,
    )
}

/// Standalone 12-bit/10-bit tail inflate loop for full 32 KiB windows (`5120` entries,
/// `used >= 128`, `dst.len() >= 104`). Marked `@inline(never)` to keep it out of `dispatch_fast`.
#[inline(never)]
pub(crate) fn decode_fast_12_tail(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    used: &mut u64,
    dst: &mut [u8],
) -> u8 {
    decode_fast_tail_wide(
        input, bits, totals, steps, 5120, 128, 4095, 4096, 1023, true, used, dst,
    )
}

/// Standalone 11-bit/9-bit combined-table fast inflate loop (`2560` entries, `used >= 66`,
/// `dst.len() >= 1_056`). Marked `@inline(never)` to keep each width out of `dispatch_fast`.
#[inline(never)]
pub(crate) fn decode_fast_11(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    used: &mut u64,
    dst: &mut [u8],
) -> u8 {
    decode_fast_wide(
        input, bits, totals, steps, 2560, 66, 2047, 2048, 511, true, used, dst,
    )
}

/// Standalone 11-bit/9-bit tail inflate loop for full 32 KiB windows (`2560` entries,
/// `used >= 64`, `dst.len() >= 104`). Marked `@inline(never)` to keep it out of `dispatch_fast`.
#[inline(never)]
pub(crate) fn decode_fast_11_tail(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    used: &mut u64,
    dst: &mut [u8],
) -> u8 {
    decode_fast_tail_wide(
        input, bits, totals, steps, 2560, 64, 2047, 2048, 511, true, used, dst,
    )
}

/// Standalone 10-bit/8-bit combined-table fast inflate loop (`1280` entries, `used >= 66`,
/// `dst.len() >= 1_056`). Marked `@inline(never)` to keep each width out of `dispatch_fast`.
#[inline(never)]
pub(crate) fn decode_fast_10(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    used: &mut u64,
    dst: &mut [u8],
) -> u8 {
    decode_fast_wide(
        input, bits, totals, steps, 1280, 66, 1023, 1024, 255, false, used, dst,
    )
}

/// Standalone 10-bit/8-bit tail inflate loop for full 32 KiB windows (`1280` entries,
/// `used >= 64`, `dst.len() >= 104`). Marked `@inline(never)` to keep it out of `dispatch_fast`.
#[inline(never)]
pub(crate) fn decode_fast_10_tail(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    used: &mut u64,
    dst: &mut [u8],
) -> u8 {
    decode_fast_tail_wide(
        input, bits, totals, steps, 1280, 64, 1023, 1024, 255, false, used, dst,
    )
}

/// Standalone 9-bit/7-bit combined-table fast inflate loop with constant masks
/// (`640` entries, `used >= 66`, `dst.len() >= 1_056`). Marked `@inline(never)` so ThinLTO
/// keeps each specialized loop out of `dispatch_fast` while non-LTO compiles without parameter spills.
#[inline(never)]
pub(crate) fn decode_fast_9(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    used: &mut u64,
    dst: &mut [u8],
) -> u8 {
    let in_len = input.len() as u64;
    let dlen = dst.len() as u64;
    if totals.len() < 640 || steps.len() < 640 {
        return 0;
    }
    if *used < 66
        || in_len < 8
        || in_len > (1u64 << 60)
        || dlen < 1_056
        || dlen > (1u64 << 60)
        || bits.count > 63
    {
        return 0;
    }
    let in_safe = in_len.wrapping_sub(8);
    let dst_safe = dlen.wrapping_sub(1_056);
    let mut at = bits.at;
    let mut buffer = bits.buffer;
    let mut count = bits.count;
    let mut pos = *used;
    if at > in_safe || pos > dst_safe {
        return 0;
    }
    if count < 12 {
        buffer |= load_u64_le(input, at) << (count & 63);
        at = at.wrapping_add((63 ^ (count & 63)) >> 3u64);
        count |= 56;
    }
    let mut t1 = totals[(buffer & 511) as usize] as u64;
    while pos <= dst_safe && at <= in_safe {
        let word = buffer | load_u64_le(input, at).wrapping_shl(count as u32);
        at = at.wrapping_add((63 ^ count) >> 3u64);
        count |= 56;
        let i1 = buffer & 511;
        if t1 < 128 {
            let w2 = word >> (t1 & 63);
            let i2 = w2 & 511;
            let t2 = totals[i2 as usize] as u64;
            let s1 = steps[i1 as usize];
            count = count.wrapping_sub(t1);
            let low1 = s1.low as u64;
            let d1 = (s1.base as u64).wrapping_add(((word >> (s1.before as u64 & 63)) & low1));
            if d1 > pos {
                count = count.wrapping_add(t1);
                buffer = word;
                break;
            }
            store_u16_le(dst, pos, low1 as u16);
            let dp1 = pos.wrapping_add(s1.count as u64);
            let lane1 = U8x32::load(dst, dp1.wrapping_sub(d1) as usize);
            lane1.store(dst, dp1 as usize);
            pos = dp1.wrapping_add(s1.run as u64);
            if t2 < 128 {
                let w3 = w2 >> (t2 & 63);
                let t3 = totals[(w3 & 511) as usize] as u64;
                let s2 = steps[i2 as usize];
                count = count.wrapping_sub(t2);
                let low2 = s2.low as u64;
                let d2 = (s2.base as u64).wrapping_add(((w2 >> (s2.before as u64 & 63)) & low2));
                if d2 > pos {
                    count = count.wrapping_add(t2);
                    buffer = w2;
                    break;
                }
                store_u16_le(dst, pos, low2 as u16);
                let dp2 = pos.wrapping_add(s2.count as u64);
                let lane2 = U8x32::load(dst, dp2.wrapping_sub(d2) as usize);
                lane2.store(dst, dp2 as usize);
                pos = dp2.wrapping_add(s2.run as u64);
                buffer = w3;
                t1 = t3;
            } else {
                buffer = w2;
                t1 = t2;
            }
            continue;
        }
        if t1 == 128 {
            buffer = word;
            break;
        }
        let dw = word >> (t1 & 63);
        let bi = 512u64.wrapping_add((dw & 127));
        let bt = totals[bi as usize] as u64;
        if bt >= 128 {
            buffer = word;
            break;
        }
        let tot = t1.wrapping_add(bt);
        let wn = word >> (tot & 63);
        let s1 = steps[i1 as usize];
        let length = (s1.base as u64)
            .wrapping_add(((word >> (s1.before as u64 & 63)) & s1.low as u64))
            & 511;
        let bs = steps[bi as usize];
        let dist = (bs.base as u64).wrapping_add(((dw >> (bs.before as u64 & 63)) & bs.low as u64));
        if dist > pos {
            *used = pos;
            return 2;
        }
        buffer = wn;
        count = count.wrapping_add(128).wrapping_sub(tot);
        t1 = totals[(wn & 511) as usize] as u64;
        if dist >= 32 {
            let end = pos.wrapping_add(length);
            let mut dst_at = pos;
            let mut src_at = pos.wrapping_sub(dist);
            while dst_at < end && src_at < end {
                let v0 = U8x32::load(dst, src_at as usize);
                v0.store(dst, dst_at as usize);
                let v1 = U8x32::load(dst, src_at.wrapping_add(32) as usize);
                v1.store(dst, dst_at.wrapping_add(32) as usize);
                dst_at = dst_at.wrapping_add(64);
                src_at = src_at.wrapping_add(64);
            }
        } else {
            copy_repeat_32(&mut dst[..dlen as usize], pos, dist, length);
        }
        pos = pos.wrapping_add(length);
    }
    *bits = Bits { at, buffer, count };
    *used = pos;
    0
}

#[inline]
pub(crate) fn dispatch_fast(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    mask: u64,
    back_mask: u64,
    max_window: u64,
    used: &mut u64,
    dst: &mut [u8],
) -> u8 {
    if max_window >= WINDOW && dst.len() >= 1_056 && *used <= dst.len() as u64 - 1_056 {
        let st = if mask == 4095 && back_mask == 1023 {
            if *used >= FAST_STEADY_POS {
                decode_fast_12_steady(input, bits, totals, steps, used, dst)
            } else {
                decode_fast_12(input, bits, totals, steps, used, dst)
            }
        } else if mask == 2047 && back_mask == 511 {
            decode_fast_11(input, bits, totals, steps, used, dst)
        } else if mask == 1023 && back_mask == 255 {
            decode_fast_10(input, bits, totals, steps, used, dst)
        } else if mask == 511 && back_mask == 127 {
            decode_fast_9(input, bits, totals, steps, used, dst)
        } else {
            return decode_fast(
                input, bits, totals, steps, mask, back_mask, max_window, used, dst,
            );
        };
        if st != 0 || *used <= dst.len() as u64 - 1_056 {
            return st;
        }
    }
    if max_window >= WINDOW {
        if mask == 4095 && back_mask == 1023 {
            return decode_fast_12_tail(input, bits, totals, steps, used, dst);
        }
        if mask == 2047 && back_mask == 511 {
            return decode_fast_11_tail(input, bits, totals, steps, used, dst);
        }
        if mask == 1023 && back_mask == 255 {
            return decode_fast_10_tail(input, bits, totals, steps, used, dst);
        }
    }
    decode_fast(
        input, bits, totals, steps, mask, back_mask, max_window, used, dst,
    )
}

/// Parameterized combined-table fast inner loop for narrow zlib `CINFO` windows, tight tails,
/// and smaller/fixed widths. Handles any `(mask, back_mask)` up to `(4095, 1023)`, with `main`
/// in `0..=mask` and `back` in `(mask + 1)..=(mask + 1 + back_mask)`. Enforces `dist <= pos` and
/// `dist <= max_window` for narrow zlib `CINFO` windows.
#[inline(never)]
pub(crate) fn decode_fast(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    mask: u64,
    back_mask: u64,
    max_window: u64,
    used: &mut u64,
    dst: &mut [u8],
) -> u8 {
    decode_fast_body(
        input, bits, totals, steps, mask, back_mask, max_window, used, dst,
    )
}

/// Internal parameterized fast inner loop expecting tables built by `fill_main_table` (or
/// `build_fixed_totals_9`). On arbitrary caller-supplied tables it exits cleanly with `0u8` or
/// `2u8` without hanging, underflowing `bits.count`, or performing out-of-bounds memory access.
#[inline(always)]
pub(crate) fn decode_fast_body(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    mask: u64,
    back_mask: u64,
    max_window: u64,
    used: &mut u64,
    dst: &mut [u8],
) -> u8 {
    let in_len = input.len() as u64;
    let dlen = dst.len() as u64;
    if mask >= 4096 || back_mask >= 1024 {
        return 0;
    }
    let boff = mask.wrapping_add(1);
    let need = boff.wrapping_add(back_mask).wrapping_add(1);
    if (totals.len() as u64) <= mask
        || (steps.len() as u64) <= mask
        || (totals.len() as u64) < need
        || (steps.len() as u64) < need
    {
        return 0;
    }
    let min_used = if mask == 4095 { 128u64 } else { 64 };
    if *used < min_used
        || in_len < 8
        || in_len > (1u64 << 60)
        || dlen < 104
        || dlen > (1u64 << 60)
        || bits.count > 63
    {
        return 0;
    }
    let in_safe = in_len.wrapping_sub(8);
    let dst_safe = dlen.wrapping_sub(36);
    let dst_safe2 = dlen.wrapping_sub(104);
    let dst_safe_m = dlen.wrapping_sub(64);
    let mut at = bits.at;
    let mut buffer = bits.buffer;
    let mut count = bits.count;
    let mut pos = *used;
    let narrow = max_window < 32_768;
    if at > in_safe || pos > dst_safe {
        return 0;
    }
    if count < 12 {
        buffer |= load_u64_le(input, at) << (count & 63);
        at = at.wrapping_add((63 ^ (count & 63)) >> 3u64);
        count |= 56;
    }
    let mut t1 = totals[(buffer & mask) as usize] as u64;
    while pos <= dst_safe && at <= in_safe {
        let prev_count = count;
        let word = buffer | load_u64_le(input, at).wrapping_shl(count as u32);
        at = at.wrapping_add((63 ^ count) >> 3u64);
        count |= 56;
        let mut i1 = buffer & mask;
        if mask > 1023 && prev_count < 12 {
            i1 = word & mask;
            t1 = totals[i1 as usize] as u64;
        }
        if t1.wrapping_sub(1) < 56 {
            let w2 = word >> (t1 & 63);
            let i2 = w2 & mask;
            let t2 = totals[i2 as usize] as u64;
            let s1 = steps[i1 as usize];
            count = count.wrapping_sub(t1);
            let c1 = s1.count as u64 & 3;
            let run1 = s1.run as u64 & 63;
            let low1 = s1.low as u64;
            let d1 = (s1.base as u64).wrapping_add(((word >> (s1.before as u64 & 63)) & low1));
            let dp1 = pos.wrapping_add(c1);
            if d1 > dp1 || (narrow && run1 != 0 && d1 > max_window) {
                *used = pos;
                return 2;
            }
            let lane1 = U8x32::load(dst, dp1.wrapping_sub(d1) as usize);
            store_u16_le(dst, pos, low1 as u16);
            lane1.store(dst, dp1 as usize);
            pos = dp1.wrapping_add(run1);
            if t2.wrapping_sub(1) < count && pos <= dst_safe2 {
                let w3 = w2 >> (t2 & 63);
                let s2 = steps[i2 as usize];
                count = count.wrapping_sub(t2);
                let c2 = s2.count as u64 & 3;
                let run2 = s2.run as u64 & 63;
                let low2 = s2.low as u64;
                let d2 = (s2.base as u64).wrapping_add(((w2 >> (s2.before as u64 & 63)) & low2));
                let dp2 = pos.wrapping_add(c2);
                if d2 > dp2 || (narrow && run2 != 0 && d2 > max_window) {
                    *used = pos;
                    return 2;
                }
                let lane2 = U8x32::load(dst, dp2.wrapping_sub(d2) as usize);
                store_u16_le(dst, pos, low2 as u16);
                lane2.store(dst, dp2 as usize);
                pos = dp2.wrapping_add(run2);
                buffer = w3;
                t1 = totals[(w3 & mask) as usize] as u64;
            } else {
                buffer = w2;
                t1 = t2;
            }
            continue;
        }
        if t1 <= 128 {
            buffer = word;
            break;
        }
        let dw = word >> (t1 & 63);
        let bi = boff.wrapping_add((dw & back_mask));
        if bi >= totals.len() as u64 || bi >= steps.len() as u64 {
            return 0;
        }
        let bt = totals[bi as usize] as u64;
        if bt >= 128 {
            buffer = word;
            break;
        }
        let s1 = steps[i1 as usize];
        let length =
            (s1.base as u64).wrapping_add(((word >> (s1.before as u64 & 63)) & s1.low as u64));
        let bs = steps[bi as usize];
        let dist = (bs.base as u64).wrapping_add(((dw >> (bs.before as u64 & 63)) & bs.low as u64));
        if dist == 0 || dist > pos {
            *used = pos;
            return 2;
        }
        if narrow && dist > max_window {
            *used = pos;
            return 2;
        }
        if length > 258 {
            *used = pos;
            return 2;
        }
        if pos > dst_safe_m || length > dst_safe_m.wrapping_sub(pos) {
            buffer = word;
            break;
        }
        let end = pos.wrapping_add(length);
        if end > dlen.wrapping_sub(64) {
            buffer = word;
            break;
        }
        let tot = t1.wrapping_add(bt);
        if tot > count.wrapping_add(128) {
            buffer = word;
            break;
        }
        buffer = word >> (tot & 63);
        count = count.wrapping_add(128).wrapping_sub(tot);
        if dist >= 32 {
            t1 = totals[(buffer & mask) as usize] as u64;
            let mut dst_at = pos;
            let mut src_at = pos.wrapping_sub(dist);
            while dst_at < end && src_at < end {
                let v0 = U8x32::load(dst, src_at as usize);
                v0.store(dst, dst_at as usize);
                let v1 = U8x32::load(dst, src_at.wrapping_add(32) as usize);
                v1.store(dst, dst_at.wrapping_add(32) as usize);
                dst_at = dst_at.wrapping_add(64);
                src_at = src_at.wrapping_add(64);
            }
        } else {
            copy_repeat_32(&mut dst[..dlen as usize], pos, dist, length);
            t1 = totals[(buffer & mask) as usize] as u64;
        }
        pos = pos.wrapping_add(length);
    }
    *bits = Bits { at, buffer, count };
    *used = pos;
    0
}
