//! `pkg/zstd/zstd/encode/match_find.blood`.
use super::*;

#[inline]
pub(crate) fn pick_hash_log(span: u64) -> u64 {
    if span <= 4096 {
        11
    } else if span <= 16384 {
        13
    } else if span <= 65536 {
        15
    } else if span <= 131_072 {
        16
    } else {
        17
    }
}

pub(crate) const HASH_SIZE: u64 = 32768;

/// Rebase threshold keeping `origin + pos + 1` strictly inside 24 bits so the upper 8 bits of each
/// hash slot hold an inline fingerprint that rejects collisions before touching `input`.
pub(crate) const ORIGIN_REBASE_LIMIT: u64 = 0x00c0_0000;

pub(crate) const ORIGIN_MAX_TAG: u64 = 0x00f8_0000;

pub(crate) const HASH_TAG_MASK: u32 = 0xff00_0000;

pub(crate) const PRIME8: u64 = 0x9e37_79b1_85eb_ca87;

#[inline]
pub(crate) fn hash4(word: u32) -> u64 {
    ((word as u64).wrapping_mul(2654435761) >> 17u64) & 32767
}

#[inline]
pub(crate) fn hash4_tagged(word32: u32, shift: u64, mask: u64) -> (u64, u32) {
    let h: u64 = (word32 as u64).wrapping_mul(PRIME8);
    (
        (h >> (shift & 63)) & mask,
        (h >> 8u64) as u32 & HASH_TAG_MASK,
    )
}

#[inline]
pub(crate) fn hash8_tagged(word: u64, shift: u64, mask: u64) -> (u64, u32) {
    let h: u64 = word.wrapping_mul(PRIME8);
    (
        (h >> (shift & 63)) & mask,
        (h >> 8u64) as u32 & HASH_TAG_MASK,
    )
}

/// Cold SIMD/8-byte/scalar continuation of match extension past an inline 8-byte probe
/// (or within 7 bytes of `input.len`). Kept out-of-line so short matches in
/// `find_sequences_nodict_17` avoid `ymm` register use (`vzeroupper`) and spilling.
#[cold]
pub(crate) fn extend_match_tail(input: &[u8], prev: u64, at: u64, start_len: u64) -> u64 {
    let n: u64 = input.len() as u64;
    let mut p: u64 = at.wrapping_add(start_len);
    let mut q: u64 = prev.wrapping_add(start_len);
    if n >= 32 {
        let lim32: u64 = n.wrapping_sub(32);
        while p <= lim32 {
            let d: u32 =
                (!U8x32::load(input, q as usize).eq(U8x32::load(input, p as usize))).bitmask();
            if d != 0 {
                return p
                    .wrapping_sub(at)
                    .wrapping_add(d.trailing_zeros() as u32 as u64);
            }
            p = p.wrapping_add(32);
            q = q.wrapping_add(32);
        }
    }
    if n >= 8 {
        let lim8: u64 = n.wrapping_sub(8);
        while p <= lim8 {
            let diff8: u64 = load_u64_le(input, q) ^ load_u64_le(input, p);
            if diff8 != 0 {
                return p
                    .wrapping_sub(at)
                    .wrapping_add((diff8.trailing_zeros() as u64 >> 3u64));
            }
            p = p.wrapping_add(8);
            q = q.wrapping_add(8);
        }
    }
    while p < n && input[q as usize] == input[p as usize] {
        p = p.wrapping_add(1);
        q = q.wrapping_add(1);
    }
    p.wrapping_sub(at)
}

/// How far the match at `at` and `prev` (`prev < at`) runs past `start_len` already-equal bytes.
#[inline(always)]
pub(crate) fn extend_match_from(input: &[u8], prev: u64, at: u64, start_len: u64) -> u64 {
    let p: u64 = at.wrapping_add(start_len);
    if input.len() >= 8 && p <= (input.len() as u64).wrapping_sub(8) {
        let diff64: u64 = load_u64_le(input, prev.wrapping_add(start_len)) ^ load_u64_le(input, p);
        if diff64 != 0 {
            return start_len.wrapping_add((diff64.trailing_zeros() as u64 >> 3u64));
        }
        return extend_match_tail(input, prev, at, start_len.wrapping_add(8));
    }
    extend_match_tail(input, prev, at, start_len)
}

#[inline]
pub(crate) fn extend_match(input: &[u8], prev: u64, at: u64) -> u64 {
    if prev >= at || at > input.len() as u64 {
        return 4;
    }
    extend_match_from(input, prev, at, 4)
}

#[inline(always)]
pub(crate) fn encode_offset(dist: u64, ll: u64, r0: &mut u64, r1: &mut u64, r2: &mut u64) -> u64 {
    if ll > 0 {
        if dist == *r0 {
            return 1;
        }
        if dist == *r1 {
            *r1 = *r0;
            *r0 = dist;
            return 2;
        }
        if dist == *r2 {
            *r2 = *r1;
            *r1 = *r0;
            *r0 = dist;
            return 3;
        }
    } else {
        if dist == *r1 {
            *r1 = *r0;
            *r0 = dist;
            return 1;
        }
        if dist == *r2 {
            *r2 = *r1;
            *r1 = *r0;
            *r0 = dist;
            return 2;
        }
        if *r0 > 1 && dist == (*r0).wrapping_sub(1) {
            *r2 = *r1;
            *r1 = *r0;
            *r0 = dist;
            return 3;
        }
    }
    *r2 = *r1;
    *r1 = *r0;
    *r0 = dist;
    dist.wrapping_add(3)
}

