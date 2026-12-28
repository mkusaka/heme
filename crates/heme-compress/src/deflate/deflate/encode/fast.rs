//! `pkg/deflate/deflate/encode/fast.blood`.
use super::*;

// --------------------- levels 1-2: one-table fast search ---------------------
#[inline(always)]
pub(crate) fn one_note_hash(
    entries: &mut [u32],
    mask: u64,
    shift: u64,
    key: u64,
    data: &[u8],
    at: u64,
) -> u64 {
    let h: u64 = load_u64_le(data, at).wrapping_mul(key).wrapping_add(at);
    let slot: u64 = h.wrapping_shr(shift as u32) & mask;
    let new_v: u32 = (h & 0xffff_ffff) as u32;
    let old_v: u32 = entries[slot as usize];
    entries[slot as usize] = new_v;
    new_v.wrapping_sub(old_v) as u64
}

#[inline(always)]
pub(crate) fn one_seed_pair(
    entries: &mut [u32],
    mask: u64,
    shift: u64,
    key: u64,
    data: &[u8],
    prev_at: u64,
    at: u64,
) -> (u32, u32) {
    let hp: u64 = load_u64_le(data, prev_at)
        .wrapping_mul(key)
        .wrapping_add(prev_at);
    entries[(hp.wrapping_shr(shift as u32) & mask) as usize] = (hp & 0xffff_ffff) as u32;
    let one: u32 = one_note_hash(entries, mask, shift, key, data, at) as u32;
    let two: u32 = one_note_hash(entries, mask, shift, key, data, at.wrapping_add(1)) as u32;
    (one, two)
}

pub(crate) const ONE_KEY5: u64 = hash_factor(5);

/// Unified single-base leaf L1 matcher (`slab.len() >= 65_536`): `slab[0..16_384]` holds the
/// hash table, `slab[16_384..16_704]` holds the 320-entry histogram, and `slab[off..]` holds
/// emitted tokens (`off >= 16_704`, `off <= 64_512`, `stop - at_in <= 1_024`).
pub(crate) fn one_by_pairs_2_14_slab(
    data: &[u8],
    at_in: u64,
    stop: u64,
    key: u64,
    slab: &mut [u32],
    off_in: u64,
) -> (u64, u64) {
    if slab.len() < 65_536 {
        return (at_in, off_in);
    }
    let dlen: u64 = data.len() as u64;
    if at_in >= stop || dlen < 17 || dlen > (1u64 << 60) || stop > dlen.wrapping_sub(17) {
        return (at_in, off_in);
    }
    if off_in < 16_704 || off_in > 64_512 || stop.wrapping_sub(at_in) > 1_024 {
        return (at_in, off_in);
    }
    let d = data;
    let mut at: u64 = at_in;
    let mut off: u64 = off_in;
    let prev_at: u64 = if at > 0 { at.wrapping_sub(1) } else { 0 };
    if prev_at > dlen.wrapping_sub(8) {
        return (at_in, off_in);
    }
    let (mut one, mut two): (u32, u32) = one_seed_pair(slab, 16_383, 50, key, d, prev_at, at);
    while at < stop {
        let one_ok: bool = one.wrapping_sub(1) < WINDOW as u32;
        let dist_u32: u32 = if one_ok { one } else { two };
        let at2: u64 = at.wrapping_add(2);
        let hn0: u64 = load_u64_le(d, at2).wrapping_mul(key).wrapping_add(at2);
        let sn0: u64 = (hn0 >> 50u64) & 16_383;
        let vn0: u32 = (hn0 & 0xffff_ffff) as u32;
        let next_one: u32 = vn0.wrapping_sub(slab[sn0 as usize]);
        slab[sn0 as usize] = vn0;
        let hn1: u64 = load_u64_le(d, at.wrapping_add(3))
            .wrapping_mul(key)
            .wrapping_add(at.wrapping_add(3));
        let sn1: u64 = (hn1 >> 50u64) & 16_383;
        let vn1: u32 = (hn1 & 0xffff_ffff) as u32;
        let next_two: u32 = vn1.wrapping_sub(slab[sn1 as usize]);
        slab[sn1 as usize] = vn1;
        if dist_u32.wrapping_sub(1) < WINDOW as u32 {
            let dist: u64 = dist_u32 as u64;
            let more: u64 = if one_ok { 0 } else { 1 };
            let place: u64 = at.wrapping_add(more);
            if dist <= place {
                let from: u64 = place.wrapping_sub(dist);
                let mm: u32 =
                    (!U8x16::load(d, place as usize).eq(U8x16::load(d, from as usize))).bitmask();
                if (mm & 15) == 0 {
                    let len_raw: u64 = if mm != 0 {
                        mm.trailing_zeros() as u32 as u64
                    } else {
                        extend_match_16(d, place, from)
                    };
                    let len: u64 = if len_raw <= MAX_MATCH {
                        len_raw
                    } else {
                        MAX_MATCH
                    };
                    let lit0: u64 = d[at as usize] as u64;
                    slab[(off & 65_535) as usize] = lit0 as u32;
                    slab[(16_384u64.wrapping_add(lit0) & 65_535) as usize] = slab
                        [(16_384u64.wrapping_add(lit0) & 65_535) as usize]
                        .wrapping_add(more as u32);
                    let dm1: u64 = dist.wrapping_sub(1);
                    let di: u64 = back_dist_index(dm1);
                    let li: u64 = LEN_SYM[len as usize] as u64;
                    slab[(off.wrapping_add(more) & 65_535) as usize] =
                        (253u64.wrapping_add(len) | (dm1 << 9u64) | (di.wrapping_add(1) << 24u64))
                            as u32;
                    off = off.wrapping_add(more.wrapping_add(1));
                    slab[(16_641u64.wrapping_add(li) & 65_535) as usize] =
                        slab[(16_641u64.wrapping_add(li) & 65_535) as usize].wrapping_add(1);
                    slab[(16_672u64.wrapping_add(di) & 65_535) as usize] =
                        slab[(16_672u64.wrapping_add(di) & 65_535) as usize].wrapping_add(1);
                    at = place.wrapping_add(len);
                    if at == 0 || at >= stop {
                        break;
                    }
                    let ha: u64 = load_u64_le(d, at.wrapping_sub(1))
                        .wrapping_mul(key)
                        .wrapping_add(at.wrapping_sub(1));
                    slab[((ha >> 50u64) & 16_383) as usize] = (ha & 0xffff_ffff) as u32;
                    let hb: u64 = load_u64_le(d, at).wrapping_mul(key).wrapping_add(at);
                    let sb: u64 = (hb >> 50u64) & 16_383;
                    let vb: u32 = (hb & 0xffff_ffff) as u32;
                    one = vb.wrapping_sub(slab[sb as usize]);
                    slab[sb as usize] = vb;
                    let hc: u64 = load_u64_le(d, at.wrapping_add(1))
                        .wrapping_mul(key)
                        .wrapping_add(at.wrapping_add(1));
                    let sc: u64 = (hc >> 50u64) & 16_383;
                    let vc: u32 = (hc & 0xffff_ffff) as u32;
                    two = vc.wrapping_sub(slab[sc as usize]);
                    slab[sc as usize] = vc;
                    if len == MAX_MATCH {
                        one = dist as u32;
                    }
                    continue;
                }
            }
        }
        let b0: u64 = d[at as usize] as u64;
        let b1: u64 = d[at.wrapping_add(1) as usize] as u64;
        slab[(off & 65_535) as usize] = b0.wrapping_add((b1.wrapping_add(256) << 23u64)) as u32;
        off = off.wrapping_add(1);
        slab[(16_384u64.wrapping_add(b0) & 65_535) as usize] =
            slab[(16_384u64.wrapping_add(b0) & 65_535) as usize].wrapping_add(1);
        slab[(16_384u64.wrapping_add(b1) & 65_535) as usize] =
            slab[(16_384u64.wrapping_add(b1) & 65_535) as usize].wrapping_add(1);
        one = next_one;
        two = next_two;
        at = at2;
    }
    (at, off)
}

