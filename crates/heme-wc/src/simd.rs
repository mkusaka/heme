//! Blocks of 64 bytes compared lane by lane (Blood's pairs of `u8x32`). A comparison gives
//! all-ones lanes, and `mask` reads them as bits (bit i = byte i).

#[cfg(target_arch = "aarch64")]
mod imp {
    use std::arch::aarch64::*;
    #[derive(Clone, Copy)]
    pub struct Block([uint8x16_t; 4]);

    /// Applies an intrinsic to each quarter.
    macro_rules! each {
        ($v:ident => $e:expr; $of:expr) => {
            // SAFETY: NEON is part of the aarch64 baseline.
            Block($of.0.map(|$v| unsafe { $e }))
        };
    }
    macro_rules! pair {
        ($f:ident, $a:expr, $b:expr) => {{
            let (a, b) = ($a.0, $b.0);
            // SAFETY: NEON is part of the aarch64 baseline.
            unsafe {
                Block([
                    $f(a[0], b[0]),
                    $f(a[1], b[1]),
                    $f(a[2], b[2]),
                    $f(a[3], b[3]),
                ])
            }
        }};
    }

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
        #[inline(always)]
        pub fn splat(b: u8) -> Block {
            // SAFETY: NEON is part of the aarch64 baseline.
            Block([unsafe { vdupq_n_u8(b) }; 4])
        }
        /// Lanes `x` with `lo <= x <= hi`.
        #[inline(always)]
        pub fn range(self, lo: u8, hi: u8) -> Block {
            each!(v => vcleq_u8(vsubq_u8(v, vdupq_n_u8(lo)), vdupq_n_u8(hi - lo)); self)
        }
        #[inline(always)]
        pub fn eq(self, o: Block) -> Block {
            pair!(vceqq_u8, self, o)
        }
        #[inline(always)]
        pub fn or(self, o: Block) -> Block {
            pair!(vorrq_u8, self, o)
        }
        #[inline(always)]
        pub fn and(self, o: Block) -> Block {
            pair!(vandq_u8, self, o)
        }
        #[inline(always)]
        pub fn xor(self, o: Block) -> Block {
            pair!(veorq_u8, self, o)
        }
        #[inline(always)]
        pub fn add(self, o: Block) -> Block {
            pair!(vaddq_u8, self, o)
        }
        /// Zero where the difference would be negative.
        #[inline(always)]
        pub fn minus(self, b: u8) -> Block {
            each!(v => vqsubq_u8(v, vdupq_n_u8(b)); self)
        }
        /// Lanes with any of `bits`.
        #[inline(always)]
        pub fn has(self, bits: u8) -> Block {
            each!(v => vtstq_u8(v, vdupq_n_u8(bits)); self)
        }
        /// Looks up the high nibble of each lane.
        #[inline(always)]
        pub fn high(self, table: &[u8; 16]) -> Block {
            // SAFETY: NEON is part of the aarch64 baseline and the table holds 16 bytes.
            let t = unsafe { vld1q_u8(table.as_ptr()) };
            each!(v => vqtbl1q_u8(t, vshrq_n_u8::<4>(v)); self)
        }
        /// Looks up the low nibble of each lane.
        #[inline(always)]
        pub fn low(self, table: &[u8; 16]) -> Block {
            // SAFETY: NEON is part of the aarch64 baseline and the table holds 16 bytes.
            let t = unsafe { vld1q_u8(table.as_ptr()) };
            each!(v => vqtbl1q_u8(t, vandq_u8(v, vdupq_n_u8(15))); self)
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
        /// Whether any lane has its highest bit set.
        #[inline(always)]
        pub fn any_high(self) -> bool {
            let v = self.0;
            // SAFETY: NEON is part of the aarch64 baseline.
            unsafe {
                let all = vorrq_u8(vorrq_u8(v[0], v[1]), vorrq_u8(v[2], v[3]));
                vmaxvq_u8(all) >= 0x80
            }
        }
        /// Whether all lanes are all-ones.
        #[inline(always)]
        pub fn all(self) -> bool {
            let v = self.0;
            // SAFETY: NEON is part of the aarch64 baseline.
            unsafe {
                let all = vandq_u8(vandq_u8(v[0], v[1]), vandq_u8(v[2], v[3]));
                vminvq_u8(all) == 0xff
            }
        }
        #[inline(always)]
        pub fn sum(self) -> u64 {
            // SAFETY: NEON is part of the aarch64 baseline.
            self.0
                .iter()
                .map(|v| u64::from(unsafe { vaddlvq_u8(*v) }))
                .sum()
        }
    }
}

