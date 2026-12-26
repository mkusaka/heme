//! The byte vectors behind Blood's `simd<u8, 16>` and `simd<u8, 32>`, plus its UTF-8 validator.
//! NEON and SSE2 are part of their baseline targets, so nothing is detected at run time; other
//! targets use plain arrays with the same results.
//!
//! Masks have one bit per byte, bit 0 for the lowest address.
#[cfg(any(not(target_arch = "x86_64"), target_feature = "ssse3"))]
use crate::unicode::decode;

#[cfg(target_arch = "aarch64")]
mod arch {
    use std::arch::aarch64::*;

    #[derive(Clone, Copy)]
    pub struct V16(uint8x16_t);

    const BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];

    #[inline(always)]
    pub fn from_array(b: &[u8; 16]) -> V16 {
        // SAFETY: NEON is a baseline feature here and `b` has 16 readable bytes.
        V16(unsafe { vld1q_u8(b.as_ptr()) })
    }

    #[inline(always)]
    pub fn mask32(a: V16, b: V16) -> u32 {
        let bits = from_array(&BITS).0;
        // SAFETY: NEON is a baseline feature here.
        unsafe {
            let s = vpaddq_u8(vandq_u8(a.0, bits), vandq_u8(b.0, bits));
            let s = vpaddq_u8(s, s);
            let s = vpaddq_u8(s, s);
            vgetq_lane_u32::<0>(vreinterpretq_u32_u8(s))
        }
    }

    #[inline(always)]
    pub fn mask64(v: [V16; 4]) -> u64 {
        let bits = from_array(&BITS).0;
        // SAFETY: NEON is a baseline feature here.
        unsafe {
            let a = vpaddq_u8(vandq_u8(v[0].0, bits), vandq_u8(v[1].0, bits));
            let b = vpaddq_u8(vandq_u8(v[2].0, bits), vandq_u8(v[3].0, bits));
            let s = vpaddq_u8(a, b);
            vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(s, s)))
        }
    }

    // SAFETY (all blocks below): NEON is a baseline feature here, and these operations only touch
    // registers, except `store`, which writes the 16 bytes of `out`.
    impl V16 {
        #[inline(always)]
        pub fn splat(b: u8) -> V16 {
            // SAFETY: see above.
            V16(unsafe { vdupq_n_u8(b) })
        }
        #[inline(always)]
        pub fn store(self, out: &mut [u8; 16]) {
            // SAFETY: see above.
            unsafe { vst1q_u8(out.as_mut_ptr(), self.0) }
        }
        #[inline(always)]
        pub fn eq(self, o: V16) -> V16 {
            // SAFETY: see above.
            V16(unsafe { vceqq_u8(self.0, o.0) })
        }
        /// Unsigned `self <= o`.
        #[inline(always)]
        pub fn le(self, o: V16) -> V16 {
            // SAFETY: see above.
            V16(unsafe { vcleq_u8(self.0, o.0) })
        }
        #[inline(always)]
        pub fn or(self, o: V16) -> V16 {
            // SAFETY: see above.
            V16(unsafe { vorrq_u8(self.0, o.0) })
        }
        #[inline(always)]
        pub fn and(self, o: V16) -> V16 {
            // SAFETY: see above.
            V16(unsafe { vandq_u8(self.0, o.0) })
        }
        #[inline(always)]
        pub fn xor(self, o: V16) -> V16 {
            // SAFETY: see above.
            V16(unsafe { veorq_u8(self.0, o.0) })
        }
        #[inline(always)]
        pub fn sub(self, o: V16) -> V16 {
            // SAFETY: see above.
            V16(unsafe { vsubq_u8(self.0, o.0) })
        }
        #[inline(always)]
        pub fn sat_sub(self, o: V16) -> V16 {
            // SAFETY: see above.
            V16(unsafe { vqsubq_u8(self.0, o.0) })
        }
        /// Whether any lane is nonzero.
        #[inline(always)]
        pub fn any(self) -> bool {
            // SAFETY: see above.
            unsafe { vmaxvq_u32(vreinterpretq_u32_u8(self.0)) != 0 }
        }
        #[inline(always)]
        pub fn mask(self) -> u32 {
            mask32(self, V16::splat(0))
        }
        /// `(table[lane & 15], table[lane >> 4])` for the two nibble tables.
        #[inline(always)]
        pub fn nibbles(self, lo: V16, hi: V16) -> (V16, V16) {
            // SAFETY: see above.
            unsafe {
                let l = vqtbl1q_u8(lo.0, vandq_u8(self.0, vdupq_n_u8(15)));
                (V16(l), V16(vqtbl1q_u8(hi.0, vshrq_n_u8::<4>(self.0))))
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
mod arch {
    use std::arch::x86_64::*;

    #[derive(Clone, Copy)]
    pub struct V16(__m128i);

    #[inline(always)]
    pub fn from_array(b: &[u8; 16]) -> V16 {
        // SAFETY: SSE2 is a baseline feature here and `b` has 16 readable bytes.
        V16(unsafe { _mm_loadu_si128(b.as_ptr().cast()) })
    }

    #[inline(always)]
    pub fn mask32(a: V16, b: V16) -> u32 {
        a.mask() | b.mask() << 16
    }

    #[inline(always)]
    pub fn mask64(v: [V16; 4]) -> u64 {
        u64::from(mask32(v[0], v[1])) | u64::from(mask32(v[2], v[3])) << 32
    }

    // SAFETY (all blocks below): SSE2 is a baseline feature here, and these operations only touch
    // registers, except `store`, which writes the 16 bytes of `out`.
    impl V16 {
        #[inline(always)]
        pub fn splat(b: u8) -> V16 {
            // SAFETY: see above.
            V16(unsafe { _mm_set1_epi8(b as i8) })
        }
        #[inline(always)]
        pub fn store(self, out: &mut [u8; 16]) {
            // SAFETY: see above.
            unsafe { _mm_storeu_si128(out.as_mut_ptr().cast(), self.0) }
        }
        #[inline(always)]
        pub fn eq(self, o: V16) -> V16 {
            // SAFETY: see above.
            V16(unsafe { _mm_cmpeq_epi8(self.0, o.0) })
        }
        /// Unsigned `self <= o`.
        #[inline(always)]
        pub fn le(self, o: V16) -> V16 {
            // SAFETY: see above.
            V16(unsafe { _mm_cmpeq_epi8(_mm_min_epu8(self.0, o.0), self.0) })
        }
        #[inline(always)]
        pub fn or(self, o: V16) -> V16 {
            // SAFETY: see above.
            V16(unsafe { _mm_or_si128(self.0, o.0) })
        }
        #[inline(always)]
        pub fn and(self, o: V16) -> V16 {
            // SAFETY: see above.
            V16(unsafe { _mm_and_si128(self.0, o.0) })
        }
        #[inline(always)]
        pub fn xor(self, o: V16) -> V16 {
            // SAFETY: see above.
            V16(unsafe { _mm_xor_si128(self.0, o.0) })
        }
        #[inline(always)]
        pub fn sub(self, o: V16) -> V16 {
            // SAFETY: see above.
            V16(unsafe { _mm_sub_epi8(self.0, o.0) })
        }
        #[inline(always)]
        pub fn sat_sub(self, o: V16) -> V16 {
            // SAFETY: see above.
            V16(unsafe { _mm_subs_epu8(self.0, o.0) })
        }
        /// Whether any lane is nonzero.
        #[inline(always)]
        pub fn any(self) -> bool {
            self.eq(V16::splat(0)).mask() != 0xffff
        }
        #[inline(always)]
        pub fn mask(self) -> u32 {
            // SAFETY: see above.
            unsafe { _mm_movemask_epi8(self.0) as u32 }
        }
        /// `(table[lane & 15], table[lane >> 4])` for the two nibble tables. The byte shuffle is
        /// SSSE3, one step above the baseline.
        #[cfg(target_feature = "ssse3")]
        #[inline(always)]
        pub fn nibbles(self, lo: V16, hi: V16) -> (V16, V16) {
            // SAFETY: the `cfg` guarantees SSSE3.
            unsafe {
                let f = _mm_set1_epi8(15);
                let l = _mm_shuffle_epi8(lo.0, _mm_and_si128(self.0, f));
                let h = _mm_and_si128(_mm_srli_epi16::<4>(self.0), f);
                (V16(l), V16(_mm_shuffle_epi8(hi.0, h)))
            }
        }
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod arch {
    #[derive(Clone, Copy)]
    pub struct V16([u8; 16]);

    #[inline(always)]
    pub fn from_array(b: &[u8; 16]) -> V16 {
        V16(*b)
    }

    #[inline(always)]
    pub fn mask32(a: V16, b: V16) -> u32 {
        a.mask() | b.mask() << 16
    }

    #[inline(always)]
    pub fn mask64(v: [V16; 4]) -> u64 {
        u64::from(mask32(v[0], v[1])) | u64::from(mask32(v[2], v[3])) << 32
    }

    impl V16 {
        #[inline(always)]
        fn zip(self, o: V16, f: impl Fn(u8, u8) -> u8) -> V16 {
            V16(std::array::from_fn(|i| f(self.0[i], o.0[i])))
        }
        #[inline(always)]
        pub fn splat(b: u8) -> V16 {
            V16([b; 16])
        }
        #[inline(always)]
        pub fn store(self, out: &mut [u8; 16]) {
            *out = self.0;
        }
        #[inline(always)]
        pub fn eq(self, o: V16) -> V16 {
            self.zip(o, |a, b| if a == b { 255 } else { 0 })
        }
        /// Unsigned `self <= o`.
        #[inline(always)]
        pub fn le(self, o: V16) -> V16 {
            self.zip(o, |a, b| if a <= b { 255 } else { 0 })
        }
        #[inline(always)]
        pub fn or(self, o: V16) -> V16 {
            self.zip(o, |a, b| a | b)
        }
        #[inline(always)]
        pub fn and(self, o: V16) -> V16 {
            self.zip(o, |a, b| a & b)
        }
        #[inline(always)]
        pub fn xor(self, o: V16) -> V16 {
            self.zip(o, |a, b| a ^ b)
        }
        #[inline(always)]
        pub fn sub(self, o: V16) -> V16 {
            self.zip(o, u8::wrapping_sub)
        }
        #[inline(always)]
        pub fn sat_sub(self, o: V16) -> V16 {
            self.zip(o, u8::saturating_sub)
        }
        /// Whether any lane is nonzero.
        #[inline(always)]
        pub fn any(self) -> bool {
            self.0.iter().fold(0, |a, b| a | b) != 0
        }
        #[inline(always)]
        pub fn mask(self) -> u32 {
            let bits = self.0.iter().enumerate();
            bits.fold(0, |m, (i, b)| m | u32::from(b >> 7) << i)
        }
        /// `(table[lane & 15], table[lane >> 4])` for the two nibble tables.
        #[inline(always)]
        pub fn nibbles(self, lo: V16, hi: V16) -> (V16, V16) {
            (
                V16(self.0.map(|b| lo.0[usize::from(b & 15)])),
                V16(self.0.map(|b| hi.0[usize::from(b >> 4)])),
            )
        }
    }
}

pub use arch::{V16, from_array, mask64};

/// Loads `s[at..at + 16]`.
#[inline(always)]
pub fn load16(s: &[u8], at: usize) -> V16 {
    let b: &[u8; 16] = s[at..at + 16].try_into().unwrap();
    from_array(b)
}

#[derive(Clone, Copy)]
pub struct V32(pub V16, pub V16);

/// Loads `s[at..at + 32]`.
#[inline(always)]
pub fn load32(s: &[u8], at: usize) -> V32 {
    let s: &[u8; 32] = s[at..at + 32].try_into().unwrap();
    V32(load16(s, 0), load16(s, 16))
}

impl V32 {
    #[inline(always)]
    pub fn map(self, f: impl Fn(V16) -> V16) -> V32 {
        V32(f(self.0), f(self.1))
    }
    #[inline(always)]
    pub fn or(self, o: V32) -> V32 {
        V32(self.0.or(o.0), self.1.or(o.1))
    }
    #[inline(always)]
    pub fn any(self) -> bool {
        self.0.or(self.1).any()
    }
    #[inline(always)]
    pub fn mask(self) -> u32 {
        arch::mask32(self.0, self.1)
    }
    /// Writes to `out[at..at + 32]`.
    #[inline(always)]
    pub fn store(self, out: &mut [u8], at: usize) {
        let out: &mut [u8; 32] = (&mut out[at..at + 32]).try_into().unwrap();
        let (a, b) = out.split_at_mut(16);
        self.0.store(a.try_into().unwrap());
        self.1.store(b.try_into().unwrap());
    }
}

/// A set of ASCII bytes with the two 16-entry nibble tables that test it: bit `h` of
/// `LO[i]` is set exactly when `h << 4 | i` is in the set, and `HI[h]` holds that one bit.
pub trait ByteSet {
    const SET: &'static [u8];
    #[cfg_attr(
        all(target_arch = "x86_64", not(target_feature = "ssse3")),
        allow(dead_code, reason = "no byte shuffle")
    )]
    const LO: [u8; 16] = {
        let mut t = [0; 16];
        let mut i = 0;
        while i < Self::SET.len() {
            let b = Self::SET[i];
            assert!(b < 128);
            t[(b & 15) as usize] |= 1 << (b >> 4);
            i += 1;
        }
        t
    };
    #[cfg_attr(
        all(target_arch = "x86_64", not(target_feature = "ssse3")),
        allow(dead_code, reason = "no byte shuffle")
    )]
    const HI: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0];
    const LUT: [bool; 256] = {
        let mut t = [false; 256];
        let mut i = 0;
        while i < Self::SET.len() {
            t[Self::SET[i] as usize] = true;
            i += 1;
        }
        t
    };

    /// All-ones lanes for members, zero for others.
    #[inline(always)]
    fn test(v: V16) -> V16 {
        #[cfg(any(not(target_arch = "x86_64"), target_feature = "ssse3"))]
        {
            let (l, h) = v.nibbles(from_array(&Self::LO), from_array(&Self::HI));
            // `h` is a single bit or zero; a zero must not count as a match.
            let hit = l.and(h);
            hit.eq(V16::splat(0)).xor(V16::splat(255))
        }
        #[cfg(all(target_arch = "x86_64", not(target_feature = "ssse3")))]
        {
            let mut m = V16::splat(0);
            for b in Self::SET {
                m = m.or(v.eq(V16::splat(*b)));
            }
            m
        }
    }
}