/// Encodes a dictionary match offset into `SeqCode.c`'s `u32` width without overflowing `dist + 3`
/// or truncating high bits. Returns `.None` without updating `r0`/`r1`/`r2` when `dist == 0` or an
/// explicit offset exceeds `u32.MAX`, so `find_sequences_dict` can fall back cleanly to raw output.
#[inline]
pub(crate) fn encode_dict_offset_u32(
    dist: u64,
    ll: u64,
    r0: &mut u64,
    r1: &mut u64,
    r2: &mut u64,
) -> Option<u32> {
    if dist == 0 {
        return None;
    }
    let mut nr0: u64 = *r0;
    let mut nr1: u64 = *r1;
    let mut nr2: u64 = *r2;
    let is_rep: bool = if ll > 0 {
        dist == nr0 || dist == nr1 || dist == nr2
    } else {
        dist == nr1 || dist == nr2 || (nr0 > 1 && dist == nr0.wrapping_sub(1))
    };
    let max_u32: u64 = u32::MAX as u64;
    if !is_rep && dist > max_u32.wrapping_sub(3) {
        return None;
    }
    let ov: u64 = encode_offset(dist, ll, &mut nr0, &mut nr1, &mut nr2);
    if ov > max_u32 {
        return None;
    }
    *r0 = nr0;
    *r1 = nr1;
    *r2 = nr2;
    Some(ov as u32)
}

#[inline]
pub(crate) fn insert_dual(
    input: &[u8],
    p: u64,
    origin: u64,
    hshift: u64,
    hmask: u64,
    hs: &mut [u32],
    wide: &mut [u32],
) {
    let w: u64 = load_u64_le(input, p);
    let pos1: u32 = origin.wrapping_add(p).wrapping_add(1) as u32;
    let (ks, fps): (u64, u32) = hash4_tagged(w as u32, hshift, hmask);
    hs[ks as usize] = fps | pos1;
    let (kw, fpw): (u64, u32) = hash8_tagged(w, hshift, hmask);
    wide[kw as usize] = fpw | pos1;
}

/// Warm blocks only need the seven positions whose 8-byte keys cross the
/// block boundary. A fresh or rebased table samples the whole retained window.
#[inline]
pub(crate) fn seed_match_tables(
    input: &[u8],
    start: u64,
    window: u64,
    origin: u64,
    phase: HeadsPhase,
    shift: u64,
    mask: u64,
    short: &mut [u32],
    wide: &mut [u32],
) {
    if matches!(phase, HeadsPhase::Dirty) {
        for i in 0..short.len() as u64 {
            short[i as usize] = 0;
            wide[i as usize] = 0;
        }
    }
    if start == 0 {
        return;
    }
    let history: u64 = if matches!(phase, HeadsPhase::Warm) {
        7
    } else {
        window
    };
    let span = min_u64(start, history);
    let step: u64 = if span <= 131_072 { 1 } else { span >> 17 };
    let stop = min_u64(start, input.len() as u64 - 7);
    let mut p = start - span;
    while p < stop {
        insert_dual(input, p, origin, shift, mask, short, wide);
        p += step;
    }
}

/// The fast stores may touch the next literal's slot; both slices must have
/// space for the entire store. Tails without slack use the exact copy.
#[inline]
pub(crate) fn copy_match_literals(dst: &mut [u8], pos: u64, lits: &[u8], cursor: u64, ll: u64) {
    if ll <= 8
        && dst.len() >= 8
        && pos <= (dst.len() as u64).wrapping_sub(8)
        && lits.len() >= 8
        && cursor <= (lits.len() as u64).wrapping_sub(8)
    {
        store_u64_le(dst, pos, load_u64_le(lits, cursor));
        return;
    }
    if ll <= 32
        && dst.len() >= 32
        && pos <= (dst.len() as u64).wrapping_sub(32)
        && lits.len() >= 32
        && cursor <= (lits.len() as u64).wrapping_sub(32)
    {
        store_u64_le(dst, pos, load_u64_le(lits, cursor));
        store_u64_le(
            dst,
            pos.wrapping_add(8),
            load_u64_le(lits, cursor.wrapping_add(8)),
        );
        if ll > 16 {
            store_u64_le(
                dst,
                pos.wrapping_add(16),
                load_u64_le(lits, cursor.wrapping_add(16)),
            );
            if ll > 24 {
                store_u64_le(
                    dst,
                    pos.wrapping_add(24),
                    load_u64_le(lits, cursor.wrapping_add(24)),
                );
            }
        }
        return;
    }
    copy_literals_long(dst, pos, lits, cursor, ll);
}

pub(crate) fn copy_literals_long(dst: &mut [u8], pos: u64, lits: &[u8], cursor: u64, ll: u64) {
    copy_slice_bytes(dst, pos, lits, cursor, ll);
}

#[inline]
pub(crate) fn insert_dual_fast(
    input: &[u8],
    p: u64,
    org1: u64,
    hshift: u64,
    hmask: u64,
    hs: &mut [u32],
    wide: &mut [u32],
) {
    let w: u64 = load_u64_le(input, p);
    let pos1: u32 = org1.wrapping_add(p) as u32;
    let hs_h: u64 = (w as u32 as u64).wrapping_mul(PRIME8);
    hs[((hs_h >> (hshift & 63)) & hmask) as usize] = ((hs_h >> 8u64) as u32 & HASH_TAG_MASK) | pos1;
    let hw_h: u64 = w.wrapping_mul(PRIME8);
    wide[((hw_h >> (hshift & 63)) & hmask) as usize] =
        ((hw_h >> 8u64) as u32 & HASH_TAG_MASK) | pos1;
}

