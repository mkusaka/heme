//! Byte comparisons on 32 and 64 byte blocks: bit `i` of a mask describes `block[i]`.

#[cfg(target_arch = "aarch64")]
mod arch {
    use std::arch::aarch64::*;

    const BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];

    /// Loads two lanes.
    #[inline(always)]
    fn load(block: &[u8; 32]) -> [uint8x16_t; 2] {
        // SAFETY: NEON is part of the aarch64 baseline, and the loads cover
        // exactly the 32 bytes of `block`.
        unsafe { [vld1q_u8(block.as_ptr()), vld1q_u8(block.as_ptr().add(16))] }
    }

    #[inline(always)]
    pub fn eq32(block: &[u8; 32], needle: u8) -> u32 {
        let v = load(block);
        // SAFETY: NEON is part of the aarch64 baseline; the load reads `BITS`.
        unsafe {
            let (n, bits) = (vdupq_n_u8(needle), vld1q_u8(BITS.as_ptr()));
            let lane = |v| vandq_u8(vceqq_u8(v, n), bits);
            let m = vpaddq_u8(lane(v[0]), lane(v[1]));
            let m = vpaddq_u8(m, m);
            vgetq_lane_u32::<0>(vreinterpretq_u32_u8(vpaddq_u8(m, m)))
        }
    }

    #[inline(always)]
    pub fn blank32(block: &[u8; 32]) -> u32 {
        let v = load(block);
        // SAFETY: NEON is part of the aarch64 baseline; the load reads `BITS`.
        unsafe {
            let bits = vld1q_u8(BITS.as_ptr());
            let lane = |v| {
                let space = vceqq_u8(v, vdupq_n_u8(b' '));
                // Tab and newline are adjacent.
                let low = vcleq_u8(vsubq_u8(v, vdupq_n_u8(b'\t')), vdupq_n_u8(1));
                vandq_u8(vorrq_u8(space, low), bits)
            };
            let m = vpaddq_u8(lane(v[0]), lane(v[1]));
            let m = vpaddq_u8(m, m);
            vgetq_lane_u32::<0>(vreinterpretq_u32_u8(vpaddq_u8(m, m)))
        }
    }

    #[inline(always)]
    pub fn dictionary32(block: &[u8; 32]) -> u32 {
        let v = load(block);
        // SAFETY: NEON is part of the aarch64 baseline; the load reads `BITS`.
        unsafe {
            let bits = vld1q_u8(BITS.as_ptr());
            let within = |v, first, n| vcltq_u8(vsubq_u8(v, vdupq_n_u8(first)), vdupq_n_u8(n));
            let lane = |v| {
                let letter = within(vorrq_u8(v, vdupq_n_u8(0x20)), b'a', 26);
                let blank = vorrq_u8(vceqq_u8(v, vdupq_n_u8(b' ')), within(v, b'\t', 2));
                vandq_u8(vorrq_u8(vorrq_u8(letter, within(v, b'0', 10)), blank), bits)
            };
            let m = vpaddq_u8(lane(v[0]), lane(v[1]));
            let m = vpaddq_u8(m, m);
            vgetq_lane_u32::<0>(vreinterpretq_u32_u8(vpaddq_u8(m, m)))
        }
    }

    #[derive(Clone, Copy)]
    pub struct Block([uint8x16_t; 4]);

    impl Block {
        #[inline(always)]
        pub fn load(block: &[u8; 64]) -> Block {
            let p = block.as_ptr();
            // SAFETY: NEON is part of the aarch64 baseline, and the loads cover
            // exactly the 64 bytes of `block`.
            unsafe {
                Block([
                    vld1q_u8(p),
                    vld1q_u8(p.add(16)),
                    vld1q_u8(p.add(32)),
                    vld1q_u8(p.add(48)),
                ])
            }
        }

        #[inline(always)]
        pub fn eq(self, needle: u8) -> u64 {
            // SAFETY: NEON is part of the aarch64 baseline; the load reads `BITS`.
            unsafe {
                let (n, bits) = (vdupq_n_u8(needle), vld1q_u8(BITS.as_ptr()));
                let lane = |i: usize| vandq_u8(vceqq_u8(self.0[i], n), bits);
                let (lo, hi) = (vpaddq_u8(lane(0), lane(1)), vpaddq_u8(lane(2), lane(3)));
                let m = vpaddq_u8(lo, hi);
                vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(m, m)))
            }
        }
    }

    /// The smallest byte of each lane seen so far.
    #[derive(Clone, Copy)]
    pub struct LaneMin(uint8x16_t);

    impl LaneMin {
        pub fn new() -> LaneMin {
            // SAFETY: NEON is part of the aarch64 baseline.
            LaneMin(unsafe { vdupq_n_u8(255) })
        }

        #[inline(always)]
        pub fn add(&mut self, b: Block) {
            // SAFETY: NEON is part of the aarch64 baseline.
            self.0 = unsafe {
                let m = vminq_u8(vminq_u8(b.0[0], b.0[1]), vminq_u8(b.0[2], b.0[3]));
                vminq_u8(self.0, m)
            };
        }

        pub fn has_zero(self) -> bool {
            // SAFETY: NEON is part of the aarch64 baseline.
            unsafe { vminvq_u8(self.0) == 0 }
        }
    }
}