/// Standalone leaf step-2 matcher for 8,192-slot tables, 5-byte keys (`2,049..=8,192` B inputs),
/// and `<= 1,024`-byte stretches.
pub(crate) fn one_by_pairs_2_13_k5(
    data: &[u8],
    at_in: u64,
    stop: u64,
    entries: &mut [u32],
    slab: &mut [u32],
    cnt_in: u64,
    seen: &mut [u32; 320],
) -> (u64, u64) {
    if entries.len() < 8_192 {
        return (at_in, cnt_in);
    }
    let dlen: u64 = data.len() as u64;
    if at_in >= stop || dlen < 17 || dlen > (1u64 << 60) || stop > dlen.wrapping_sub(17) {
        return (at_in, cnt_in);
    }
    let slen: u64 = slab.len() as u64;
    if slen < 1_024
        || slen > (1u64 << 60)
        || cnt_in > slen.wrapping_sub(1_024)
        || stop.wrapping_sub(at_in) > 1_024
    {
        return (at_in, cnt_in);
    }
    let d = data;
    let mut at: u64 = at_in;
    let mut lcnt: u64 = 0;
    let sh: u64 = 51;
    let prev_at: u64 = if at > 0 { at.wrapping_sub(1) } else { 0 };
    if prev_at > dlen.wrapping_sub(8) {
        return (at_in, cnt_in);
    }
    let (mut one, mut two): (u32, u32) =
        one_seed_pair(entries, 8_191, sh, ONE_KEY5, d, prev_at, at);
    while at < stop {
        let one_ok: bool = one.wrapping_sub(1) < WINDOW as u32;
        let dist: u64 = (if one_ok { one } else { two }) as u64;
        let at2: u64 = at.wrapping_add(2);
        let hn0: u64 = load_u64_le(d, at2).wrapping_mul(ONE_KEY5).wrapping_add(at2);
        let sn0: u64 = hn0.wrapping_shr(sh as u32) & 8_191;
        let vn0: u32 = (hn0 & 0xffff_ffff) as u32;
        let next_one: u32 = vn0.wrapping_sub(entries[sn0 as usize]);
        entries[sn0 as usize] = vn0;
        let hn1: u64 = load_u64_le(d, at.wrapping_add(3))
            .wrapping_mul(ONE_KEY5)
            .wrapping_add(at.wrapping_add(3));
        let sn1: u64 = hn1.wrapping_shr(sh as u32) & 8_191;
        let vn1: u32 = (hn1 & 0xffff_ffff) as u32;
        let next_two: u32 = vn1.wrapping_sub(entries[sn1 as usize]);
        entries[sn1 as usize] = vn1;
        if dist.wrapping_sub(1) < WINDOW {
            let more: u64 = if one_ok { 0 } else { 1 };
            let place: u64 = at.wrapping_add(more);
            if dist <= place {
                let from: u64 = place.wrapping_sub(dist);
                let mm: u32 =
                    (!U8x16::load(d, place as usize).eq(U8x16::load(d, from as usize))).bitmask();
                if (mm & 15) == 0 {
                    let len_raw: u64 = if mm != 0 {
                        mm.trailing_zeros() as u32 as u64
                    } else {
                        extend_match_16(d, place, from)
                    };
                    let len: u64 = if len_raw <= MAX_MATCH {
                        len_raw
                    } else {
                        MAX_MATCH
                    };
                    let lit0: u64 = d[at as usize] as u64;
                    slab[cnt_in.wrapping_add((lcnt & 1_023)) as usize] = lit0 as u32;
                    seen[lit0 as usize] = seen[lit0 as usize].wrapping_add(more as u32);
                    let dm1: u64 = dist.wrapping_sub(1);
                    let di: u64 = back_dist_index(dm1);
                    let li: u64 = LEN_SYM[len as usize] as u64 & 31;
                    slab[cnt_in.wrapping_add((lcnt.wrapping_add(more) & 1_023)) as usize] =
                        (253u64.wrapping_add(len) | (dm1 << 9u64) | (di.wrapping_add(1) << 24u64))
                            as u32;
                    lcnt = lcnt.wrapping_add(more.wrapping_add(1));
                    seen[257u64.wrapping_add(li) as usize] =
                        seen[257u64.wrapping_add(li) as usize].wrapping_add(1);
                    seen[SYM_DIST.wrapping_add((di & 31)) as usize] =
                        seen[SYM_DIST.wrapping_add((di & 31)) as usize].wrapping_add(1);
                    at = place.wrapping_add(len);
                    if at == 0 || at >= stop {
                        break;
                    }
                    let ha: u64 = load_u64_le(d, at.wrapping_sub(1))
                        .wrapping_mul(ONE_KEY5)
                        .wrapping_add(at.wrapping_sub(1));
                    entries[(ha.wrapping_shr(sh as u32) & 8_191) as usize] =
                        (ha & 0xffff_ffff) as u32;
                    let hb: u64 = load_u64_le(d, at).wrapping_mul(ONE_KEY5).wrapping_add(at);
                    let sb: u64 = hb.wrapping_shr(sh as u32) & 8_191;
                    let vb: u32 = (hb & 0xffff_ffff) as u32;
                    one = vb.wrapping_sub(entries[sb as usize]);
                    entries[sb as usize] = vb;
                    let hc: u64 = load_u64_le(d, at.wrapping_add(1))
                        .wrapping_mul(ONE_KEY5)
                        .wrapping_add(at.wrapping_add(1));
                    let sc: u64 = hc.wrapping_shr(sh as u32) & 8_191;
                    let vc: u32 = (hc & 0xffff_ffff) as u32;
                    two = vc.wrapping_sub(entries[sc as usize]);
                    entries[sc as usize] = vc;
                    if len == MAX_MATCH {
                        one = dist as u32;
                    }
                    continue;
                }
            }
        }
        let b0: u64 = d[at as usize] as u64;
        let b1: u64 = d[at.wrapping_add(1) as usize] as u64;
        slab[cnt_in.wrapping_add((lcnt & 1_023)) as usize] =
            b0.wrapping_add((b1.wrapping_add(256) << 23u64)) as u32;
        lcnt = lcnt.wrapping_add(1);
        seen[b0 as usize] = seen[b0 as usize].wrapping_add(1);
        seen[b1 as usize] = seen[b1 as usize].wrapping_add(1);
        one = next_one;
        two = next_two;
        at = at2;
    }
    (at, cnt_in.wrapping_add(lcnt))
}