#[inline]
pub(crate) fn insert_wide_fast(
    input: &[u8],
    p: u64,
    org1: u64,
    hshift: u64,
    hmask: u64,
    wide: &mut [u32],
) {
    let hw_h: u64 = load_u64_le(input, p).wrapping_mul(PRIME8);
    wide[((hw_h >> (hshift & 63)) & hmask) as usize] =
        ((hw_h >> 8u64) as u32 & HASH_TAG_MASK) | org1.wrapping_add(p) as u32;
}

/// Combined 128K-entry 8-byte wide table (0..WIDE_17_LEN) and 64K-entry 5-byte short table
/// (WIDE_17_LEN..DUAL_17_LEN), totaling 768 KiB in one buffer so both share a single base pointer.
pub(crate) const WIDE_17_LEN: u64 = 131_072;

pub(crate) const DUAL_17_LEN: u64 = 196_608;

#[inline(always)]
pub(crate) fn insert_dual_17(input: &[u8], p: u64, org1: u64, tbl: &mut [u32]) {
    let w: u64 = load_u64_le(input, p);
    let pos1: u32 = org1.wrapping_add(p) as u32;
    let hs_h: u64 = (w << 24u64).wrapping_mul(PRIME8);
    tbl[(hs_h >> 48u64).wrapping_add(WIDE_17_LEN) as usize] =
        ((hs_h >> 8u64) as u32 & HASH_TAG_MASK) | pos1;
    let hw_h: u64 = w.wrapping_mul(PRIME8);
    tbl[(hw_h >> 47u64) as usize] = (hw_h as u32 & HASH_TAG_MASK) | pos1;
}

#[inline(always)]
pub(crate) fn insert_short_17(input: &[u8], p: u64, org1: u64, tbl: &mut [u32]) {
    let hs_h: u64 = (load_u64_le(input, p) << 24u64).wrapping_mul(PRIME8);
    tbl[(hs_h >> 48u64).wrapping_add(WIDE_17_LEN) as usize] =
        ((hs_h >> 8u64) as u32 & HASH_TAG_MASK) | org1.wrapping_add(p) as u32;
}

pub(crate) fn prepare_tables_17(
    input: &[u8],
    start: u64,
    window: u64,
    org1: u64,
    phase: HeadsPhase,
    tbl: &mut [u32],
) {
    if (tbl.len() as u64) < DUAL_17_LEN || input.len() < 8 {
        return;
    }
    if matches!(phase, HeadsPhase::Dirty) {
        for i in 0u64..DUAL_17_LEN {
            tbl[i as usize] = 0;
        }
    }
    if start == 0 {
        return;
    }
    let history: u64 = if matches!(phase, HeadsPhase::Warm) {
        7
    } else {
        window
    };
    let span: u64 = min_u64(start, history);
    let step: u64 = if span <= 131_072 { 1 } else { span >> 17u64 };
    let stop: u64 = min_u64(start, (input.len() as u64).wrapping_sub(7));
    let mut p: u64 = start.wrapping_sub(span);
    while p < stop {
        insert_dual_17(input, p, org1, tbl);
        p = p.wrapping_add(step);
    }
}

pub(crate) fn ensure_seq_buf(seq_buf: &mut Vec<SeqCode>, need: u64) {
    let cur: u64 = seq_buf.len() as u64;
    if cur >= need {
        return;
    }
    buf_reserve(seq_buf, need - cur);
    let zero: SeqCode = SeqCode {
        a: 0,
        b: 0,
        c: 0,
        pad: 0,
    };
    for _ in cur..need {
        seq_buf.push(zero);
    }
}

pub(crate) const SEQ_BUF_INIT_CAP: u64 = 4096;

/// Routes `hash_log == 16` callers (spans up to 128 KiB) to the shared dual-table matcher.
pub(crate) fn find_sequences_nodict_16(
    input: &[u8],
    heads: &mut Vec<u32>,
    heads_phase: &mut HeadsPhase,
    wide_buf: &mut Vec<u32>,
    lits: &mut Vec<u8>,
    seq_buf: &mut Vec<SeqCode>,
    r0: &mut u64,
    r1: &mut u64,
    r2: &mut u64,
    start: u64,
    window: u64,
    origin: u64,
) -> (u64, u64) {
    find_sequences_nodict_fast(
        input,
        heads,
        16,
        heads_phase,
        wide_buf,
        lits,
        seq_buf,
        r0,
        r1,
        r2,
        start,
        window,
        origin,
    )
}

