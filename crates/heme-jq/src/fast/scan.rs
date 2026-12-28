//! `apps/bjq/fast/scan.blood`.
use crate::*;

/// How deep bjq's byte-level fast paths follow containers before handing the document to the
/// general parser. Those paths scan recursively, so they stop where they always have; a document
/// nested past this still parses, through the general reader up to `MAX_DOCUMENT_DEPTH`.
pub const MAX_FAST_DEPTH: u64 = 128;

/// Register-only state threaded through a single validating object walk (zero heap allocations).
#[derive(Clone, Copy, Debug)]
pub(crate) struct WalkState {
    pub present: u64,
    pub plain: u64,
    pub clean: bool,
    pub dup_ok: bool,
}

pub(crate) const DUP_SMALL_CAP: u64 = 32;

pub(crate) const DUP_STRIDE: u64 = 128;

pub(crate) const DUP_INIT_LEVELS: u64 = 8;

pub(crate) const DUP_ESC_BIT: u64 = 0x8000_0000_0000_0000;

pub(crate) const DUP_END_MASK: u64 = 0x7fff_ffff_ffff_ffff;

#[inline(always)]
pub(crate) fn stop_at_32(bytes: &[u8], from: u64) -> u64 {
    let n: u64 = bytes.len() as u64;
    if n >= 32 && from <= n.wrapping_sub(32) {
        let x: U8x32 = U8x32::load(bytes, from as usize);
        let m: u32 = ((x - U8x32::splat(32)).ge(U8x32::splat(96))
            | x.eq(U8x32::splat(34))
            | x.eq(U8x32::splat(92)))
        .bitmask();
        if m != 0 {
            return from.wrapping_add(m.trailing_zeros() as u32 as u64);
        }
        return rt::json::stop_at(bytes, from.wrapping_add(32));
    }
    rt::json::stop_at(bytes, from)
}

pub(crate) fn count_nl_fast(data: &[u8]) -> u64 {
    let n: u64 = data.len() as u64;
    let mut i: u64 = 0;
    let mut total: u64 = 0;
    let nl: U8x32 = U8x32::splat(b'\n');
    while i.wrapping_add(32) <= n {
        total = total.wrapping_add(
            U8x32::load(data, i as usize).eq(nl).bitmask().count_ones() as u32 as u64
        );
        i = i.wrapping_add(32);
    }
    while i < n {
        if data[i as usize] == b'\n' {
            total = total.wrapping_add(1);
        }
        i = i.wrapping_add(1);
    }
    total
}

#[inline]
pub(crate) fn spare_push_i64(w: &mut SpareWriter, v: i64) {
    let mut tmp: [u8; 24] = [0u8; 24];
    let mut p: u64 = 24;
    let neg: bool = v < 0;
    let mut u: u64 = if neg {
        0u64.wrapping_sub(v as u64)
    } else {
        v as u64
    };
    while u >= 100 {
        let r: u64 = u % 100;
        u = u / 100;
        p = p.wrapping_sub(2);
        tmp[p as usize] = b'0'.wrapping_add((r / 10) as u8);
        tmp[p.wrapping_add(1) as usize] = b'0'.wrapping_add((r % 10) as u8);
    }
    if u >= 10 {
        p = p.wrapping_sub(2);
        tmp[p as usize] = b'0'.wrapping_add((u / 10) as u8);
        tmp[p.wrapping_add(1) as usize] = b'0'.wrapping_add((u % 10) as u8);
    } else {
        p = p.wrapping_sub(1);
        tmp[p as usize] = b'0'.wrapping_add(u as u8);
    }
    if neg {
        p = p.wrapping_sub(1);
        tmp[p as usize] = b'-';
    }
    w.push_bytes(&tmp[p as usize..24]);
}

pub(crate) fn push_json_quoted_canonical(out: &mut Bytes, data: &[u8], start: u64, end: u64) {
    bytes_reserve(out, end.wrapping_sub(start).wrapping_add(8));
    rt::push_byte(out, b'"');
    let mut i: u64 = start;
    while i < end {
        let hit: u64 = rt::bytes::find_byte2(data, i, end, b'"', b'\\');
        if hit > i {
            rt::push_bytes(out, &data[i as usize..hit as usize]);
        }
        if hit >= end {
            break;
        }
        rt::push_byte(out, b'\\');
        rt::push_byte(out, data[hit as usize]);
        i = hit.wrapping_add(1);
    }
    rt::push_byte(out, b'"');
}

#[inline(always)]
pub(crate) fn skip_ws_fast(data: &[u8], i: u64) -> u64 {
    if i < data.len() as u64 && data[i as usize] > 32 {
        i
    } else {
        skip_json_space(data, i)
    }
}

#[inline(always)]
pub(crate) fn skip_str_fast(data: &[u8], at: u64, has_esc: &mut bool) -> Option<u64> {
    let stop: u64 = stop_at_32(data, at.wrapping_add(1));
    if stop < data.len() as u64 && data[stop as usize] == b'"' {
        return Some(stop.wrapping_add(1));
    }
    skip_str_info(data, at, has_esc)
}

#[inline(always)]
pub(crate) fn push_str_span(
    out: &mut Bytes,
    data: &[u8],
    start: u64,
    end: u64,
    esc: bool,
    raw: bool,
) {
    if raw {
        if !esc {
            rt::push_bytes(out, &data[(start + 1) as usize..(end - 1) as usize]);
        } else {
            push_unescaped_json_str_span(out, data, start, end);
        }
    } else if !esc || json_str_span_canonical(data, start, end) {
        rt::push_bytes(out, &data[start as usize..end as usize]);
    } else {
        push_canonical_json_str_span(out, data, start, end);
    }
}

/// Reusable duplicate-key checker for zero-DOM JSON walks: zero allocation and zero `Vec.push`
/// growth checks per object for `<= 16` keys via a single per-depth flat table (`DUP_STRIDE`
/// `u64`s per depth: `[count, bloom, h[0..16], ks[0..16], ke_esc[0..16], ...]`, so each insert
/// performs one `slice_mut` COW check instead of five), and an epoch-stamped open-addressing hash
/// table for wide objects. Returns `false` on any duplicate or simultaneous nested `> 16`-key
/// objects so callers fall back cleanly.
#[derive(Debug)]
pub(crate) struct DupScratch {
    pub small: Vec<u64>,
    pub hashes: Vec<u64>,
    pub starts: Vec<u64>,
    pub ends: Vec<u64>,
    pub escaped: Vec<bool>,
    pub ht_base: u64,
    pub ht_depth: Option<u64>,
    pub ht_epoch: u64,
    /// Packed `(epoch << 32) | key_idx` open-addressing table (1 cache line read per probe).
    pub ht: Vec<u64>,
}