/// Trailing zeros as an index.
#[inline(always)]
pub fn tz(m: u32) -> usize {
    m.trailing_zeros() as usize
}

/// First byte of `s[from..]` that `lanes` (vectors) and `one` (single bytes) agree to flag, or
/// `s.len()`: 64 bytes a step, then 32, 16, and an overlapping last 16.
#[inline(always)]
pub fn find_first(
    s: &[u8],
    from: usize,
    lanes: impl Fn(V16) -> V16 + Copy,
    one: impl Fn(u8) -> bool,
) -> usize {
    let n = s.len();
    let mut at = from;
    if at >= n {
        return n;
    }
    if n - at < 16 {
        while at < n && !one(s[at]) {
            at += 1;
        }
        return at;
    }
    while n - at >= 64 {
        let m0 = load32(s, at).map(lanes);
        let m1 = load32(s, at + 32).map(lanes);
        if m0.or(m1).any() {
            let m = mask64([m0.0, m0.1, m1.0, m1.1]);
            return at + m.trailing_zeros() as usize;
        }
        at += 64;
    }
    if n - at >= 32 {
        let m = load32(s, at).map(lanes).mask();
        if m != 0 {
            return at + tz(m);
        }
        at += 32;
    }
    if n - at >= 16 {
        let m = lanes(load16(s, at)).mask();
        if m != 0 {
            return at + tz(m);
        }
        at += 16;
    }
    if at < n {
        let base = n - 16;
        let m = lanes(load16(s, base)).mask() >> (at - base);
        if m != 0 {
            return at + tz(m);
        }
    }
    n
}