/// Generic-table step-2 matcher for L2 and small inputs (hash-tag verified entries).
pub(crate) fn one_by_pairs_2_gen(
    data: &[u8],
    at_in: u64,
    stop: u64,
    key: u64,
    entries: &mut [u32],
    mask: u64,
    shift: u64,
    slab: &mut [u32],
    cnt_in: u64,
    seen: &mut [u32; 320],
) -> (u64, u64) {
    let dlen: u64 = data.len() as u64;
    if at_in >= stop
        || dlen < 17
        || dlen > (1u64 << 60)
        || stop > dlen.wrapping_sub(17)
        || mask >= entries.len() as u64
    {
        return (at_in, cnt_in);
    }
    let slen: u64 = slab.len() as u64;
    if slen < 8
        || slen > (1u64 << 60)
        || cnt_in > slen.wrapping_sub(8)
        || stop.wrapping_sub(at_in) > slen.wrapping_sub(8).wrapping_sub(cnt_in)
    {
        return (at_in, cnt_in);
    }
    let slab_lim: u64 = slen.wrapping_sub(2);
    let sh: u64 = shift & 63;
    let mut at: u64 = at_in;
    let mut cnt: u64 = cnt_in;
    let prev_at: u64 = if at > 0 { at.wrapping_sub(1) } else { 0 };
    if prev_at > dlen.wrapping_sub(8) {
        return (at_in, cnt_in);
    }
    let _ = one_note_hash(entries, mask, sh, key, data, prev_at);
    let mut one: u64 = one_note_hash(entries, mask, sh, key, data, at);
    let mut two: u64 = one_note_hash(entries, mask, sh, key, data, at.wrapping_add(1));
    while at < stop && cnt < slab_lim {
        let one_ok: bool = one.wrapping_sub(1) < WINDOW;
        let dist: u64 = if one_ok { one } else { two };
        let wn: u64 = load_u64_le(data, at.wrapping_add(2));
        let hn0: u64 = wn.wrapping_mul(key).wrapping_add(at.wrapping_add(2));
        let hn1: u64 = (wn >> 8u64)
            .wrapping_mul(key)
            .wrapping_add(at.wrapping_add(3));
        let sn0: u64 = hn0.wrapping_shr(sh as u32) & mask;
        let sn1: u64 = hn1.wrapping_shr(sh as u32) & mask;
        let vn0: u32 = (hn0 & 0xffff_ffff) as u32;
        let vn1: u32 = (hn1 & 0xffff_ffff) as u32;
        let next_one: u64 = vn0.wrapping_sub(entries[sn0 as usize]) as u64;
        entries[sn0 as usize] = vn0;
        let next_two: u64 = vn1.wrapping_sub(entries[sn1 as usize]) as u64;
        entries[sn1 as usize] = vn1;
        if dist.wrapping_sub(1) < WINDOW {
            let more: u64 = if one_ok { 0 } else { 1 };
            let place: u64 = at.wrapping_add(more);
            if dist <= place {
                let from: u64 = place.wrapping_sub(dist);
                let d0: u64 = load_u64_le(data, place) ^ load_u64_le(data, from);
                let d1: u64 = load_u64_le(data, place.wrapping_add(8))
                    ^ load_u64_le(data, from.wrapping_add(8));
                let tz0: u64 = d0.trailing_zeros() as u64;
                let tz1: u64 = d1.trailing_zeros() as u64;
                let len16: u64 =
                    (tz0 >> 3u64).wrapping_add(((tz1 >> 3u64) & 0u64.wrapping_sub((tz0 >> 6u64))));
                let len_raw: u64 = if len16 < 16 {
                    len16
                } else {
                    extend_match_16(data, place, from)
                };
                if len_raw >= 4 {
                    let len: u64 = if len_raw <= MAX_MATCH {
                        len_raw
                    } else {
                        MAX_MATCH
                    };
                    let lit0: u64 = data[at as usize] as u64;
                    slab[cnt as usize] = lit0 as u32;
                    seen[lit0 as usize] = seen[lit0 as usize].wrapping_add(more as u32);
                    let dm1: u64 = dist.wrapping_sub(1);
                    let di: u64 = back_dist_index(dm1);
                    let li: u64 = LEN_SYM[len as usize] as u64 & 31;
                    slab[cnt.wrapping_add(more) as usize] =
                        (253u64.wrapping_add(len) | (dm1 << 9u64) | (di.wrapping_add(1) << 24u64))
                            as u32;
                    cnt = cnt.wrapping_add(more.wrapping_add(1));
                    seen[257u64.wrapping_add(li) as usize] =
                        seen[257u64.wrapping_add(li) as usize].wrapping_add(1);
                    seen[SYM_DIST.wrapping_add((di & 31)) as usize] =
                        seen[SYM_DIST.wrapping_add((di & 31)) as usize].wrapping_add(1);
                    at = place.wrapping_add(len);
                    if at > 0 && at < stop {
                        let _ = one_note_hash(entries, mask, sh, key, data, at.wrapping_sub(1));
                        one = one_note_hash(entries, mask, sh, key, data, at);
                        two = one_note_hash(entries, mask, sh, key, data, at.wrapping_add(1));
                        if len == MAX_MATCH {
                            one = dist;
                        }
                    }
                    continue;
                }
            }
        }
        let b0: u64 = data[at as usize] as u64;
        let b1: u64 = data[at.wrapping_add(1) as usize] as u64;
        slab[cnt as usize] = pack_pair(b0, b1);
        cnt = cnt.wrapping_add(1);
        seen[b0 as usize] = seen[b0 as usize].wrapping_add(1);
        seen[b1 as usize] = seen[b1 as usize].wrapping_add(1);
        one = next_one;
        two = next_two;
        at = at.wrapping_add(2);
    }
    (at, cnt)
}

/// Zero-trap unified single-base leaf step-8 sparse matcher (`slab.len() >= 65_536`):
/// `slab[0..16_384]` holds hash entries, `slab[16_384..16_704]` holds `seen`, `slab[off..]` tokens.
pub(crate) fn one_by_pairs_8_14(
    data: &[u8],
    at_in: u64,
    stop: u64,
    key: u64,
    slab: &mut [u32],
    off_in: u64,
) -> (u64, u64) {
    if slab.len() < 65_536 {
        return (at_in, off_in);
    }
    let dlen: u64 = data.len() as u64;
    if at_in >= stop
        || dlen < 17
        || dlen > (1u64 << 60)
        || stop > dlen.wrapping_sub(17)
        || stop.wrapping_sub(at_in) > 256
    {
        return (at_in, off_in);
    }
    if off_in < 16_704 || off_in > 65_280 {
        return (at_in, off_in);
    }
    let d = data;
    let mut at: u64 = at_in;
    let mut off: u64 = off_in;
    let p0: u64 = if at > 0 { at.wrapping_sub(1) } else { 0 };
    if p0 > dlen.wrapping_sub(8) {
        return (at_in, off_in);
    }
    let (mut one, mut two): (u32, u32) = one_seed_pair(slab, 16_383, 50, key, d, p0, at);
    while at < stop {
        let one_ok: bool = one.wrapping_sub(1) < WINDOW as u32;
        let dist: u64 = (if one_ok { one } else { two }) as u64;
        let at8: u64 = at.wrapping_add(8);
        let hn0: u64 = load_u64_le(d, at8).wrapping_mul(key).wrapping_add(at8);
        let sn0: u64 = (hn0 >> 50u64) & 16_383;
        let vn0: u32 = (hn0 & 0xffff_ffff) as u32;
        one = vn0.wrapping_sub(slab[sn0 as usize]);
        slab[sn0 as usize] = vn0;
        let hn1: u64 = load_u64_le(d, at.wrapping_add(9))
            .wrapping_mul(key)
            .wrapping_add(at.wrapping_add(9));
        let sn1: u64 = (hn1 >> 50u64) & 16_383;
        let vn1: u32 = (hn1 & 0xffff_ffff) as u32;
        two = vn1.wrapping_sub(slab[sn1 as usize]);
        slab[sn1 as usize] = vn1;
        if dist.wrapping_sub(1) < WINDOW {
            let more: u64 = if one_ok { 0 } else { 1 };
            let place: u64 = at.wrapping_add(more);
            if dist <= place {
                let from: u64 = place.wrapping_sub(dist);
                let mm: u32 =
                    (!U8x16::load(d, place as usize).eq(U8x16::load(d, from as usize))).bitmask();
                if (mm & 15) == 0 {
                    let len_raw: u64 = if mm != 0 {
                        mm.trailing_zeros() as u32 as u64
                    } else {
                        extend_match_16(d, place, from)
                    };
                    let len: u64 = if len_raw <= MAX_MATCH {
                        len_raw
                    } else {
                        MAX_MATCH
                    };
                    let lit0: u64 = d[at as usize] as u64;
                    slab[(off & 65_535) as usize] = lit0 as u32;
                    slab[(16_384u64.wrapping_add(lit0) & 65_535) as usize] = slab
                        [(16_384u64.wrapping_add(lit0) & 65_535) as usize]
                        .wrapping_add(more as u32);
                    let dm1: u64 = dist.wrapping_sub(1);
                    let di: u64 = back_dist_index(dm1);
                    let li: u64 = LEN_SYM[len as usize] as u64;
                    slab[(off.wrapping_add(more) & 65_535) as usize] =
                        (253u64.wrapping_add(len) | (dm1 << 9u64) | (di.wrapping_add(1) << 24u64))
                            as u32;
                    off = off.wrapping_add(more.wrapping_add(1));
                    slab[(16_641u64.wrapping_add(li) & 65_535) as usize] =
                        slab[(16_641u64.wrapping_add(li) & 65_535) as usize].wrapping_add(1);
                    slab[(16_672u64.wrapping_add(di) & 65_535) as usize] =
                        slab[(16_672u64.wrapping_add(di) & 65_535) as usize].wrapping_add(1);
                    at = place.wrapping_add(len);
                    if at == 0 || at >= stop {
                        break;
                    }
                    let ha: u64 = load_u64_le(d, at.wrapping_sub(1))
                        .wrapping_mul(key)
                        .wrapping_add(at.wrapping_sub(1));
                    slab[((ha >> 50u64) & 16_383) as usize] = (ha & 0xffff_ffff) as u32;
                    let hb: u64 = load_u64_le(d, at).wrapping_mul(key).wrapping_add(at);
                    let sb: u64 = (hb >> 50u64) & 16_383;
                    let vb: u32 = (hb & 0xffff_ffff) as u32;
                    one = vb.wrapping_sub(slab[sb as usize]);
                    slab[sb as usize] = vb;
                    let hc: u64 = load_u64_le(d, at.wrapping_add(1))
                        .wrapping_mul(key)
                        .wrapping_add(at.wrapping_add(1));
                    let sc: u64 = (hc >> 50u64) & 16_383;
                    let vc: u32 = (hc & 0xffff_ffff) as u32;
                    two = vc.wrapping_sub(slab[sc as usize]);
                    slab[sc as usize] = vc;
                    if len == MAX_MATCH {
                        one = dist as u32;
                    }
                    continue;
                }
            }
        }
        let w0: u64 = load_u64_le(d, at);
        let b0: u64 = w0 & 255;
        let b1: u64 = (w0 >> 8u64) & 255;
        let b2: u64 = (w0 >> 16u64) & 255;
        let b3: u64 = (w0 >> 24u64) & 255;
        let b4: u64 = (w0 >> 32u64) & 255;
        let b5: u64 = (w0 >> 40u64) & 255;
        let b6: u64 = (w0 >> 48u64) & 255;
        let b7: u64 = (w0 >> 56u64) & 255;
        slab[(off & 65_535) as usize] = b0.wrapping_add((b1.wrapping_add(256) << 23u64)) as u32;
        slab[(off.wrapping_add(1) & 65_535) as usize] =
            b2.wrapping_add((b3.wrapping_add(256) << 23u64)) as u32;
        slab[(off.wrapping_add(2) & 65_535) as usize] =
            b4.wrapping_add((b5.wrapping_add(256) << 23u64)) as u32;
        slab[(off.wrapping_add(3) & 65_535) as usize] =
            b6.wrapping_add((b7.wrapping_add(256) << 23u64)) as u32;
        off = off.wrapping_add(4);
        slab[(16_384u64.wrapping_add(b0) & 65_535) as usize] =
            slab[(16_384u64.wrapping_add(b0) & 65_535) as usize].wrapping_add(1);
        slab[(16_384u64.wrapping_add(b1) & 65_535) as usize] =
            slab[(16_384u64.wrapping_add(b1) & 65_535) as usize].wrapping_add(1);
        slab[(16_384u64.wrapping_add(b2) & 65_535) as usize] =
            slab[(16_384u64.wrapping_add(b2) & 65_535) as usize].wrapping_add(1);
        slab[(16_384u64.wrapping_add(b3) & 65_535) as usize] =
            slab[(16_384u64.wrapping_add(b3) & 65_535) as usize].wrapping_add(1);
        slab[(16_384u64.wrapping_add(b4) & 65_535) as usize] =
            slab[(16_384u64.wrapping_add(b4) & 65_535) as usize].wrapping_add(1);
        slab[(16_384u64.wrapping_add(b5) & 65_535) as usize] =
            slab[(16_384u64.wrapping_add(b5) & 65_535) as usize].wrapping_add(1);
        slab[(16_384u64.wrapping_add(b6) & 65_535) as usize] =
            slab[(16_384u64.wrapping_add(b6) & 65_535) as usize].wrapping_add(1);
        slab[(16_384u64.wrapping_add(b7) & 65_535) as usize] =
            slab[(16_384u64.wrapping_add(b7) & 65_535) as usize].wrapping_add(1);
        at = at8;
    }
    (at, off)
}

