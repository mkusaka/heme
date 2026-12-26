//! Sixty-four bytes compared at once (two of Blood's `u8x32`), as four of the baseline vectors.
//! Comparisons answer with one bit per byte: bit i stands for byte i.

#[cfg(target_arch = "aarch64")]
mod imp {
    use std::arch::aarch64::*;
    pub type V = uint8x16_t;

    // SAFETY of all blocks here: NEON is part of the aarch64 baseline, and every pointer comes from
    // an array of 16 bytes.
    #[inline(always)]
    pub fn load(b: &[u8; 16]) -> V {
        // SAFETY: see above.
        unsafe { vld1q_u8(b.as_ptr()) }
    }
    #[inline(always)]
    pub fn splat(b: u8) -> V {
        // SAFETY: see above.
        unsafe { vdupq_n_u8(b) }
    }
    #[inline(always)]
    pub fn eq(a: V, b: V) -> V {
        // SAFETY: see above.
        unsafe { vceqq_u8(a, b) }
    }
    #[inline(always)]
    pub fn or(a: V, b: V) -> V {
        // SAFETY: see above.
        unsafe { vorrq_u8(a, b) }
    }
    /// White space, including the end of a line.
    #[inline(always)]
    pub fn blank(v: V) -> V {
        // SAFETY: see above.
        let control = unsafe { vcltq_u8(vsubq_u8(v, vdupq_n_u8(9)), vdupq_n_u8(5)) };
        or(control, eq(v, splat(b' ')))
    }
    #[inline(always)]
    pub fn any(v: V) -> bool {
        // SAFETY: see above.
        unsafe { vmaxvq_u8(v) != 0 }
    }
    #[inline(always)]
    pub fn mask(v: [V; 4]) -> u64 {
        const BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
        let w = load(&BITS);
        // SAFETY: see above.
        unsafe {
            let a = vpaddq_u8(vandq_u8(v[0], w), vandq_u8(v[1], w));
            let b = vpaddq_u8(vandq_u8(v[2], w), vandq_u8(v[3], w));
            let q = vpaddq_u8(a, b);
            vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(q, q)))
        }
    }
    #[inline(always)]
    pub fn mask2(a: V, b: V) -> u32 {
        mask([a, b, splat(0), splat(0)]) as u32
    }

    /// A few bytes to look for: a table that has each one at its low four bits, and one more for
    /// two bytes that share them.
    #[derive(Clone, Copy)]
    pub struct Set {
        table: V,
        extra: V,
    }

    impl Set {
        /// `0` is always part of it.
        pub fn new(bytes: [u8; 4]) -> Set {
            // A byte that belongs elsewhere marks an empty place.
            let mut table: [u8; 16] = std::array::from_fn(|i| (i as u8 + 1) & 15);
            table[0] = 0;
            table[15] = 1;
            let mut extra = 0;
            for b in bytes {
                let at = usize::from(b & 15);
                if table[at] != b && usize::from(table[at] & 15) == at {
                    debug_assert!(extra == 0 || extra == b, "one collision is possible");
                    extra = b;
                } else {
                    table[at] = b;
                }
            }
            Set {
                table: load(&table),
                extra: splat(extra),
            }
        }
        #[inline(always)]
        pub fn hits(&self, v: V) -> V {
            // SAFETY: see above.
            let found = unsafe { vqtbl1q_u8(self.table, vandq_u8(v, vdupq_n_u8(15))) };
            or(eq(found, v), eq(v, self.extra))
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[allow(unused_unsafe)]
mod imp {
    use std::arch::x86_64::*;
    pub type V = __m128i;

    // SAFETY of all blocks here: SSE2 is part of the x86-64 baseline, and every pointer comes from
    // an array of 16 bytes.
    #[inline(always)]
    pub fn load(b: &[u8; 16]) -> V {
        // SAFETY: see above.
        unsafe { _mm_loadu_si128(b.as_ptr().cast()) }
    }
    #[inline(always)]
    pub fn splat(b: u8) -> V {
        // SAFETY: see above.
        unsafe { _mm_set1_epi8(b as i8) }
    }
    #[inline(always)]
    pub fn eq(a: V, b: V) -> V {
        // SAFETY: see above.
        unsafe { _mm_cmpeq_epi8(a, b) }
    }
    #[inline(always)]
    pub fn or(a: V, b: V) -> V {
        // SAFETY: see above.
        unsafe { _mm_or_si128(a, b) }
    }
    /// White space, including the end of a line.
    #[inline(always)]
    pub fn blank(v: V) -> V {
        // SAFETY: see above.
        let control = unsafe {
            let d = _mm_sub_epi8(v, _mm_set1_epi8(9));
            _mm_cmpeq_epi8(_mm_min_epu8(d, _mm_set1_epi8(4)), d)
        };
        or(control, eq(v, splat(b' ')))
    }
    #[inline(always)]
    fn bits(v: V) -> u32 {
        // SAFETY: see above.
        unsafe { _mm_movemask_epi8(v) as u32 }
    }
    #[inline(always)]
    pub fn any(v: V) -> bool {
        bits(v) != 0
    }
    #[inline(always)]
    pub fn mask2(a: V, b: V) -> u32 {
        bits(a) | bits(b) << 16
    }
    #[inline(always)]
    pub fn mask(v: [V; 4]) -> u64 {
        u64::from(mask2(v[0], v[1])) | u64::from(mask2(v[2], v[3])) << 32
    }

    /// A few bytes to look for. The baseline cannot look up a table, so there is one comparison
    /// for each of them.
    #[derive(Clone, Copy)]
    pub struct Set([V; 4]);

    impl Set {
        /// `0` is always part of it.
        pub fn new(bytes: [u8; 4]) -> Set {
            Set(bytes.map(splat))
        }
        #[inline(always)]
        pub fn hits(&self, v: V) -> V {
            let Set([a, b, c, d]) = *self;
            let (x, y) = (or(eq(v, a), eq(v, b)), or(eq(v, c), eq(v, d)));
            or(or(x, y), eq(v, splat(0)))
        }
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod imp {
    pub type V = [u8; 16];

    fn lanes(f: impl Fn(usize) -> bool) -> V {
        std::array::from_fn(|i| if f(i) { 255 } else { 0 })
    }
    pub fn load(b: &[u8; 16]) -> V {
        *b
    }
    pub fn splat(b: u8) -> V {
        [b; 16]
    }
    pub fn eq(a: V, b: V) -> V {
        lanes(|i| a[i] == b[i])
    }
    pub fn or(a: V, b: V) -> V {
        std::array::from_fn(|i| a[i] | b[i])
    }
    /// White space, including the end of a line.
    pub fn blank(v: V) -> V {
        lanes(|i| matches!(v[i], 9..=13 | b' '))
    }
    pub fn any(v: V) -> bool {
        v != [0; 16]
    }
    fn bits(v: V) -> u32 {
        (0..16).fold(0, |m, i| m | u32::from(v[i] >> 7) << i)
    }
    pub fn mask2(a: V, b: V) -> u32 {
        bits(a) | bits(b) << 16
    }
    pub fn mask(v: [V; 4]) -> u64 {
        u64::from(mask2(v[0], v[1])) | u64::from(mask2(v[2], v[3])) << 32
    }

    /// A few bytes to look for.
    #[derive(Clone, Copy)]
    pub struct Set([bool; 256]);

    impl Set {
        /// `0` is always part of it.
        pub fn new(bytes: [u8; 4]) -> Set {
            let mut set = [false; 256];
            set[0] = true;
            bytes.iter().for_each(|b| set[usize::from(*b)] = true);
            Set(set)
        }
        pub fn hits(&self, v: V) -> V {
            lanes(|i| self.0[usize::from(v[i])])
        }
    }
}

pub use imp::Set;
use imp::V;

#[inline(always)]
fn load(d: &[u8], at: usize) -> V {
    imp::load(d[at..at + 16].try_into().expect("a slice of 16"))
}

/// The number of bytes of a [`Block`].
pub const WIDTH: usize = 64;

#[derive(Clone, Copy)]
pub struct Block([V; 4]);

impl Block {
    /// The 64 bytes at `at`, which have to be there.
    #[inline(always)]
    pub fn load(d: &[u8], at: usize) -> Block {
        let d = &d[at..at + WIDTH];
        Block(std::array::from_fn(|i| load(d, i * 16)))
    }
    #[inline(always)]
    pub fn eq(&self, b: u8) -> u64 {
        let b = imp::splat(b);
        imp::mask(self.0.map(|v| imp::eq(v, b)))
    }
    /// Where one of these bytes is.
    #[inline(always)]
    pub fn any<const N: usize>(&self, set: [u8; N]) -> u64 {
        let set = set.map(imp::splat);
        imp::mask(self.0.map(|v| {
            let hits = set.iter().map(|b| imp::eq(v, *b));
            hits.reduce(imp::or).expect("there is a byte")
        }))
    }
    #[inline(always)]
    pub fn hits(&self, set: &Set) -> u64 {
        imp::mask(self.0.map(|v| set.hits(v)))
    }
    /// Where something else than white space and ends of lines is.
    #[inline(always)]
    pub fn text(&self) -> u64 {
        !imp::mask(self.0.map(imp::blank))
    }
    #[inline(always)]
    pub fn has_nul(&self) -> bool {
        let z = imp::splat(0);
        let [a, b, c, d] = self.0.map(|v| imp::eq(v, z));
        imp::any(imp::or(imp::or(a, b), imp::or(c, d)))
    }
}

/// The bits from `at` on.
#[inline(always)]
pub fn since(mask: u64, at: usize) -> u64 {
    if at < WIDTH { mask & u64::MAX << at } else { 0 }
}

/// The first of `needles` in `d` from `from` on, or the end: 32 bytes at once, then 8, then one.
#[inline(always)]
pub fn find<const N: usize>(d: &[u8], from: usize, needles: [u8; N]) -> usize {
    const ONES: u64 = u64::MAX / 255;
    let mut i = from;
    if i + 32 <= d.len() {
        let vectors = needles.map(imp::splat);
        let hits = |v: V| {
            let all = vectors.iter().map(|n| imp::eq(v, *n));
            all.reduce(imp::or).expect("there is a needle")
        };
        while i + 32 <= d.len() {
            let m = imp::mask2(hits(load(d, i)), hits(load(d, i + 16)));
            if m != 0 {
                return i + m.trailing_zeros() as usize;
            }
            i += 32;
        }
    }
    while let Some(word) = d.get(i..i + 8) {
        let word = u64::from_le_bytes(word.try_into().expect("a slice of 8"));
        // A byte that is zero borrows from its high bit. Only the lowest one is reliable.
        let m = needles.iter().fold(0, |m, b| {
            let x = word ^ (ONES * u64::from(*b));
            m | x.wrapping_sub(ONES) & !x
        });
        let m = m & (ONES << 7);
        if m != 0 {
            return i + m.trailing_zeros() as usize / 8;
        }
        i += 8;
    }
    let rest = d[i..].iter().position(|b| needles.contains(b));
    rest.map_or(d.len(), |n| i + n)
}
