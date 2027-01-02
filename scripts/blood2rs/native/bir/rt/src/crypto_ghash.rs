//! Hardware GHASH using the native reflected Montgomery representation.

use crate::Slice;

#[cfg(any(
    target_arch = "x86_64",
    all(target_arch = "aarch64", target_endian = "little")
))]
mod folded {
    use super::Slice;

    const REDUCTION: u128 = 0xc200_0000_0000_0000_0000_0000_0000_0001;

    #[inline(always)]
    fn reduce(lo: u128, mid: u128, hi: u128, mul: impl Fn(u64, u64) -> u128) -> u128 {
        let lo = lo ^ (mid << 64);
        let hi = hi ^ (mid >> 64);
        let first = mul(lo as u64, (REDUCTION >> 64) as u64) ^ lo.rotate_left(64);
        mul(first as u64, (REDUCTION >> 64) as u64) ^ first.rotate_left(64) ^ hi
    }

    #[inline(always)]
    fn product<const SCHOOL: bool>(a: u128, h: u128, mul: impl Fn(u64, u64) -> u128) -> [u128; 3] {
        let (a0, a1) = (a as u64, (a >> 64) as u64);
        let (h0, h1) = (h as u64, (h >> 64) as u64);
        let lo = mul(a0, h0);
        let hi = mul(a1, h1);
        let mid = if SCHOOL {
            mul(a0, h1) ^ mul(a1, h0)
        } else {
            mul(a0 ^ a1, h0 ^ h1)
        };
        [lo, mid, hi]
    }

    #[inline(always)]
    fn montgomery(a: u128, h: u128, mul: impl Fn(u64, u64) -> u128 + Copy) -> u128 {
        let [lo, mid, hi] = product::<false>(a, h, mul);
        reduce(lo, mid ^ lo ^ hi, hi, mul)
    }

    #[inline(always)]
    fn be(blocks: Slice<u8>, index: usize) -> u128 {
        u128::from_be_bytes(blocks.data.project(index * 16).read())
    }

    #[inline(always)]
    fn xor(a: [u128; 3], b: [u128; 3]) -> [u128; 3] {
        [a[0] ^ b[0], a[1] ^ b[1], a[2] ^ b[2]]
    }

    #[inline(always)]
    fn group<const N: usize, const SCHOOL: bool>(
        acc: u128,
        blocks: Slice<u8>,
        offset: usize,
        powers: &[u128; 16],
        mul: impl Fn(u64, u64) -> u128 + Copy,
    ) -> u128 {
        let mut products: [[u128; 3]; N] = core::array::from_fn(|i| {
            if i == N - 1 {
                [0; 3]
            } else {
                product::<SCHOOL>(be(blocks, offset + i + 1), powers[N - 2 - i], mul)
            }
        });
        let mut count = N / 2;
        let mut step = 1;
        while count != 0 {
            for i in 0..count {
                let j = i * step * 2;
                products[j] = xor(products[j], products[j + step]);
            }
            count /= 2;
            step *= 2;
        }
        let [lo, mid, hi] = xor(
            products[0],
            product::<SCHOOL>(acc ^ be(blocks, offset), powers[N - 1], mul),
        );
        reduce(lo, if SCHOOL { mid } else { mid ^ lo ^ hi }, hi, mul)
    }