/// Sparse step-8 matcher (hashes 2 of every 8 bytes and emits 4 literal-pair tokens via one
/// 64-bit load) with inline histogram updates.
pub(crate) fn one_by_pairs_8(
    data: &[u8],
    at_in: u64,
    stop: u64,
    key: u64,
    entries: &mut [u32],
    mask: u64,
    shift: u64,
    slab: &mut [u32],
    cnt_in: u64,
    seen: &mut [u32; 320],
) -> (u64, u64) {
    let dlen: u64 = data.len() as u64;
    if at_in >= stop
        || dlen < 17
        || dlen > (1u64 << 60)
        || stop > dlen.wrapping_sub(17)
        || mask >= entries.len() as u64
    {
        return (at_in, cnt_in);
    }
    let slen: u64 = slab.len() as u64;
    if slen < 8
        || slen > (1u64 << 60)
        || cnt_in > slen.wrapping_sub(8)
        || stop.wrapping_sub(at_in) > slen.wrapping_sub(8).wrapping_sub(cnt_in)
    {
        return (at_in, cnt_in);
    }
    let slab_lim: u64 = slen.wrapping_sub(4);
    let sh: u64 = shift & 63;
    let mut at: u64 = at_in;
    let mut cnt: u64 = cnt_in;
    let p0: u64 = if at > 0 { at.wrapping_sub(1) } else { 0 };
    if p0 > dlen.wrapping_sub(8) {
        return (at_in, cnt_in);
    }
    let _ = one_note_hash(entries, mask, sh, key, data, p0);
    let mut one: u64 = one_note_hash(entries, mask, sh, key, data, at);
    let mut two: u64 = one_note_hash(entries, mask, sh, key, data, at.wrapping_add(1));
    while at < stop && cnt < slab_lim {
        let one_ok: bool = one.wrapping_sub(1) < WINDOW;
        let more: u64 = if one_ok { 0 } else { 1 };
        let dist: u64 = if one_ok { one } else { two };
        let wn: u64 = load_u64_le(data, at.wrapping_add(8));
        let hn0: u64 = wn.wrapping_mul(key).wrapping_add(at.wrapping_add(8));
        let hn1: u64 = (wn >> 8).wrapping_mul(key).wrapping_add(at.wrapping_add(9));
        let sn0: u64 = hn0.wrapping_shr(sh as u32) & mask;
        let sn1: u64 = hn1.wrapping_shr(sh as u32) & mask;
        let vn0: u32 = (hn0 & 0xffff_ffff) as u32;
        let vn1: u32 = (hn1 & 0xffff_ffff) as u32;
        one = vn0.wrapping_sub(entries[sn0 as usize]) as u64;
        entries[sn0 as usize] = vn0;
        two = vn1.wrapping_sub(entries[sn1 as usize]) as u64;
        entries[sn1 as usize] = vn1;
        let place: u64 = at.wrapping_add(more);
        if dist.wrapping_sub(1) < WINDOW && dist <= place {
            let from: u64 = place.wrapping_sub(dist);
            let d0: u64 = load_u64_le(data, place) ^ load_u64_le(data, from);
            if (d0 & 0xffff_ffff) == 0 {
                let len_raw: u64 = match_len_fast(data, place, dist);
                let len: u64 = if len_raw <= MAX_MATCH {
                    len_raw
                } else {
                    MAX_MATCH
                };
                let lit0: u64 = data[at as usize] as u64;
                slab[cnt as usize] = lit0 as u32;
                seen[lit0 as usize] = seen[lit0 as usize].wrapping_add(more as u32);
                let dm1: u64 = dist.wrapping_sub(1);
                let di: u64 = back_dist_index(dm1);
                let li: u64 = LEN_SYM[len as usize] as u64 & 31;
                slab[cnt.wrapping_add(more) as usize] = pack_match(len, di, dist);
                cnt = cnt.wrapping_add(more.wrapping_add(1));
                seen[257u64.wrapping_add(li) as usize] =
                    seen[257u64.wrapping_add(li) as usize].wrapping_add(1);
                seen[SYM_DIST.wrapping_add((di & 31)) as usize] =
                    seen[SYM_DIST.wrapping_add((di & 31)) as usize].wrapping_add(1);
                at = place.wrapping_add(len);
                if at > 0 && at < stop {
                    let _ = one_note_hash(entries, mask, sh, key, data, at.wrapping_sub(1));
                    one = one_note_hash(entries, mask, sh, key, data, at);
                    two = one_note_hash(entries, mask, sh, key, data, at.wrapping_add(1));
                    if len == MAX_MATCH {
                        one = dist;
                    }
                }
                continue;
            }
        }
        let w0: u64 = load_u64_le(data, at);
        let b0: u64 = w0 & 255;
        let b1: u64 = (w0 >> 8) & 255;
        let b2: u64 = (w0 >> 16) & 255;
        let b3: u64 = (w0 >> 24) & 255;
        let b4: u64 = (w0 >> 32) & 255;
        let b5: u64 = (w0 >> 40) & 255;
        let b6: u64 = (w0 >> 48) & 255;
        let b7: u64 = (w0 >> 56) & 255;
        slab[cnt as usize] = (b0 | (b1 << 23)) as u32 | TOK_PAIR;
        slab[cnt.wrapping_add(1) as usize] = (b2 | (b3 << 23)) as u32 | TOK_PAIR;
        slab[cnt.wrapping_add(2) as usize] = (b4 | (b5 << 23)) as u32 | TOK_PAIR;
        slab[cnt.wrapping_add(3) as usize] = (b6 | (b7 << 23)) as u32 | TOK_PAIR;
        cnt = cnt.wrapping_add(4);
        seen[b0 as usize] = seen[b0 as usize].wrapping_add(1);
        seen[b1 as usize] = seen[b1 as usize].wrapping_add(1);
        seen[b2 as usize] = seen[b2 as usize].wrapping_add(1);
        seen[b3 as usize] = seen[b3 as usize].wrapping_add(1);
        seen[b4 as usize] = seen[b4 as usize].wrapping_add(1);
        seen[b5 as usize] = seen[b5 as usize].wrapping_add(1);
        seen[b6 as usize] = seen[b6 as usize].wrapping_add(1);
        seen[b7 as usize] = seen[b7 as usize].wrapping_add(1);
        at = at.wrapping_add(8);
    }
    (at, cnt)
}

