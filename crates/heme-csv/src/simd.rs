//! 64-byte blocks compared at once: bit `i` of a mask describes `block[i]`.

#[cfg(target_arch = "aarch64")]
mod arch {
    use std::arch::aarch64::*;

    #[derive(Clone, Copy)]
    pub struct Lanes([uint8x16_t; 4]);

    #[inline(always)]
    pub fn load(block: &[u8; 64]) -> Lanes {
        let p = block.as_ptr();
        // SAFETY: NEON is part of the aarch64 baseline, and the loads cover
        // exactly the 64 bytes of `block`.
        unsafe {
            Lanes([
                vld1q_u8(p),
                vld1q_u8(p.add(16)),
                vld1q_u8(p.add(32)),
                vld1q_u8(p.add(48)),
            ])
        }
    }

    impl Lanes {
        #[inline(always)]
        pub fn eq(self, needle: u8) -> u64 {
            const BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
            // SAFETY: NEON is part of the aarch64 baseline, and the only load
            // reads the 16 bytes of `BITS`.
            unsafe {
                let bits = vld1q_u8(BITS.as_ptr());
                let n = vdupq_n_u8(needle);
                let lane = |i: usize| vandq_u8(vceqq_u8(self.0[i], n), bits);
                let lo = vpaddq_u8(lane(0), lane(1));
                let hi = vpaddq_u8(lane(2), lane(3));
                let all = vpaddq_u8(lo, hi);
                vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(all, all)))
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
mod arch {
    use std::arch::x86_64::*;

    #[derive(Clone, Copy)]
    pub struct Lanes([__m128i; 4]);

    #[inline(always)]
    pub fn load(block: &[u8; 64]) -> Lanes {
        let p = block.as_ptr();
        // SAFETY: SSE2 is part of the x86-64 baseline, and the unaligned loads
        // cover exactly the 64 bytes of `block`.
        unsafe {
            Lanes([
                _mm_loadu_si128(p.cast()),
                _mm_loadu_si128(p.add(16).cast()),
                _mm_loadu_si128(p.add(32).cast()),
                _mm_loadu_si128(p.add(48).cast()),
            ])
        }
    }

    impl Lanes {
        #[inline(always)]
        pub fn eq(self, needle: u8) -> u64 {
            // SAFETY: SSE2 is part of the x86-64 baseline; nothing is dereferenced.
            unsafe {
                let n = _mm_set1_epi8(needle as i8);
                let lane = |i: usize| {
                    let m = _mm_movemask_epi8(_mm_cmpeq_epi8(self.0[i], n));
                    u64::from(m as u32) << (i * 16)
                };
                lane(0) | lane(1) | lane(2) | lane(3)
            }
        }
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod arch {
    #[derive(Clone, Copy)]
    pub struct Lanes([u8; 64]);

    #[inline(always)]
    pub fn load(block: &[u8; 64]) -> Lanes {
        Lanes(*block)
    }

    impl Lanes {
        #[inline(always)]
        pub fn eq(self, needle: u8) -> u64 {
            self.0
                .iter()
                .enumerate()
                .fold(0, |m, (i, &b)| m | (u64::from(b == needle) << i))
        }
    }
}

pub use arch::load;

/// Bit `i` of the result is the parity of bits `0..=i` of `x`.
#[inline(always)]
pub fn prefix_xor(mut x: u64) -> u64 {
    for shift in [1, 2, 4, 8, 16, 32] {
        x ^= x << shift;
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_find_every_needle() {
        let block: [u8; 64] = std::array::from_fn(|i| b",\"\n\rxy"[i * 7 % 6]);
        for needle in *b",\"\n\rz" {
            let mask = load(&block).eq(needle);
            for (i, b) in block.iter().enumerate() {
                assert_eq!(mask >> i & 1 == 1, *b == needle);
            }
        }
    }

    #[test]
    fn prefix_xor_is_a_running_parity() {
        let x = 0x8000_1234_5678_9ABD;
        let mut parity = 0;
        for i in 0..64 {
            parity ^= x >> i & 1;
            assert_eq!(prefix_xor(x) >> i & 1, parity);
        }
    }
}