fn ascii_prefix(s: &[u8]) -> usize {
    let high = V16::splat(128);
    let ascii = |v: V32| !V32(high.le(v.0), high.le(v.1)).any();
    let n = s.len();
    let mut at = 0;
    while n - at >= 256 {
        let v = |k: usize| load32(s, at + k).or(load32(s, at + k + 32));
        if !ascii(v(0).or(v(64)).or(v(128).or(v(192)))) {
            break;
        }
        at += 256;
    }
    while n - at >= 32 {
        if !ascii(load32(s, at)) {
            break;
        }
        at += 32;
    }
    at + s[at..].iter().take_while(|b| **b < 128).count()
}

/// Whether `s` is UTF-8: an ASCII prefix scan, then the Keiser-Lemire lookup over runs of 64-byte
/// blocks that double up to 64 KiB between error tests.
#[cfg(any(not(target_arch = "x86_64"), target_feature = "ssse3"))]
pub fn is_utf8(s: &[u8]) -> bool {
    const PREV_HI: [u8; 16] = [
        2, 2, 2, 2, 2, 2, 2, 2, 0x80, 0x80, 0x80, 0x80, 0x21, 0x01, 0x15, 0x49,
    ];
    const PREV_LO: [u8; 16] = [
        0xe7, 0xa3, 0x83, 0x83, 0x8b, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xdb, 0xcb,
        0xcb,
    ];
    const CUR_HI: [u8; 16] = [1, 1, 1, 1, 1, 1, 1, 1, 0xe6, 0xae, 0xba, 0xba, 1, 1, 1, 1];
    const RUN_MAX: usize = 65_536;

    let n = s.len();
    let mut at = ascii_prefix(s);
    if at == n {
        return true;
    }
    // Each block looks three bytes back.
    while at < n.min(3) {
        let (_, next) = decode(s, at);
        if s[at] >= 128 && next == at + 1 {
            return false;
        }
        at = next;
    }
    if n - at < 64 {
        return std::str::from_utf8(&s[at..]).is_ok();
    }
    let prev_hi = from_array(&PREV_HI);
    let prev_lo = from_array(&PREV_LO);
    let cur_hi = from_array(&CUR_HI);
    let zero = V16::splat(0);
    let (lead3, lead4) = (V16::splat(0x60), V16::splat(0x70));
    // A pair of adjacent bytes is malformed when the three lookups share a bit. Bit 7 marks
    // two continuations in a row, which are legal exactly where a longer lead asks for them.
    let check = |w: &[u8; 19]| {
        let c = load16(w, 3);
        let (p1_lo, p1_hi) = load16(w, 2).nibbles(prev_lo, prev_hi);
        let pair = p1_lo.and(p1_hi).and(c.nibbles(zero, cur_hi).1);
        let p2 = load16(w, 1).sat_sub(lead3);
        let p3 = load16(w, 0).sat_sub(lead4);
        (pair, pair.xor(p2).xor(p3))
    };
    let mut run = 64;
    while n - at >= 64 {
        if !V32::any(
            load32(s, at)
                .or(load32(s, at + 32))
                .map(|v| V16::splat(128).le(v)),
        ) && s[at - 3..at].iter().all(|b| *b < 128)
        {
            at += 64 + ascii_prefix(&s[at + 64..]) / 64 * 64;
            run = 64;
            continue;
        }
        let take = run.min((n - at) / 64 * 64);
        let (mut pairs, mut conts) = (zero, zero);
        for w in s[at - 3..at + take].windows(19).step_by(16) {
            let (p, c) = check(w.try_into().unwrap());
            pairs = pairs.or(p);
            conts = conts.or(c);
        }
        let bad = pairs.and(V16::splat(127)).or(conts.and(V16::splat(128)));
        if bad.any() {
            return false;
        }
        at += take;
        run = (run * 2).min(RUN_MAX);
    }
    // The last scalar of the blocks may continue into the tail.
    let back = (1..=3)
        .find(|k| s[at - k] & 0xc0 != 0x80)
        .filter(|k| s[at - k] >= 0xc0)
        .unwrap_or(0);
    std::str::from_utf8(&s[at - back..]).is_ok()
}