/// Specialized 15-bit unified-slab pair matcher for level-1 inputs `> 32_768` B.
/// `slab[0..32_768]` holds hash entries, `slab[32_768..33_088]` holds `seen`, and `slab[off..]`
/// holds emitted tokens (`33_088 <= off <= 64_512`, `stop - at_in <= 1_024`, `stop <= dlen - 33`).
/// Keeps both speculative lookahead hashes (`at + 2`, `at + 3`) before the match branch for ILP,
/// uses a single `u8x32` initial probe with cold `extend_match_32`, and omits the post-match
/// `at - 1` insert (recovered with headroom by the doubled 15-bit hash table).
pub(crate) fn one_by_pairs_2_15_slab(
    data: &[u8],
    at_in: u64,
    stop: u64,
    key: u64,
    slab: &mut [u32],
    off_in: u64,
) -> (u64, u64) {
    if slab.len() < 65_536 {
        return (at_in, off_in);
    }
    let dlen: u64 = data.len() as u64;
    // Literal 33u64 (= ENC_TAIL_32) so the prove kernel elides loop bounds checks.
    if at_in >= stop || dlen < 33 || dlen > (1u64 << 60) || stop > dlen.wrapping_sub(33) {
        return (at_in, off_in);
    }
    if off_in < 33_088 || off_in > 64_512 || stop.wrapping_sub(at_in) > 1_024 {
        return (at_in, off_in);
    }
    let d = data;
    let mut at: u64 = at_in;
    let mut off: u64 = off_in;
    let prev_at: u64 = if at > 0 { at.wrapping_sub(1) } else { 0 };
    if prev_at > dlen.wrapping_sub(8) {
        return (at_in, off_in);
    }
    let (mut one, mut two): (u32, u32) = one_seed_pair(slab, 32_767, 49, key, d, prev_at, at);
    while at < stop {
        let one_ok: bool = one.wrapping_sub(1) < WINDOW as u32;
        let dist_u32: u32 = if one_ok { one } else { two };
        let at2: u64 = at.wrapping_add(2);
        let hn0: u64 = load_u64_le(d, at2).wrapping_mul(key).wrapping_add(at2);
        let sn0: u64 = (hn0 >> 49u64) & 32_767;
        let vn0: u32 = (hn0 & 0xffff_ffff) as u32;
        let next_one: u32 = vn0.wrapping_sub(slab[sn0 as usize]);
        slab[sn0 as usize] = vn0;
        let hn1: u64 = load_u64_le(d, at.wrapping_add(3))
            .wrapping_mul(key)
            .wrapping_add(at.wrapping_add(3));
        let sn1: u64 = (hn1 >> 49u64) & 32_767;
        let vn1: u32 = (hn1 & 0xffff_ffff) as u32;
        let next_two: u32 = vn1.wrapping_sub(slab[sn1 as usize]);
        slab[sn1 as usize] = vn1;
        if dist_u32.wrapping_sub(1) < WINDOW as u32 {
            let dist: u64 = dist_u32 as u64;
            let more: u64 = if one_ok { 0 } else { 1 };
            let place: u64 = at.wrapping_add(more);
            if dist <= place {
                let from: u64 = place.wrapping_sub(dist);
                let mm: u32 =
                    (!U8x32::load(d, place as usize).eq(U8x32::load(d, from as usize))).bitmask();
                if (mm & 15) == 0 {
                    let len_raw: u64 = if mm != 0 {
                        mm.trailing_zeros() as u32 as u64
                    } else {
                        extend_match_32(d, place, from)
                    };
                    let len: u64 = if len_raw <= MAX_MATCH {
                        len_raw
                    } else {
                        MAX_MATCH
                    };
                    let lit0: u64 = d[at as usize] as u64;
                    slab[(off & 65_535) as usize] = lit0 as u32;
                    slab[(32_768u64.wrapping_add(lit0) & 65_535) as usize] = slab
                        [(32_768u64.wrapping_add(lit0) & 65_535) as usize]
                        .wrapping_add(more as u32);
                    let dm1: u64 = dist.wrapping_sub(1);
                    let di: u64 = back_dist_index(dm1);
                    let li: u64 = LEN_SYM[len as usize] as u64;
                    slab[(off.wrapping_add(more) & 65_535) as usize] =
                        (253u64.wrapping_add(len) | (dm1 << 9u64) | (di.wrapping_add(1) << 24u64))
                            as u32;
                    off = off.wrapping_add(more.wrapping_add(1));
                    slab[(33_025u64.wrapping_add(li) & 65_535) as usize] =
                        slab[(33_025u64.wrapping_add(li) & 65_535) as usize].wrapping_add(1);
                    slab[(33_056u64.wrapping_add(di) & 65_535) as usize] =
                        slab[(33_056u64.wrapping_add(di) & 65_535) as usize].wrapping_add(1);
                    at = place.wrapping_add(len);
                    if at >= stop {
                        break;
                    }
                    let hb: u64 = load_u64_le(d, at).wrapping_mul(key).wrapping_add(at);
                    let sb: u64 = (hb >> 49u64) & 32_767;
                    let vb: u32 = (hb & 0xffff_ffff) as u32;
                    one = vb.wrapping_sub(slab[sb as usize]);
                    slab[sb as usize] = vb;
                    let hc: u64 = load_u64_le(d, at.wrapping_add(1))
                        .wrapping_mul(key)
                        .wrapping_add(at.wrapping_add(1));
                    let sc: u64 = (hc >> 49u64) & 32_767;
                    let vc: u32 = (hc & 0xffff_ffff) as u32;
                    two = vc.wrapping_sub(slab[sc as usize]);
                    slab[sc as usize] = vc;
                    if len == MAX_MATCH {
                        one = dist as u32;
                    }
                    continue;
                }
            }
        }
        let b0: u64 = d[at as usize] as u64;
        let b1: u64 = d[at.wrapping_add(1) as usize] as u64;
        slab[(off & 65_535) as usize] = b0.wrapping_add((b1.wrapping_add(256) << 23u64)) as u32;
        off = off.wrapping_add(1);
        slab[(32_768u64.wrapping_add(b0) & 65_535) as usize] =
            slab[(32_768u64.wrapping_add(b0) & 65_535) as usize].wrapping_add(1);
        slab[(32_768u64.wrapping_add(b1) & 65_535) as usize] =
            slab[(32_768u64.wrapping_add(b1) & 65_535) as usize].wrapping_add(1);
        one = next_one;
        two = next_two;
        at = at2;
    }
    (at, off)
}

