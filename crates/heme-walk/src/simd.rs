//! The few vector helpers that Blood takes from `std.simd` and `std.bytes`.
use heme_simd::{HAS_SWIZZLE, U8x16};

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
    while HAS_SWIZZLE && at + 16 <= window.len() {
        let v = U8x16::load(window, at);
        let low = v.low_nibbles(U8x16::from_array(*lo));
        let high = v.high_nibbles(U8x16::from_array(*hi));
        if let Some(n) = (!(low & high).eq(0)).first() {
            return from + at + n;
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
    #[inline(always)]
    fn chunk_eq(a: &[u8; 16], b: &[u8; 16]) -> bool {
        let low = |b: &[u8; 16]| U8x16::from_array(*b).to_ascii_lower();
        low(a).eq(low(b)).all()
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
        let mut mask = U8x16::from_array(*chunk).eq(needle).bitmask();
        while mask != 0 {
            hit(block * 16 + mask.trailing_zeros() as usize);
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