/// Two-loop dual-table LZ77 for spans above 128 KiB (128K 8-byte wide + 64K 5-byte short in one
/// 768 KiB buffer with 8-bit inline fingerprint tags, merged `at + 1` wide lookahead, and
/// immediate repeat-offset-2/3 chaining). Writes 16-byte `SeqCode` records into a pre-sized slice.
/// Caller guarantees `1 <= r0, r1, r2 <= window` and `window >= 8`.
pub(crate) fn find_sequences_nodict_17(
    input: &[u8],
    heads: &mut Vec<u32>,
    heads_phase: &mut HeadsPhase,
    lits: &mut Vec<u8>,
    seq_buf: &mut Vec<SeqCode>,
    r0: &mut u64,
    r1: &mut u64,
    r2: &mut u64,
    start: u64,
    window: u64,
    origin: u64,
) -> (u64, u64) {
    let n: u64 = input.len() as u64;
    if n < 9 || start >= n || (heads.len() as u64) < DUAL_17_LEN {
        seq_buf.clear();
        return (0, 0);
    }
    let span: u64 = n.wrapping_sub(start);
    if (lits.len() as u64) < span {
        seq_buf.clear();
        return (0, 0);
    }
    let max_seqs: u64 = (span >> 2u64).wrapping_add(1);
    if (seq_buf.len() as u64) < max_seqs {
        ensure_seq_buf(seq_buf, max_seqs);
    }
    let tbl = &mut heads[..DUAL_17_LEN as usize];
    let ldst = &mut lits[..span as usize];
    let sv = &mut seq_buf[..max_seqs as usize];
    let lim8: u64 = n.wrapping_sub(8);
    let org1: u64 = origin.wrapping_add(1);
    if matches!(*heads_phase, HeadsPhase::Dirty) || start > 0 {
        prepare_tables_17(input, start, window, org1, *heads_phase, tbl);
    }
    *heads_phase = HeadsPhase::Warm;
    let mut lr0: u64 = *r0;
    let mut lr1: u64 = *r1;
    let mut lr2: u64 = *r2;
    let mut lits_len: u64 = 0;
    let mut qi: u64 = 0;
    let mut at: u64 = start;
    let mut anchor: u64 = start;
    let mut matched: u64 = 0;
    let mut bail_at: u64 = start.wrapping_add(16_384);
    let bail_done: u64 = span.wrapping_add((span >> 6u64)).wrapping_add(1) >> 7u64;
    if at == 0 {
        insert_dual_17(input, 0, org1, tbl);
        at = 1;
    }
    loop {
        let mut kind: u64 = 0;
        let mut mprev: u64 = 0;
        let scan_lim: u64 = min_u64(lim8, bail_at);
        while at < scan_lim {
            let word: u64 = load_u64_le(input, at);
            let pos1: u32 = org1.wrapping_add(at) as u32;
            let hs0: u64 = (word << 24u64).wrapping_mul(PRIME8);
            let ks0: u64 = (hs0 >> 48u64).wrapping_add(WIDE_17_LEN);
            let fps0: u32 = (hs0 >> 8u64) as u32 & HASH_TAG_MASK;
            let es0: u32 = tbl[ks0 as usize];
            tbl[ks0 as usize] = fps0 | pos1;
            let hw0: u64 = word.wrapping_mul(PRIME8);
            let kw0: u64 = hw0 >> 47u64;
            let fpw0: u32 = hw0 as u32 & HASH_TAG_MASK;
            let ew0: u32 = tbl[kw0 as usize];
            tbl[kw0 as usize] = fpw0 | pos1;
            let at1: u64 = at.wrapping_add(1);
            if lr0 <= at1 && (word >> 8u64) as u32 == load_u32_le(input, at1.wrapping_sub(lr0)) {
                mprev = at1.wrapping_sub(lr0);
                kind = 1;
                break;
            }
            let pw0: u64 = ((ew0 ^ fpw0) as u64).wrapping_sub(org1);
            if pw0 < at && at.wrapping_sub(pw0) <= window && load_u64_le(input, pw0) == word {
                mprev = pw0;
                kind = 2;
                break;
            }
            let ps0: u64 = ((es0 ^ fps0) as u64).wrapping_sub(org1);
            if ps0 < at && at.wrapping_sub(ps0) <= window && load_u32_le(input, ps0) == word as u32
            {
                mprev = ps0;
                kind = 3;
                break;
            }
            at = at1.wrapping_add((at.wrapping_sub(anchor) >> 7u64));
        }
        if kind == 0 {
            if at >= bail_at && matched < bail_done {
                return (0, 0);
            }
            break;
        }
        let curr: u64 = at;
        let mut mstart: u64 = if kind == 1 { at.wrapping_add(1) } else { at };
        let base_len: u64 = if kind == 2 { 8 } else { 4 };
        let mut mlen: u64 = extend_match_from(input, mprev, mstart, base_len);
        let mut dist: u64 = mstart.wrapping_sub(mprev);
        if kind >= 2 && curr.wrapping_add(1) <= lim8 {
            let p1: u64 = curr.wrapping_add(1);
            let w1: u64 = load_u64_le(input, p1);
            let pos_p1: u32 = org1.wrapping_add(p1) as u32;
            let hw1: u64 = w1.wrapping_mul(PRIME8);
            let kw1: u64 = hw1 >> 47u64;
            let fpw1: u32 = hw1 as u32 & HASH_TAG_MASK;
            if mlen < 16 {
                let pw1: u64 = ((tbl[kw1 as usize] ^ fpw1) as u64).wrapping_sub(org1);
                if pw1 < p1 && p1.wrapping_sub(pw1) <= window && load_u64_le(input, pw1) == w1 {
                    let mut lw1: u64 = 8;
                    if p1.wrapping_add(8) <= lim8 {
                        let d1: u64 = load_u64_le(input, pw1.wrapping_add(8))
                            ^ load_u64_le(input, p1.wrapping_add(8));
                        lw1 = if d1 != 0 {
                            8u64.wrapping_add((d1.trailing_zeros() as u64 >> 3u64))
                        } else {
                            extend_match_tail(input, pw1, p1, 16)
                        };
                    } else {
                        lw1 = extend_match_tail(input, pw1, p1, 8);
                    }
                    if lw1 > mlen.wrapping_add(1) || (lw1 > mlen && p1.wrapping_sub(pw1) < dist) {
                        mstart = p1;
                        mlen = lw1;
                        dist = p1.wrapping_sub(pw1);
                    }
                }
            }
            tbl[kw1 as usize] = fpw1 | pos_p1;
            let hs1: u64 = (w1 << 24u64).wrapping_mul(PRIME8);
            tbl[(hs1 >> 48u64).wrapping_add(WIDE_17_LEN) as usize] =
                ((hs1 >> 8u64) as u32 & HASH_TAG_MASK) | pos_p1;
        }
        if kind != 1 {
            while mstart > anchor
                && mstart > dist
                && input[mstart.wrapping_sub(1) as usize]
                    == input[mstart.wrapping_sub(dist).wrapping_sub(1) as usize]
            {
                mstart = mstart.wrapping_sub(1);
                mlen = mlen.wrapping_add(1);
            }
        }
        let ll: u64 = mstart.wrapping_sub(anchor);
        if ll > 0 {
            copy_match_literals(ldst, lits_len, input, anchor, ll);
            lits_len = lits_len.wrapping_add(ll);
        }
        let ov: u64 = encode_offset(dist, ll, &mut lr0, &mut lr1, &mut lr2);
        if qi < max_seqs {
            sv[qi as usize] = SeqCode {
                a: ll as u32,
                b: mlen as u32,
                c: ov as u32,
                pad: 0,
            };
        }
        qi = qi.wrapping_add(1);
        matched = matched.wrapping_add(mlen);
        if matched >= bail_done {
            bail_at = lim8;
        } else {
            let bl: u64 = start.wrapping_add((matched.wrapping_add(1) << 7u64));
            if bl > bail_at {
                bail_at = bl;
            }
        }
        at = mstart.wrapping_add(mlen);
        anchor = at;
        if at <= lim8 && at >= 2 {
            if curr.wrapping_add(4) < at && curr.wrapping_add(2) <= lim8 {
                insert_dual_17(input, curr.wrapping_add(2), org1, tbl);
            }
            insert_dual_17(input, at.wrapping_sub(2), org1, tbl);
            insert_short_17(input, at.wrapping_sub(1), org1, tbl);
            while at <= lim8 {
                let wr: u32 = load_u32_le(input, at);
                if lr1 <= at && load_u32_le(input, at.wrapping_sub(lr1)) == wr {
                    let rl: u64 = extend_match_from(input, at.wrapping_sub(lr1), at, 4);
                    let tr: u64 = lr1;
                    lr1 = lr0;
                    lr0 = tr;
                    insert_dual_17(input, at, org1, tbl);
                    if qi < max_seqs {
                        sv[qi as usize] = SeqCode {
                            a: 0,
                            b: rl as u32,
                            c: 1,
                            pad: 0,
                        };
                    }
                    qi = qi.wrapping_add(1);
                    matched = matched.wrapping_add(rl);
                    at = at.wrapping_add(rl);
                    anchor = at;
                } else if lr2 <= at && load_u32_le(input, at.wrapping_sub(lr2)) == wr {
                    let rl: u64 = extend_match_from(input, at.wrapping_sub(lr2), at, 4);
                    let tr: u64 = lr2;
                    lr2 = lr1;
                    lr1 = lr0;
                    lr0 = tr;
                    insert_dual_17(input, at, org1, tbl);
                    if qi < max_seqs {
                        sv[qi as usize] = SeqCode {
                            a: 0,
                            b: rl as u32,
                            c: 2,
                            pad: 0,
                        };
                    }
                    qi = qi.wrapping_add(1);
                    matched = matched.wrapping_add(rl);
                    at = at.wrapping_add(rl);
                    anchor = at;
                } else {
                    break;
                }
            }
            if matched >= bail_done {
                bail_at = lim8;
            } else {
                let bl: u64 = start.wrapping_add((matched.wrapping_add(1) << 7u64));
                if bl > bail_at {
                    bail_at = bl;
                }
            }
        }
    }
    *r0 = lr0;
    *r1 = lr1;
    *r2 = lr2;
    let tail: u64 = n.wrapping_sub(anchor);
    if tail > 0 {
        copy_literals_long(ldst, lits_len, input, anchor, tail);
        lits_len = lits_len.wrapping_add(tail);
    }
    (lits_len, qi)
}