/// Sparse step-8 matcher sharing the 15-bit unified slab (`0..32_768` hash, `32_768..33_088` seen,
/// `33_088 <= off <= 65_024`, `stop - at_in <= 512`).
pub(crate) fn one_by_pairs_8_15(
    data: &[u8],
    at_in: u64,
    stop: u64,
    key: u64,
    slab: &mut [u32],
    off_in: u64,
) -> (u64, u64) {
    if slab.len() < 65_536 {
        return (at_in, off_in);
    }
    let dlen: u64 = data.len() as u64;
    if at_in >= stop
        || dlen < 17
        || dlen > (1u64 << 60)
        || stop > dlen.wrapping_sub(17)
        || stop.wrapping_sub(at_in) > 512
    {
        return (at_in, off_in);
    }
    if off_in < 33_088 || off_in > 65_024 {
        return (at_in, off_in);
    }
    let d = data;
    let mut at: u64 = at_in;
    let mut off: u64 = off_in;
    let p0: u64 = if at > 0 { at.wrapping_sub(1) } else { 0 };
    if p0 > dlen.wrapping_sub(8) {
        return (at_in, off_in);
    }
    let (mut one, mut two): (u32, u32) = one_seed_pair(slab, 32_767, 49, key, d, p0, at);
    while at < stop {
        let one_ok: bool = one.wrapping_sub(1) < WINDOW as u32;
        let dist: u64 = (if one_ok { one } else { two }) as u64;
        let at8: u64 = at.wrapping_add(8);
        let hn0: u64 = load_u64_le(d, at8).wrapping_mul(key).wrapping_add(at8);
        let sn0: u64 = (hn0 >> 49u64) & 32_767;
        let vn0: u32 = (hn0 & 0xffff_ffff) as u32;
        one = vn0.wrapping_sub(slab[sn0 as usize]);
        slab[sn0 as usize] = vn0;
        let hn1: u64 = load_u64_le(d, at.wrapping_add(9))
            .wrapping_mul(key)
            .wrapping_add(at.wrapping_add(9));
        let sn1: u64 = (hn1 >> 49u64) & 32_767;
        let vn1: u32 = (hn1 & 0xffff_ffff) as u32;
        two = vn1.wrapping_sub(slab[sn1 as usize]);
        slab[sn1 as usize] = vn1;
        if dist.wrapping_sub(1) < WINDOW {
            let more: u64 = if one_ok { 0 } else { 1 };
            let place: u64 = at.wrapping_add(more);
            if dist <= place {
                let from: u64 = place.wrapping_sub(dist);
                let mm: u32 =
                    (!U8x16::load(d, place as usize).eq(U8x16::load(d, from as usize))).bitmask();
                if (mm & 15) == 0 {
                    let len_raw: u64 = if mm != 0 {
                        mm.trailing_zeros() as u32 as u64
                    } else {
                        extend_match_16(d, place, from)
                    };
                    let len: u64 = if len_raw <= MAX_MATCH {
                        len_raw
                    } else {
                        MAX_MATCH
                    };
                    let lit0: u64 = d[at as usize] as u64;
                    slab[(off & 65_535) as usize] = lit0 as u32;
                    slab[(32_768u64.wrapping_add(lit0) & 65_535) as usize] = slab
                        [(32_768u64.wrapping_add(lit0) & 65_535) as usize]
                        .wrapping_add(more as u32);
                    let dm1: u64 = dist.wrapping_sub(1);
                    let di: u64 = back_dist_index(dm1);
                    let li: u64 = LEN_SYM[len as usize] as u64;
                    slab[(off.wrapping_add(more) & 65_535) as usize] =
                        (253u64.wrapping_add(len) | (dm1 << 9u64) | (di.wrapping_add(1) << 24u64))
                            as u32;
                    off = off.wrapping_add(more.wrapping_add(1));
                    slab[(33_025u64.wrapping_add(li) & 65_535) as usize] =
                        slab[(33_025u64.wrapping_add(li) & 65_535) as usize].wrapping_add(1);
                    slab[(33_056u64.wrapping_add(di) & 65_535) as usize] =
                        slab[(33_056u64.wrapping_add(di) & 65_535) as usize].wrapping_add(1);
                    at = place.wrapping_add(len);
                    if at >= stop {
                        break;
                    }
                    let hb: u64 = load_u64_le(d, at).wrapping_mul(key).wrapping_add(at);
                    let sb: u64 = (hb >> 49u64) & 32_767;
                    let vb: u32 = (hb & 0xffff_ffff) as u32;
                    one = vb.wrapping_sub(slab[sb as usize]);
                    slab[sb as usize] = vb;
                    let hc: u64 = load_u64_le(d, at.wrapping_add(1))
                        .wrapping_mul(key)
                        .wrapping_add(at.wrapping_add(1));
                    let sc: u64 = (hc >> 49u64) & 32_767;
                    let vc: u32 = (hc & 0xffff_ffff) as u32;
                    two = vc.wrapping_sub(slab[sc as usize]);
                    slab[sc as usize] = vc;
                    if len == MAX_MATCH {
                        one = dist as u32;
                    }
                    continue;
                }
            }
        }
        let w0: u64 = load_u64_le(d, at);
        let b0: u64 = w0 & 255;
        let b1: u64 = (w0 >> 8u64) & 255;
        let b2: u64 = (w0 >> 16u64) & 255;
        let b3: u64 = (w0 >> 24u64) & 255;
        let b4: u64 = (w0 >> 32u64) & 255;
        let b5: u64 = (w0 >> 40u64) & 255;
        let b6: u64 = (w0 >> 48u64) & 255;
        let b7: u64 = (w0 >> 56u64) & 255;
        slab[(off & 65_535) as usize] = b0.wrapping_add((b1.wrapping_add(256) << 23u64)) as u32;
        slab[(off.wrapping_add(1) & 65_535) as usize] =
            b2.wrapping_add((b3.wrapping_add(256) << 23u64)) as u32;
        slab[(off.wrapping_add(2) & 65_535) as usize] =
            b4.wrapping_add((b5.wrapping_add(256) << 23u64)) as u32;
        slab[(off.wrapping_add(3) & 65_535) as usize] =
            b6.wrapping_add((b7.wrapping_add(256) << 23u64)) as u32;
        off = off.wrapping_add(4);
        slab[(32_768u64.wrapping_add(b0) & 65_535) as usize] =
            slab[(32_768u64.wrapping_add(b0) & 65_535) as usize].wrapping_add(1);
        slab[(32_768u64.wrapping_add(b1) & 65_535) as usize] =
            slab[(32_768u64.wrapping_add(b1) & 65_535) as usize].wrapping_add(1);
        slab[(32_768u64.wrapping_add(b2) & 65_535) as usize] =
            slab[(32_768u64.wrapping_add(b2) & 65_535) as usize].wrapping_add(1);
        slab[(32_768u64.wrapping_add(b3) & 65_535) as usize] =
            slab[(32_768u64.wrapping_add(b3) & 65_535) as usize].wrapping_add(1);
        slab[(32_768u64.wrapping_add(b4) & 65_535) as usize] =
            slab[(32_768u64.wrapping_add(b4) & 65_535) as usize].wrapping_add(1);
        slab[(32_768u64.wrapping_add(b5) & 65_535) as usize] =
            slab[(32_768u64.wrapping_add(b5) & 65_535) as usize].wrapping_add(1);
        slab[(32_768u64.wrapping_add(b6) & 65_535) as usize] =
            slab[(32_768u64.wrapping_add(b6) & 65_535) as usize].wrapping_add(1);
        slab[(32_768u64.wrapping_add(b7) & 65_535) as usize] =
            slab[(32_768u64.wrapping_add(b7) & 65_535) as usize].wrapping_add(1);
        at = at8;
    }
    (at, off)
}

/// Out-of-line 2x-unrolled step-2 rehash for the 16-bit tagged L1 slab table (`slab[0..65_536]`).
#[inline(never)]
pub(crate) fn one_rehash_16_slab(data: &[u8], from: u64, at: u64, key: u64, slab: &mut [u32]) {
    let n: u64 = data.len() as u64;
    if slab.len() < 65_536 || n < 8 || n > (1u64 << 60) || from >= at || at > n.wrapping_sub(8) {
        return;
    }
    let mut fi: u64 = from;
    while fi.wrapping_add(2) < at {
        let h0: u64 = load_u64_le(data, fi).wrapping_mul(key);
        let f1: u64 = fi.wrapping_add(2);
        let h1: u64 = load_u64_le(data, f1).wrapping_mul(key);
        slab[((h0 >> 48u64) & 65_535) as usize] = (h0 >> 16u64).wrapping_add(fi) as u32;
        slab[((h1 >> 48u64) & 65_535) as usize] = (h1 >> 16u64).wrapping_add(f1) as u32;
        fi = fi.wrapping_add(4);
    }
    if fi < at {
        let h: u64 = load_u64_le(data, fi).wrapping_mul(key);
        slab[((h >> 48u64) & 65_535) as usize] = (h >> 16u64).wrapping_add(fi) as u32;
    }
}

