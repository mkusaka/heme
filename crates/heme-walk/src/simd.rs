//! The few vector helpers that Blood takes from `std.simd` and `std.bytes`. Each has one
//! implementation for AArch64, one for x86-64 where its baseline is enough, and a scalar one.

/// The first index in `from..to` whose byte is selected by both nibble tables, or `to`.
#[inline]
pub(crate) fn find_stop_nibble(
    data: &[u8],
    from: usize,
    to: usize,
    lo: &[u8; 16],
    hi: &[u8; 16],
) -> usize {
    let window = &data[from..to];
    let mut at = 0;
    #[cfg(target_arch = "aarch64")]
    for chunk in window.as_chunks::<16>().0 {
        let mask = neon::nibble_mask(chunk, lo, hi);
        if mask != 0 {
            return from + at + (mask.trailing_zeros() / 4) as usize;
        }
        at += 16;
    }
    while at < window.len() {
        let b = window[at];
        if lo[(b & 15) as usize] & hi[(b >> 4) as usize] != 0 {
            return from + at;
        }
        at += 1;
    }
    to
}

/// Whether two slices of one length, of at least 16 bytes, are equal when ASCII case is folded.
pub(crate) fn eq_ignore_ascii_case(a: &[u8], b: &[u8]) -> bool {
    // Fixed-size arrays let the compiler turn the inner loop into vector instructions.
    #[inline(always)]
    fn chunk_eq(a: &[u8; 16], b: &[u8; 16]) -> bool {
        let mut diff = 0;
        for i in 0..16 {
            diff |= a[i].to_ascii_lowercase() ^ b[i].to_ascii_lowercase();
        }
        diff == 0
    }
    let (a_chunks, b_chunks) = (a.as_chunks::<16>().0, b.as_chunks::<16>().0);
    a.len() == b.len()
        && a_chunks.iter().zip(b_chunks).all(|(a, b)| chunk_eq(a, b))
        && match (a.last_chunk(), b.last_chunk()) {
            (Some(a), Some(b)) => chunk_eq(a, b),
            _ => a.eq_ignore_ascii_case(b),
        }
}

/// Calls `hit` with the index of every byte of `hints` equal to `needle`, in order.
#[inline]
pub(crate) fn for_each_equal(hints: &[u8], needle: u8, mut hit: impl FnMut(usize)) {
    let (chunks, tail) = hints.as_chunks::<16>();
    for (block, chunk) in chunks.iter().enumerate() {
        // Four bits per lane on AArch64, one elsewhere.
        #[cfg(target_arch = "aarch64")]
        let (mut mask, width) = (neon::eq_mask(chunk, needle) & 0x1111_1111_1111_1111, 4);
        #[cfg(target_arch = "x86_64")]
        let (mut mask, width) = (sse2::eq_mask(chunk, needle), 1);
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        let (mut mask, width) = {
            let mut mask = 0u32;
            for (i, &b) in chunk.iter().enumerate() {
                mask |= u32::from(b == needle) << i;
            }
            (mask, 1)
        };
        while mask != 0 {
            hit(block * 16 + (mask.trailing_zeros() / width) as usize);
            mask &= mask - 1;
        }
    }
    let base = hints.len() - tail.len();
    for (i, &b) in tail.iter().enumerate() {
        if b == needle {
            hit(base + i);
        }
    }
}

/// Calls `hit` with the index of every mask of `masks` whose bits are all in `have`, in order.
#[inline]
pub(crate) fn for_each_subset(masks: &[u32], have: u32, mut hit: impl FnMut(usize)) {
    let missing = !have;
    let (chunks, tail) = masks.as_chunks::<4>();
    for (block, chunk) in chunks.iter().enumerate() {
        // The compiler computes the four lanes in one register.
        let outside = chunk.map(|mask| mask & missing);
        for (i, &bits) in outside.iter().enumerate() {
            if bits == 0 {
                hit(block * 4 + i);
            }
        }
    }
    let base = masks.len() - tail.len();
    for (i, &mask) in tail.iter().enumerate() {
        if mask & missing == 0 {
            hit(base + i);
        }
    }
}

