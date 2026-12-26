//! Sixteen bytes compared at once (Blood's `u8x16`; its `u8x32` is a pair of these).

#[cfg(target_arch = "aarch64")]
mod imp {
    use std::arch::aarch64::*;
    #[derive(Clone, Copy)]
    pub struct V16(uint8x16_t);
    impl V16 {
        #[inline(always)]
        pub fn load(b: &[u8; 16]) -> V16 {
            // SAFETY: NEON is part of the aarch64 baseline and `b` holds 16 readable bytes.
            V16(unsafe { vld1q_u8(b.as_ptr()) })
        }
        /// Lanes `x` with `lo <= x <= hi`.
        #[inline(always)]
        pub fn within(self, lo: u8, hi: u8) -> V16 {
            // SAFETY: NEON is part of the aarch64 baseline.
            V16(unsafe { vcleq_u8(vsubq_u8(self.0, vdupq_n_u8(lo)), vdupq_n_u8(hi - lo)) })
        }
        #[inline(always)]
        pub fn eq(self, b: u8) -> V16 {
            // SAFETY: NEON is part of the aarch64 baseline.
            V16(unsafe { vceqq_u8(self.0, vdupq_n_u8(b)) })
        }
        #[inline(always)]
        pub fn or(self, o: V16) -> V16 {
            // SAFETY: NEON is part of the aarch64 baseline.
            V16(unsafe { vorrq_u8(self.0, o.0) })
        }
        /// Every byte with `bits` set.
        #[inline(always)]
        pub fn with_bits(self, bits: u8) -> V16 {
            // SAFETY: NEON is part of the aarch64 baseline.
            V16(unsafe { vorrq_u8(self.0, vdupq_n_u8(bits)) })
        }
        /// Four bits per lane.
        #[inline(always)]
        fn nibbles(self) -> u64 {
            // SAFETY: NEON is part of the aarch64 baseline.
            unsafe {
                let n = vshrn_n_u16::<4>(vreinterpretq_u16_u8(self.0));
                vget_lane_u64::<0>(vreinterpret_u64_u8(n))
            }
        }
        /// The first lane from `from` on that is set.
        #[inline(always)]
        pub fn first(self, from: usize) -> Option<usize> {
            let n = self.nibbles() >> (4 * from);
            (n != 0).then(|| from + n.trailing_zeros() as usize / 4)
        }
        #[inline(always)]
        pub fn any(self) -> bool {
            // SAFETY: NEON is part of the aarch64 baseline.
            unsafe { vmaxvq_u8(self.0) != 0 }
        }
    }
}

