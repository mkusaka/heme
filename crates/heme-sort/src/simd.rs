//! 64-byte equality masks: bit `i` is set when `block[i] == needle`.

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub fn mask64(block: &[u8; 64], needle: u8) -> u64 {
    use std::arch::aarch64::*;
    const BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
    // SAFETY: NEON is part of the aarch64 baseline, and every load stays inside
    // `block` (four 16-byte lanes) or `BITS`.
    unsafe {
        let n = vdupq_n_u8(needle);
        let bits = vld1q_u8(BITS.as_ptr());
        let p = block.as_ptr();
        let lane = |i: usize| vandq_u8(vceqq_u8(vld1q_u8(p.add(i * 16)), n), bits);
        let lo = vpaddq_u8(lane(0), lane(1));
        let hi = vpaddq_u8(lane(2), lane(3));
        let all = vpaddq_u8(lo, hi);
        vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(all, all)))
    }
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
pub fn mask64(block: &[u8; 64], needle: u8) -> u64 {
    use std::arch::x86_64::*;
    // SAFETY: SSE2 is part of the x86-64 baseline, and the four unaligned loads
    // cover exactly the 64 bytes of `block`.
    unsafe {
        let n = _mm_set1_epi8(needle as i8);
        let p = block.as_ptr();
        let lane = |i: usize| {
            let v = _mm_loadu_si128(p.add(i * 16).cast());
            u64::from(_mm_movemask_epi8(_mm_cmpeq_epi8(v, n)) as u32) << (i * 16)
        };
        lane(0) | lane(1) | lane(2) | lane(3)
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
#[inline(always)]
pub fn mask64(block: &[u8; 64], needle: u8) -> u64 {
    block
        .iter()
        .enumerate()
        .fold(0, |m, (i, &b)| m | (u64::from(b == needle) << i))
}

/// Calls `f(start, end)` for every record of `data`; `end` excludes the delimiter.
/// An unterminated tail is a record of its own.
#[inline(always)]
pub fn for_each_record(data: &[u8], delim: u8, mut f: impl FnMut(usize, usize)) {
    let (blocks, _) = data.as_chunks::<64>();
    let mut start = 0;
    for (i, block) in blocks.iter().enumerate() {
        let mut mask = mask64(block, delim);
        while mask != 0 {
            let end = i * 64 + mask.trailing_zeros() as usize;
            f(start, end);
            start = end + 1;
            mask &= mask - 1;
        }
    }
    for (at, b) in data.iter().enumerate().skip(blocks.len() * 64) {
        if *b == delim {
            f(start, at);
            start = at + 1;
        }
    }
    if start < data.len() {
        f(start, data.len());
    }
}

/// The position after the `n`-th (1-based) `needle` in `data[lo..hi]`, or `hi`
/// when there are fewer. `data` may extend past `hi`, which allows wide loads.
#[inline]
pub fn after_nth(data: &[u8], mut lo: usize, hi: usize, needle: u8, mut n: usize) -> usize {
    if n == 0 {
        return lo;
    }
    while lo < hi {
        let Some(block) = data[lo..].first_chunk::<64>() else {
            for (i, &b) in data[lo..hi].iter().enumerate() {
                if b == needle {
                    n -= 1;
                    if n == 0 {
                        return lo + i + 1;
                    }
                }
            }
            return hi;
        };
        let mut mask = mask64(block, needle);
        if hi - lo < 64 {
            mask &= (1 << (hi - lo)) - 1;
        }
        let hits = mask.count_ones() as usize;
        if hits >= n {
            for _ in 1..n {
                mask &= mask - 1;
            }
            return lo + mask.trailing_zeros() as usize + 1;
        }
        n -= hits;
        lo += 64;
    }
    hi
}

/// The first `needle` in `data[lo..hi]`, or `hi`.
#[inline]
pub fn find(data: &[u8], lo: usize, hi: usize, needle: u8) -> usize {
    if lo >= hi {
        return hi;
    }
    if let Some(block) = data[lo..].first_chunk::<64>() {
        let mask = mask64(block, needle);
        if mask != 0 {
            return hi.min(lo + mask.trailing_zeros() as usize);
        }
        if hi - lo <= 64 {
            return hi;
        }
    }
    memchr::memchr(needle, &data[lo..hi]).map_or(hi, |i| lo + i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_match_split() {
        for len in [0usize, 1, 63, 64, 65, 200] {
            for step in [1usize, 3, 7, 64, 100] {
                let data: Vec<u8> = (0..len)
                    .map(|i| if i % step == step - 1 { b'\n' } else { b'x' })
                    .collect();
                let mut got = vec![];
                for_each_record(&data, b'\n', |a, b| got.push(data[a..b].to_vec()));
                let mut want: Vec<Vec<u8>> = data.split(|b| *b == b'\n').map(Into::into).collect();
                want.pop_if(|l| l.is_empty());
                assert_eq!(got, want, "len {len} step {step}");
            }
        }
    }

    #[test]
    fn nth_and_find_agree_with_scalar_search() {
        let data: Vec<u8> = (0..300u32).map(|i| (i * 7 % 11) as u8).collect();
        for lo in [0, 5, 100, 250] {
            for hi in [lo, lo + 1, lo + 30, 280, 300] {
                let hi = hi.max(lo);
                let hits: Vec<usize> = (lo..hi).filter(|&i| data[i] == 3).collect();
                assert_eq!(find(&data, lo, hi, 3), hits.first().copied().unwrap_or(hi));
                for n in 1..12 {
                    let want = hits.get(n - 1).map_or(hi, |p| p + 1);
                    assert_eq!(after_nth(&data, lo, hi, 3, n), want);
                }
            }
        }
    }
}