#[cfg(target_arch = "aarch64")]
mod neon {
    use std::arch::aarch64::{
        uint8x16_t, vandq_u8, vceqq_u8, vdupq_n_u8, vget_lane_u64, vld1q_u8, vqtbl1q_u8,
        vreinterpret_u64_u8, vreinterpretq_u16_u8, vshrn_n_u16, vshrq_n_u8, vtstq_u8,
    };

    /// Narrows a vector of all-ones and all-zeros lanes to four bits per lane.
    #[inline(always)]
    fn lane_mask(lanes: uint8x16_t) -> u64 {
        // SAFETY: NEON is part of the AArch64 baseline.
        unsafe {
            vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(
                lanes,
            ))))
        }
    }

    #[inline(always)]
    pub(super) fn eq_mask(chunk: &[u8; 16], needle: u8) -> u64 {
        // SAFETY: NEON is part of the AArch64 baseline and the load reads the 16 bytes of `chunk`.
        lane_mask(unsafe { vceqq_u8(vld1q_u8(chunk.as_ptr()), vdupq_n_u8(needle)) })
    }

    #[inline(always)]
    pub(super) fn nibble_mask(chunk: &[u8; 16], lo: &[u8; 16], hi: &[u8; 16]) -> u64 {
        // SAFETY: NEON is part of the AArch64 baseline and every load reads a 16-byte array.
        lane_mask(unsafe {
            let bytes = vld1q_u8(chunk.as_ptr());
            let low = vqtbl1q_u8(vld1q_u8(lo.as_ptr()), vandq_u8(bytes, vdupq_n_u8(15)));
            let high = vqtbl1q_u8(vld1q_u8(hi.as_ptr()), vshrq_n_u8::<4>(bytes));
            vtstq_u8(low, high)
        })
    }
}

#[cfg(target_arch = "x86_64")]
mod sse2 {
    use std::arch::x86_64::{_mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_set1_epi8};

    #[inline(always)]
    pub(super) fn eq_mask(chunk: &[u8; 16], needle: u8) -> u32 {
        // SAFETY: SSE2 is part of the x86-64 baseline and the unaligned load reads the 16 bytes of
        // `chunk`.
        unsafe {
            let bytes = _mm_loadu_si128(chunk.as_ptr().cast());
            _mm_movemask_epi8(_mm_cmpeq_epi8(bytes, _mm_set1_epi8(needle as i8))) as u32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vector_helpers_agree_with_scalar_loops() {
        let mut state = 1u64;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (state >> 33) as u8
        };
        // Selects exactly 'a'..='c' and '['.
        let mut lo = [0u8; 16];
        let mut hi = [0u8; 16];
        (lo[1], lo[2], lo[3], lo[11]) = (1, 1, 1, 2);
        (hi[6], hi[5]) = (1, 2);
        for len in 0..70 {
            let data: Vec<u8> = (0..len)
                .map(|_| b"abcxyz[/"[(next() % 8) as usize])
                .collect();
            for from in 0..=len {
                let want = (from..len)
                    .find(|&i| matches!(data[i], b'a'..=b'c' | b'['))
                    .unwrap_or(len);
                assert_eq!(find_stop_nibble(&data, from, len, &lo, &hi), want);
            }
            let mut got = Vec::new();
            for_each_equal(&data, b'x', |i| got.push(i));
            let want: Vec<usize> = (0..len).filter(|&i| data[i] == b'x').collect();
            assert_eq!(got, want);

            let masks: Vec<u32> = data.iter().map(|&b| u32::from(b & 7)).collect();
            got.clear();
            for_each_subset(&masks, 5, |i| got.push(i));
            let want: Vec<usize> = (0..len).filter(|&i| masks[i] & !5 == 0).collect();
            assert_eq!(got, want);

            let upper = data.to_ascii_uppercase();
            assert!(eq_ignore_ascii_case(&data, &upper));
            for at in 0..len {
                let mut other = upper.clone();
                other[at] = b'#';
                assert!(!eq_ignore_ascii_case(&data, &other));
            }
        }
    }
}
