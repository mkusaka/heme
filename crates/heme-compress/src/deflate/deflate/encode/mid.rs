//! `pkg/deflate/deflate/encode/mid.blood`.
use super::*;

// --------------------- level 3: two-table search ---------------------
#[inline]
pub(crate) fn two_note(table: &mut [u32], mask: u64, factor: u64, data: &[u8], at: u64) -> u64 {
    let h: u64 = load_u64_le(data, at).wrapping_mul(factor);
    let slot: u64 = (h >> 49) & mask;
    let old_v: u32 = table[slot as usize];
    let new_v: u32 = ((h >> 16).wrapping_add(at) & 0xffff_ffff) as u32;
    table[slot as usize] = new_v.wrapping_add(1);
    new_v.wrapping_sub(old_v) as u64
}

/// Unified-slab 32,768-slot two-table matcher for inputs >= 16,385 B.
/// Slab layout (`>= 131,072` u32): `0..32,768` short hash, `32,768..65,536` long hash,
/// `65,536..65,856` `seen[320]`, `65,856..131,072` tokens (`65,856 <= off_in <= 130,040`).
/// Keeps `frame = 0` via inlined `extend_match_32_body` and avoids self-clobbering
/// `longs[end_m]` when `len == 3` (`at + 3 == end_m`).
#[inline(never)]
pub(crate) fn two_stretch_slab(
    data: &[u8],
    at_in: u64,
    stop: u64,
    key: u64,
    long_key: u64,
    slab: &mut [u32],
    off_in: u64,
) -> (u64, u64) {
    if slab.len() < 131_072 {
        return (at_in, off_in);
    }
    let dlen: u64 = data.len() as u64;
    // Literal 33u64 (= ENC_TAIL_32) so the prove kernel elides loop bounds checks.
    if at_in >= stop || dlen < 33 || dlen > (1u64 << 60) || stop > dlen.wrapping_sub(33) {
        return (at_in, off_in);
    }
    // `off_in <= 130_040` plus at most `1_025` tokens (`stop - at_in <= 1_024`) fits in `131_072`.
    if off_in < 65_856 || off_in > 130_040 || stop.wrapping_sub(at_in) > 1_024 {
        return (at_in, off_in);
    }
    let d = data;
    let mut at: u64 = at_in;
    let mut off: u64 = off_in;
    while at < stop {
        let mut w: u64 = load_u64_le(d, at);
        let hs: u64 = w.wrapping_mul(key);
        let ss: u64 = (hs >> 49u64) & 32_767;
        let ns: u32 = (hs >> 16u64).wrapping_add(at) as u32;
        let short_b: u32 = ns.wrapping_sub(slab[ss as usize]);
        slab[ss as usize] = ns.wrapping_add(1);
        let hl: u64 = w.wrapping_mul(long_key);
        let sl: u64 = 32_768u64.wrapping_add(((hl >> 49u64) & 32_767));
        let nl: u32 = (hl >> 16u64).wrapping_add(at) as u32;
        let long_b: u32 = nl.wrapping_sub(slab[sl as usize]);
        slab[sl as usize] = nl.wrapping_add(1);
        let back_u32: u32 = if long_b < WINDOW as u32 {
            long_b
        } else {
            short_b
        };
        if back_u32 < WINDOW as u32 {
            let mut back: u64 = back_u32 as u64;
            if back < at {
                let from0: u64 = at.wrapping_sub(1).wrapping_sub(back);
                let mm: u32 =
                    (!U8x32::load(d, at as usize).eq(U8x32::load(d, from0 as usize))).bitmask();
                let mut len: u64 = if mm != 0 {
                    mm.trailing_zeros() as u32 as u64
                } else {
                    extend_match_32_body(d, at, from0)
                };
                let at1: u64 = at.wrapping_add(1);
                let wn: u64 = load_u64_le(d, at1);
                let hln: u64 = wn.wrapping_mul(long_key);
                let sln: u64 = 32_768u64.wrapping_add(((hln >> 49u64) & 32_767));
                let nln: u32 = (hln >> 16u64).wrapping_add(at1) as u32;
                let next_b: u64 = nln.wrapping_sub(slab[sln as usize]) as u64;
                slab[sln as usize] = nln.wrapping_add(1);
                if next_b < WINDOW && next_b != back && len < 32 && next_b <= at {
                    let from1: u64 = at.wrapping_sub(next_b);
                    let nmm: u32 = (!U8x32::load(d, at1 as usize)
                        .eq(U8x32::load(d, from1 as usize)))
                    .bitmask();
                    let more: u64 = if nmm != 0 {
                        nmm.trailing_zeros() as u32 as u64
                    } else {
                        extend_match_32_body(d, at1, from1)
                    };
                    if more > len {
                        let lb: u64 = w & 255;
                        slab[(off & 131_071) as usize] = lb as u32;
                        off = off.wrapping_add(1);
                        slab[(65_536u64.wrapping_add(lb) & 131_071) as usize] =
                            slab[(65_536u64.wrapping_add(lb) & 131_071) as usize].wrapping_add(1);
                        at = at1;
                        w = wn;
                        back = next_b;
                        len = more;
                        let hsn: u64 = wn.wrapping_mul(key);
                        slab[((hsn >> 49u64) & 32_767) as usize] =
                            ((hsn >> 16u64).wrapping_add(at1) as u32).wrapping_add(1);
                    }
                }
                if len >= 3 && len <= MAX_MATCH {
                    let di: u64 = back_dist_index(back);
                    let li: u64 = LEN_SYM[len as usize] as u64 & 31;
                    slab[(off & 131_071) as usize] =
                        (253u64.wrapping_add(len) | (back << 9u64) | (di.wrapping_add(1) << 24u64))
                            as u32;
                    off = off.wrapping_add(1);
                    slab[(65_793u64.wrapping_add(li) & 131_071) as usize] =
                        slab[(65_793u64.wrapping_add(li) & 131_071) as usize].wrapping_add(1);
                    slab[(65_824u64.wrapping_add(di) & 131_071) as usize] =
                        slab[(65_824u64.wrapping_add(di) & 131_071) as usize].wrapping_add(1);
                    let end_m: u64 = at.wrapping_add(len);
                    if end_m <= dlen.wrapping_sub(8) {
                        let p1: u64 = at.wrapping_add(1);
                        let p2: u64 = at.wrapping_add(2);
                        let w1: u64 = load_u64_le(d, p1);
                        let w2: u64 = load_u64_le(d, p2);
                        let a1: u64 = w1.wrapping_mul(key);
                        slab[((a1 >> 49u64) & 32_767) as usize] =
                            ((a1 >> 16u64).wrapping_add(p1) as u32).wrapping_add(1);
                        let a2: u64 = w2.wrapping_mul(key);
                        slab[((a2 >> 49u64) & 32_767) as usize] =
                            ((a2 >> 16u64).wrapping_add(p2) as u32).wrapping_add(1);
                        let b2: u64 = w2.wrapping_mul(long_key);
                        slab[32_768u64.wrapping_add(((b2 >> 49u64) & 32_767)) as usize] =
                            ((b2 >> 16u64).wrapping_add(p2) as u32).wrapping_add(1);
                        if len >= 4 {
                            let p3: u64 = at.wrapping_add(3);
                            let pm3: u64 = end_m.wrapping_sub(3);
                            let pm2: u64 = end_m.wrapping_sub(2);
                            let pm1: u64 = end_m.wrapping_sub(1);
                            let w3: u64 = load_u64_le(d, p3);
                            let wm3: u64 = load_u64_le(d, pm3);
                            let wm2: u64 = load_u64_le(d, pm2);
                            let wm1: u64 = load_u64_le(d, pm1);
                            let am2: u64 = wm2.wrapping_mul(key);
                            slab[((am2 >> 49u64) & 32_767) as usize] =
                                ((am2 >> 16u64).wrapping_add(pm2) as u32).wrapping_add(1);
                            let am1: u64 = wm1.wrapping_mul(key);
                            slab[((am1 >> 49u64) & 32_767) as usize] =
                                ((am1 >> 16u64).wrapping_add(pm1) as u32).wrapping_add(1);
                            let b3: u64 = w3.wrapping_mul(long_key);
                            slab[32_768u64.wrapping_add(((b3 >> 49u64) & 32_767)) as usize] =
                                ((b3 >> 16u64).wrapping_add(p3) as u32).wrapping_add(1);
                            let bm3: u64 = wm3.wrapping_mul(long_key);
                            slab[32_768u64.wrapping_add(((bm3 >> 49u64) & 32_767)) as usize] =
                                ((bm3 >> 16u64).wrapping_add(pm3) as u32).wrapping_add(1);
                            let bm2: u64 = wm2.wrapping_mul(long_key);
                            slab[32_768u64.wrapping_add(((bm2 >> 49u64) & 32_767)) as usize] =
                                ((bm2 >> 16u64).wrapping_add(pm2) as u32).wrapping_add(1);
                            let bm1: u64 = wm1.wrapping_mul(long_key);
                            slab[32_768u64.wrapping_add(((bm1 >> 49u64) & 32_767)) as usize] =
                                ((bm1 >> 16u64).wrapping_add(pm1) as u32).wrapping_add(1);
                        }
                    }
                    at = end_m;
                    continue;
                }
            }
        }
        let b: u64 = w & 255;
        slab[(off & 131_071) as usize] = b as u32;
        off = off.wrapping_add(1);
        slab[(65_536u64.wrapping_add(b) & 131_071) as usize] =
            slab[(65_536u64.wrapping_add(b) & 131_071) as usize].wrapping_add(1);
        at = at.wrapping_add(1);
    }
    (at, off)
}

