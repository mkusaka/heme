//! SlimTeddy and FatTeddy nybble-mask LUT construction for `pkg/regex/teddy.blood`.
use crate::*;

#[inline]
pub(crate) fn teddy_unfold_byte(b: u8) -> u8 {
    if b.is_ascii_lowercase() { b - 32 } else { b }
}

#[inline]
pub(crate) fn teddy_add_byte(lo: &mut [u8; 32], hi: &mut [u8; 32], raw: u8, bit: u8, fold: bool) {
    let b0: u8 = if fold { ascii_lower(raw) } else { raw };
    let l0 = (b0 & 15) as usize;
    let h0 = (b0 >> 4) as usize;
    lo[l0] |= bit;
    lo[l0 + 16] |= bit;
    hi[h0] |= bit;
    hi[h0 + 16] |= bit;
    if fold {
        let b1 = teddy_unfold_byte(b0);
        if b1 != b0 {
            let l1 = (b1 & 15) as usize;
            let h1 = (b1 >> 4) as usize;
            lo[l1] |= bit;
            lo[l1 + 16] |= bit;
            hi[h1] |= bit;
            hi[h1 + 16] |= bit;
        }
    }
}

pub(crate) fn teddy_col_weights(lo: &[u8; 32], hi: &[u8; 32]) -> [usize; 8] {
    let mut w: [usize; 8] = [0; 8];
    for hn in 0..16 {
        let hm = hi[hn];
        if hm == 0 {
            continue;
        }
        let base = hn << 4;
        for ln in 0..16 {
            let mut m = (lo[ln] & hm) as usize;
            if m != 0 {
                let f = BYTE_FREQ[base | ln] as usize;
                while m != 0 {
                    let b = m.trailing_zeros() as usize;
                    w[b] = w[b].wrapping_add(f);
                    m = m & m.wrapping_sub(1);
                }
            }
        }
    }
    w
}

#[inline]
pub(crate) fn teddy_fat_bucket(
    blob: &[u8],
    off: usize,
    idx: usize,
    count: usize,
    c0: usize,
    c1: usize,
) -> usize {
    if count <= 16 {
        return idx & 15;
    }
    let x0 = blob[off + c0] as usize;
    let x1 = blob[off + c1] as usize;
    ((x0 * 31) ^ (x1 * 17) ^ (x0 >> 3)) & 15
}

#[inline]
pub(crate) fn teddy_fat_add_byte(
    loa: &mut [u8; 32],
    hia: &mut [u8; 32],
    lob: &mut [u8; 32],
    hib: &mut [u8; 32],
    raw: u8,
    bucket: usize,
    fold: bool,
) {
    if bucket < 8 {
        teddy_add_byte(loa, hia, raw, (1usize << bucket) as u8, fold);
    } else {
        teddy_add_byte(lob, hib, raw, (1usize << (bucket - 8)) as u8, fold);
    }
}

