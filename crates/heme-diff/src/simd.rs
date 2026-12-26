//! Thirty-two bytes compared at once (Blood's `u8x32`), as two halves of the baseline vectors.
//! A comparison gives all-ones lanes, and `mask` reads them as bits (bit i = byte i).

#[cfg(target_arch = "aarch64")]
mod imp {
    use std::arch::aarch64::*;
    #[derive(Clone, Copy)]
    pub struct V32(uint8x16_t, uint8x16_t);

    macro_rules! pair {
        ($f:ident, $a:expr, $b:expr) => {
            // SAFETY: NEON is part of the aarch64 baseline.
            unsafe { V32($f($a.0, $b.0), $f($a.1, $b.1)) }
        };
    }

    impl V32 {
        #[inline(always)]
        pub fn load(b: &[u8; 32]) -> V32 {
            // SAFETY: NEON is part of the aarch64 baseline and `b` holds 32 readable bytes.
            unsafe { V32(vld1q_u8(b.as_ptr()), vld1q_u8(b.as_ptr().add(16))) }
        }
        #[inline(always)]
        pub fn store(self, b: &mut [u8; 32]) {
            // SAFETY: NEON is part of the aarch64 baseline and `b` holds 32 writable bytes.
            unsafe {
                vst1q_u8(b.as_mut_ptr(), self.0);
                vst1q_u8(b.as_mut_ptr().add(16), self.1);
            }
        }
        #[inline(always)]
        pub fn splat(b: u8) -> V32 {
            // SAFETY: NEON is part of the aarch64 baseline.
            unsafe { V32(vdupq_n_u8(b), vdupq_n_u8(b)) }
        }
        #[inline(always)]
        pub fn eq(self, o: V32) -> V32 {
            pair!(vceqq_u8, self, o)
        }
        #[inline(always)]
        pub fn or(self, o: V32) -> V32 {
            pair!(vorrq_u8, self, o)
        }
        #[inline(always)]
        pub fn and(self, o: V32) -> V32 {
            pair!(vandq_u8, self, o)
        }
        #[inline(always)]
        pub fn add(self, o: V32) -> V32 {
            pair!(vaddq_u8, self, o)
        }
        #[inline(always)]
        pub fn sub(self, o: V32) -> V32 {
            pair!(vsubq_u8, self, o)
        }
        /// Lanes `x` with `lo <= x <= hi`.
        #[inline(always)]
        pub fn range(self, lo: u8, hi: u8) -> V32 {
            pair!(vcleq_u8, self.sub(V32::splat(lo)), V32::splat(hi - lo))
        }
        #[inline(always)]
        pub fn mask(self) -> u32 {
            const BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
            // SAFETY: NEON is part of the aarch64 baseline and BITS holds 16 bytes.
            unsafe {
                let w = vld1q_u8(BITS.as_ptr());
                let q = vpaddq_u8(vandq_u8(self.0, w), vandq_u8(self.1, w));
                let q = vpaddq_u8(q, q);
                vgetq_lane_u32::<0>(vreinterpretq_u32_u8(vpaddq_u8(q, q)))
            }
        }
        /// Whether any lane is not zero.
        #[inline(always)]
        pub fn any(self) -> bool {
            // SAFETY: NEON is part of the aarch64 baseline.
            unsafe { vmaxvq_u8(vorrq_u8(self.0, self.1)) != 0 }
        }
        /// Whether every lane is all-ones.
        #[inline(always)]
        pub fn all(self) -> bool {
            // SAFETY: NEON is part of the aarch64 baseline.
            unsafe { vminvq_u8(vandq_u8(self.0, self.1)) == 0xff }
        }
        #[inline(always)]
        pub fn sum(self) -> usize {
            // SAFETY: NEON is part of the aarch64 baseline.
            unsafe { usize::from(vaddlvq_u8(self.0)) + usize::from(vaddlvq_u8(self.1)) }
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[allow(unused_unsafe)]
mod imp {
    use std::arch::x86_64::*;
    #[derive(Clone, Copy)]
    pub struct V32(__m128i, __m128i);

    macro_rules! pair {
        ($f:ident, $a:expr, $b:expr) => {
            // SAFETY: SSE2 is part of the x86-64 baseline.
            unsafe { V32($f($a.0, $b.0), $f($a.1, $b.1)) }
        };
    }

    impl V32 {
        #[inline(always)]
        pub fn load(b: &[u8; 32]) -> V32 {
            let p = b.as_ptr().cast::<__m128i>();
            // SAFETY: SSE2 is part of the x86-64 baseline and `b` holds 32 readable bytes.
            unsafe { V32(_mm_loadu_si128(p), _mm_loadu_si128(p.add(1))) }
        }
        #[inline(always)]
        pub fn store(self, b: &mut [u8; 32]) {
            let p = b.as_mut_ptr().cast::<__m128i>();
            // SAFETY: SSE2 is part of the x86-64 baseline and `b` holds 32 writable bytes.
            unsafe {
                _mm_storeu_si128(p, self.0);
                _mm_storeu_si128(p.add(1), self.1);
            }
        }
        #[inline(always)]
        pub fn splat(b: u8) -> V32 {
            // SAFETY: SSE2 is part of the x86-64 baseline.
            let v = unsafe { _mm_set1_epi8(b as i8) };
            V32(v, v)
        }
        #[inline(always)]
        pub fn eq(self, o: V32) -> V32 {
            pair!(_mm_cmpeq_epi8, self, o)
        }
        #[inline(always)]
        pub fn or(self, o: V32) -> V32 {
            pair!(_mm_or_si128, self, o)
        }
        #[inline(always)]
        pub fn and(self, o: V32) -> V32 {
            pair!(_mm_and_si128, self, o)
        }
        #[inline(always)]
        pub fn add(self, o: V32) -> V32 {
            pair!(_mm_add_epi8, self, o)
        }
        #[inline(always)]
        pub fn sub(self, o: V32) -> V32 {
            pair!(_mm_sub_epi8, self, o)
        }
        /// Lanes `x` with `lo <= x <= hi`.
        #[inline(always)]
        pub fn range(self, lo: u8, hi: u8) -> V32 {
            let d = self.sub(V32::splat(lo));
            pair!(_mm_min_epu8, d, V32::splat(hi - lo)).eq(d)
        }
        #[inline(always)]
        pub fn mask(self) -> u32 {
            // SAFETY: SSE2 is part of the x86-64 baseline.
            unsafe { _mm_movemask_epi8(self.0) as u32 | (_mm_movemask_epi8(self.1) as u32) << 16 }
        }
        /// Whether any lane is not zero.
        #[inline(always)]
        pub fn any(self) -> bool {
            self.eq(V32::splat(0)).mask() != u32::MAX
        }
        /// Whether every lane is all-ones.
        #[inline(always)]
        pub fn all(self) -> bool {
            self.mask() == u32::MAX
        }
        #[inline(always)]
        pub fn sum(self) -> usize {
            // SAFETY: SSE2 is part of the x86-64 baseline.
            unsafe {
                let z = _mm_setzero_si128();
                let s = _mm_add_epi64(_mm_sad_epu8(self.0, z), _mm_sad_epu8(self.1, z));
                (_mm_cvtsi128_si64(s) + _mm_cvtsi128_si64(_mm_unpackhi_epi64(s, s))) as usize
            }
        }
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod imp {
    #[derive(Clone, Copy)]
    pub struct V32([u8; 32]);

    fn lane(on: bool) -> u8 {
        if on { 255 } else { 0 }
    }

    impl V32 {
        fn pair(self, o: V32, f: impl Fn(u8, u8) -> u8) -> V32 {
            V32(std::array::from_fn(|i| f(self.0[i], o.0[i])))
        }
        pub fn load(b: &[u8; 32]) -> V32 {
            V32(*b)
        }
        pub fn store(self, b: &mut [u8; 32]) {
            *b = self.0;
        }
        pub fn splat(b: u8) -> V32 {
            V32([b; 32])
        }
        pub fn eq(self, o: V32) -> V32 {
            self.pair(o, |a, b| lane(a == b))
        }
        pub fn or(self, o: V32) -> V32 {
            self.pair(o, |a, b| a | b)
        }
        pub fn and(self, o: V32) -> V32 {
            self.pair(o, |a, b| a & b)
        }
        pub fn add(self, o: V32) -> V32 {
            self.pair(o, u8::wrapping_add)
        }
        pub fn sub(self, o: V32) -> V32 {
            self.pair(o, u8::wrapping_sub)
        }
        /// Lanes `x` with `lo <= x <= hi`.
        pub fn range(self, lo: u8, hi: u8) -> V32 {
            V32(self.0.map(|b| lane((lo..=hi).contains(&b))))
        }
        pub fn mask(self) -> u32 {
            (0..32).fold(0, |m, i| m | u32::from(self.0[i] >> 7) << i)
        }
        /// Whether any lane is not zero.
        pub fn any(self) -> bool {
            self.0 != [0; 32]
        }
        /// Whether every lane is all-ones.
        pub fn all(self) -> bool {
            self.0 == [255; 32]
        }
        pub fn sum(self) -> usize {
            self.0.iter().map(|b| usize::from(*b)).sum()
        }
    }
}

pub use imp::V32;

/// The 32 bytes at `at`, which have to be there.
#[inline(always)]
pub fn load(d: &[u8], at: usize) -> V32 {
    V32::load(d[at..at + 32].try_into().expect("a slice of 32"))
}

/// Overwrites the 32 bytes at `at`.
#[inline(always)]
pub fn store(d: &mut [u8], at: usize, v: V32) {
    v.store((&mut d[at..at + 32]).try_into().expect("a slice of 32"));
}

/// Lanes with ASCII letters in lower case.
#[inline(always)]
pub fn lower(v: V32) -> V32 {
    v.add(v.range(b'A', b'Z').and(V32::splat(0x20)))
}

/// Lanes of the 32 bytes at `i` and `j` that differ, as bits.
#[inline(always)]
pub fn differs(a: &[u8], i: usize, b: &[u8], j: usize) -> u32 {
    !load(a, i).eq(load(b, j)).mask()
}

#[inline(always)]
pub fn word(d: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(d[at..at + 8].try_into().expect("a slice of 8"))
}

#[inline(always)]
pub fn half(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().expect("a slice of 4"))
}

/// Equality without a call for the usual lengths of a line.
#[inline(always)]
pub fn same(a: &[u8], b: &[u8]) -> bool {
    let n = a.len();
    if n != b.len() {
        return false;
    }
    if n > 64 {
        return a == b;
    }
    if n > 32 {
        let x = load(a, 0).eq(load(b, 0));
        return x.and(load(a, n - 32).eq(load(b, n - 32))).all();
    }
    let x = |i: usize| word(a, i) ^ word(b, i);
    if n >= 8 {
        let d = x(0) | x(n - 8);
        if d != 0 || n <= 16 {
            return d == 0;
        }
        return x(8) | x(n - 16) == 0;
    }
    if n >= 4 {
        return (half(a, 0) ^ half(b, 0)) | (half(a, n - 4) ^ half(b, n - 4)) == 0;
    }
    n == 0 || (a[0] ^ b[0]) | (a[n / 2] ^ b[n / 2]) | (a[n - 1] ^ b[n - 1]) == 0
}

/// How many bytes agree at the start.
pub fn common_prefix(a: &[u8], b: &[u8]) -> usize {
    let n = a.len().min(b.len());
    let mut at = 0;
    while n - at >= 128 {
        let e = |i: usize| load(a, at + i).eq(load(b, at + i));
        if !e(0).and(e(32)).and(e(64).and(e(96))).all() {
            break;
        }
        at += 128;
    }
    while n - at >= 32 {
        let d = differs(a, at, b, at);
        if d != 0 {
            return at + d.trailing_zeros() as usize;
        }
        at += 32;
    }
    while at < n && a[at] == b[at] {
        at += 1;
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lanes_agree_with_a_byte_loop() {
        let b: [u8; 32] = std::array::from_fn(|i| (i * 37 + 11) as u8);
        let v = V32::load(&b);
        let bits =
            |f: &dyn Fn(u8) -> bool| (0..32).fold(0, |m: u32, i| m | u32::from(f(b[i])) << i);
        assert_eq!(v.range(0, 32).mask(), bits(&|b| b <= 32));
        assert_eq!(v.range(65, 200).mask(), bits(&|b| (65..=200).contains(&b)));
        assert_eq!(v.eq(V32::splat(b[7])).mask(), 1 << 7);
        assert_eq!(v.sum(), b.iter().map(|b| usize::from(*b)).sum());
        assert!(v.any() && !v.all() && v.eq(v).all() && !V32::splat(0).any());
        let mut low = [0; 32];
        lower(v).store(&mut low);
        assert_eq!(low, b.map(|b| b.to_ascii_lowercase()));
    }

    #[test]
    fn same_and_common_prefix_find_every_single_difference() {
        for n in 0..200 {
            let a: Vec<u8> = (0..n).map(|i| i as u8).collect();
            assert!(same(&a, &a));
            assert_eq!(common_prefix(&a, &a), n);
            for i in 0..n {
                let mut b = a.clone();
                b[i] ^= 1;
                assert!(!same(&a, &b), "{n} {i}");
                assert_eq!(common_prefix(&a, &b), i);
            }
        }
    }
}
