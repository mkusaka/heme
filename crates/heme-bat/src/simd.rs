//! The 32-byte compare Blood writes as `u8x32`, on the vector unit every target has.

/// One bit per byte of `block` that equals `needle`.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn eq16(block: &[u8; 16], needle: u8) -> u64 {
    use std::arch::aarch64::*;
    // SAFETY: NEON is part of the aarch64 baseline, and the load reads the 16 bytes of `block`.
    unsafe {
        let eq = vceqq_u8(vld1q_u8(block.as_ptr()), vdupq_n_u8(needle));
        vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(
            eq,
        ))))
    }
}
#[cfg(target_arch = "aarch64")]
const BITS: u32 = 4;

/// One bit per byte of `block` that equals `needle`.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn eq16(block: &[u8; 16], needle: u8) -> u64 {
    use std::arch::x86_64::*;
    // SAFETY: SSE2 is part of the x86-64 baseline, and the load reads the 16 bytes of `block`.
    unsafe {
        let v = _mm_loadu_si128(block.as_ptr().cast());
        _mm_movemask_epi8(_mm_cmpeq_epi8(v, _mm_set1_epi8(needle as i8))) as u32 as u64
    }
}
#[cfg(target_arch = "x86_64")]
const BITS: u32 = 1;

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
#[inline(always)]
fn eq16(block: &[u8; 16], needle: u8) -> u64 {
    (0..16).fold(0, |m, i| m | u64::from(block[i] == needle) << i)
}
#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
const BITS: u32 = 1;

/// Offset of the first `needle` in `data[pos..end]`, or `end`. Inline, for the short distances
/// between line ends and quotes; `lut::find_byte` calls the general searcher.
#[inline(always)]
pub fn find_byte_fast(data: &[u8], pos: usize, end: usize, needle: u8) -> usize {
    let data = &data[..end];
    let mut p = pos;
    while let Some(block) = data.get(p..).and_then(|d| d.first_chunk::<16>()) {
        let m = eq16(block, needle);
        if m != 0 {
            return p + (m.trailing_zeros() / BITS) as usize;
        }
        p += 16;
    }
    while p < end {
        if data[p] == needle {
            return p;
        }
        p += 1;
    }
    end
}

#[cfg(test)]
mod tests {
    use super::find_byte_fast;

    #[test]
    fn finds_the_first_match_at_every_distance() {
        for len in 0..70 {
            let mut data = vec![b'x'; len];
            assert_eq!(find_byte_fast(&data, 0, len, b'\n'), len);
            for at in (0..len).rev() {
                data[at] = b'\n';
                for from in 0..=at {
                    assert_eq!(find_byte_fast(&data, from, len, b'\n'), at);
                }
                assert_eq!(find_byte_fast(&data, 0, at, b'\n'), at);
            }
        }
    }
}