pub(crate) fn build_slim_teddy(
    blob: &[u8],
    off: &[u32],
    count: usize,
    min_len: usize,
    fold: bool,
) -> TeddyTables {
    if min_len == 1 {
        let mut lo0: [u8; 32] = [0; 32];
        let mut hi0: [u8; 32] = [0; 32];
        for i in 0..count {
            let bit = (1usize << (i & 7)) as u8;
            teddy_add_byte(&mut lo0, &mut hi0, blob[off[i] as usize], bit, fold);
        }
        return TeddyTables {
            c0: 0,
            c1: 0,
            c2: 0,
            c3: 0,
            two_byte: false,
            has_c2: false,
            inline_c2: false,
            has_c3: false,
            lo0a: lo0,
            hi0a: hi0,
            lo1a: [0; 32],
            hi1a: [0; 32],
            lo2a: [0; 32],
            hi2a: [0; 32],
            lo0b: [0; 32],
            hi0b: [0; 32],
            lo1b: [0; 32],
            hi1b: [0; 32],
            lo2b: [0; 32],
            hi2b: [0; 32],
            lo3a: [0; 32],
            hi3a: [0; 32],
            lo3b: [0; 32],
            hi3b: [0; 32],
        };
    }
    let cap: usize = if min_len < 8 { min_len } else { 8 };
    let mut best_c0: usize = 0;
    let mut best_c1: usize = 1;
    let mut best_score = usize::MAX;
    let mut best_lo0: [u8; 32] = [0; 32];
    let mut best_hi0: [u8; 32] = [0; 32];
    let mut best_lo1: [u8; 32] = [0; 32];
    let mut best_hi1: [u8; 32] = [0; 32];
    let mut best_w0: [usize; 8] = [0; 8];
    let mut best_w1: [usize; 8] = [0; 8];
    for c0 in 0..cap {
        for c1 in (c0 + 1)..cap {
            let mut lo0: [u8; 32] = [0; 32];
            let mut hi0: [u8; 32] = [0; 32];
            let mut lo1: [u8; 32] = [0; 32];
            let mut hi1: [u8; 32] = [0; 32];
            for i in 0..count {
                let base = off[i] as usize;
                let bit = (1usize << (i & 7)) as u8;
                teddy_add_byte(&mut lo0, &mut hi0, blob[base + c0], bit, fold);
                teddy_add_byte(&mut lo1, &mut hi1, blob[base + c1], bit, fold);
            }
            let w0 = teddy_col_weights(&lo0, &hi0);
            let w1 = teddy_col_weights(&lo1, &hi1);
            let mut score: usize = 0;
            for b in 0..8 {
                score += w0[b] * w1[b];
            }
            if score < best_score {
                best_score = score;
                best_c0 = c0;
                best_c1 = c1;
                best_lo0 = lo0;
                best_hi0 = hi0;
                best_lo1 = lo1;
                best_hi1 = hi1;
                best_w0 = w0;
                best_w1 = w1;
            }
        }
    }
    let mut has_c2 = false;
    let mut best_c2: usize = 0;
    let mut best_lo2: [u8; 32] = [0; 32];
    let mut best_hi2: [u8; 32] = [0; 32];
    if cap >= 3 && best_score > 250_000 {
        let mut best_s3 = usize::MAX;
        for c2 in 0..cap {
            if c2 == best_c0 || c2 == best_c1 {
                continue;
            }
            let mut lo2: [u8; 32] = [0; 32];
            let mut hi2: [u8; 32] = [0; 32];
            for i in 0..count {
                let base = off[i] as usize;
                let bit = (1usize << (i & 7)) as u8;
                teddy_add_byte(&mut lo2, &mut hi2, blob[base + c2], bit, fold);
            }
            let w2 = teddy_col_weights(&lo2, &hi2);
            let mut s3: usize = 0;
            for b in 0..8 {
                s3 += ((best_w0[b] * best_w1[b]) / 64 + 1) * w2[b];
            }
            if s3 < best_s3 {
                best_s3 = s3;
                has_c2 = true;
                best_c2 = c2;
                best_lo2 = lo2;
                best_hi2 = hi2;
            }
        }
    }
    let mut sum0: usize = 0;
    let mut sum1: usize = 0;
    for b in 0..8 {
        sum0 += best_w0[b];
        sum1 += best_w1[b];
    }
    if sum1 < sum0 {
        std::mem::swap(&mut best_c0, &mut best_c1);
        std::mem::swap(&mut best_lo0, &mut best_lo1);
        std::mem::swap(&mut best_hi0, &mut best_hi1);
    }
    TeddyTables {
        c0: best_c0,
        c1: best_c1,
        c2: best_c2,
        c3: 0,
        two_byte: true,
        has_c2,
        inline_c2: false,
        has_c3: false,
        lo0a: best_lo0,
        hi0a: best_hi0,
        lo1a: best_lo1,
        hi1a: best_hi1,
        lo2a: best_lo2,
        hi2a: best_hi2,
        lo0b: [0; 32],
        hi0b: [0; 32],
        lo1b: [0; 32],
        hi1b: [0; 32],
        lo2b: [0; 32],
        hi2b: [0; 32],
        lo3a: [0; 32],
        hi3a: [0; 32],
        lo3b: [0; 32],
        hi3b: [0; 32],
    }
}