/// General unified-slab L3 matcher handling `n <= 16,384` (smaller power-of-two `size`) and the
/// final `<= 16` B tail between `n - ENC_TAIL_32` and `n - ENC_TAIL` for `size == 32,768`.
/// Slab layout: `0..size` short hash, `size..2*size` long hash, `seen_off..seen_off+320` counts,
/// `tok_off..` tokens.
#[inline(never)]
pub(crate) fn two_stretch_slab_tail(
    data: &[u8],
    at_in: u64,
    stop: u64,
    key: u64,
    long_key: u64,
    size: u64,
    slab: &mut [u32],
    tok_off: u64,
    cnt_in: u64,
) -> (u64, u64) {
    let n: u64 = data.len() as u64;
    if size == 0 || size > WINDOW || (size & size.wrapping_sub(1)) != 0 {
        return (at_in, cnt_in);
    }
    let mask: u64 = size.wrapping_sub(1);
    let seen_off: u64 = size.wrapping_mul(2);
    if tok_off < seen_off.wrapping_add(SYM_STRIDE)
        || (slab.len() as u64) < tok_off
        || n < ENC_TAIL
        || n > (1u64 << 60)
        || stop > n.wrapping_sub(ENC_TAIL)
    {
        return (at_in, cnt_in);
    }
    let mut ga: u64 = at_in;
    let mut gc: u64 = cnt_in;
    while ga < stop && tok_off.wrapping_add(gc).wrapping_add(2) <= slab.len() as u64 {
        let ww: u64 = load_u64_le(data, ga);
        let hs: u64 = ww.wrapping_mul(key);
        let ss: u64 = (hs >> 49u64) & mask;
        let ns: u32 = (hs >> 16u64).wrapping_add(ga) as u32;
        let sb: u64 = ns.wrapping_sub(slab[ss as usize]) as u64;
        slab[ss as usize] = ns.wrapping_add(1);
        let hl: u64 = ww.wrapping_mul(long_key);
        let sl: u64 = size.wrapping_add(((hl >> 49u64) & mask));
        let nl: u32 = (hl >> 16u64).wrapping_add(ga) as u32;
        let lb0: u64 = nl.wrapping_sub(slab[sl as usize]) as u64;
        slab[sl as usize] = nl.wrapping_add(1);
        let mut bk: u64 = if lb0 < WINDOW { lb0 } else { sb };
        if bk < WINDOW && bk < ga {
            let mut ln: u64 = match_len_fast(data, ga, bk.wrapping_add(1));
            let wn: u64 = load_u64_le(data, ga.wrapping_add(1));
            let hln: u64 = wn.wrapping_mul(long_key);
            let sln: u64 = size.wrapping_add(((hln >> 49u64) & mask));
            let nln: u32 = (hln >> 16u64).wrapping_add(ga).wrapping_add(1) as u32;
            let nb0: u64 = nln.wrapping_sub(slab[sln as usize]) as u64;
            slab[sln as usize] = nln.wrapping_add(1);
            if nb0 < WINDOW && nb0 != bk && ln < 32 && nb0 <= ga {
                let mr: u64 = match_len_fast(data, ga.wrapping_add(1), nb0.wrapping_add(1));
                if mr > ln {
                    let ch: u64 = data[ga as usize] as u64;
                    slab[tok_off.wrapping_add(gc) as usize] = ch as u32;
                    gc = gc.wrapping_add(1);
                    slab[seen_off.wrapping_add(ch) as usize] =
                        slab[seen_off.wrapping_add(ch) as usize].wrapping_add(1);
                    ga = ga.wrapping_add(1);
                    bk = nb0;
                    ln = mr;
                    let hsn: u64 = wn.wrapping_mul(key);
                    slab[((hsn >> 49u64) & mask) as usize] =
                        ((hsn >> 16u64).wrapping_add(ga) as u32).wrapping_add(1);
                }
            }
            if ln >= 3 && ln <= MAX_MATCH {
                let li: u64 = LEN_SYM[ln as usize] as u64 & 31;
                let di: u64 = back_dist_index(bk);
                slab[tok_off.wrapping_add(gc) as usize] = pack_match(ln, di, bk.wrapping_add(1));
                gc = gc.wrapping_add(1);
                slab[seen_off.wrapping_add(257).wrapping_add(li) as usize] =
                    slab[seen_off.wrapping_add(257).wrapping_add(li) as usize].wrapping_add(1);
                slab[seen_off.wrapping_add(SYM_DIST).wrapping_add(di) as usize] =
                    slab[seen_off.wrapping_add(SYM_DIST).wrapping_add(di) as usize].wrapping_add(1);
                if n.wrapping_sub(ga).wrapping_sub(ln) >= 8 {
                    let em: u64 = ga.wrapping_add(ln);
                    let p1: u64 = ga.wrapping_add(1);
                    let p2: u64 = ga.wrapping_add(2);
                    let a1: u64 = load_u64_le(data, p1).wrapping_mul(key);
                    slab[((a1 >> 49u64) & mask) as usize] =
                        ((a1 >> 16u64).wrapping_add(p1) as u32).wrapping_add(1);
                    let a2: u64 = load_u64_le(data, p2).wrapping_mul(key);
                    slab[((a2 >> 49u64) & mask) as usize] =
                        ((a2 >> 16u64).wrapping_add(p2) as u32).wrapping_add(1);
                    let b2: u64 = load_u64_le(data, p2).wrapping_mul(long_key);
                    slab[size.wrapping_add(((b2 >> 49u64) & mask)) as usize] =
                        ((b2 >> 16u64).wrapping_add(p2) as u32).wrapping_add(1);
                    if ln >= 4 {
                        let p3: u64 = ga.wrapping_add(3);
                        let pm3: u64 = em.wrapping_sub(3);
                        let pm2: u64 = em.wrapping_sub(2);
                        let pm1: u64 = em.wrapping_sub(1);
                        let am2: u64 = load_u64_le(data, pm2).wrapping_mul(key);
                        slab[((am2 >> 49u64) & mask) as usize] =
                            ((am2 >> 16u64).wrapping_add(pm2) as u32).wrapping_add(1);
                        let am1: u64 = load_u64_le(data, pm1).wrapping_mul(key);
                        slab[((am1 >> 49u64) & mask) as usize] =
                            ((am1 >> 16u64).wrapping_add(pm1) as u32).wrapping_add(1);
                        let b3: u64 = load_u64_le(data, p3).wrapping_mul(long_key);
                        slab[size.wrapping_add(((b3 >> 49u64) & mask)) as usize] =
                            ((b3 >> 16u64).wrapping_add(p3) as u32).wrapping_add(1);
                        let bm3: u64 = load_u64_le(data, pm3).wrapping_mul(long_key);
                        slab[size.wrapping_add(((bm3 >> 49u64) & mask)) as usize] =
                            ((bm3 >> 16u64).wrapping_add(pm3) as u32).wrapping_add(1);
                        let bm2: u64 = load_u64_le(data, pm2).wrapping_mul(long_key);
                        slab[size.wrapping_add(((bm2 >> 49u64) & mask)) as usize] =
                            ((bm2 >> 16u64).wrapping_add(pm2) as u32).wrapping_add(1);
                        let bm1: u64 = load_u64_le(data, pm1).wrapping_mul(long_key);
                        slab[size.wrapping_add(((bm1 >> 49u64) & mask)) as usize] =
                            ((bm1 >> 16u64).wrapping_add(pm1) as u32).wrapping_add(1);
                    }
                }
                ga = ga.wrapping_add(ln);
                continue;
            }
        }
        let ch0: u64 = data[ga as usize] as u64;
        slab[tok_off.wrapping_add(gc) as usize] = ch0 as u32;
        gc = gc.wrapping_add(1);
        slab[seen_off.wrapping_add(ch0) as usize] =
            slab[seen_off.wrapping_add(ch0) as usize].wrapping_add(1);
        ga = ga.wrapping_add(1);
    }
    (ga, gc)
}