    #[inline(always)]
    pub(super) fn run<const WIDE: bool>(
        tag: Slice<u8>,
        h: Slice<u8>,
        blocks: Slice<u8>,
        mul: impl Fn(u64, u64) -> u128 + Copy,
    ) {
        let count = (blocks.len / 16) as usize;
        if count == 0 {
            return;
        }
        let precomputed = h.len == 272;
        let use_wide = WIDE && count >= if precomputed { 16 } else { 64 };
        let extent = if use_wide {
            16
        } else if count >= 8 {
            8
        } else if count >= 4 {
            4
        } else {
            1
        };
        let mut powers = [0; 16];
        if precomputed {
            for (i, power) in powers[..extent].iter_mut().enumerate() {
                *power = u128::from_le_bytes(h.data.project((i + 1) * 16).read());
            }
        } else {
            let raw = be(h, 0);
            powers[0] = (raw << 1) ^ (0u128.wrapping_sub(raw >> 127) & REDUCTION);
            for k in 2..=extent {
                powers[k - 1] = if k % 2 == 0 {
                    let half = powers[k / 2 - 1];
                    montgomery(half, half, mul)
                } else {
                    montgomery(powers[k - 2], powers[0], mul)
                };
            }
        }
        let mut acc = be(tag, 0);
        let mut i = 0;
        while use_wide && count - i >= 16 {
            acc = group::<16, true>(acc, blocks, i, &powers, mul);
            i += 16;
        }
        while count - i >= 8 {
            acc = group::<8, false>(acc, blocks, i, &powers, mul);
            i += 8;
        }
        while count - i >= 4 {
            acc = group::<4, false>(acc, blocks, i, &powers, mul);
            i += 4;
        }
        while i < count {
            acc = montgomery(acc ^ be(blocks, i), powers[0], mul);
            i += 1;
        }
        tag.data.project::<[u8; 16]>(0).write(acc.to_be_bytes());
    }
}

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[target_feature(enable = "aes")]
unsafe fn arm(tag: Slice<u8>, h: Slice<u8>, blocks: Slice<u8>) {
    folded::run::<true>(tag, h, blocks, |a, b| core::arch::aarch64::vmull_p64(a, b));
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq")]
unsafe fn x86(tag: Slice<u8>, h: Slice<u8>, blocks: Slice<u8>) {
    use core::arch::x86_64::*;
    folded::run::<false>(tag, h, blocks, |a, b| {
        let a = _mm_cvtsi64_si128(a as i64);
        let b = _mm_cvtsi64_si128(b as i64);
        let p = _mm_clmulepi64_si128::<0>(a, b);
        let mut bytes = [0u8; 16];
        // SAFETY: The local output array holds one complete, unaligned vector.
        unsafe { _mm_storeu_si128(bytes.as_mut_ptr().cast(), p) };
        u128::from_le_bytes(bytes)
    });
}

/// Returns false without changing the accumulator if hardware is unavailable.
/// The lowering checks the native accumulator and key extents before this call.
pub fn try_ghash_blocks(tag: Slice<u8>, h: Slice<u8>, blocks: Slice<u8>) -> bool {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if std::arch::is_aarch64_feature_detected!("aes")
        && std::arch::is_aarch64_feature_detected!("pmull")
    {
        // SAFETY: CPU has PMULL and checked BIR supplies initialized slices and writable tag.
        unsafe { arm(tag, h, blocks) };
        return true;
    }
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("pclmulqdq") {
        // SAFETY: CPU has PCLMULQDQ and checked BIR supplies initialized slices and writable tag.
        unsafe { x86(tag, h, blocks) };
        return true;
    }
    let _ = (tag, h, blocks);
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::P;

    fn slice(bytes: &mut [u8]) -> Slice<u8> {
        Slice {
            data: P::from_raw(bytes.as_mut_ptr()),
            len: bytes.len() as u64,
        }
    }

    // Straight-line reference for public fixtures, using the SP 800-38D bit order.
    fn reference_mul(x: u128, mut y: u128) -> u128 {
        let mut acc = 0;
        for i in (0..128).rev() {
            if (x >> i) & 1 != 0 {
                acc ^= y;
            }
            y = (y >> 1) ^ (0xe100_0000_0000_0000_0000_0000_0000_0000 & 0u128.wrapping_sub(y & 1));
        }
        acc
    }

    #[test]
    fn raw_and_precomputed_match_the_external_block_order() {
        let key = 0x66e9_4bd4_ef8a_2c3b_884c_fa59_ca34_2b2eu128;
        let initial = 0x1234_5678_9012_3456_1234_5678_9012_3456u128;
        let mut raw = key.to_be_bytes();
        let mut table = [0u8; 272];
        table[..16].copy_from_slice(&raw);
        let mut power = key;
        for entry in table[16..].chunks_exact_mut(16) {
            let hp = (power << 1)
                ^ (0xc200_0000_0000_0000_0000_0000_0000_0001 & 0u128.wrapping_sub(power >> 127));
            entry.copy_from_slice(&hp.to_le_bytes());
            power = reference_mul(power, key);
        }
        let mut data: [u8; 1041] = core::array::from_fn(|i| ((i * 97 + i / 13) % 251) as u8);
        for n in [0, 1, 3, 4, 7, 8, 15, 16, 17, 63, 64, 65] {
            let with_tail = &mut data[..n * 16 + 1];
            let expected = with_tail.chunks_exact(16).fold(initial, |tag, block| {
                reference_mul(tag ^ u128::from_be_bytes(block.try_into().unwrap()), key)
            });
            for key_bytes in [raw.as_mut_slice(), table.as_mut_slice()] {
                let mut tag = [0xa5u8; 17];
                tag[..16].copy_from_slice(&initial.to_be_bytes());
                let ran = try_ghash_blocks(slice(&mut tag), slice(key_bytes), slice(with_tail));
                #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
                assert!(ran);
                assert_eq!(
                    &tag[..16],
                    &if ran { expected } else { initial }.to_be_bytes()
                );
                assert_eq!(tag[16], 0xa5);
            }
        }
    }
}
