//! The 32-byte compare Blood writes as `u8x32`.
use heme_simd::{ONE_REGISTER_OF_32, U8x16, U8x32};

/// Offset of the first `needle` in `data[pos..end]`, or `end`. Inline, for the short distances
/// between line ends and quotes; `lut::find_byte` calls the general searcher.
#[inline(always)]
pub fn find_byte_fast(data: &[u8], pos: usize, end: usize, needle: u8) -> usize {
    let data = &data[..end];
    let mut p = pos;
    // One step of 32 bytes only pays where they fit into a register.
    while ONE_REGISTER_OF_32 && p + 32 <= end {
        if let Some(n) = U8x32::load(data, p).eq(needle).first() {
            return p + n;
        }
        p += 32;
    }
    while p + 16 <= end {
        if let Some(n) = U8x16::load(data, p).eq(needle).first() {
            return p + n;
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