/// 2x-unrolled leaf rehash pass for the unified-slab 32,768-slot L3 tables.
#[inline(never)]
pub(crate) fn two_rehash_slab_32k(
    data: &[u8],
    from: u64,
    at: u64,
    key: u64,
    long_key: u64,
    slab: &mut [u32],
) {
    let n: u64 = data.len() as u64;
    if slab.len() < 65_536 || n < 8 || n > (1u64 << 60) || from >= at || at > n.wrapping_sub(8) {
        return;
    }
    let mut fi: u64 = from;
    while fi.wrapping_add(1) < at {
        let w0: u64 = load_u64_le(data, fi);
        let f1: u64 = fi.wrapping_add(1);
        let w1: u64 = load_u64_le(data, f1);
        let hs0: u64 = w0.wrapping_mul(key);
        let hl0: u64 = w0.wrapping_mul(long_key);
        slab[((hs0 >> 49u64) & 32_767) as usize] =
            ((hs0 >> 16u64).wrapping_add(fi) as u32).wrapping_add(1);
        slab[32_768u64.wrapping_add(((hl0 >> 49u64) & 32_767)) as usize] =
            ((hl0 >> 16u64).wrapping_add(fi) as u32).wrapping_add(1);
        let hs1: u64 = w1.wrapping_mul(key);
        let hl1: u64 = w1.wrapping_mul(long_key);
        slab[((hs1 >> 49u64) & 32_767) as usize] =
            ((hs1 >> 16u64).wrapping_add(f1) as u32).wrapping_add(1);
        slab[32_768u64.wrapping_add(((hl1 >> 49u64) & 32_767)) as usize] =
            ((hl1 >> 16u64).wrapping_add(f1) as u32).wrapping_add(1);
        fi = fi.wrapping_add(2);
    }
    if fi < at {
        let ww: u64 = load_u64_le(data, fi);
        let hs: u64 = ww.wrapping_mul(key);
        slab[((hs >> 49u64) & 32_767) as usize] =
            ((hs >> 16u64).wrapping_add(fi) as u32).wrapping_add(1);
        let hl: u64 = ww.wrapping_mul(long_key);
        slab[32_768u64.wrapping_add(((hl >> 49u64) & 32_767)) as usize] =
            ((hl >> 16u64).wrapping_add(fi) as u32).wrapping_add(1);
    }
}