/// These functions are only called, and inlined, inside `count::scan_avx2`.
#[cfg(target_arch = "x86_64")]
mod imp {
    use std::arch::x86_64::*;
    #[derive(Clone, Copy)]
    pub struct Block([__m256i; 2]);

    macro_rules! each {
        ($v:ident => $e:expr; $of:expr) => {
            // SAFETY: the caller made sure of AVX2.
            Block($of.0.map(|$v| unsafe { $e }))
        };
    }
    macro_rules! pair {
        ($f:ident, $a:expr, $b:expr) => {{
            let (a, b) = ($a.0, $b.0);
            // SAFETY: the caller made sure of AVX2.
            unsafe { Block([$f(a[0], b[0]), $f(a[1], b[1])]) }
        }};
    }

    impl Block {
        #[inline(always)]
        pub fn load(b: &[u8; 64]) -> Block {
            let p = b.as_ptr().cast::<__m256i>();
            // SAFETY: the caller made sure of AVX2, and `b` holds 64 readable bytes.
            unsafe { Block([_mm256_loadu_si256(p), _mm256_loadu_si256(p.add(1))]) }
        }
        #[inline(always)]
        pub fn splat(b: u8) -> Block {
            // SAFETY: the caller made sure of AVX2.
            Block([unsafe { _mm256_set1_epi8(b as i8) }; 2])
        }
        #[inline(always)]
        fn table(table: &[u8; 16]) -> __m256i {
            // SAFETY: the caller made sure of AVX2, and the table holds 16 bytes.
            unsafe { _mm256_broadcastsi128_si256(_mm_loadu_si128(table.as_ptr().cast())) }
        }
        /// Lanes `x` with `lo <= x <= hi`.
        #[inline(always)]
        pub fn range(self, lo: u8, hi: u8) -> Block {
            each!(v => {
                let d = _mm256_sub_epi8(v, _mm256_set1_epi8(lo as i8));
                _mm256_cmpeq_epi8(_mm256_min_epu8(d, _mm256_set1_epi8((hi - lo) as i8)), d)
            }; self)
        }
        #[inline(always)]
        pub fn eq(self, o: Block) -> Block {
            pair!(_mm256_cmpeq_epi8, self, o)
        }
        #[inline(always)]
        pub fn or(self, o: Block) -> Block {
            pair!(_mm256_or_si256, self, o)
        }
        #[inline(always)]
        pub fn and(self, o: Block) -> Block {
            pair!(_mm256_and_si256, self, o)
        }
        #[inline(always)]
        pub fn xor(self, o: Block) -> Block {
            pair!(_mm256_xor_si256, self, o)
        }
        #[inline(always)]
        pub fn add(self, o: Block) -> Block {
            pair!(_mm256_add_epi8, self, o)
        }
        /// Zero where the difference would be negative.
        #[inline(always)]
        pub fn minus(self, b: u8) -> Block {
            each!(v => _mm256_subs_epu8(v, _mm256_set1_epi8(b as i8)); self)
        }
        /// Lanes with any of `bits`.
        #[inline(always)]
        pub fn has(self, bits: u8) -> Block {
            each!(v => {
                let none = _mm256_cmpeq_epi8(
                    _mm256_and_si256(v, _mm256_set1_epi8(bits as i8)),
                    _mm256_setzero_si256(),
                );
                _mm256_xor_si256(none, _mm256_set1_epi8(-1))
            }; self)
        }
        /// Looks up the high nibble of each lane.
        #[inline(always)]
        pub fn high(self, table: &[u8; 16]) -> Block {
            let t = Block::table(table);
            each!(v => {
                let n = _mm256_and_si256(_mm256_srli_epi16::<4>(v), _mm256_set1_epi8(15));
                _mm256_shuffle_epi8(t, n)
            }; self)
        }
        /// Looks up the low nibble of each lane.
        #[inline(always)]
        pub fn low(self, table: &[u8; 16]) -> Block {
            let t = Block::table(table);
            each!(v => _mm256_shuffle_epi8(t, _mm256_and_si256(v, _mm256_set1_epi8(15))); self)
        }
        /// One bit per all-ones lane.
        #[inline(always)]
        pub fn mask(self) -> u64 {
            // SAFETY: the caller made sure of AVX2.
            let m = self
                .0
                .map(|v| u64::from(unsafe { _mm256_movemask_epi8(v) } as u32));
            m[0] | m[1] << 32
        }
        /// Whether any lane has its highest bit set.
        #[inline(always)]
        pub fn any_high(self) -> bool {
            self.mask() != 0
        }
        /// Whether all lanes are all-ones.
        #[inline(always)]
        pub fn all(self) -> bool {
            self.mask() == u64::MAX
        }
        #[inline(always)]
        pub fn sum(self) -> u64 {
            let mut lanes = [0u64; 4];
            // SAFETY: the caller made sure of AVX2, and `lanes` has room for 32 bytes.
            unsafe {
                let zero = _mm256_setzero_si256();
                let s = self.0.map(|v| _mm256_sad_epu8(v, zero));
                _mm256_storeu_si256(lanes.as_mut_ptr().cast(), _mm256_add_epi64(s[0], s[1]));
            }
            lanes.iter().sum()
        }
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod imp {
    #[derive(Clone, Copy)]
    pub struct Block([u8; 64]);
    impl Block {
        fn each(self, f: impl Fn(u8) -> u8) -> Block {
            Block(self.0.map(f))
        }
        fn pair(self, o: Block, f: impl Fn(u8, u8) -> u8) -> Block {
            Block(std::array::from_fn(|i| f(self.0[i], o.0[i])))
        }
        pub fn load(b: &[u8; 64]) -> Block {
            Block(*b)
        }
        pub fn splat(b: u8) -> Block {
            Block([b; 64])
        }
        /// Lanes `x` with `lo <= x <= hi`.
        pub fn range(self, lo: u8, hi: u8) -> Block {
            self.each(|b| if (lo..=hi).contains(&b) { 255 } else { 0 })
        }
        pub fn eq(self, o: Block) -> Block {
            self.pair(o, |a, b| if a == b { 255 } else { 0 })
        }
        pub fn or(self, o: Block) -> Block {
            self.pair(o, |a, b| a | b)
        }
        pub fn and(self, o: Block) -> Block {
            self.pair(o, |a, b| a & b)
        }
        pub fn xor(self, o: Block) -> Block {
            self.pair(o, |a, b| a ^ b)
        }
        pub fn add(self, o: Block) -> Block {
            self.pair(o, u8::wrapping_add)
        }
        /// Zero where the difference would be negative.
        pub fn minus(self, b: u8) -> Block {
            self.each(|a| a.saturating_sub(b))
        }
        /// Lanes with any of `bits`.
        pub fn has(self, bits: u8) -> Block {
            self.each(|a| if a & bits != 0 { 255 } else { 0 })
        }
        /// Looks up the high nibble of each lane.
        pub fn high(self, table: &[u8; 16]) -> Block {
            self.each(|a| table[usize::from(a >> 4)])
        }
        /// Looks up the low nibble of each lane.
        pub fn low(self, table: &[u8; 16]) -> Block {
            self.each(|a| table[usize::from(a & 15)])
        }
        /// One bit per all-ones lane.
        pub fn mask(self) -> u64 {
            (0..64).fold(0, |m, i| m | (u64::from(self.0[i] >> 7) << i))
        }
        /// Whether any lane has its highest bit set.
        pub fn any_high(self) -> bool {
            self.mask() != 0
        }
        /// Whether all lanes are all-ones.
        pub fn all(self) -> bool {
            self.mask() == u64::MAX
        }
        pub fn sum(self) -> u64 {
            self.0.iter().map(|b| u64::from(*b)).sum()
        }
    }
}

pub use imp::Block;

/// The 64 bytes at `at`, which have to be there.
#[inline(always)]
pub fn load(d: &[u8], at: usize) -> Block {
    Block::load(d[at..at + 64].try_into().expect("a slice of 64"))
}

impl Block {
    #[inline(always)]
    pub fn is(self, b: u8) -> Block {
        self.eq(Block::splat(b))
    }
    /// Lanes that are not zero.
    #[inline(always)]
    pub fn set(self) -> Block {
        self.has(0xff)
    }
}