#[cfg(target_arch = "x86_64")]
mod arch {
    use std::arch::x86_64::*;

    #[inline(always)]
    fn load(block: &[u8; 32]) -> [__m128i; 2] {
        let p = block.as_ptr();
        // SAFETY: SSE2 is part of the x86-64 baseline, and the unaligned loads
        // cover exactly the 32 bytes of `block`.
        unsafe { [_mm_loadu_si128(p.cast()), _mm_loadu_si128(p.add(16).cast())] }
    }

    #[inline(always)]
    pub fn eq32(block: &[u8; 32], needle: u8) -> u32 {
        let v = load(block);
        // SAFETY: SSE2 is part of the x86-64 baseline.
        unsafe {
            let n = _mm_set1_epi8(needle as i8);
            let lane = |v| _mm_movemask_epi8(_mm_cmpeq_epi8(v, n)) as u32;
            lane(v[0]) | lane(v[1]) << 16
        }
    }

    #[inline(always)]
    pub fn blank32(block: &[u8; 32]) -> u32 {
        eq32(block, b' ') | eq32(block, b'\t') | eq32(block, b'\n')
    }

    #[inline(always)]
    pub fn dictionary32(block: &[u8; 32]) -> u32 {
        let v = load(block);
        // SAFETY: SSE2 is part of the x86-64 baseline.
        let plain = unsafe {
            let within = |v, first: u8, n: u8| {
                let at = _mm_sub_epi8(v, _mm_set1_epi8(first as i8));
                _mm_cmpeq_epi8(_mm_min_epu8(at, _mm_set1_epi8(n as i8 - 1)), at)
            };
            let lane = |v| {
                let letter = within(_mm_or_si128(v, _mm_set1_epi8(0x20)), b'a', 26);
                _mm_movemask_epi8(_mm_or_si128(letter, within(v, b'0', 10))) as u32
            };
            lane(v[0]) | lane(v[1]) << 16
        };
        plain | blank32(block)
    }

    #[derive(Clone, Copy)]
    pub struct Block([__m128i; 4]);

    impl Block {
        #[inline(always)]
        pub fn load(block: &[u8; 64]) -> Block {
            let p = block.as_ptr();
            // SAFETY: SSE2 is part of the x86-64 baseline, and the unaligned
            // loads cover exactly the 64 bytes of `block`.
            unsafe {
                Block([
                    _mm_loadu_si128(p.cast()),
                    _mm_loadu_si128(p.add(16).cast()),
                    _mm_loadu_si128(p.add(32).cast()),
                    _mm_loadu_si128(p.add(48).cast()),
                ])
            }
        }