/// Out-of-line leaf rehash pass for `deflate_two_tables` when `mask == 32_767`: loads each
/// 8-byte window once and updates both 32,768-slot hash tables across `from..at` without spilling
/// inside `deflate_two_tables`'s frame.
#[cold]
pub(crate) fn two_rehash_32k(
    data: &[u8],
    from: u64,
    at: u64,
    key: u64,
    long_key: u64,
    table: &mut [u32],
    longs: &mut [u32],
) {
    let n: u64 = data.len() as u64;
    if table.len() < 32_768 || longs.len() < 32_768 || n < 8 || n > (1u64 << 60) {
        return;
    }
    if from >= at || at > n.wrapping_sub(8) {
        return;
    }
    let mut fill: u64 = from;
    while fill < at {
        let w: u64 = load_u64_le(data, fill);
        let hs: u64 = w.wrapping_mul(key);
        table[((hs >> 49u64) & 32_767) as usize] =
            ((hs >> 16u64).wrapping_add(fill) as u32).wrapping_add(1);
        let hl: u64 = w.wrapping_mul(long_key);
        longs[((hl >> 49u64) & 32_767) as usize] =
            ((hl >> 16u64).wrapping_add(fill) as u32).wrapping_add(1);
        fill = fill.wrapping_add(1);
    }
}