#[cfg(target_arch = "x86_64")]
mod imp {
    use std::arch::x86_64::*;
    #[derive(Clone, Copy)]
    pub struct V16(__m128i);
    #[allow(unused_unsafe)]
    impl V16 {
        #[inline(always)]
        pub fn load(b: &[u8; 16]) -> V16 {
            // SAFETY: SSE2 is part of the x86-64 baseline and `b` holds 16 readable bytes.
            V16(unsafe { _mm_loadu_si128(b.as_ptr().cast()) })
        }
        /// Lanes `x` with `lo <= x <= hi`.
        #[inline(always)]
        pub fn within(self, lo: u8, hi: u8) -> V16 {
            // SAFETY: SSE2 is part of the x86-64 baseline.
            unsafe {
                let d = _mm_sub_epi8(self.0, _mm_set1_epi8(lo as i8));
                V16(_mm_cmpeq_epi8(
                    _mm_min_epu8(d, _mm_set1_epi8((hi - lo) as i8)),
                    d,
                ))
            }
        }
        #[inline(always)]
        pub fn eq(self, b: u8) -> V16 {
            // SAFETY: SSE2 is part of the x86-64 baseline.
            V16(unsafe { _mm_cmpeq_epi8(self.0, _mm_set1_epi8(b as i8)) })
        }
        #[inline(always)]
        pub fn or(self, o: V16) -> V16 {
            // SAFETY: SSE2 is part of the x86-64 baseline.
            V16(unsafe { _mm_or_si128(self.0, o.0) })
        }
        /// Every byte with `bits` set.
        #[inline(always)]
        pub fn with_bits(self, bits: u8) -> V16 {
            // SAFETY: SSE2 is part of the x86-64 baseline.
            V16(unsafe { _mm_or_si128(self.0, _mm_set1_epi8(bits as i8)) })
        }
        #[inline(always)]
        fn mask(self) -> u32 {
            // SAFETY: SSE2 is part of the x86-64 baseline.
            unsafe { _mm_movemask_epi8(self.0) as u32 }
        }
        /// The first lane from `from` on that is set.
        #[inline(always)]
        pub fn first(self, from: usize) -> Option<usize> {
            let m = self.mask() >> from;
            (m != 0).then(|| from + m.trailing_zeros() as usize)
        }
        #[inline(always)]
        pub fn any(self) -> bool {
            self.mask() != 0
        }
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod imp {
    #[derive(Clone, Copy)]
    pub struct V16([u8; 16]);
    impl V16 {
        fn each(self, f: impl Fn(u8) -> bool) -> V16 {
            V16(self.0.map(|b| if f(b) { 255 } else { 0 }))
        }
        pub fn load(b: &[u8; 16]) -> V16 {
            V16(*b)
        }
        /// Lanes `x` with `lo <= x <= hi`.
        pub fn within(self, lo: u8, hi: u8) -> V16 {
            self.each(|b| (lo..=hi).contains(&b))
        }
        pub fn eq(self, b: u8) -> V16 {
            self.each(|x| x == b)
        }
        pub fn or(self, o: V16) -> V16 {
            V16(std::array::from_fn(|i| self.0[i] | o.0[i]))
        }
        /// Every byte with `bits` set.
        pub fn with_bits(self, bits: u8) -> V16 {
            V16(self.0.map(|b| b | bits))
        }
        /// The first lane from `from` on that is set.
        pub fn first(self, from: usize) -> Option<usize> {
            (from..16).find(|i| self.0[*i] != 0)
        }
        pub fn any(self) -> bool {
            self.first(0).is_some()
        }
    }
}

pub use imp::V16;

/// The 16 bytes at `at`, which have to be there.
#[inline(always)]
pub fn load(s: &[u8], at: usize) -> V16 {
    V16::load(s[at..at + 16].try_into().expect("a slice of 16"))
}

/// The first byte from `at` on for which `hit` sets its lane and `one` is true, or the length.
#[inline(always)]
pub fn find(s: &[u8], mut at: usize, hit: impl Fn(V16) -> V16, one: impl Fn(u8) -> bool) -> usize {
    let n = s.len();
    if at >= n {
        return n;
    }
    if n - at >= 32 {
        // Most keys and strings end here.
        for _ in 0..2 {
            if let Some(i) = hit(load(s, at)).first(0) {
                return at + i;
            }
            at += 16;
        }
        while n - at >= 64 {
            let v = [0, 16, 32, 48].map(|i| hit(load(s, at + i)));
            if v[0].or(v[1]).or(v[2].or(v[3])).any() {
                break;
            }
            at += 64;
        }
    }
    while n - at >= 16 {
        if let Some(i) = hit(load(s, at)).first(0) {
            return at + i;
        }
        at += 16;
    }
    if n >= 16 {
        if at < n {
            let base = n - 16;
            return hit(load(s, base)).first(at - base).map_or(n, |i| base + i);
        }
        return n;
    }
    while at < n && !one(s[at]) {
        at += 1;
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_agrees_with_a_byte_loop() {
        for n in 0..150usize {
            let s: Vec<u8> = (0..n).map(|i| (i * 37 % 251) as u8).collect();
            for at in [0, 1, 7, 15, 16, 40, 149] {
                let one = |b: u8| b == 111 || (3..=5).contains(&b);
                let want = (at.min(n)..n).find(|i| one(s[*i])).unwrap_or(n);
                let hit = |v: V16| v.eq(111).or(v.within(3, 5));
                assert_eq!(find(&s, at, hit, one), want, "{n} {at}");
            }
        }
    }
}