pub(crate) fn make_dup_scratch() -> DupScratch {
    DupScratch {
        small: Vec::new(),
        hashes: Vec::new(),
        starts: Vec::new(),
        ends: Vec::new(),
        escaped: Vec::new(),
        ht_base: 0,
        ht_depth: None,
        ht_epoch: 0,
        ht: Vec::new(),
    }
}

#[cold]
pub(crate) fn dup_clear_wide(d: &mut DupScratch) {
    d.hashes.truncate(0);
    d.starts.truncate(0);
    d.ends.truncate(0);
    d.escaped.truncate(0);
}

#[inline(always)]
pub(crate) fn dup_reset(d: &mut DupScratch) {
    if !d.hashes.is_empty() {
        dup_clear_wide(d);
    }
    d.ht_depth = None;
}

#[cold]
pub(crate) fn dup_ensure_level(d: &mut DupScratch, depth: u64) {
    let old_cap: u64 = d.small.len() as u64 >> 7u64;
    let mut new_cap: u64 = if old_cap == 0 {
        DUP_INIT_LEVELS
    } else if old_cap < 32 {
        32
    } else {
        MAX_FAST_DEPTH + 1
    };
    if new_cap <= depth {
        new_cap = MAX_FAST_DEPTH + 1;
    }
    let add_words: u64 = (new_cap - old_cap) * DUP_STRIDE;
    buf_reserve(&mut d.small, add_words);
    for _ in 0u64..add_words {
        d.small.push_grown(0);
    }
}

#[inline(always)]
pub(crate) fn dup_push_obj(d: &mut DupScratch, depth: u64) {
    let row: u64 = depth << 7u64;
    if row.wrapping_add(DUP_STRIDE) > d.small.len() as u64 {
        dup_ensure_level(d, depth);
    }
    let sm = &mut d.small[row as usize..row.wrapping_add(3) as usize];
    sm[0] = 0;
    sm[1] = 0;
    sm[2] = 0;
}

#[cold]
pub(crate) fn dup_pop_ht(d: &mut DupScratch) {
    let base: u64 = d.ht_base;
    d.hashes.truncate(base as usize);
    d.starts.truncate(base as usize);
    d.ends.truncate(base as usize);
    d.escaped.truncate(base as usize);
    d.ht_depth = None;
}

#[inline(always)]
pub(crate) fn dup_pop_obj(d: &mut DupScratch, depth: u64) {
    if d.ht_depth == Some(depth) {
        dup_pop_ht(d);
    }
}

#[inline(always)]
pub(crate) fn dup_depth0_count(d: &DupScratch) -> u64 {
    if d.ht_depth == Some(0) {
        d.starts.len() as u64
    } else {
        d.small[0]
    }
}

#[inline(always)]
pub(crate) fn dup_depth0_start(d: &DupScratch, idx: u64) -> u64 {
    if d.ht_depth == Some(0) {
        d.starts[idx as usize]
    } else {
        d.small[(35 + idx) as usize]
    }
}

#[inline(always)]
pub(crate) fn dup_depth0_end(d: &DupScratch, idx: u64) -> u64 {
    if d.ht_depth == Some(0) {
        d.ends[idx as usize]
    } else {
        d.small[(67 + idx) as usize] & DUP_END_MASK
    }
}

#[inline(always)]
pub(crate) fn dup_bloom_mask(h: u64) -> u64 {
    (1u64 << (h & 63)) | (1u64 << ((h >> 6u64) & 63))
}

#[cold]
pub(crate) fn hash_key_long(data: &[u8], ks: u64, ke: u64) -> u64 {
    let klen: u64 = ke.wrapping_sub(ks);
    if klen == 0 {
        return 0x517cc1b7_27220a95;
    }
    let seed: u64 = klen.wrapping_mul(0x9e3779b9_7f4a7c15);
    if klen <= 8 {
        let mut w: u64 = 0;
        for k in 0..klen {
            w = w | (data[ks.wrapping_add(k) as usize] as u64).wrapping_shl((k << 3u64) as u32);
        }
        let h: u64 = (w ^ seed).wrapping_mul(0xbf58476d_1ce4e5b9);
        return h ^ (h >> 27u64);
    }
    if klen <= 16 {
        let w0: u64 = load_u64_le(data, ks);
        let w1: u64 = load_u64_le(data, ke.wrapping_sub(8));
        let h: u64 =
            (w0 ^ seed).wrapping_mul(0xbf58476d_1ce4e5b9) ^ w1.wrapping_mul(0x94d049bb_133111eb);
        return h ^ (h >> 27u64);
    }
    let mut h: u64 = seed ^ 0x94d049bb_133111eb;
    let mut i: u64 = ks;
    while i.wrapping_add(8) <= ke {
        h = (h ^ load_u64_le(data, i)).wrapping_mul(0xbf58476d_1ce4e5b9);
        i = i.wrapping_add(8);
    }
    while i < ke {
        h = (h ^ data[i as usize] as u64).wrapping_mul(0x94d049bb_133111eb);
        i = i.wrapping_add(1);
    }
    h ^ (h >> 27u64)
}

#[inline(always)]
pub(crate) fn hash_key_bytes(data: &[u8], ks: u64, ke: u64) -> u64 {
    let klen: u64 = ke.wrapping_sub(ks);
    if klen > 0 && klen <= 8 && data.len() >= 8 && ks <= (data.len() as u64).wrapping_sub(8) {
        let mask: u64 =
            0xffff_ffff_ffff_ffffu64.wrapping_shr((8u64.wrapping_sub(klen) << 3u64) as u32);
        let w: u64 = load_u64_le(data, ks) & mask;
        let h: u64 = (w ^ klen.wrapping_mul(0x9e3779b9_7f4a7c15)).wrapping_mul(0xbf58476d_1ce4e5b9);
        return h ^ (h >> 27u64);
    }
    hash_key_long(data, ks, ke)
}