        #[inline(always)]
        pub fn eq(self, needle: u8) -> u64 {
            // SAFETY: SSE2 is part of the x86-64 baseline.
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

    /// The smallest byte of each lane seen so far.
    #[derive(Clone, Copy)]
    pub struct LaneMin(__m128i);

    impl LaneMin {
        pub fn new() -> LaneMin {
            // SAFETY: SSE2 is part of the x86-64 baseline.
            LaneMin(unsafe { _mm_set1_epi8(-1) })
        }

        #[inline(always)]
        pub fn add(&mut self, b: Block) {
            // SAFETY: SSE2 is part of the x86-64 baseline.
            self.0 = unsafe {
                let m = _mm_min_epu8(_mm_min_epu8(b.0[0], b.0[1]), _mm_min_epu8(b.0[2], b.0[3]));
                _mm_min_epu8(self.0, m)
            };
        }

        pub fn has_zero(self) -> bool {
            // SAFETY: SSE2 is part of the x86-64 baseline.
            unsafe { _mm_movemask_epi8(_mm_cmpeq_epi8(self.0, _mm_setzero_si128())) != 0 }
        }
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod arch {
    fn mask(block: &[u8], hit: impl Fn(u8) -> bool) -> u64 {
        let bits = block.iter().enumerate();
        bits.fold(0, |m, (i, b)| m | (u64::from(hit(*b)) << i))
    }

    pub fn eq32(block: &[u8; 32], needle: u8) -> u32 {
        mask(block, |b| b == needle) as u32
    }

    pub fn blank32(block: &[u8; 32]) -> u32 {
        mask(block, |b| matches!(b, b' ' | b'\t' | b'\n')) as u32
    }

    pub fn dictionary32(block: &[u8; 32]) -> u32 {
        let hit = |b: u8| matches!(b, b' ' | b'\t' | b'\n') || b.is_ascii_alphanumeric();
        mask(block, hit) as u32
    }

    #[derive(Clone, Copy)]
    pub struct Block([u8; 64]);

    impl Block {
        pub fn load(block: &[u8; 64]) -> Block {
            Block(*block)
        }

        pub fn eq(self, needle: u8) -> u64 {
            mask(&self.0, |b| b == needle)
        }
    }

    /// The smallest byte seen so far.
    #[derive(Clone, Copy)]
    pub struct LaneMin(u8);

    impl LaneMin {
        pub fn new() -> LaneMin {
            LaneMin(255)
        }

        pub fn add(&mut self, b: Block) {
            self.0 = b.0.iter().fold(self.0, |m, b| m.min(*b));
        }

        pub fn has_zero(self) -> bool {
            self.0 == 0
        }
    }
}

pub use arch::{Block, LaneMin, blank32, dictionary32, eq32};

/// The first `needle` in `data[lo..hi]`, or `hi`.
#[inline]
pub fn find(data: &[u8], lo: usize, hi: usize, needle: u8) -> usize {
    if lo >= hi {
        return hi;
    }
    if let Some(block) = data[lo..].first_chunk::<32>() {
        let mask = eq32(block, needle);
        if mask != 0 {
            return hi.min(lo + mask.trailing_zeros() as usize);
        }
        if hi - lo <= 32 {
            return hi;
        }
    }
    memchr::memchr(needle, &data[lo..hi]).map_or(hi, |i| lo + i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_match_a_scalar_search() {
        let data: [u8; 64] = std::array::from_fn(|i| b" \t\n\0a,\x0b\x08"[i * 5 % 8]);
        let scalar = |s: &[u8], f: &dyn Fn(u8) -> bool| {
            (0..s.len()).fold(0u64, |m, i| m | (u64::from(f(s[i])) << i))
        };
        let half = data.first_chunk::<32>().unwrap();
        for n in *b" \t\n\0a,z" {
            assert_eq!(Block::load(&data).eq(n), scalar(&data, &|b| b == n));
            assert_eq!(u64::from(eq32(half, n)), scalar(half, &|b| b == n));
        }
        let blank = scalar(half, &|b| matches!(b, b' ' | b'\t' | b'\n'));
        assert_eq!(u64::from(blank32(half)), blank);
        let mut min = LaneMin::new();
        min.add(Block::load(&[1; 64]));
        assert!(!min.has_zero());
        min.add(Block::load(&data));
        assert!(min.has_zero());
    }

    #[test]
    fn dictionary_masks_cover_every_byte() {
        for start in (0..=255u8).step_by(32) {
            let block: [u8; 32] = std::array::from_fn(|i| start + i as u8);
            let kept = |b: u8| matches!(b, b' ' | b'\t' | b'\n') || b.is_ascii_alphanumeric();
            let want = (0..32).fold(0, |m, i| m | (u32::from(kept(block[i])) << i));
            assert_eq!(dictionary32(&block), want, "from {start}");
        }
    }

    #[test]
    fn find_agrees_with_a_scalar_search() {
        let data: Vec<u8> = (0..300u32).map(|i| (i * 7 % 101) as u8).collect();
        for lo in [0, 5, 100, 250, 299] {
            for hi in [lo, lo + 1, lo + 30, 280, 300] {
                let (lo, hi) = (lo.min(hi), hi.min(300));
                let want = (lo..hi).find(|&i| data[i] == 3).unwrap_or(hi);
                assert_eq!(find(&data, lo, hi, 3), want);
            }
        }
    }
}