/// Whether `s` is UTF-8. The Keiser-Lemire lookup needs SSSE3, so the x86-64 baseline build only
/// has the ASCII scan in front of the standard library's validator.
#[cfg(all(target_arch = "x86_64", not(target_feature = "ssse3")))]
pub fn is_utf8(s: &[u8]) -> bool {
    std::str::from_utf8(&s[ascii_prefix(s)..]).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Demo;
    impl ByteSet for Demo {
        const SET: &'static [u8] = b"\0\n&<>[]~";
    }

    #[test]
    fn set_tests_match_membership_for_every_byte() {
        for b in 0..=255u8 {
            let want = Demo::SET.contains(&b);
            let v = Demo::test(V16::splat(b));
            assert_eq!(v.mask(), if want { 0xffff } else { 0 }, "{b}");
            assert_eq!(Demo::LUT[usize::from(b)], want);
        }
    }

    #[test]
    fn find_first_agrees_with_a_byte_loop() {
        let is = |b: u8| b == b'&';
        for len in 0..150 {
            for at in 0..=len {
                let mut s = vec![b'a'; len];
                if at < len {
                    s[at] = b'&';
                }
                for from in [0, at / 2, at] {
                    let got = find_first(&s, from, |v| v.eq(V16::splat(b'&')), is);
                    assert_eq!(got, at, "{len} {from}");
                }
            }
        }
    }

    #[test]
    fn utf8_validation_agrees_with_std() {
        let bits = [
            "a",
            "é",
            "漢",
            "👩",
            "\u{7ff}",
            "\u{800}",
            "\u{d7ff}",
            "\u{e000}",
            "\u{10ffff}",
        ];
        let broken: [&[u8]; 12] = [
            b"\x80",
            b"\xc0\x80",
            b"\xc3",
            b"\xe0\x80\x80",
            b"\xe3\x81",
            b"\xed\xa0\x80",
            b"\xf0\x80\x80\x80",
            b"\xf0\x9f\x8c",
            b"\xf4\x90\x80\x80",
            b"\xf5\x80\x80\x80",
            b"\xff",
            b"\xe3\x81\x82\x82",
        ];
        let mut x = 1u64;
        let mut next = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n as u64) as usize
        };
        for round in 0..4000 {
            let mut s = vec![];
            for _ in 0..next(300) {
                let b = bits[if round % 3 == 0 {
                    next(9)
                } else {
                    next(9) * next(2)
                }];
                s.extend_from_slice(b.as_bytes());
            }
            if round % 2 == 0 {
                let at = next(s.len() + 1);
                s.splice(at..at, broken[next(12)].iter().copied());
            }
            s.truncate(s.len() - next(3).min(s.len()));
            assert_eq!(is_utf8(&s), std::str::from_utf8(&s).is_ok(), "{s:x?}");
        }
    }
}
