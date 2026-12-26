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
        /// Two vectors of 16 bytes.
        #[inline(always)]
        pub fn halves(a: &[u8; 16], b: &[u8; 16]) -> V32 {
            // SAFETY: NEON is part of the aarch64 baseline and both hold 16 readable bytes.
            unsafe { V32(vld1q_u8(a.as_ptr()), vld1q_u8(b.as_ptr())) }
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
        /// Two vectors of 16 bytes.
        #[inline(always)]
        pub fn halves(a: &[u8; 16], b: &[u8; 16]) -> V32 {
            // SAFETY: SSE2 is part of the x86-64 baseline and both hold 16 readable bytes.
            unsafe {
                V32(
                    _mm_loadu_si128(a.as_ptr().cast()),
                    _mm_loadu_si128(b.as_ptr().cast()),
                )
            }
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
        /// Two vectors of 16 bytes.
        pub fn halves(a: &[u8; 16], b: &[u8; 16]) -> V32 {
            V32(std::array::from_fn(
                |i| if i < 16 { a[i] } else { b[i - 16] },
            ))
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

/// Eight signed 16-bit lanes for the rows of an alignment.
#[cfg(target_arch = "aarch64")]
mod rows {
    use std::arch::aarch64::*;
    #[derive(Clone, Copy)]
    pub struct I16(int16x8_t);

    macro_rules! neon {
        ($e:expr) => {
            // SAFETY: NEON is part of the aarch64 baseline.
            I16(unsafe { $e })
        };
    }

    impl I16 {
        #[inline(always)]
        pub fn load(w: &[i16; 8]) -> I16 {
            // SAFETY: NEON is part of the aarch64 baseline and `w` holds eight lanes.
            I16(unsafe { vld1q_s16(w.as_ptr()) })
        }
        #[inline(always)]
        pub fn store(self, w: &mut [i16; 8]) {
            // SAFETY: NEON is part of the aarch64 baseline and `w` holds eight lanes.
            unsafe { vst1q_s16(w.as_mut_ptr(), self.0) }
        }
        #[inline(always)]
        pub fn splat(v: i16) -> I16 {
            neon!(vdupq_n_s16(v))
        }
        #[inline(always)]
        pub fn widen(b: &[u8; 8]) -> I16 {
            // SAFETY: NEON is part of the aarch64 baseline and `b` holds eight bytes.
            I16(unsafe { vreinterpretq_s16_u16(vmovl_u8(vld1_u8(b.as_ptr()))) })
        }
        #[inline(always)]
        pub fn add(self, o: I16) -> I16 {
            neon!(vaddq_s16(self.0, o.0))
        }
        #[inline(always)]
        pub fn sub(self, o: I16) -> I16 {
            neon!(vsubq_s16(self.0, o.0))
        }
        #[inline(always)]
        pub fn max(self, o: I16) -> I16 {
            neon!(vmaxq_s16(self.0, o.0))
        }
        #[inline(always)]
        pub fn or(self, o: I16) -> I16 {
            neon!(vorrq_s16(self.0, o.0))
        }
        /// All-ones lanes where both are equal.
        #[inline(always)]
        pub fn eq(self, o: I16) -> I16 {
            neon!(vreinterpretq_s16_u16(vceqq_s16(self.0, o.0)))
        }
        /// `a` where this mask is set, and `b` elsewhere.
        #[inline(always)]
        pub fn pick(self, a: I16, b: I16) -> I16 {
            neon!(vbslq_s16(vreinterpretq_u16_s16(self.0), a.0, b.0))
        }
        /// Moves every lane up by one, two or four places, with lanes of `fill` below.
        #[inline(always)]
        pub fn up1(self, fill: I16) -> I16 {
            neon!(vextq_s16::<7>(fill.0, self.0))
        }
        #[inline(always)]
        pub fn up2(self, fill: I16) -> I16 {
            neon!(vextq_s16::<6>(fill.0, self.0))
        }
        #[inline(always)]
        pub fn up4(self, fill: I16) -> I16 {
            neon!(vextq_s16::<4>(fill.0, self.0))
        }
        /// The highest lane everywhere.
        #[inline(always)]
        pub fn last(self) -> I16 {
            neon!(vdupq_laneq_s16::<7>(self.0))
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[allow(unused_unsafe)]
mod rows {
    use std::arch::x86_64::*;
    #[derive(Clone, Copy)]
    pub struct I16(__m128i);

    macro_rules! sse {
        ($e:expr) => {
            // SAFETY: SSE2 is part of the x86-64 baseline.
            I16(unsafe { $e })
        };
    }

    impl I16 {
        #[inline(always)]
        pub fn load(w: &[i16; 8]) -> I16 {
            // SAFETY: SSE2 is part of the x86-64 baseline and `w` holds eight lanes.
            I16(unsafe { _mm_loadu_si128(w.as_ptr().cast()) })
        }
        #[inline(always)]
        pub fn store(self, w: &mut [i16; 8]) {
            // SAFETY: SSE2 is part of the x86-64 baseline and `w` holds eight lanes.
            unsafe { _mm_storeu_si128(w.as_mut_ptr().cast(), self.0) }
        }
        #[inline(always)]
        pub fn splat(v: i16) -> I16 {
            sse!(_mm_set1_epi16(v))
        }
        #[inline(always)]
        pub fn widen(b: &[u8; 8]) -> I16 {
            // SAFETY: SSE2 is part of the x86-64 baseline and `b` holds eight bytes.
            I16(unsafe {
                _mm_unpacklo_epi8(_mm_loadl_epi64(b.as_ptr().cast()), _mm_setzero_si128())
            })
        }
        #[inline(always)]
        pub fn add(self, o: I16) -> I16 {
            sse!(_mm_add_epi16(self.0, o.0))
        }
        #[inline(always)]
        pub fn sub(self, o: I16) -> I16 {
            sse!(_mm_sub_epi16(self.0, o.0))
        }
        #[inline(always)]
        pub fn max(self, o: I16) -> I16 {
            sse!(_mm_max_epi16(self.0, o.0))
        }
        #[inline(always)]
        pub fn or(self, o: I16) -> I16 {
            sse!(_mm_or_si128(self.0, o.0))
        }
        /// All-ones lanes where both are equal.
        #[inline(always)]
        pub fn eq(self, o: I16) -> I16 {
            sse!(_mm_cmpeq_epi16(self.0, o.0))
        }
        /// `a` where this mask is set, and `b` elsewhere.
        #[inline(always)]
        pub fn pick(self, a: I16, b: I16) -> I16 {
            sse!(_mm_or_si128(
                _mm_and_si128(self.0, a.0),
                _mm_andnot_si128(self.0, b.0)
            ))
        }
        /// Moves every lane up by one, two or four places, with lanes of `fill` below.
        #[inline(always)]
        pub fn up1(self, fill: I16) -> I16 {
            sse!(_mm_or_si128(
                _mm_slli_si128::<2>(self.0),
                _mm_srli_si128::<14>(fill.0)
            ))
        }
        #[inline(always)]
        pub fn up2(self, fill: I16) -> I16 {
            sse!(_mm_or_si128(
                _mm_slli_si128::<4>(self.0),
                _mm_srli_si128::<12>(fill.0)
            ))
        }
        #[inline(always)]
        pub fn up4(self, fill: I16) -> I16 {
            sse!(_mm_or_si128(
                _mm_slli_si128::<8>(self.0),
                _mm_srli_si128::<8>(fill.0)
            ))
        }
        /// The highest lane everywhere.
        #[inline(always)]
        pub fn last(self) -> I16 {
            sse!({
                let high = _mm_shufflehi_epi16::<0xff>(self.0);
                _mm_unpackhi_epi64(high, high)
            })
        }
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod rows {
    #[derive(Clone, Copy)]
    pub struct I16([i16; 8]);

    impl I16 {
        fn each(self, o: I16, f: impl Fn(i16, i16) -> i16) -> I16 {
            I16(std::array::from_fn(|i| f(self.0[i], o.0[i])))
        }
        fn up(self, fill: I16, n: usize) -> I16 {
            I16(std::array::from_fn(|i| {
                if i < n { fill.0[i] } else { self.0[i - n] }
            }))
        }
        pub fn load(w: &[i16; 8]) -> I16 {
            I16(*w)
        }
        pub fn store(self, w: &mut [i16; 8]) {
            *w = self.0;
        }
        pub fn splat(v: i16) -> I16 {
            I16([v; 8])
        }
        pub fn widen(b: &[u8; 8]) -> I16 {
            I16(b.map(i16::from))
        }
        pub fn add(self, o: I16) -> I16 {
            self.each(o, i16::wrapping_add)
        }
        pub fn sub(self, o: I16) -> I16 {
            self.each(o, i16::wrapping_sub)
        }
        pub fn max(self, o: I16) -> I16 {
            self.each(o, i16::max)
        }
        pub fn or(self, o: I16) -> I16 {
            self.each(o, |a, b| a | b)
        }
        /// All-ones lanes where both are equal.
        pub fn eq(self, o: I16) -> I16 {
            self.each(o, |a, b| if a == b { -1 } else { 0 })
        }
        /// `a` where this mask is set, and `b` elsewhere.
        pub fn pick(self, a: I16, b: I16) -> I16 {
            I16(std::array::from_fn(|i| {
                if self.0[i] != 0 { a.0[i] } else { b.0[i] }
            }))
        }
        /// Moves every lane up by one, two or four places, with lanes of `fill` below.
        pub fn up1(self, fill: I16) -> I16 {
            self.up(fill, 1)
        }
        pub fn up2(self, fill: I16) -> I16 {
            self.up(fill, 2)
        }
        pub fn up4(self, fill: I16) -> I16 {
            self.up(fill, 4)
        }
        /// The highest lane everywhere.
        pub fn last(self) -> I16 {
            I16([self.0[7]; 8])
        }
    }
}

pub use rows::I16;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_agree_with_a_loop() {
        let b: [u8; 32] = std::array::from_fn(|i| (i * 37 + 11) as u8);
        let v = V32::load(&b);
        let bits =
            |f: &dyn Fn(u8) -> bool| (0..32).fold(0, |m: u32, i| m | u32::from(f(b[i])) << i);
        assert_eq!(v.range(65, 200).mask(), bits(&|b| (65..=200).contains(&b)));
        assert_eq!(v.eq(V32::splat(b[7])).mask(), 1 << 7);
        assert!(v.any() && !V32::splat(0).any());
        let (x, y) = (&b[..16], &b[16..]);
        let h = V32::halves(x.try_into().unwrap(), y.try_into().unwrap());
        let mut out = [0; 32];
        h.store(&mut out);
        assert_eq!(out, b);
    }

    #[test]
    fn rows_agree_with_a_loop() {
        let a: [i16; 8] = std::array::from_fn(|i| i as i16 * 100 - 350);
        let v = I16::load(&a);
        let fill = I16::splat(-9);
        let out = |v: I16| {
            let mut o = [0; 8];
            v.store(&mut o);
            o
        };
        assert_eq!(out(v.up1(fill))[..3], [-9, a[0], a[1]]);
        assert_eq!(out(v.up2(fill))[..3], [-9, -9, a[0]]);
        assert_eq!(out(v.up4(fill))[3..6], [-9, a[0], a[1]]);
        assert_eq!(out(v.last()), [a[7]; 8]);
        assert_eq!(out(v.max(fill)), a.map(|x| x.max(-9)));
        assert_eq!(out(v.add(fill).sub(fill)), a);
        let same = v.eq(I16::splat(a[3]));
        assert_eq!(
            out(same.pick(v, fill)),
            a.map(|x| if x == a[3] { x } else { -9 })
        );
        assert_eq!(out(I16::widen(&[1, 255, 3, 4, 5, 6, 7, 8]))[..2], [1, 255]);
    }
}