// --------------------- levels 4-5: dual-link lazy search ---------------------
#[inline]
pub(crate) fn link_dist(from: u64, prev: u64, at: u64) -> u64 {
    let d: u64 = (from.wrapping_sub(prev).wrapping_sub(1) & WINDOW.wrapping_sub(1)).wrapping_add(1);
    if d < at { d } else { at }
}

#[inline]
pub(crate) fn lazy_probe(
    data: &[u8],
    at: u64,
    learly: &[u16],
    lmask: u64,
    searly: &[u16],
    smask: u64,
) -> (u64, u64) {
    let near: u64 = link_dist(at, searly[(at & smask) as usize] as u64, at);
    let far: u64 = link_dist(at, learly[(at & lmask) as usize] as u64, at);
    let nl: u64 = match8(data, at, at.wrapping_sub(near));
    let fl: u64 = match8(data, at, at.wrapping_sub(far));
    if fl > nl { (fl, far) } else { (nl, near) }
}

#[inline]
pub(crate) fn lazy_is_better(len: u64, back: u64, nlen: u64, nback: u64, skipped: u64) -> bool {
    let near: u64 = (back as u32).leading_zeros() as u32 as u64;
    let nnear: u64 = (nback as u32).leading_zeros() as u32 as u64;
    nlen >= len
        && (4u64.wrapping_mul(nlen).wrapping_add(nnear)
            > 4u64
                .wrapping_mul(len)
                .wrapping_add(near)
                .wrapping_add(2u64.wrapping_mul(skipped)))
}

