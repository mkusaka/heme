//! 64-byte blocks compared lane by lane, with the result read as a bit mask (bit i = byte i).

#[cfg(target_arch = "aarch64")]
mod imp {
    use std::arch::aarch64::*;
    #[derive(Clone, Copy)]
    pub struct Block([uint8x16_t; 4]);
    impl Block {
        #[inline(always)]
        pub fn load(b: &[u8; 64]) -> Block {
            // SAFETY: NEON is part of the aarch64 baseline and `b` holds 64 readable bytes.
            unsafe {
                let p = b.as_ptr();
                Block([
                    vld1q_u8(p),
                    vld1q_u8(p.add(16)),
                    vld1q_u8(p.add(32)),
                    vld1q_u8(p.add(48)),
                ])
            }
        }
        /// Lanes `x` with `lo <= x <= hi`, as all-ones lanes.
        #[inline(always)]
        pub fn range(self, lo: u8, hi: u8) -> Block {
            // SAFETY: NEON is part of the aarch64 baseline.
            Block(self.0.map(|v| unsafe {
                vcleq_u8(vsubq_u8(v, vdupq_n_u8(lo)), vdupq_n_u8(hi.wrapping_sub(lo)))
            }))
        }
        #[inline(always)]
        pub fn or(self, o: Block) -> Block {
            let f = |i: usize| {
                // SAFETY: NEON is part of the aarch64 baseline.
                unsafe { vorrq_u8(self.0[i], o.0[i]) }
            };
            Block([f(0), f(1), f(2), f(3)])
        }
        /// One bit per all-ones lane.
        #[inline(always)]
        pub fn mask(self) -> u64 {
            const BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
            // SAFETY: NEON is part of the aarch64 baseline and BITS holds 16 bytes.
            unsafe {
                let w = vld1q_u8(BITS.as_ptr());
                let v = self.0.map(|v| vandq_u8(v, w));
                let q = vpaddq_u8(vpaddq_u8(v[0], v[1]), vpaddq_u8(v[2], v[3]));
                vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(q, q)))
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
mod imp {
    use std::arch::x86_64::*;
    #[derive(Clone, Copy)]
    pub struct Block([__m128i; 4]);
    impl Block {
        #[inline(always)]
        pub fn load(b: &[u8; 64]) -> Block {
            // SAFETY: SSE2 is part of the x86-64 baseline and `b` holds 64 readable bytes.
            unsafe {
                let p = b.as_ptr().cast::<__m128i>();
                Block([
                    _mm_loadu_si128(p),
                    _mm_loadu_si128(p.add(1)),
                    _mm_loadu_si128(p.add(2)),
                    _mm_loadu_si128(p.add(3)),
                ])
            }
        }
        /// Lanes `x` with `lo <= x <= hi`, as all-ones lanes.
        #[inline(always)]
        #[allow(unused_unsafe)]
        pub fn range(self, lo: u8, hi: u8) -> Block {
            // SAFETY: SSE2 is part of the x86-64 baseline.
            Block(self.0.map(|v| unsafe {
                let d = _mm_sub_epi8(v, _mm_set1_epi8(lo as i8));
                _mm_cmpeq_epi8(_mm_min_epu8(d, _mm_set1_epi8(hi.wrapping_sub(lo) as i8)), d)
            }))
        }
        #[inline(always)]
        #[allow(unused_unsafe)]
        pub fn or(self, o: Block) -> Block {
            let f = |i: usize| {
                // SAFETY: SSE2 is part of the x86-64 baseline.
                unsafe { _mm_or_si128(self.0[i], o.0[i]) }
            };
            Block([f(0), f(1), f(2), f(3)])
        }
        /// One bit per all-ones lane.
        #[inline(always)]
        #[allow(unused_unsafe)]
        pub fn mask(self) -> u64 {
            let f = |i: usize| {
                // SAFETY: SSE2 is part of the x86-64 baseline.
                unsafe { u64::from(_mm_movemask_epi8(self.0[i]) as u32) << (16 * i) }
            };
            f(0) | f(1) | f(2) | f(3)
        }
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod imp {
    #[derive(Clone, Copy)]
    pub struct Block([u8; 64]);
    impl Block {
        pub fn load(b: &[u8; 64]) -> Block {
            Block(*b)
        }
        pub fn range(self, lo: u8, hi: u8) -> Block {
            Block(self.0.map(|b| if (lo..=hi).contains(&b) { 255 } else { 0 }))
        }
        pub fn or(self, o: Block) -> Block {
            Block(std::array::from_fn(|i| self.0[i] | o.0[i]))
        }
        pub fn mask(self) -> u64 {
            (0..64).fold(0, |m, i| m | (u64::from(self.0[i] & 1) << i))
        }
    }
}

pub use imp::Block;

#[cfg(test)]
mod tests {
    use super::Block;

    #[test]
    fn masks_match_a_byte_loop() {
        for seed in 0..=255u8 {
            let b: [u8; 64] =
                std::array::from_fn(|i| seed.wrapping_mul(31) ^ (i as u8).wrapping_mul(7));
            for (lo, hi) in [(0, 255), (9, 13), (32, 32), (127, 160), (194, 244)] {
                let want =
                    (0..64).fold(0u64, |m, i| m | (u64::from((lo..=hi).contains(&b[i])) << i));
                let v = Block::load(&b);
                assert_eq!(v.range(lo, hi).mask(), want);
                assert_eq!(v.range(lo, hi).or(v.range(5, 5)).mask() & want, want);
            }
        }
    }
}