#[inline]
pub(crate) fn slice_eq(data: &[u8], a0: u64, a1: u64, b0: u64, b1: u64) -> bool {
    let n: u64 = a1.wrapping_sub(a0);
    if n != b1.wrapping_sub(b0) {
        return false;
    }
    if n <= 8
        && data.len() >= 8
        && a0 <= (data.len() as u64).wrapping_sub(8)
        && b0 <= (data.len() as u64).wrapping_sub(8)
    {
        let mask: u64 = if n == 8 {
            0xffff_ffff_ffff_ffff
        } else if n == 0 {
            0
        } else {
            1u64.wrapping_shl((n << 3u64) as u32).wrapping_sub(1)
        };
        return ((load_u64_le(data, a0) ^ load_u64_le(data, b0)) & mask) == 0;
    }
    let mut i: u64 = 0;
    while i.wrapping_add(8) <= n {
        if load_u64_le(data, a0.wrapping_add(i)) != load_u64_le(data, b0.wrapping_add(i)) {
            return false;
        }
        i = i.wrapping_add(8);
    }
    while i < n {
        if data[a0.wrapping_add(i) as usize] != data[b0.wrapping_add(i) as usize] {
            return false;
        }
        i = i.wrapping_add(1);
    }
    true
}

#[inline]
pub(crate) fn cmp_raw_slices(data: &[u8], a0: u64, a1: u64, b0: u64, b1: u64) -> Ordering {
    let la: u64 = a1.wrapping_sub(a0);
    let lb: u64 = b1.wrapping_sub(b0);
    let n: u64 = if la < lb { la } else { lb };
    let mut i: u64 = 0;
    while i.wrapping_add(8) <= n {
        let wa: u64 = load_u64_le(data, a0.wrapping_add(i));
        let wb: u64 = load_u64_le(data, b0.wrapping_add(i));
        if wa != wb {
            let diff: u64 = (wa ^ wb).trailing_zeros() as u64 >> 3u64;
            let ca: u8 = data[a0.wrapping_add(i).wrapping_add(diff) as usize];
            let cb: u8 = data[b0.wrapping_add(i).wrapping_add(diff) as usize];
            return if ca < cb {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        i = i.wrapping_add(8);
    }
    while i < n {
        let ca: u8 = data[a0.wrapping_add(i) as usize];
        let cb: u8 = data[b0.wrapping_add(i) as usize];
        if ca != cb {
            return if ca < cb {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        i = i.wrapping_add(1);
    }
    la.cmp(&lb)
}

pub(crate) fn dup_ht_rehash(d: &mut DupScratch, base: u64, end_idx: u64, new_cap: u64) -> bool {
    if d.ht_epoch >= 0xffff_fffe {
        return false;
    }
    let old_cap: u64 = d.ht.len() as u64;
    if new_cap > old_cap {
        buf_reserve(&mut d.ht, new_cap.wrapping_sub(old_cap));
        for _ in old_cap..new_cap {
            d.ht.push_grown(0);
        }
    }
    let mask: u64 = (d.ht.len() as u64).wrapping_sub(1);
    d.ht_epoch = d.ht_epoch.wrapping_add(1);
    let ep_hi: u64 = d.ht_epoch << 32u64;
    let mut idx: u64 = base;
    while idx < end_idx {
        let mut slot: u64 = d.hashes[idx as usize] & mask;
        while (d.ht[slot as usize] & 0xffff_ffff_0000_0000) == ep_hi {
            slot = slot.wrapping_add(1) & mask;
        }
        d.ht[slot as usize] = ep_hi | idx;
        idx = idx.wrapping_add(1);
    }
    true
}

#[cold]
pub(crate) fn dup_small_check_plain(
    data: &[u8],
    d: &DupScratch,
    row: u64,
    count: u64,
    h: u64,
    ks: u64,
    ke: u64,
) -> bool {
    let mut j: u64 = 0;
    while j < count {
        if d.small[row.wrapping_add(3).wrapping_add(j) as usize] == h {
            let s0: u64 = d.small[row.wrapping_add(35).wrapping_add(j) as usize];
            let raw_e: u64 = d.small[row.wrapping_add(67).wrapping_add(j) as usize];
            let s1: u64 = raw_e & DUP_END_MASK;
            let eq: bool = if (raw_e & DUP_ESC_BIT) == 0 {
                slice_eq(data, s0, s1, ks, ke)
            } else {
                escaped_body_eq_raw(data, s0, s1, ks, ke)
            };
            if eq {
                return false;
            }
        }
        j = j.wrapping_add(1);
    }
    true
}

#[cold]
pub(crate) fn dup_promote_ht(d: &mut DupScratch, depth: u64) -> Option<u64> {
    if matches!(d.ht_depth, Some(_)) {
        return None;
    }
    let base: u64 = d.hashes.len() as u64;
    if base.wrapping_add(DUP_SMALL_CAP) >= 0xffff_ffff {
        return None;
    }
    let row: u64 = depth << 7u64;
    d.ht_base = base;
    buf_reserve(&mut d.hashes, DUP_SMALL_CAP);
    buf_reserve(&mut d.starts, DUP_SMALL_CAP);
    buf_reserve(&mut d.ends, DUP_SMALL_CAP);
    buf_reserve(&mut d.escaped, DUP_SMALL_CAP);
    for j in 0u64..DUP_SMALL_CAP {
        let raw_e: u64 = d.small[row.wrapping_add(67).wrapping_add(j) as usize];
        d.hashes
            .push_grown(d.small[row.wrapping_add(3).wrapping_add(j) as usize]);
        d.starts
            .push_grown(d.small[row.wrapping_add(35).wrapping_add(j) as usize]);
        d.ends.push_grown(raw_e & DUP_END_MASK);
        d.escaped.push_grown((raw_e & DUP_ESC_BIT) != 0);
    }
    d.ht_depth = Some(depth);
    let cap: u64 = if d.ht.len() >= 256 {
        d.ht.len() as u64
    } else {
        256
    };
    if !dup_ht_rehash(d, base, base.wrapping_add(DUP_SMALL_CAP), cap) {
        return None;
    }
    Some(base)
}

#[cold]
pub(crate) fn dup_add_ht(
    d: &mut DupScratch,
    depth: u64,
    data: &[u8],
    ks: u64,
    ke: u64,
    h: u64,
    escaped: bool,
    buf: &[u8],
    dlen: u64,
) -> bool {
    let base: u64 = if d.ht_depth == Some(depth) {
        d.ht_base
    } else {
        match dup_promote_ht(d, depth) {
            Some(b) => b,
            None => return false,
        }
    };
    let cur: u64 = d.hashes.len() as u64;
    if cur >= 0xffff_ffff {
        return false;
    }
    let count: u64 = cur.wrapping_sub(base);
    let ht_len: u64 = d.ht.len() as u64;
    if count.wrapping_add(1).wrapping_mul(2) > ht_len {
        let grow: u64 = if ht_len < 65536 {
            ht_len.wrapping_mul(4)
        } else {
            ht_len.wrapping_mul(2)
        };
        if !dup_ht_rehash(d, base, cur, grow) {
            return false;
        }
    }
    let mask: u64 = (d.ht.len() as u64).wrapping_sub(1);
    let ep_hi: u64 = d.ht_epoch << 32u64;
    let mut slot: u64 = h & mask;
    loop {
        let entry: u64 = d.ht[slot as usize];
        if (entry & 0xffff_ffff_0000_0000) != ep_hi {
            break;
        }
        let idx: u64 = entry & 0xffff_ffff;
        if d.hashes[idx as usize] == h
            && (if escaped {
                dup_existing_eq_buf(data, d, idx, buf, dlen)
            } else {
                dup_existing_eq_plain(data, d, idx, ks, ke)
            })
        {
            return false;
        }
        slot = slot.wrapping_add(1) & mask;
    }
    d.ht[slot as usize] = ep_hi | cur;
    d.hashes.push_grown(h);
    d.starts.push_grown(ks);
    d.ends.push_grown(ke);
    d.escaped.push_grown(escaped);
    true
}

#[inline(always)]
pub(crate) fn dup_add(d: &mut DupScratch, depth: u64, data: &[u8], ks: u64, ke: u64) -> bool {
    let row: u64 = depth << 7u64;
    let count: u64 = d.small[row as usize];
    let h: u64 = hash_key_bytes(data, ks, ke);
    if count < DUP_SMALL_CAP {
        let b0: u64 = d.small[row.wrapping_add(1) as usize];
        let b1: u64 = d.small[row.wrapping_add(2) as usize];
        let m0: u64 = dup_bloom_mask(h);
        let m1: u64 = dup_bloom_mask(h >> 12u64);
        if (b0 & m0) == m0 && (b1 & m1) == m1 {
            if !dup_small_check_plain(data, d, row, count, h, ks, ke) {
                return false;
            }
        }
        let sm = &mut d.small[row as usize..row.wrapping_add(99) as usize];
        sm[0] = count.wrapping_add(1);
        sm[1] = b0 | m0;
        sm[2] = b1 | m1;
        sm[3u64.wrapping_add(count) as usize] = h;
        sm[35u64.wrapping_add(count) as usize] = ks;
        sm[67u64.wrapping_add(count) as usize] = ke;
        return true;
    }
    dup_add_ht(d, depth, data, ks, ke, h, false, &[], 0)
}

/// Hash/compare helpers for escaped object keys stored by the identity fast paths.
pub(crate) fn dup_existing_eq_plain(
    data: &[u8],
    d: &DupScratch,
    idx: u64,
    ks: u64,
    ke: u64,
) -> bool {
    if !d.escaped[idx as usize] {
        return slice_eq(data, d.starts[idx as usize], d.ends[idx as usize], ks, ke);
    }
    escaped_body_eq_raw(data, d.starts[idx as usize], d.ends[idx as usize], ks, ke)
}

pub(crate) fn decode_body_into_buf(
    data: &[u8],
    start: u64,
    end: u64,
    dst: &mut [u8],
    cap: u64,
) -> Option<u64> {
    let mut n: u64 = 0;
    let mut i: u64 = start;
    while i < end {
        let c: u8 = data[i as usize];
        if c == b'\\' {
            let Some(esc) =
                rt::json::decode_escape_at(&data[..end as usize], i, Surrogates::Reject)
            else {
                return None;
            };
            let mut tmp: [u8; 4] = [0u8; 4];
            let len: u64 = rt::bytes::encode_utf8_at(&mut tmp, 0, esc.cp).unwrap_or(0);
            if n + len > cap {
                return None;
            }
            for k in 0..len {
                dst[(n + k) as usize] = tmp[k as usize];
            }
            n = n + len;
            i = esc.next;
        } else {
            if n >= cap {
                return None;
            }
            dst[n as usize] = c;
            n += 1;
            i += 1;
        }
    }
    Some(n)
}

pub(crate) fn dup_span_eq_buf(
    data: &[u8],
    s0: u64,
    s1: u64,
    is_esc: bool,
    buf: &[u8],
    dlen: u64,
) -> bool {
    if !is_esc {
        if s1 - s0 != dlen {
            return false;
        }
        let mut i: u64 = 0;
        while i < dlen {
            if data[(s0 + i) as usize] != buf[i as usize] {
                return false;
            }
            i += 1;
        }
        return true;
    }
    let mut other: [u8; 256] = [0u8; 256];
    let Some(olen) = decode_body_into_buf(data, s0, s1, &mut other, 256) else {
        return true;
    };
    if olen != dlen {
        return false;
    }
    for k in 0..dlen {
        if other[k as usize] != buf[k as usize] {
            return false;
        }
    }
    true
}

pub(crate) fn dup_existing_eq_buf(
    data: &[u8],
    d: &DupScratch,
    idx: u64,
    buf: &[u8],
    dlen: u64,
) -> bool {
    dup_span_eq_buf(
        data,
        d.starts[idx as usize],
        d.ends[idx as usize],
        d.escaped[idx as usize],
        buf,
        dlen,
    )
}

#[cold]
pub(crate) fn dup_add_escaped(
    d: &mut DupScratch,
    depth: u64,
    data: &[u8],
    ks: u64,
    ke: u64,
) -> bool {
    if ke >= DUP_ESC_BIT {
        return false;
    }
    let mut buf: [u8; 256] = [0u8; 256];
    let Some(dlen) = decode_body_into_buf(data, ks, ke, &mut buf, 256) else {
        return false;
    };
    let h: u64 = hash_key_bytes(&buf, 0, dlen);
    let row: u64 = depth << 7u64;
    let small_cnt: u64 = d.small[row as usize];
    if small_cnt < DUP_SMALL_CAP {
        let b0: u64 = d.small[row.wrapping_add(1) as usize];
        let b1: u64 = d.small[row.wrapping_add(2) as usize];
        let m0: u64 = dup_bloom_mask(h);
        let m1: u64 = dup_bloom_mask(h >> 12u64);
        if (b0 & m0) == m0 && (b1 & m1) == m1 {
            let mut j: u64 = 0;
            while j < small_cnt {
                if d.small[row.wrapping_add(3).wrapping_add(j) as usize] == h {
                    let raw_e: u64 = d.small[row.wrapping_add(67).wrapping_add(j) as usize];
                    if dup_span_eq_buf(
                        data,
                        d.small[row.wrapping_add(35).wrapping_add(j) as usize],
                        raw_e & DUP_END_MASK,
                        (raw_e & DUP_ESC_BIT) != 0,
                        &buf,
                        dlen,
                    ) {
                        return false;
                    }
                }
                j = j.wrapping_add(1);
            }
        }
        let sm = &mut d.small[row as usize..row.wrapping_add(99) as usize];
        sm[0] = small_cnt.wrapping_add(1);
        sm[1] = b0 | m0;
        sm[2] = b1 | m1;
        sm[3u64.wrapping_add(small_cnt) as usize] = h;
        sm[35u64.wrapping_add(small_cnt) as usize] = ks;
        sm[67u64.wrapping_add(small_cnt) as usize] = ke | DUP_ESC_BIT;
        return true;
    }
    dup_add_ht(d, depth, data, ks, ke, h, true, &buf, dlen)
}

#[inline]
pub(crate) fn lower_hex4(data: &[u8], at: u64) -> bool {
    for k in 0..4u64 {
        let b: u8 = data[at.wrapping_add(k) as usize];
        if !((b >= b'0' && b <= b'9') || (b >= b'a' && b <= b'f')) {
            return false;
        }
    }
    true
}

/// Zero-allocation validator for one JSON string opening at at, rejecting unpaired surrogate
/// escapes so the fast path hands them to the general jq evaluator.
#[inline]
pub(crate) fn scan_json_str_span(data: &[u8], at: u64) -> Option<(u64, bool)> {
    match rt::json::scan_string_span(data, at, Surrogates::Reject) {
        Some(sp) => Some((sp.end, sp.has_escape)),
        None => None,
    }
}

/// Skips one JSON string opening at at without allocating, setting has_esc when it holds a backslash.
#[inline]
pub(crate) fn skip_str_info(data: &[u8], at: u64, has_esc: &mut bool) -> Option<u64> {
    let Some(sp) = rt::json::scan_string_span(data, at, Surrogates::Reject) else {
        return None;
    };
    *has_esc = sp.has_escape;
    Some(sp.end)
}

/// Skips a JSON object key opening at at and rejects any key containing a backslash (so escaped
/// keys fall back to decoded lookup in the general evaluator), avoiding a second scan on plain ASCII.
#[inline]
pub(crate) fn skip_plain_key(data: &[u8], at: u64) -> Option<u64> {
    let Some(sp) = rt::json::scan_string_span(data, at, Surrogates::Reject) else {
        return None;
    };
    if sp.has_escape { None } else { Some(sp.end) }
}

/// Whether raw string span data[start..end] (including quotes, already validated) already has
/// jq's canonical compact JSON encoding, so it can be copied verbatim without decoding.
pub(crate) fn json_str_span_canonical(data: &[u8], start: u64, end: u64) -> bool {
    if end < start.wrapping_add(2) {
        return false;
    }
    let stop: u64 = end.wrapping_sub(1);
    let mut i: u64 = start.wrapping_add(1);
    while i < stop {
        i = rt::bytes::find_byte2(data, i, stop, b'\\', 127);
        if i >= stop {
            break;
        }
        if data[i as usize] == 127 || i.wrapping_add(1) >= stop {
            return false;
        }
        let e: u8 = data[i.wrapping_add(1) as usize];
        if e == 34 || e == 92 || e == 98 || e == 102 || e == 110 || e == 114 || e == 116 {
            i = i.wrapping_add(2);
            continue;
        }
        if e != 117 || i.wrapping_add(6) > stop || !lower_hex4(data, i.wrapping_add(2)) {
            return false;
        }
        let Some(hi) = rt::json::decode_hex4(&data[..stop as usize], i.wrapping_add(2)) else {
            return false;
        };
        if !((hi < 32 && hi != 8 && hi != 9 && hi != 10 && hi != 12 && hi != 13) || hi == 127) {
            return false;
        }
        i = i.wrapping_add(6);
    }
    true
}

/// Appends the canonical jq JSON encoding of a validated JSON string span (quotes included)
/// without decoding into a heap str.
pub(crate) fn push_canonical_json_str_span(out: &mut Bytes, data: &[u8], start: u64, end: u64) {
    bytes_reserve(out, end.wrapping_sub(start));
    rt::push_byte(out, b'"');
    let stop: u64 = end.wrapping_sub(1);
    let body = &data[..stop as usize];
    let mut i: u64 = start.wrapping_add(1);
    while i < stop {
        let hit: u64 = rt::bytes::find_byte2(data, i, stop, b'\\', 127);
        if hit > i {
            rt::push_bytes(out, &data[i as usize..hit as usize]);
        }
        if hit >= stop {
            break;
        }
        if data[hit as usize] == 127 {
            rt::push_bytes(out, "\\u007f".as_bytes());
            i = hit.wrapping_add(1);
        } else {
            let e: u8 = if hit.wrapping_add(1) < stop {
                data[hit.wrapping_add(1) as usize]
            } else {
                0
            };
            if e == 34 || e == 92 || e == 98 || e == 102 || e == 110 || e == 114 || e == 116 {
                rt::push_bytes(out, &data[hit as usize..hit.wrapping_add(2) as usize]);
                i = hit.wrapping_add(2);
            } else if e == b'/' {
                rt::push_byte(out, b'/');
                i = hit.wrapping_add(2);
            } else if let Some(esc) = rt::json::decode_escape_at(body, hit, Surrogates::Reject) {
                if esc.cp < 128 {
                    rt::json::push_escape_byte_with(out, esc.cp as u8, true);
                } else {
                    let _ = rt::bytes::bytes_::push_scalar(out, esc.cp);
                }
                i = esc.next;
            } else {
                rt::push_byte(out, b'\\');
                i = hit.wrapping_add(1);
            }
        }
    }
    rt::push_byte(out, b'"');
}

/// Decodes a validated JSON string span (quotes included) into its raw UTF-8 bytes in out.
pub(crate) fn push_unescaped_json_str_span(out: &mut Bytes, data: &[u8], start: u64, end: u64) {
    let stop: u64 = end - 1;
    let s0: u64 = start + 1;
    if s0 >= stop {
        return;
    }
    let body = &data[..stop as usize];
    let _ = write_spare(out, stop - s0, |w: &mut SpareWriter| {
        let mut i: u64 = s0;
        while i < stop {
            let bs: u64 = rt::bytes::find_byte(data, i, stop, b'\\');
            if bs > i {
                w.push_bytes(&data[i as usize..bs as usize]);
            }
            if bs >= stop {
                break;
            }
            let e: u8 = data[(bs + 1) as usize];
            if e == b'n' {
                w.push(b'\n');
                i = bs + 2;
            } else if e == b't' {
                w.push(b'\t');
                i = bs + 2;
            } else if e == b'"' {
                w.push(b'"');
                i = bs + 2;
            } else if e == b'\\' {
                w.push(b'\\');
                i = bs + 2;
            } else if e == b'r' {
                w.push(b'\r');
                i = bs + 2;
            } else if e == b'/' {
                w.push(b'/');
                i = bs + 2;
            } else if e == b'b' {
                w.push(8);
                i = bs + 2;
            } else if e == b'f' {
                w.push(12);
                i = bs + 2;
            } else if let Some(esc) = rt::json::decode_escape_at(body, bs, Surrogates::Reject) {
                let mut tmp: [u8; 4] = [0u8; 4];
                let n: u64 = rt::bytes::encode_utf8_at(&mut tmp, 0, esc.cp).unwrap_or(0);
                if n > 0 {
                    w.push_bytes(&tmp[..n as usize]);
                }
                i = esc.next;
            } else {
                i = bs + 1;
            }
        }
    });
}

/// Whether the decoded body of an escaped JSON string [start..end) equals `want`, without allocating.
pub(crate) fn escaped_body_eq_bytes(data: &[u8], start: u64, end: u64, want: &[u8]) -> bool {
    let rlen: u64 = want.len() as u64;
    let body = &data[..end as usize];
    let mut tmp: [u8; 4] = [0u8; 4];
    let mut i: u64 = start;
    let mut wi: u64 = 0;
    while i < end {
        let c: u8 = data[i as usize];
        if c == b'\\' {
            let Some(esc) = rt::json::decode_escape_at(body, i, Surrogates::Reject) else {
                return false;
            };
            let n: u64 = rt::bytes::encode_utf8_at(&mut tmp, 0, esc.cp).unwrap_or(0);
            if wi + n > rlen {
                return false;
            }
            for k in 0..n {
                if want[(wi + k) as usize] != tmp[k as usize] {
                    return false;
                }
            }
            wi = wi + n;
            i = esc.next;
        } else {
            if wi >= rlen || want[wi as usize] != c {
                return false;
            }
            wi += 1;
            i += 1;
        }
    }
    wi == rlen
}

/// Whether the decoded body of an escaped JSON string [start..end) equals want, without allocating.
#[inline]
pub(crate) fn escaped_body_eq_str(data: &[u8], start: u64, end: u64, want: &str) -> bool {
    escaped_body_eq_bytes(data, start, end, want.as_bytes())
}

/// Whether the decoded body of an escaped JSON string [start..end) equals raw bytes [raw_start..raw_end).
#[inline]
pub(crate) fn escaped_body_eq_raw(
    data: &[u8],
    start: u64,
    end: u64,
    raw_start: u64,
    raw_end: u64,
) -> bool {
    escaped_body_eq_bytes(
        data,
        start,
        end,
        &data[raw_start as usize..raw_end as usize],
    )
}

/// Lexicographic comparison of the decoded body of an escaped JSON string [start..end) to rhs.
pub(crate) fn cmp_escaped_body_str(data: &[u8], start: u64, end: u64, rhs: &str) -> Ordering {
    let body = &data[..end as usize];
    let mut tmp: [u8; 4] = [0u8; 4];
    let mut i: u64 = start;
    let mut ri: u64 = 0;
    while i < end {
        let c: u8 = data[i as usize];
        if c == b'\\' {
            let Some(esc) = rt::json::decode_escape_at(body, i, Surrogates::Reject) else {
                return Ordering::Equal;
            };
            let n: u64 = rt::bytes::encode_utf8_at(&mut tmp, 0, esc.cp).unwrap_or(0);
            for k in 0..n {
                let b: u8 = tmp[k as usize];
                if ri >= rhs.len() as u64 {
                    return Ordering::Greater;
                }
                let rb: u8 = rhs.as_bytes()[ri as usize];
                if b != rb {
                    return if b < rb {
                        Ordering::Less
                    } else {
                        Ordering::Greater
                    };
                }
                ri += 1;
            }
            i = esc.next;
        } else {
            if ri >= rhs.len() as u64 {
                return Ordering::Greater;
            }
            let rb: u8 = rhs.as_bytes()[ri as usize];
            if c != rb {
                return if c < rb {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
            }
            ri += 1;
            i += 1;
        }
    }
    if ri < rhs.len() as u64 {
        Ordering::Less
    } else {
        Ordering::Equal
    }
}

#[inline(always)]
pub(crate) fn skip_ws_track(data: &[u8], at: u64, clean: &mut bool) -> u64 {
    if at < data.len() as u64 && data[at as usize] > 32 {
        return at;
    }
    let next: u64 = skip_json_space(data, at);
    if next != at {
        *clean = false;
    }
    next
}

/// A scalar immediately followed by `{`, `[` or `"` starts a concatenated stream.
/// Only retry a lexer miss: next_doc uses the same grammar with top-level boundaries.
pub(crate) fn adjacent_scalar_end(data: &[u8], at: u64) -> Option<u64> {
    let mut docs = rt::json::Cursor::new(&data[at as usize..data.len()]);
    match 'try_32: {
        let _ = match docs.next_doc() {
            Ok(v) => v,
            Err(e) => break 'try_32 Err(e),
        };
        Ok(Some(at + docs.offset()))
    } {
        Ok(v) => v,
        Err(Bad { .. }) => None,
    }
}

#[inline(always)]
pub(crate) fn is_scalar_delim(d: u8) -> bool {
    d == b',' || d == b'}' || d == b']' || d == b' ' || d == b'\n' || d == b'\r' || d == b'\t'
}

#[cold]
pub(crate) fn skip_scalar_slow(
    data: &[u8],
    at: u64,
    track: CleanTrack,
    allow_eof: bool,
    clean: &mut bool,
) -> Option<u64> {
    let c = data[at as usize];
    let number = c == b'-' || is_digit(c);
    if !number && c != b't' && c != b'f' && c != b'n' {
        return None;
    }
    let mut end = at;
    match rt::json::lex(data, &mut end) {
        rt::json::Token::Number
        | rt::json::Token::True
        | rt::json::Token::False
        | rt::json::Token::Null => {}
        rt::json::Token::Other => {
            end = adjacent_scalar_end(data, at)?;
        }
        _ => return None,
    }
    if *clean && number && matches!(track, CleanTrack::Track) && needs_dec_reformat(data, at, end) {
        *clean = false;
    }
    if end == data.len() as u64 && !allow_eof {
        return None;
    }
    Some(end)
}

/// The caller has already skipped whitespace. At the end of a partial chunk a scalar
/// can still grow or fuse with the next token, so wait for a delimiter or confirmed EOF.
#[inline(always)]
pub(crate) fn skip_scalar_fast(
    data: &[u8],
    at: u64,
    track: CleanTrack,
    allow_eof: bool,
    clean: &mut bool,
) -> Option<u64> {
    let n: u64 = data.len() as u64;
    if at >= n {
        return None;
    }
    let c: u8 = data[at as usize];
    let d0: u64 = if c == b'-' { at.wrapping_add(1) } else { at };
    if d0 < n && data[d0 as usize] >= b'1' && data[d0 as usize] <= b'9' {
        let mut p: u64 = d0.wrapping_add(1);
        while p < n && data[p as usize] >= b'0' && data[p as usize] <= b'9' {
            p = p.wrapping_add(1);
        }
        if p < n {
            let d: u8 = data[p as usize];
            if is_scalar_delim(d) {
                return Some(p);
            }
            if d == b'.'
                && p.wrapping_add(1) < n
                && data[p.wrapping_add(1) as usize] >= b'0'
                && data[p.wrapping_add(1) as usize] <= b'9'
            {
                p = p.wrapping_add(2);
                while p < n && data[p as usize] >= b'0' && data[p as usize] <= b'9' {
                    p = p.wrapping_add(1);
                }
                if p < n && is_scalar_delim(data[p as usize]) {
                    return Some(p);
                }
            }
        } else if allow_eof {
            return Some(p);
        }
        return skip_scalar_slow(data, at, track, allow_eof, clean);
    }
    if d0 < n
        && data[d0 as usize] == b'0'
        && d0.wrapping_add(1) < n
        && is_scalar_delim(data[d0.wrapping_add(1) as usize])
    {
        return Some(d0.wrapping_add(1));
    } else if c == b't'
        && at.wrapping_add(4) < n
        && load_u32_le(data, at) == 0x65757274
        && is_scalar_delim(data[at.wrapping_add(4) as usize])
    {
        return Some(at.wrapping_add(4));
    } else if c == b'f'
        && at.wrapping_add(5) < n
        && load_u32_le(data, at) == 0x736c6166
        && data[at.wrapping_add(4) as usize] == b'e'
        && is_scalar_delim(data[at.wrapping_add(5) as usize])
    {
        return Some(at.wrapping_add(5));
    } else if c == b'n'
        && at.wrapping_add(4) < n
        && load_u32_le(data, at) == 0x6c6c756e
        && is_scalar_delim(data[at.wrapping_add(4) as usize])
    {
        return Some(at.wrapping_add(4));
    }
    skip_scalar_slow(data, at, track, allow_eof, clean)
}

pub(crate) fn skip_val(
    data: &[u8],
    at: u64,
    depth: u64,
    track: CleanTrack,
    st: &mut WalkState,
    dup: &mut DupScratch,
) -> Option<u64> {
    if at >= data.len() as u64 {
        return None;
    }
    let c: u8 = data[at as usize];
    if c == b'"' {
        let mut esc: bool = false;
        let r = skip_str_fast(data, at, &mut esc);
        if esc {
            st.clean = false;
        }
        return r;
    }
    if c == b'{' {
        return skip_object_val(data, at, depth, track, st, dup);
    }
    if c == b'[' {
        return skip_array_val(data, at, depth, track, st, dup);
    }
    let mut clean: bool = st.clean;
    let res: Option<u64> = skip_scalar_fast(data, at, track, false, &mut clean);
    st.clean = clean;
    res
}

pub(crate) fn skip_object_val(
    data: &[u8],
    at: u64,
    depth: u64,
    track: CleanTrack,
    st: &mut WalkState,
    dup: &mut DupScratch,
) -> Option<u64> {
    if depth >= MAX_FAST_DEPTH {
        return None;
    }
    let mut clean: bool = st.clean;
    let mut i: u64 = skip_ws_track(data, at.wrapping_add(1), &mut clean);
    if i >= data.len() as u64 {
        return None;
    }
    if data[i as usize] == 125 {
        st.clean = clean;
        return Some(i.wrapping_add(1));
    }
    let check_dup: bool = !matches!(track, CleanTrack::Ignore) && st.dup_ok;
    if check_dup {
        dup_push_obj(dup, depth);
    }
    loop {
        if data[i as usize] != 34 {
            if check_dup {
                dup_pop_obj(dup, depth);
            }
            return None;
        }
        let ks: u64 = i.wrapping_add(1);
        let stop: u64 = stop_at_32(data, ks);
        if stop < data.len() as u64 && data[stop as usize] == 34 {
            if check_dup && st.dup_ok && !dup_add(dup, depth, data, ks, stop) {
                st.dup_ok = false;
                clean = false;
            }
            i = stop.wrapping_add(1);
        } else {
            let mut esc: bool = false;
            i = match skip_str_info(data, i, &mut esc) {
                Some(value) => value,
                None => {
                    if check_dup {
                        dup_pop_obj(dup, depth);
                    }
                    return None;
                }
            };
            if esc {
                clean = false;
                if check_dup && st.dup_ok {
                    if !matches!(track, CleanTrack::DupOnly)
                        || !dup_add_escaped(dup, depth, data, ks, i.wrapping_sub(1))
                    {
                        st.dup_ok = false;
                    }
                }
            } else if check_dup && st.dup_ok {
                if !dup_add(dup, depth, data, ks, i.wrapping_sub(1)) {
                    st.dup_ok = false;
                    clean = false;
                }
            }
        }
        i = skip_ws_track(data, i, &mut clean);
        if i >= data.len() as u64 || data[i as usize] != 58 {
            if check_dup {
                dup_pop_obj(dup, depth);
            }
            return None;
        }
        i = skip_ws_track(data, i.wrapping_add(1), &mut clean);
        if i >= data.len() as u64 {
            if check_dup {
                dup_pop_obj(dup, depth);
            }
            return None;
        }
        let vc: u8 = data[i as usize];
        if vc == 34 {
            let vs: u64 = stop_at_32(data, i.wrapping_add(1));
            if vs < data.len() as u64 && data[vs as usize] == 34 {
                i = vs.wrapping_add(1);
            } else {
                let mut esc: bool = false;
                let Some(se) = skip_str_info(data, i, &mut esc) else {
                    if check_dup {
                        dup_pop_obj(dup, depth);
                    }
                    return None;
                };
                if esc {
                    clean = false;
                }
                i = se;
            }
        } else if vc != 123 && vc != 91 {
            let Some(se) = skip_scalar_fast(data, i, track, false, &mut clean) else {
                if check_dup {
                    dup_pop_obj(dup, depth);
                }
                return None;
            };
            i = se;
        } else {
            st.clean = clean;
            let r = if vc == 123 {
                skip_object_val(data, i, depth.wrapping_add(1), track, st, dup)
            } else {
                skip_array_val(data, i, depth.wrapping_add(1), track, st, dup)
            };
            let Some(se) = r else {
                if check_dup {
                    dup_pop_obj(dup, depth);
                }
                return None;
            };
            clean = st.clean;
            i = se;
        }
        i = skip_ws_track(data, i, &mut clean);
        if i >= data.len() as u64 {
            if check_dup {
                dup_pop_obj(dup, depth);
            }
            return None;
        }
        if data[i as usize] == 125 {
            if check_dup {
                dup_pop_obj(dup, depth);
            }
            st.clean = clean;
            return Some(i.wrapping_add(1));
        }
        if data[i as usize] != 44 {
            if check_dup {
                dup_pop_obj(dup, depth);
            }
            return None;
        }
        i = skip_ws_track(data, i.wrapping_add(1), &mut clean);
        if i >= data.len() as u64 {
            if check_dup {
                dup_pop_obj(dup, depth);
            }
            return None;
        }
    }
}

pub(crate) fn skip_array_val(
    data: &[u8],
    at: u64,
    depth: u64,
    track: CleanTrack,
    st: &mut WalkState,
    dup: &mut DupScratch,
) -> Option<u64> {
    if depth >= MAX_FAST_DEPTH {
        return None;
    }
    let mut clean: bool = st.clean;
    let mut i: u64 = skip_ws_track(data, at.wrapping_add(1), &mut clean);
    if i >= data.len() as u64 {
        return None;
    }
    if data[i as usize] == 93 {
        st.clean = clean;
        return Some(i.wrapping_add(1));
    }
    loop {
        if data[i as usize] == b'"' {
            let vs: u64 = stop_at_32(data, i.wrapping_add(1));
            if vs < data.len() as u64 && data[vs as usize] == b'"' {
                i = vs.wrapping_add(1);
            } else {
                let mut esc: bool = false;
                let Some(se) = skip_str_info(data, i, &mut esc) else {
                    return None;
                };
                if esc {
                    clean = false;
                }
                i = se;
            }
        } else {
            st.clean = clean;
            let Some(se) = skip_val(data, i, depth.wrapping_add(1), track, st, dup) else {
                return None;
            };
            clean = st.clean;
            i = se;
        }
        i = skip_ws_track(data, i, &mut clean);
        if i >= data.len() as u64 {
            return None;
        }
        if data[i as usize] == 93 {
            st.clean = clean;
            return Some(i.wrapping_add(1));
        }
        if data[i as usize] != 44 {
            return None;
        }
        i = skip_ws_track(data, i.wrapping_add(1), &mut clean);
        if i >= data.len() as u64 {
            return None;
        }
    }
}

#[inline]
pub(crate) fn key_matches(data: &[u8], from: u64, to: u64, key: &str) -> bool {
    if to - from != key.len() as u64 {
        return false;
    }
    let mut i: u64 = 0;
    while i < key.len() as u64 {
        if data[(from + i) as usize] != key.as_bytes()[i as usize] {
            return false;
        }
        i = i + 1;
    }
    true
}

#[cold]
pub(crate) fn find_trie_edge_slow(
    data: &[u8],
    kstart: u64,
    kend: u64,
    klen: u64,
    plan: &FastPlan,
    node: TrieNode,
) -> Option<EdgeMeta> {
    let mut ei: u64 = node.lo;
    while ei < node.hi {
        if plan.edge_meta[ei as usize].key_len == klen
            && key_matches(data, kstart, kend, &plan.edge_keys[ei as usize])
        {
            return Some(plan.edge_meta[ei as usize]);
        }
        ei = ei + 1;
    }
    None
}

/// Finds the edge matching `data[kstart..kend]` inside `node`, rejecting unreferenced keys via
/// length and first-byte bitmasks and comparing 1..=8 byte keys with a single `u64` equality.
#[inline]
pub(crate) fn find_trie_edge(
    data: &[u8],
    kstart: u64,
    kend: u64,
    plan: &FastPlan,
    node: TrieNode,
) -> Option<EdgeMeta> {
    let klen: u64 = kend.wrapping_sub(kstart);
    if klen < 64 {
        if (node.len_mask & 1u64.wrapping_shl(klen as u32)) == 0 {
            return None;
        }
    } else if !node.has_long {
        return None;
    }
    let b0: u8 = if klen > 0 { data[kstart as usize] } else { 0 };
    if (node.first_mask & 1u64.wrapping_shl((b0 & 63) as u64 as u32)) == 0 {
        return None;
    }
    if klen > 0 && klen <= 8 && data.len() >= 8 && kstart <= (data.len() as u64).wrapping_sub(8) {
        let mask: u64 =
            0xffff_ffff_ffff_ffffu64.wrapping_shr((8u64.wrapping_sub(klen) << 3u64) as u32);
        let word: u64 = load_u64_le(data, kstart) & mask;
        let mut ei: u64 = node.lo;
        while ei < node.hi {
            let em: EdgeMeta = plan.edge_meta[ei as usize];
            if em.key_len == klen && em.key_u64 == word {
                return Some(em);
            }
            ei = ei.wrapping_add(1);
        }
        return None;
    }
    find_trie_edge_slow(data, kstart, kend, klen, plan, node)
}

#[inline]
pub(crate) fn record_slot(
    slots: &mut Vec<Span>,
    st: &mut WalkState,
    slot: SlotId,
    start: u64,
    end: u64,
    plain: bool,
) {
    slots[slot.index() as usize] = Span { start, end };
    let bit: u64 = slot.bit();
    st.present = st.present | bit;
    if plain {
        st.plain = st.plain | bit;
    } else {
        st.plain = st.plain & !bit;
    }
}