pub(crate) fn lazy_stretch(
    data: &[u8],
    at_in: u64,
    stop: u64,
    least: u64,
    overlap: u64,
    depth: u64,
    learly: &[u16],
    lmask: u64,
    searly: &[u16],
    smask: u64,
    slab: &mut [u32],
    ts: &mut TokStream,
) -> u64 {
    let end: u64 = data.len() as u64;
    let slen: u64 = slab.len() as u64;
    if at_in == 0
        || at_in >= stop
        || end < ENC_TAIL
        || end > (1u64 << 60)
        || stop > end.wrapping_sub(ENC_TAIL)
    {
        return at_in;
    }
    if lmask >= learly.len() as u64
        || smask >= searly.len() as u64
        || slen > (1u64 << 60)
        || ts.tok_off > slen
        || ts.count > slen.wrapping_sub(ts.tok_off)
        || stop.wrapping_sub(at_in) > slen.wrapping_sub(ts.tok_off).wrapping_sub(ts.count)
    {
        return at_in;
    }
    let mut at: u64 = at_in;
    while at < stop {
        let (mut len, mut back) = lazy_probe(data, at, learly, lmask, searly, smask);
        if len < least {
            ts_literal(slab, ts, data[at as usize]);
            at = at.wrapping_add(1);
            continue;
        }
        while len < 8 && at.wrapping_add(1) < stop {
            let (nlen, nback) = lazy_probe(data, at.wrapping_add(1), learly, lmask, searly, smask);
            if !lazy_is_better(len, back, nlen, nback, 1) {
                break;
            }
            ts_literal(slab, ts, data[at as usize]);
            at = at.wrapping_add(1);
            len = nlen;
            back = nback;
        }
        if len == 8 {
            let cap: u64 = if end.wrapping_sub(at) > MAX_MATCH {
                MAX_MATCH
            } else {
                end.wrapping_sub(at)
            };
            len = extend_match(data, at, at.wrapping_sub(back), 8, cap);
            let mut from: u64 = at.wrapping_add(len).wrapping_sub(overlap);
            let mut place: u64 = from;
            let mut nearest: u64 = 0;
            let mut left: u64 = depth;
            while left > 0 && len < MAX_MATCH && at.wrapping_add(2) < stop {
                place = learly[(place & lmask) as usize] as u64;
                let nback: u64 = link_dist(from, place, at);
                if nback <= nearest {
                    break;
                }
                nearest = nback;
                left = left.wrapping_sub(1);
                let diff: u64 = load_u64_le(data, at.wrapping_sub(nback)) ^ load_u64_le(data, at);
                if diff < 65_536 {
                    let skip: u64 = u64::wrapping_add(
                        (if diff > 0 { 1 } else { 0 }),
                        (if diff > 255 { 1 } else { 0 }),
                    );
                    let start: u64 = at.wrapping_add(skip);
                    let scap: u64 = if end.wrapping_sub(start) > MAX_MATCH {
                        MAX_MATCH
                    } else {
                        end.wrapping_sub(start)
                    };
                    let nlen: u64 = extend_match(data, start, start.wrapping_sub(nback), 0, scap);
                    if lazy_is_better(len, back, nlen, nback, skip) {
                        if skip >= 1 && ts.count < slen.wrapping_sub(ts.tok_off) {
                            ts_literal(slab, ts, data[at as usize]);
                        }
                        if skip >= 2 && ts.count < slen.wrapping_sub(ts.tok_off) {
                            ts_literal(slab, ts, data[at.wrapping_add(1) as usize]);
                        }
                        at = start;
                        len = nlen;
                        back = nback;
                        from = at.wrapping_add(len).wrapping_sub(overlap);
                        place = from;
                        nearest = 0;
                    }
                }
            }
        }
        ts_match(slab, ts, back, len);
        at = at.wrapping_add(len);
    }
    at
}