/// Specialized 16-bit tagged unified-slab pair matcher with 1-step lazy match deferral for
/// level-1 inputs `> 65_536` B. `slab[0..65_536]` holds hash entries tagged with `h >> 16`
/// (preserving exact mod-2^32 distance on tag hit while rejecting bucket collisions for short
/// 3- and 4-byte keys), `slab[65_536..65_856]` holds `seen`, and `slab[off..]` holds emitted
/// tokens (`65_856 <= off <= 128_320`, `stop - at_in <= 1_024`, `stop <= dlen - 33`).
pub(crate) fn one_by_pairs_2_16_slab(
    data: &[u8],
    at_in: u64,
    stop: u64,
    key: u64,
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
    if off_in < 65_856 || off_in > 128_320 || stop.wrapping_sub(at_in) > 1_024 {
        return (at_in, off_in);
    }
    let d = data;
    let mut at: u64 = at_in;
    let mut off: u64 = off_in;
    let prev_at: u64 = if at > 0 { at.wrapping_sub(1) } else { 0 };
    if prev_at > dlen.wrapping_sub(8) {
        return (at_in, off_in);
    }
    let hp: u64 = load_u64_le(d, prev_at).wrapping_mul(key);
    slab[((hp >> 48u64) & 65_535) as usize] = (hp >> 16u64).wrapping_add(prev_at) as u32;
    let h0: u64 = load_u64_le(d, at).wrapping_mul(key);
    let s0: u64 = (h0 >> 48u64) & 65_535;
    let v0: u32 = (h0 >> 16u64).wrapping_add(at) as u32;
    let mut one: u32 = v0.wrapping_sub(slab[s0 as usize]);
    slab[s0 as usize] = v0;
    let h1: u64 = load_u64_le(d, at.wrapping_add(1)).wrapping_mul(key);
    let s1: u64 = (h1 >> 48u64) & 65_535;
    let v1: u32 = (h1 >> 16u64).wrapping_add(at.wrapping_add(1)) as u32;
    let mut two: u32 = v1.wrapping_sub(slab[s1 as usize]);
    slab[s1 as usize] = v1;
    while at < stop {
        let one_ok: bool = one.wrapping_sub(1) < WINDOW as u32;
        let dist_u32: u32 = if one_ok { one } else { two };
        let at2: u64 = at.wrapping_add(2);
        let hn0: u64 = load_u64_le(d, at2).wrapping_mul(key);
        let sn0: u64 = (hn0 >> 48u64) & 65_535;
        let vn0: u32 = (hn0 >> 16u64).wrapping_add(at2) as u32;
        let next_one: u32 = vn0.wrapping_sub(slab[sn0 as usize]);
        slab[sn0 as usize] = vn0;
        let hn1: u64 = load_u64_le(d, at.wrapping_add(3)).wrapping_mul(key);
        let sn1: u64 = (hn1 >> 48u64) & 65_535;
        let vn1: u32 = (hn1 >> 16u64).wrapping_add(at.wrapping_add(3)) as u32;
        let next_two: u32 = vn1.wrapping_sub(slab[sn1 as usize]);
        slab[sn1 as usize] = vn1;
        if dist_u32.wrapping_sub(1) < WINDOW as u32 {
            let mut dist: u64 = dist_u32 as u64;
            let mut more: u64 = if one_ok { 0 } else { 1 };
            let mut place: u64 = at.wrapping_add(more);
            if dist <= place {
                let from: u64 = place.wrapping_sub(dist);
                let mm: u32 =
                    (!U8x32::load(d, place as usize).eq(U8x32::load(d, from as usize))).bitmask();
                if (mm & 7) == 0 {
                    let len_raw: u64 = if mm != 0 {
                        mm.trailing_zeros() as u32 as u64
                    } else {
                        extend_match_32(d, place, from)
                    };
                    let mut len: u64 = if len_raw <= MAX_MATCH {
                        len_raw
                    } else {
                        MAX_MATCH
                    };
                    let cand_u32: u32 = if one_ok { two } else { next_one };
                    if len < 24 && cand_u32.wrapping_sub(1) < WINDOW as u32 {
                        let d2: u64 = cand_u32 as u64;
                        let p2: u64 = place.wrapping_add(1);
                        if d2 <= p2 {
                            let f2: u64 = p2.wrapping_sub(d2);
                            let mm2: u32 = (!U8x32::load(d, p2 as usize)
                                .eq(U8x32::load(d, f2 as usize)))
                            .bitmask();
                            let l2r: u64 = if mm2 != 0 {
                                mm2.trailing_zeros() as u32 as u64
                            } else {
                                extend_match_32(d, p2, f2)
                            };
                            let l2: u64 = if l2r <= MAX_MATCH { l2r } else { MAX_MATCH };
                            if l2 > len {
                                len = l2;
                                dist = d2;
                                more = more.wrapping_add(1);
                                place = p2;
                            }
                        }
                    }
                    if more == 2 {
                        let lb0: u64 = d[at as usize] as u64;
                        let lb1: u64 = d[at.wrapping_add(1) as usize] as u64;
                        slab[(off & 131_071) as usize] =
                            lb0.wrapping_add((lb1.wrapping_add(256) << 23u64)) as u32;
                        off = off.wrapping_add(1);
                        slab[(65_536u64.wrapping_add(lb0) & 131_071) as usize] =
                            slab[(65_536u64.wrapping_add(lb0) & 131_071) as usize].wrapping_add(1);
                        slab[(65_536u64.wrapping_add(lb1) & 131_071) as usize] =
                            slab[(65_536u64.wrapping_add(lb1) & 131_071) as usize].wrapping_add(1);
                    } else if more == 1 {
                        let lb0: u64 = d[at as usize] as u64;
                        slab[(off & 131_071) as usize] = lb0 as u32;
                        off = off.wrapping_add(1);
                        slab[(65_536u64.wrapping_add(lb0) & 131_071) as usize] =
                            slab[(65_536u64.wrapping_add(lb0) & 131_071) as usize].wrapping_add(1);
                    }
                    let dm1: u64 = dist.wrapping_sub(1);
                    let di: u64 = back_dist_index(dm1);
                    let li: u64 = LEN_SYM[len as usize] as u64;
                    slab[(off & 131_071) as usize] =
                        (253u64.wrapping_add(len) | (dm1 << 9u64) | (di.wrapping_add(1) << 24u64))
                            as u32;
                    off = off.wrapping_add(1);
                    slab[(65_793u64.wrapping_add(li) & 131_071) as usize] =
                        slab[(65_793u64.wrapping_add(li) & 131_071) as usize].wrapping_add(1);
                    slab[(65_824u64.wrapping_add(di) & 131_071) as usize] =
                        slab[(65_824u64.wrapping_add(di) & 131_071) as usize].wrapping_add(1);
                    at = place.wrapping_add(len);
                    if at < 2 || at >= stop {
                        break;
                    }
                    let ha0: u64 = load_u64_le(d, at.wrapping_sub(2)).wrapping_mul(key);
                    slab[((ha0 >> 48u64) & 65_535) as usize] =
                        (ha0 >> 16u64).wrapping_add(at.wrapping_sub(2)) as u32;
                    let ha: u64 = load_u64_le(d, at.wrapping_sub(1)).wrapping_mul(key);
                    slab[((ha >> 48u64) & 65_535) as usize] =
                        (ha >> 16u64).wrapping_add(at.wrapping_sub(1)) as u32;
                    let hb: u64 = load_u64_le(d, at).wrapping_mul(key);
                    let sb: u64 = (hb >> 48u64) & 65_535;
                    let vb: u32 = (hb >> 16u64).wrapping_add(at) as u32;
                    one = vb.wrapping_sub(slab[sb as usize]);
                    slab[sb as usize] = vb;
                    let hc: u64 = load_u64_le(d, at.wrapping_add(1)).wrapping_mul(key);
                    let sc: u64 = (hc >> 48u64) & 65_535;
                    let vc: u32 = (hc >> 16u64).wrapping_add(at.wrapping_add(1)) as u32;
                    two = vc.wrapping_sub(slab[sc as usize]);
                    slab[sc as usize] = vc;
                    if len == MAX_MATCH {
                        one = dist as u32;
                    }
                    continue;
                }
            }
        }
        let b0: u64 = d[at as usize] as u64;
        let b1: u64 = d[at.wrapping_add(1) as usize] as u64;
        slab[(off & 131_071) as usize] = b0.wrapping_add((b1.wrapping_add(256) << 23u64)) as u32;
        off = off.wrapping_add(1);
        slab[(65_536u64.wrapping_add(b0) & 131_071) as usize] =
            slab[(65_536u64.wrapping_add(b0) & 131_071) as usize].wrapping_add(1);
        slab[(65_536u64.wrapping_add(b1) & 131_071) as usize] =
            slab[(65_536u64.wrapping_add(b1) & 131_071) as usize].wrapping_add(1);
        one = next_one;
        two = next_two;
        at = at2;
    }
    (at, off)
}

