//! Pack one slot byte per checked boolean SIMD lane, least-significant lane first.

#[inline(always)]
pub fn pack<const N: usize>(bytes: [u8; N]) -> u64 {
    const { assert!(matches!(N, 16 | 32 | 64)) };
    let (chunks, _) = bytes.as_chunks::<8>();
    let mut bits = 0u64;
    for (i, &chunk) in chunks.iter().enumerate() {
        let lanes = u64::from_le_bytes(chunk) & 0x0101_0101_0101_0101;
        // Multiplication moves byte-lane j's low bit from 8*j to 56+j.
        // The shifted copies do not collide at any bit, so no carry can mix lanes.
        let packed = lanes.wrapping_mul(0x0102_0408_1020_4080) >> 56;
        bits |= packed << (8 * i);
    }
    bits
}

#[cfg(test)]
mod tests {
    use super::pack;

    fn check_lanes<const N: usize>() {
        for lane in 0..N {
            for byte in 0..=255u8 {
                let mut mask = [0u8; N];
                mask[lane] = byte;
                assert_eq!(pack(mask), u64::from(byte & 1) << lane);
            }
        }
        for chunk in 0..N / 8 {
            for bits in 0..=255u64 {
                let mut mask = [0u8; N];
                for i in 0..8 {
                    mask[chunk * 8 + i] = 0xa0 | ((bits >> i) & 1) as u8;
                }
                assert_eq!(pack(mask), bits << (chunk * 8));
            }
        }
        assert_eq!(pack([1; N]), (u64::MAX >> (64 - N)));
    }

    #[test]
    fn mask_uses_each_lane_low_bit_in_storage_order() {
        check_lanes::<16>();
        check_lanes::<32>();
        check_lanes::<64>();
    }
}