/// Dual-table LZ77 writing compact 16-byte `SeqCode` records into reusable `seq_buf`
/// (lazy uninitialized reserve on the first match, single-branch 16 KiB bailout, non-wrapping distance verification).
/// Returns `(lits_len, seq_count)`.
pub(crate) fn find_sequences_nodict_fast(
    input: &[u8],
    heads: &mut Vec<u32>,
    hash_log: u64,
    heads_phase: &mut HeadsPhase,
    wide_buf: &mut Vec<u32>,
    lits: &mut Vec<u8>,
    seq_buf: &mut Vec<SeqCode>,
    r0: &mut u64,
    r1: &mut u64,
    r2: &mut u64,
    start: u64,
    window: u64,
    origin: u64,
) -> (u64, u64) {
    seq_buf.clear();
    let n: u64 = input.len() as u64;
    if n < 8 || start >= n || hash_log < 10 || hash_log > 20 {
        return (0, 0);
    }
    let span: u64 = n.wrapping_sub(start);
    let hsize: u64 = 1u64.wrapping_shl(hash_log as u32);
    let hmask: u64 = hsize.wrapping_sub(1);
    let hshift: u64 = 64u64.wrapping_sub(hash_log);
    if (heads.len() as u64) < hsize || (wide_buf.len() as u64) < hsize || (lits.len() as u64) < span
    {
        return (0, 0);
    }
    // Every emitted match consumes at least 4 bytes, so `span / 4 + 1` strictly bounds sequence count.
    let init_cap: u64 = min_u64((span / 4).wrapping_add(1), SEQ_BUF_INIT_CAP);
    let hs = &mut heads[..hsize as usize];
    let wide = &mut wide_buf[..hsize as usize];
    let ldst = &mut lits[..span as usize];
    let lim8: u64 = n.wrapping_sub(8);
    let org1: u64 = origin.wrapping_add(1);
    seed_match_tables(
        input,
        start,
        window,
        origin,
        *heads_phase,
        hshift,
        hmask,
        hs,
        wide,
    );
    *heads_phase = HeadsPhase::Warm;
    let mut lr0: u64 = *r0;
    let mut lr1: u64 = *r1;
    let mut lr2: u64 = *r2;
    let mut lits_len: u64 = 0;
    let mut qi: u64 = 0;
    let mut at: u64 = start;
    let mut anchor: u64 = start;
    let mut matched: u64 = 0;
    let bail_at: u64 = start.wrapping_add(16384);
    if at == 0 {
        insert_dual_fast(input, 0, org1, hshift, hmask, hs, wide);
        at = 1;
    }
    while at <= lim8 {
        let word: u64 = load_u64_le(input, at);
        let w32: u32 = word as u32;
        let pos1: u32 = org1.wrapping_add(at) as u32;
        let hs_h: u64 = (w32 as u64).wrapping_mul(PRIME8);
        let ks: u64 = hs_h.wrapping_shr(hshift as u32) & hmask;
        let fps: u32 = (hs_h >> 8u64) as u32 & HASH_TAG_MASK;
        let es: u32 = hs[ks as usize];
        hs[ks as usize] = fps | pos1;
        let hw_h: u64 = word.wrapping_mul(PRIME8);
        let kw: u64 = hw_h.wrapping_shr(hshift as u32) & hmask;
        let fpw: u32 = (hw_h >> 8u64) as u32 & HASH_TAG_MASK;
        let ew: u32 = wide[kw as usize];
        wide[kw as usize] = fpw | pos1;
        let mut dist: u64 = 0;
        let mut mlen: u64 = 0;
        let mut match_at: u64 = at;
        let at1: u64 = at.wrapping_add(1);
        if lr0 > 0
            && lr0 <= at1
            && lr0 <= window
            && (word >> 8u64) as u32 == load_u32_le(input, at1.wrapping_sub(lr0))
        {
            match_at = at1;
            dist = lr0;
            mlen = extend_match_from(input, at1.wrapping_sub(lr0), at1, 4);
        } else if at == anchor
            && lr1 > 0
            && lr1 <= at
            && lr1 <= window
            && load_u32_le(input, at.wrapping_sub(lr1)) == w32
        {
            dist = lr1;
            mlen = extend_match_from(input, at.wrapping_sub(lr1), at, 4);
        } else if at == anchor
            && lr2 > 0
            && lr2 <= at
            && lr2 <= window
            && load_u32_le(input, at.wrapping_sub(lr2)) == w32
        {
            dist = lr2;
            mlen = extend_match_from(input, at.wrapping_sub(lr2), at, 4);
        } else {
            let pw: u64 = ((ew ^ fpw) as u64).wrapping_sub(org1);
            if pw < at && at.wrapping_sub(pw) <= window && load_u64_le(input, pw) == word {
                dist = at.wrapping_sub(pw);
                mlen = extend_match_from(input, pw, at, 8);
            } else {
                let ps: u64 = ((es ^ fps) as u64).wrapping_sub(org1);
                if ps >= at || at.wrapping_sub(ps) > window || load_u32_le(input, ps) != w32 {
                    at = at
                        .wrapping_add(1)
                        .wrapping_add((at.wrapping_sub(anchor) >> 6u64));
                    if at >= bail_at && matched < (at.wrapping_sub(start) >> 7u64) {
                        seq_buf.clear();
                        *r0 = lr0;
                        *r1 = lr1;
                        *r2 = lr2;
                        return (0, 0);
                    }
                    continue;
                }
                dist = at.wrapping_sub(ps);
                mlen = extend_match_from(input, ps, at, 4);
            }
            if mlen < 40 && at < lim8 {
                let w1: u64 = load_u64_le(input, at1);
                let hw1: u64 = w1.wrapping_mul(PRIME8);
                let kw1: u64 = hw1.wrapping_shr(hshift as u32) & hmask;
                let fpw1: u32 = (hw1 >> 8u64) as u32 & HASH_TAG_MASK;
                let pw1: u64 = ((wide[kw1 as usize] ^ fpw1) as u64).wrapping_sub(org1);
                if pw1 < at1 && at1.wrapping_sub(pw1) <= window && load_u64_le(input, pw1) == w1 {
                    let lw1: u64 = extend_match_from(input, pw1, at1, 8);
                    let dw1: u64 = at1.wrapping_sub(pw1);
                    if lw1 > mlen.wrapping_add(1) || (lw1 > mlen && dw1 < dist) {
                        wide[kw1 as usize] = fpw1 | org1.wrapping_add(at1) as u32;
                        match_at = at1;
                        dist = dw1;
                        mlen = lw1;
                    }
                } else if mlen < 16 {
                    let w1_32: u32 = w1 as u32;
                    let hs1: u64 = (w1_32 as u64).wrapping_mul(PRIME8);
                    let ks1: u64 = hs1.wrapping_shr(hshift as u32) & hmask;
                    let fps1: u32 = (hs1 >> 8u64) as u32 & HASH_TAG_MASK;
                    let ps1: u64 = ((hs[ks1 as usize] ^ fps1) as u64).wrapping_sub(org1);
                    if ps1 < at1
                        && at1.wrapping_sub(ps1) <= window
                        && load_u32_le(input, ps1) == w1_32
                    {
                        let ln0: u64 = extend_match_from(input, ps1, at1, 4);
                        let dn0: u64 = at1.wrapping_sub(ps1);
                        if ln0 > mlen.wrapping_add(1) || (ln0 > mlen && dn0 < dist) {
                            hs[ks1 as usize] = fps1 | org1.wrapping_add(at1) as u32;
                            match_at = at1;
                            dist = dn0;
                            mlen = ln0;
                        }
                    }
                }
            }
        }
        let end: u64 = match_at.wrapping_add(mlen);
        let mut mstart: u64 = match_at;
        while mstart > anchor
            && mstart > dist
            && input[mstart.wrapping_sub(1) as usize]
                == input[mstart.wrapping_sub(dist).wrapping_sub(1) as usize]
        {
            mstart = mstart.wrapping_sub(1);
        }
        let final_len: u64 = end.wrapping_sub(mstart);
        let ll: u64 = mstart.wrapping_sub(anchor);
        if ll > 0 {
            copy_match_literals(ldst, lits_len, input, anchor, ll);
            lits_len = lits_len.wrapping_add(ll);
        }
        let ov: u64 = encode_offset(dist, ll, &mut lr0, &mut lr1, &mut lr2);
        if qi == 0 {
            buf_reserve(seq_buf, init_cap);
        }
        seq_buf.push(SeqCode {
            a: ll as u32,
            b: final_len as u32,
            c: ov as u32,
            pad: 0,
        });
        qi = qi.wrapping_add(1);
        matched = matched.wrapping_add(final_len);
        if end <= lim8.wrapping_add(1) {
            let gap: u64 = end.wrapping_sub(match_at);
            if gap <= 8 {
                let mut p: u64 = match_at.wrapping_add(1);
                while p < end {
                    insert_dual_fast(input, p, org1, hshift, hmask, hs, wide);
                    p = p.wrapping_add(1);
                }
            } else {
                insert_dual_fast(
                    input,
                    match_at.wrapping_add(1),
                    org1,
                    hshift,
                    hmask,
                    hs,
                    wide,
                );
                insert_wide_fast(input, match_at.wrapping_add(2), org1, hshift, hmask, wide);
                if gap <= 24 {
                    insert_dual_fast(
                        input,
                        match_at.wrapping_add(3),
                        org1,
                        hshift,
                        hmask,
                        hs,
                        wide,
                    );
                    insert_wide_fast(input, match_at.wrapping_add(4), org1, hshift, hmask, wide);
                    if gap >= 12 {
                        insert_wide_fast(
                            input,
                            match_at.wrapping_add(6),
                            org1,
                            hshift,
                            hmask,
                            wide,
                        );
                    }
                    if gap >= 16 {
                        insert_wide_fast(
                            input,
                            match_at.wrapping_add(8),
                            org1,
                            hshift,
                            hmask,
                            wide,
                        );
                    }
                    insert_wide_fast(input, end.wrapping_sub(4), org1, hshift, hmask, wide);
                }
                insert_dual_fast(input, end.wrapping_sub(2), org1, hshift, hmask, hs, wide);
                insert_dual_fast(input, end.wrapping_sub(1), org1, hshift, hmask, hs, wide);
            }
        }
        at = end;
        anchor = end;
    }
    *r0 = lr0;
    *r1 = lr1;
    *r2 = lr2;
    let tail: u64 = n.wrapping_sub(anchor);
    if tail > 0 {
        copy_slice_bytes(ldst, lits_len, input, anchor, tail);
        lits_len = lits_len.wrapping_add(tail);
    }
    (lits_len, qi)
}