/// Sparse step-8 matcher sharing the 16-bit tagged unified slab (`0..65_536` hash,
/// `65_536..65_856` seen, `65_856 <= off <= 128_832`, `stop - at_in <= 512`).
pub(crate) fn one_by_pairs_8_16(
    data: &[u8],
    at_in: u64,
    stop: u64,
    key: u64,
    slab: &mut [u32],
    off_in: u64,
) -> (u64, u64) {
    if slab.len() < 131_072 {
        return (at_in, off_in);
    }
    let dlen: u64 = data.len() as u64;
    if at_in >= stop
        || dlen < 17
        || dlen > (1u64 << 60)
        || stop > dlen.wrapping_sub(17)
        || stop.wrapping_sub(at_in) > 512
    {
        return (at_in, off_in);
    }
    if off_in < 65_856 || off_in > 128_832 {
        return (at_in, off_in);
    }
    let d = data;
    let mut at: u64 = at_in;
    let mut off: u64 = off_in;
    let p0: u64 = if at > 0 { at.wrapping_sub(1) } else { 0 };
    if p0 > dlen.wrapping_sub(8) {
        return (at_in, off_in);
    }
    let hp: u64 = load_u64_le(d, p0).wrapping_mul(key);
    slab[((hp >> 48u64) & 65_535) as usize] = (hp >> 16u64).wrapping_add(p0) as u32;
    let h0: u64 = load_u64_le(d, at).wrapping_mul(key);
    let s0: u64 = (h0 >> 48u64) & 65_535;
    let v0: u32 = (h0 >> 16u64).wrapping_add(at) as u32;
    let mut one: u32 = v0.wrapping_sub(slab[s0 as usize]);
    slab[s0 as usize] = v0;
    let h1: u64 = load_u64_le(d, at.wrapping_add(1)).wrapping_mul(key);
    let s1: u64 = (h1 >> 48u64) & 65_535;
    let v1: u32 = (h1 >> 16u64).wrapping_add(at.wrapping_add(1)) as u32;
    let mut two: u32 = v1.wrapping_sub(slab[s1 as usize]);
    slab[s1 as usize] = v1;
    while at < stop {
        let one_ok: bool = one.wrapping_sub(1) < WINDOW as u32;
        let dist: u64 = (if one_ok { one } else { two }) as u64;
        let at8: u64 = at.wrapping_add(8);
        let hn0: u64 = load_u64_le(d, at8).wrapping_mul(key);
        let sn0: u64 = (hn0 >> 48u64) & 65_535;
        let vn0: u32 = (hn0 >> 16u64).wrapping_add(at8) as u32;
        one = vn0.wrapping_sub(slab[sn0 as usize]);
        slab[sn0 as usize] = vn0;
        let hn1: u64 = load_u64_le(d, at.wrapping_add(9)).wrapping_mul(key);
        let sn1: u64 = (hn1 >> 48u64) & 65_535;
        let vn1: u32 = (hn1 >> 16u64).wrapping_add(at.wrapping_add(9)) as u32;
        two = vn1.wrapping_sub(slab[sn1 as usize]);
        slab[sn1 as usize] = vn1;
        if dist.wrapping_sub(1) < WINDOW {
            let more: u64 = if one_ok { 0 } else { 1 };
            let place: u64 = at.wrapping_add(more);
            if dist <= place {
                let from: u64 = place.wrapping_sub(dist);
                let mm: u32 =
                    (!U8x16::load(d, place as usize).eq(U8x16::load(d, from as usize))).bitmask();
                if (mm & 15) == 0 {
                    let len_raw: u64 = if mm != 0 {
                        mm.trailing_zeros() as u32 as u64
                    } else {
                        extend_match_16(d, place, from)
                    };
                    let len: u64 = if len_raw <= MAX_MATCH {
                        len_raw
                    } else {
                        MAX_MATCH
                    };
                    let lit0: u64 = d[at as usize] as u64;
                    slab[(off & 131_071) as usize] = lit0 as u32;
                    slab[(65_536u64.wrapping_add(lit0) & 131_071) as usize] = slab
                        [(65_536u64.wrapping_add(lit0) & 131_071) as usize]
                        .wrapping_add(more as u32);
                    let dm1: u64 = dist.wrapping_sub(1);
                    let di: u64 = back_dist_index(dm1);
                    let li: u64 = LEN_SYM[len as usize] as u64;
                    slab[(off.wrapping_add(more) & 131_071) as usize] =
                        (253u64.wrapping_add(len) | (dm1 << 9u64) | (di.wrapping_add(1) << 24u64))
                            as u32;
                    off = off.wrapping_add(more.wrapping_add(1));
                    slab[(65_793u64.wrapping_add(li) & 131_071) as usize] =
                        slab[(65_793u64.wrapping_add(li) & 131_071) as usize].wrapping_add(1);
                    slab[(65_824u64.wrapping_add(di) & 131_071) as usize] =
                        slab[(65_824u64.wrapping_add(di) & 131_071) as usize].wrapping_add(1);
                    at = place.wrapping_add(len);
                    if at >= stop {
                        break;
                    }
                    let hb: u64 = load_u64_le(d, at).wrapping_mul(key);
                    let sb: u64 = (hb >> 48u64) & 65_535;
                    let vb: u32 = (hb >> 16u64).wrapping_add(at) as u32;
                    one = vb.wrapping_sub(slab[sb as usize]);
                    slab[sb as usize] = vb;
                    let hc: u64 = load_u64_le(d, at.wrapping_add(1)).wrapping_mul(key);
                    let sc: u64 = (hc >> 48u64) & 65_535;
                    let vc: u32 = (hc >> 16u64).wrapping_add(at.wrapping_add(1)) as u32;
                    two = vc.wrapping_sub(slab[sc as usize]);
                    slab[sc as usize] = vc;
                    if len == MAX_MATCH {
                        one = dist as u32;
                    }
                    continue;
                }
            }
        }
        let w0: u64 = load_u64_le(d, at);
        let b0: u64 = w0 & 255;
        let b1: u64 = (w0 >> 8u64) & 255;
        let b2: u64 = (w0 >> 16u64) & 255;
        let b3: u64 = (w0 >> 24u64) & 255;
        let b4: u64 = (w0 >> 32u64) & 255;
        let b5: u64 = (w0 >> 40u64) & 255;
        let b6: u64 = (w0 >> 48u64) & 255;
        let b7: u64 = (w0 >> 56u64) & 255;
        slab[(off & 131_071) as usize] = b0.wrapping_add((b1.wrapping_add(256) << 23u64)) as u32;
        slab[(off.wrapping_add(1) & 131_071) as usize] =
            b2.wrapping_add((b3.wrapping_add(256) << 23u64)) as u32;
        slab[(off.wrapping_add(2) & 131_071) as usize] =
            b4.wrapping_add((b5.wrapping_add(256) << 23u64)) as u32;
        slab[(off.wrapping_add(3) & 131_071) as usize] =
            b6.wrapping_add((b7.wrapping_add(256) << 23u64)) as u32;
        off = off.wrapping_add(4);
        slab[(65_536u64.wrapping_add(b0) & 131_071) as usize] =
            slab[(65_536u64.wrapping_add(b0) & 131_071) as usize].wrapping_add(1);
        slab[(65_536u64.wrapping_add(b1) & 131_071) as usize] =
            slab[(65_536u64.wrapping_add(b1) & 131_071) as usize].wrapping_add(1);
        slab[(65_536u64.wrapping_add(b2) & 131_071) as usize] =
            slab[(65_536u64.wrapping_add(b2) & 131_071) as usize].wrapping_add(1);
        slab[(65_536u64.wrapping_add(b3) & 131_071) as usize] =
            slab[(65_536u64.wrapping_add(b3) & 131_071) as usize].wrapping_add(1);
        slab[(65_536u64.wrapping_add(b4) & 131_071) as usize] =
            slab[(65_536u64.wrapping_add(b4) & 131_071) as usize].wrapping_add(1);
        slab[(65_536u64.wrapping_add(b5) & 131_071) as usize] =
            slab[(65_536u64.wrapping_add(b5) & 131_071) as usize].wrapping_add(1);
        slab[(65_536u64.wrapping_add(b6) & 131_071) as usize] =
            slab[(65_536u64.wrapping_add(b6) & 131_071) as usize].wrapping_add(1);
        slab[(65_536u64.wrapping_add(b7) & 131_071) as usize] =
            slab[(65_536u64.wrapping_add(b7) & 131_071) as usize].wrapping_add(1);
        at = at8;
    }
    (at, off)
}