pub(crate) fn build_fat_teddy(
    blob: &[u8],
    off: &[u32],
    count: usize,
    min_len: usize,
    fold: bool,
) -> TeddyTables {
    if min_len == 1 {
        let mut lo0a: [u8; 32] = [0; 32];
        let mut hi0a: [u8; 32] = [0; 32];
        let mut lo0b: [u8; 32] = [0; 32];
        let mut hi0b: [u8; 32] = [0; 32];
        for i in 0..count {
            let bk = i & 15;
            teddy_fat_add_byte(
                &mut lo0a,
                &mut hi0a,
                &mut lo0b,
                &mut hi0b,
                blob[off[i] as usize],
                bk,
                fold,
            );
        }
        return TeddyTables {
            c0: 0,
            c1: 0,
            c2: 0,
            c3: 0,
            two_byte: false,
            has_c2: false,
            inline_c2: false,
            has_c3: false,
            lo0a,
            hi0a,
            lo0b,
            hi0b,
            lo1a: [0; 32],
            hi1a: [0; 32],
            lo1b: [0; 32],
            hi1b: [0; 32],
            lo2a: [0; 32],
            hi2a: [0; 32],
            lo2b: [0; 32],
            hi2b: [0; 32],
            lo3a: [0; 32],
            hi3a: [0; 32],
            lo3b: [0; 32],
            hi3b: [0; 32],
        };
    }
    let cap: usize = if min_len < 8 { min_len } else { 8 };
    let mut bc0: usize = 0;
    let mut bc1: usize = 1;
    let mut best_score = usize::MAX;
    let mut b_lo0a: [u8; 32] = [0; 32];
    let mut b_hi0a: [u8; 32] = [0; 32];
    let mut b_lo0b: [u8; 32] = [0; 32];
    let mut b_hi0b: [u8; 32] = [0; 32];
    let mut b_lo1a: [u8; 32] = [0; 32];
    let mut b_hi1a: [u8; 32] = [0; 32];
    let mut b_lo1b: [u8; 32] = [0; 32];
    let mut b_hi1b: [u8; 32] = [0; 32];
    let mut bw0a: [usize; 8] = [0; 8];
    let mut bw0b: [usize; 8] = [0; 8];
    let mut bw1a: [usize; 8] = [0; 8];
    let mut bw1b: [usize; 8] = [0; 8];
    for c0 in 0..cap {
        for c1 in (c0 + 1)..cap {
            let mut lo0a: [u8; 32] = [0; 32];
            let mut hi0a: [u8; 32] = [0; 32];
            let mut lo0b: [u8; 32] = [0; 32];
            let mut hi0b: [u8; 32] = [0; 32];
            let mut lo1a: [u8; 32] = [0; 32];
            let mut hi1a: [u8; 32] = [0; 32];
            let mut lo1b: [u8; 32] = [0; 32];
            let mut hi1b: [u8; 32] = [0; 32];
            for i in 0..count {
                let base = off[i] as usize;
                let bk = teddy_fat_bucket(blob, base, i, count, c0, c1);
                teddy_fat_add_byte(
                    &mut lo0a,
                    &mut hi0a,
                    &mut lo0b,
                    &mut hi0b,
                    blob[base + c0],
                    bk,
                    fold,
                );
                teddy_fat_add_byte(
                    &mut lo1a,
                    &mut hi1a,
                    &mut lo1b,
                    &mut hi1b,
                    blob[base + c1],
                    bk,
                    fold,
                );
            }
            let w0a = teddy_col_weights(&lo0a, &hi0a);
            let w0b = teddy_col_weights(&lo0b, &hi0b);
            let w1a = teddy_col_weights(&lo1a, &hi1a);
            let w1b = teddy_col_weights(&lo1b, &hi1b);
            let mut sc: usize = 0;
            for b in 0..8 {
                sc = sc + w0a[b] * w1a[b] + w0b[b] * w1b[b];
            }
            if sc < best_score {
                best_score = sc;
                bc0 = c0;
                bc1 = c1;
                b_lo0a = lo0a;
                b_hi0a = hi0a;
                b_lo0b = lo0b;
                b_hi0b = hi0b;
                b_lo1a = lo1a;
                b_hi1a = hi1a;
                b_lo1b = lo1b;
                b_hi1b = hi1b;
                bw0a = w0a;
                bw0b = w0b;
                bw1a = w1a;
                bw1b = w1b;
            }
        }
    }
    let mut has_c2 = false;
    let mut bc2: usize = 0;
    let mut b_lo2a: [u8; 32] = [0; 32];
    let mut b_hi2a: [u8; 32] = [0; 32];
    let mut b_lo2b: [u8; 32] = [0; 32];
    let mut b_hi2b: [u8; 32] = [0; 32];
    let mut bw2a: [usize; 8] = [0; 8];
    let mut bw2b: [usize; 8] = [0; 8];
    if cap >= 3 {
        let mut best_s3 = usize::MAX;
        for c2 in 0..cap {
            if c2 == bc0 || c2 == bc1 {
                continue;
            }
            let mut lo2a: [u8; 32] = [0; 32];
            let mut hi2a: [u8; 32] = [0; 32];
            let mut lo2b: [u8; 32] = [0; 32];
            let mut hi2b: [u8; 32] = [0; 32];
            for i in 0..count {
                let base = off[i] as usize;
                let bk = teddy_fat_bucket(blob, base, i, count, bc0, bc1);
                teddy_fat_add_byte(
                    &mut lo2a,
                    &mut hi2a,
                    &mut lo2b,
                    &mut hi2b,
                    blob[base + c2],
                    bk,
                    fold,
                );
            }
            let w2a = teddy_col_weights(&lo2a, &hi2a);
            let w2b = teddy_col_weights(&lo2b, &hi2b);
            let mut s3: usize = 0;
            for b in 0..8 {
                s3 = s3
                    + ((bw0a[b] * bw1a[b]) / 64 + 1) * w2a[b]
                    + ((bw0b[b] * bw1b[b]) / 64 + 1) * w2b[b];
            }
            if s3 < best_s3 {
                best_s3 = s3;
                has_c2 = true;
                bc2 = c2;
                b_lo2a = lo2a;
                b_hi2a = hi2a;
                b_lo2b = lo2b;
                b_hi2b = hi2b;
                bw2a = w2a;
                bw2b = w2b;
            }
        }
    }
    let mut has_c3 = false;
    let mut bc3: usize = 0;
    let mut b_lo3a: [u8; 32] = [0; 32];
    let mut b_hi3a: [u8; 32] = [0; 32];
    let mut b_lo3b: [u8; 32] = [0; 32];
    let mut b_hi3b: [u8; 32] = [0; 32];
    if has_c2 && cap >= 4 && count >= 24 {
        let mut best_s4 = usize::MAX;
        for c3 in 0..cap {
            if c3 == bc0 || c3 == bc1 || c3 == bc2 {
                continue;
            }
            let mut lo3a: [u8; 32] = [0; 32];
            let mut hi3a: [u8; 32] = [0; 32];
            let mut lo3b: [u8; 32] = [0; 32];
            let mut hi3b: [u8; 32] = [0; 32];
            for i in 0..count {
                let base = off[i] as usize;
                let bk = teddy_fat_bucket(blob, base, i, count, bc0, bc1);
                teddy_fat_add_byte(
                    &mut lo3a,
                    &mut hi3a,
                    &mut lo3b,
                    &mut hi3b,
                    blob[base + c3],
                    bk,
                    fold,
                );
            }
            let w3a = teddy_col_weights(&lo3a, &hi3a);
            let w3b = teddy_col_weights(&lo3b, &hi3b);
            let mut s4: usize = 0;
            for b in 0..8 {
                let pa = ((bw0a[b] * bw1a[b]) / 256 + 1) * (bw2a[b] / 4 + 1);
                let pb = ((bw0b[b] * bw1b[b]) / 256 + 1) * (bw2b[b] / 4 + 1);
                s4 = s4 + pa * w3a[b] + pb * w3b[b];
            }
            if s4 < best_s4 {
                best_s4 = s4;
                has_c3 = true;
                bc3 = c3;
                b_lo3a = lo3a;
                b_hi3a = hi3a;
                b_lo3b = lo3b;
                b_hi3b = hi3b;
            }
        }
    }
    let inline_c2 = has_c2 && (count >= 24 || best_score > 600_000);
    TeddyTables {
        c0: bc0,
        c1: bc1,
        c2: bc2,
        c3: bc3,
        two_byte: true,
        has_c2,
        inline_c2,
        has_c3,
        lo0a: b_lo0a,
        hi0a: b_hi0a,
        lo0b: b_lo0b,
        hi0b: b_hi0b,
        lo1a: b_lo1a,
        hi1a: b_hi1a,
        lo1b: b_lo1b,
        hi1b: b_hi1b,
        lo2a: b_lo2a,
        hi2a: b_hi2a,
        lo2b: b_lo2b,
        hi2b: b_hi2b,
        lo3a: b_lo3a,
        hi3a: b_hi3a,
        lo3b: b_lo3b,
        hi3b: b_hi3b,
    }
}