/// Dictionary-aware hash-chain LZ77 used when `dict_len > 0` and dictionary content sits at
/// `input[0..dict_len]` (reachable while `frame_before + (at - start) < window`).
pub(crate) fn find_sequences_dict(
    input: &[u8],
    heads: &mut Vec<u32>,
    heads_phase: &mut HeadsPhase,
    chain: &mut Vec<u32>,
    lits: &mut Vec<u8>,
    seq_buf: &mut Vec<SeqCode>,
    r0: &mut u64,
    r1: &mut u64,
    r2: &mut u64,
    start: u64,
    window: u64,
    dict_len: u64,
    frame_before: u64,
) -> (u64, u64) {
    seq_buf.clear();
    let n: u64 = input.len() as u64;
    if n < 4 || start >= n || n >= u32::MAX as u64 {
        return (0, 0);
    }
    let span: u64 = n.wrapping_sub(start);
    if (heads.len() as u64) < HASH_SIZE || (chain.len() as u64) < n || (lits.len() as u64) < span {
        return (0, 0);
    }
    let init_cap: u64 = min_u64((span / 4).wrapping_add(1), SEQ_BUF_INIT_CAP);
    let hs = &mut heads[..HASH_SIZE as usize];
    let ch = &mut chain[..n as usize];
    let ldst = &mut lits[..span as usize];
    if !matches!(*heads_phase, HeadsPhase::Zeroed) {
        for i in 0u64..HASH_SIZE {
            hs[i as usize] = 0;
        }
    }
    *heads_phase = HeadsPhase::Dirty;
    let lim4: u64 = n.wrapping_sub(4);
    if start > 0 {
        let seed_step: u64 = if start <= 131072 { 1 } else { start >> 17u64 };
        let seed_lim: u64 = min_u64(start, lim4.wrapping_add(1));
        let mut p: u64 = 0;
        while p < seed_lim {
            let ph: u64 = hash4(load_u32_le(input, p));
            ch[p as usize] = hs[ph as usize];
            hs[ph as usize] = p.wrapping_add(1) as u32;
            p = p.wrapping_add(seed_step);
        }
    }
    let mut lr0: u64 = *r0;
    let mut lr1: u64 = *r1;
    let mut lr2: u64 = *r2;
    let mut lits_len: u64 = 0;
    let mut qi: u64 = 0;
    let mut at: u64 = start;
    let mut anchor: u64 = start;
    let mut matched: u64 = 0;
    while at <= lim4 {
        let cur4: u32 = load_u32_le(input, at);
        let h: u64 = hash4(cur4);
        let mut cand: u64 = hs[h as usize] as u64;
        let miss: u64 = at.wrapping_sub(anchor);
        let step: u64 = min_u64((miss >> 6u64).wrapping_add(1), 32);
        ch[at as usize] = cand as u32;
        hs[h as usize] = at.wrapping_add(1) as u32;
        let max_tries: u64 = if step == 1 { 8 } else { 1 };
        let mut best: u64 = 0;
        let mut dist: u64 = 0;
        let mut tries: u64 = 0;
        let max_len: u64 = n.wrapping_sub(at);
        let dict_ok: bool = frame_before.wrapping_add(at.wrapping_sub(start)) < window;
        let mut best_byte: u8 = 0;
        while cand != 0 && cand <= at && tries < max_tries {
            let prev: u64 = cand.wrapping_sub(1);
            let allowed: bool = if prev < dict_len {
                dict_ok
            } else {
                at.wrapping_sub(prev) <= window
            };
            if allowed
                && (best == 0
                    || (best < max_len && input[prev.wrapping_add(best) as usize] == best_byte))
                && load_u32_le(input, prev) == cur4
            {
                let len: u64 = extend_match(input, prev, at);
                if len > best {
                    best = len;
                    dist = at.wrapping_sub(prev);
                    if best >= 96 || best == max_len {
                        break;
                    }
                    best_byte = input[at.wrapping_add(best) as usize];
                }
            }
            cand = ch[prev as usize] as u64;
            tries = tries.wrapping_add(1);
        }
        if best >= 4 {
            let end: u64 = at.wrapping_add(best);
            let mut mstart: u64 = at;
            while mstart > anchor
                && mstart > dist
                && (mstart.wrapping_sub(dist) > dict_len
                    || frame_before.wrapping_add(mstart.wrapping_sub(1).wrapping_sub(start))
                        < window)
                && input[mstart.wrapping_sub(1) as usize]
                    == input[mstart.wrapping_sub(dist).wrapping_sub(1) as usize]
            {
                mstart = mstart.wrapping_sub(1);
            }
            let final_len: u64 = end.wrapping_sub(mstart);
            let ll: u64 = mstart.wrapping_sub(anchor);
            if ll > 0 {
                copy_match_literals(ldst, lits_len, input, anchor, ll);
                lits_len = lits_len.wrapping_add(ll);
            }
            let ov: u32 = match encode_dict_offset_u32(dist, ll, &mut lr0, &mut lr1, &mut lr2) {
                Some(v) => v,
                None => {
                    seq_buf.clear();
                    return (0, 0);
                }
            };
            if qi == 0 {
                buf_reserve(seq_buf, init_cap);
            }
            seq_buf.push(SeqCode {
                a: ll as u32,
                b: final_len as u32,
                c: ov,
                pad: 0,
            });
            qi = qi.wrapping_add(1);
            matched = matched.wrapping_add(final_len);
            let ins: u64 = if final_len <= 32 {
                1
            } else {
                final_len.wrapping_sub(3)
            };
            let plim: u64 = min_u64(end, lim4.wrapping_add(1));
            let mut p: u64 = at.wrapping_add(1);
            while p < plim {
                let ph: u64 = hash4(load_u32_le(input, p));
                ch[p as usize] = hs[ph as usize];
                hs[ph as usize] = p.wrapping_add(1) as u32;
                p = p.wrapping_add(ins);
            }
            at = end;
            anchor = end;
        } else {
            at = at.wrapping_add(step);
            if at.wrapping_sub(start) >= 16384 && matched < (at.wrapping_sub(start) >> 7u64) {
                *r0 = lr0;
                *r1 = lr1;
                *r2 = lr2;
                seq_buf.clear();
                return (0, 0);
            }
        }
    }
    *r0 = lr0;
    *r1 = lr1;
    *r2 = lr2;
    let tail: u64 = n.wrapping_sub(anchor);
    if tail > 0 {
        copy_slice_bytes(ldst, lits_len, input, anchor, tail);
        lits_len = lits_len.wrapping_add(tail);
    }
    (lits_len, qi)
}