pub(crate) fn teddy_build_flat(
    count: usize,
    min_len: usize,
    fold: bool,
    blob: Vec<u8>,
    off: Vec<u32>,
    len: Vec<u32>,
) -> Option<Teddy> {
    if !(TEDDY_MIN_LITERALS..=TEDDY_MAX_LITERALS).contains(&count) || min_len == 0 {
        return None;
    }
    let mut counts: [u32; 256] = [0; 256];
    let mut first_mask: [u8; 256] = [0; 256];
    let mut total: usize = 0;
    let bs = &blob[..];
    let os = &off[..];
    for i in 0..count {
        let b0 = bs[os[i] as usize];
        let u0 = b0 as usize;
        counts[u0] += 1;
        first_mask[u0] = 1;
        total += 1;
        if fold {
            let b1 = teddy_unfold_byte(b0);
            if b1 != b0 {
                let u1 = b1 as usize;
                counts[u1] += 1;
                first_mask[u1] = 1;
                total += 1;
            }
        }
    }
    let mut first_off: [u32; 257] = [0; 257];
    let mut cur: [u32; 256] = [0; 256];
    let mut sum: u32 = 0;
    for b in 0..256 {
        first_off[b] = sum;
        cur[b] = sum;
        sum += counts[b];
    }
    first_off[256] = sum;
    let mut first_idx = vec![0; total];
    for i in 0..count {
        let b0 = bs[os[i] as usize];
        let u0 = b0 as usize;
        let p0 = cur[u0] as usize;
        first_idx[p0] = i as u32;
        cur[u0] += 1;
        if fold {
            let b1 = teddy_unfold_byte(b0);
            if b1 != b0 {
                let u1 = b1 as usize;
                let p1 = cur[u1] as usize;
                first_idx[p1] = i as u32;
                cur[u1] += 1;
            }
        }
    }
    let fat = count > 8;
    let tbl = if !fat {
        build_slim_teddy(bs, os, count, min_len, fold)
    } else {
        build_fat_teddy(bs, os, count, min_len, fold)
    };
    Some(Teddy {
        tbl,
        fat,
        fold,
        count,
        min_len,
        blob,
        off,
        len,
        first_off,
        first_idx,
        first_mask,
    })
}
