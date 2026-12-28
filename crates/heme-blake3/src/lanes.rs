//! Vectors of 32-bit words. Four lanes use the baseline of the target. Eight lanes are a pair of
//! those, which keeps the execution units of a wide core busy, or one AVX2 register.

pub trait Lanes: Copy {
    const N: usize;
    fn splat(w: u32) -> Self;
    /// The first `N` words.
    fn load(w: &[u32]) -> Self;
    fn store(self, w: &mut [u32]);
    fn add(self, o: Self) -> Self;
    fn xor(self, o: Self) -> Self;
    /// Rotations to the right.
    fn rot16(self) -> Self;
    fn rot12(self) -> Self;
    fn rot8(self) -> Self;
    fn rot7(self) -> Self;
    /// The words of `N` blocks of 64 bytes, which start at `at` and then every 1,024 bytes: word
    /// `i` of all blocks is vector `i`.
    fn blocks(d: &[u8], at: usize) -> [Self; 16];
}

/// One vector with a row of the state, for a single block.
pub trait Row: Lanes {
    /// Moves every lane down by one, two or three places.
    fn turn1(self) -> Self;
    fn turn2(self) -> Self;
    fn turn3(self) -> Self;
}

#[cfg(target_arch = "aarch64")]
mod imp {
    use super::{Lanes, Row};
    use std::arch::aarch64::*;

    #[derive(Clone, Copy)]
    pub struct Four(uint32x4_t);

    macro_rules! neon {
        ($e:expr) => {
            // SAFETY: NEON is part of the aarch64 baseline.
            unsafe { $e }
        };
    }

    impl Four {
        #[inline(always)]
        fn bytes(b: &[u8; 16]) -> Four {
            // SAFETY: NEON is part of the aarch64 baseline and `b` holds 16 readable bytes.
            Four(unsafe { vreinterpretq_u32_u8(vld1q_u8(b.as_ptr())) })
        }
    }

    impl Lanes for Four {
        const N: usize = 4;
        #[inline(always)]
        fn splat(w: u32) -> Four {
            Four(neon!(vdupq_n_u32(w)))
        }
        #[inline(always)]
        fn load(w: &[u32]) -> Four {
            let w: &[u32; 4] = w[..4].try_into().expect("a slice of 4");
            // SAFETY: NEON is part of the aarch64 baseline and `w` holds four words.
            Four(unsafe { vld1q_u32(w.as_ptr()) })
        }
        #[inline(always)]
        fn store(self, w: &mut [u32]) {
            let w: &mut [u32; 4] = (&mut w[..4]).try_into().expect("a slice of 4");
            // SAFETY: NEON is part of the aarch64 baseline and `w` holds four words.
            unsafe { vst1q_u32(w.as_mut_ptr(), self.0) }
        }
        #[inline(always)]
        fn add(self, o: Four) -> Four {
            Four(neon!(vaddq_u32(self.0, o.0)))
        }
        #[inline(always)]
        fn xor(self, o: Four) -> Four {
            Four(neon!(veorq_u32(self.0, o.0)))
        }
        #[inline(always)]
        fn rot16(self) -> Four {
            Four(neon!(vreinterpretq_u32_u16(vrev32q_u16(
                vreinterpretq_u16_u32(self.0)
            ))))
        }
        #[inline(always)]
        fn rot12(self) -> Four {
            Four(neon!(vsriq_n_u32::<12>(vshlq_n_u32::<20>(self.0), self.0)))
        }
        #[inline(always)]
        fn rot8(self) -> Four {
            const TABLE: [u8; 16] = [1, 2, 3, 0, 5, 6, 7, 4, 9, 10, 11, 8, 13, 14, 15, 12];
            // SAFETY: NEON is part of the aarch64 baseline and TABLE holds 16 bytes.
            Four(unsafe {
                vreinterpretq_u32_u8(vqtbl1q_u8(
                    vreinterpretq_u8_u32(self.0),
                    vld1q_u8(TABLE.as_ptr()),
                ))
            })
        }
        #[inline(always)]
        fn rot7(self) -> Four {
            Four(neon!(vsriq_n_u32::<7>(vshlq_n_u32::<25>(self.0), self.0)))
        }
        #[inline(always)]
        fn blocks(d: &[u8], at: usize) -> [Four; 16] {
            super::blocks_of_four(d, at, Four::bytes, |r| {
                neon!({
                    let (a, b) = (vtrnq_u32(r[0].0, r[1].0), vtrnq_u32(r[2].0, r[3].0));
                    let pair = |x, y| (vreinterpretq_u64_u32(x), vreinterpretq_u64_u32(y));
                    let (e, f) = (pair(a.0, b.0), pair(a.1, b.1));
                    [
                        Four(vreinterpretq_u32_u64(vtrn1q_u64(e.0, e.1))),
                        Four(vreinterpretq_u32_u64(vtrn1q_u64(f.0, f.1))),
                        Four(vreinterpretq_u32_u64(vtrn2q_u64(e.0, e.1))),
                        Four(vreinterpretq_u32_u64(vtrn2q_u64(f.0, f.1))),
                    ]
                })
            })
        }
    }

    impl Row for Four {
        #[inline(always)]
        fn turn1(self) -> Four {
            Four(neon!(vextq_u32::<1>(self.0, self.0)))
        }
        #[inline(always)]
        fn turn2(self) -> Four {
            Four(neon!(vextq_u32::<2>(self.0, self.0)))
        }
        #[inline(always)]
        fn turn3(self) -> Four {
            Four(neon!(vextq_u32::<3>(self.0, self.0)))
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[allow(unused_unsafe)]
mod imp {
    use super::{Lanes, Row};
    use std::arch::x86_64::*;

    #[derive(Clone, Copy)]
    pub struct Four(__m128i);

    macro_rules! sse {
        ($e:expr) => {
            // SAFETY: SSE2 is part of the x86-64 baseline.
            unsafe { $e }
        };
    }

    impl Four {
        #[inline(always)]
        fn bytes(b: &[u8; 16]) -> Four {
            // SAFETY: SSE2 is part of the x86-64 baseline and `b` holds 16 readable bytes.
            Four(unsafe { _mm_loadu_si128(b.as_ptr().cast()) })
        }
    }

    impl Lanes for Four {
        const N: usize = 4;
        #[inline(always)]
        fn splat(w: u32) -> Four {
            Four(sse!(_mm_set1_epi32(w as i32)))
        }
        #[inline(always)]
        fn load(w: &[u32]) -> Four {
            let w: &[u32; 4] = w[..4].try_into().expect("a slice of 4");
            // SAFETY: SSE2 is part of the x86-64 baseline and `w` holds four words.
            Four(unsafe { _mm_loadu_si128(w.as_ptr().cast()) })
        }
        #[inline(always)]
        fn store(self, w: &mut [u32]) {
            let w: &mut [u32; 4] = (&mut w[..4]).try_into().expect("a slice of 4");
            // SAFETY: SSE2 is part of the x86-64 baseline and `w` holds four words.
            unsafe { _mm_storeu_si128(w.as_mut_ptr().cast(), self.0) }
        }
        #[inline(always)]
        fn add(self, o: Four) -> Four {
            Four(sse!(_mm_add_epi32(self.0, o.0)))
        }
        #[inline(always)]
        fn xor(self, o: Four) -> Four {
            Four(sse!(_mm_xor_si128(self.0, o.0)))
        }
        #[inline(always)]
        fn rot16(self) -> Four {
            Four(sse!(_mm_shufflehi_epi16::<0xb1>(
                _mm_shufflelo_epi16::<0xb1>(self.0)
            )))
        }
        #[inline(always)]
        fn rot12(self) -> Four {
            Four(sse!(_mm_or_si128(
                _mm_srli_epi32::<12>(self.0),
                _mm_slli_epi32::<20>(self.0)
            )))
        }
        #[inline(always)]
        fn rot8(self) -> Four {
            Four(sse!(_mm_or_si128(
                _mm_srli_epi32::<8>(self.0),
                _mm_slli_epi32::<24>(self.0)
            )))
        }
        #[inline(always)]
        fn rot7(self) -> Four {
            Four(sse!(_mm_or_si128(
                _mm_srli_epi32::<7>(self.0),
                _mm_slli_epi32::<25>(self.0)
            )))
        }
        #[inline(always)]
        fn blocks(d: &[u8], at: usize) -> [Four; 16] {
            super::blocks_of_four(d, at, Four::bytes, |r| {
                sse!({
                    let (a, b) = (
                        _mm_unpacklo_epi32(r[0].0, r[1].0),
                        _mm_unpacklo_epi32(r[2].0, r[3].0),
                    );
                    let (e, f) = (
                        _mm_unpackhi_epi32(r[0].0, r[1].0),
                        _mm_unpackhi_epi32(r[2].0, r[3].0),
                    );
                    [
                        Four(_mm_unpacklo_epi64(a, b)),
                        Four(_mm_unpackhi_epi64(a, b)),
                        Four(_mm_unpacklo_epi64(e, f)),
                        Four(_mm_unpackhi_epi64(e, f)),
                    ]
                })
            })
        }
    }

    impl Row for Four {
        #[inline(always)]
        fn turn1(self) -> Four {
            Four(sse!(_mm_shuffle_epi32::<0b00_11_10_01>(self.0)))
        }
        #[inline(always)]
        fn turn2(self) -> Four {
            Four(sse!(_mm_shuffle_epi32::<0b01_00_11_10>(self.0)))
        }
        #[inline(always)]
        fn turn3(self) -> Four {
            Four(sse!(_mm_shuffle_epi32::<0b10_01_00_11>(self.0)))
        }
    }

    /// Eight lanes in one register. Its functions are only called, and inlined, where the caller
    /// made sure of AVX2.
    #[derive(Clone, Copy)]
    pub struct Avx2(__m256i);

    macro_rules! avx {
        ($e:expr) => {
            // SAFETY: the caller made sure of AVX2.
            unsafe { $e }
        };
    }

    impl Lanes for Avx2 {
        const N: usize = 8;
        #[inline(always)]
        fn splat(w: u32) -> Avx2 {
            Avx2(avx!(_mm256_set1_epi32(w as i32)))
        }
        #[inline(always)]
        fn load(w: &[u32]) -> Avx2 {
            let w: &[u32; 8] = w[..8].try_into().expect("a slice of 8");
            // SAFETY: the caller made sure of AVX2, and `w` holds eight words.
            Avx2(unsafe { _mm256_loadu_si256(w.as_ptr().cast()) })
        }
        #[inline(always)]
        fn store(self, w: &mut [u32]) {
            let w: &mut [u32; 8] = (&mut w[..8]).try_into().expect("a slice of 8");
            // SAFETY: the caller made sure of AVX2, and `w` holds eight words.
            unsafe { _mm256_storeu_si256(w.as_mut_ptr().cast(), self.0) }
        }
        #[inline(always)]
        fn add(self, o: Avx2) -> Avx2 {
            Avx2(avx!(_mm256_add_epi32(self.0, o.0)))
        }
        #[inline(always)]
        fn xor(self, o: Avx2) -> Avx2 {
            Avx2(avx!(_mm256_xor_si256(self.0, o.0)))
        }
        #[inline(always)]
        fn rot16(self) -> Avx2 {
            Avx2(avx!(_mm256_shuffle_epi8(
                self.0,
                _mm256_setr_epi8(
                    2, 3, 0, 1, 6, 7, 4, 5, 10, 11, 8, 9, 14, 15, 12, 13, //
                    2, 3, 0, 1, 6, 7, 4, 5, 10, 11, 8, 9, 14, 15, 12, 13,
                ),
            )))
        }
        #[inline(always)]
        fn rot12(self) -> Avx2 {
            Avx2(avx!(_mm256_or_si256(
                _mm256_srli_epi32::<12>(self.0),
                _mm256_slli_epi32::<20>(self.0)
            )))
        }
        #[inline(always)]
        fn rot8(self) -> Avx2 {
            Avx2(avx!(_mm256_shuffle_epi8(
                self.0,
                _mm256_setr_epi8(
                    1, 2, 3, 0, 5, 6, 7, 4, 9, 10, 11, 8, 13, 14, 15, 12, //
                    1, 2, 3, 0, 5, 6, 7, 4, 9, 10, 11, 8, 13, 14, 15, 12,
                ),
            )))
        }
        #[inline(always)]
        fn rot7(self) -> Avx2 {
            Avx2(avx!(_mm256_or_si256(
                _mm256_srli_epi32::<7>(self.0),
                _mm256_slli_epi32::<25>(self.0)
            )))
        }
        #[inline(always)]
        fn blocks(d: &[u8], at: usize) -> [Avx2; 16] {
            let (a, b) = (Avx2::half(d, at), Avx2::half(d, at + 32));
            [
                a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], //
                b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
            ]
        }
    }

    impl Avx2 {
        /// The first eight words of eight blocks, turned as in [`Lanes::blocks`].
        ///
        /// There is no closure in here: one that goes to a function of the standard library is compiled there, without AVX2, and
        /// then every instruction becomes a call.
        #[inline(always)]
        fn half(d: &[u8], at: usize) -> [Avx2; 8] {
            macro_rules! row {
                ($k:literal) => {{
                    let from = at + $k * 1024;
                    let b: &[u8; 32] = d[from..from + 32].try_into().expect("a slice of 32");
                    _mm256_loadu_si256(b.as_ptr().cast())
                }};
            }
            // Rows 0-3 and 4-7: words, then pairs of words.
            macro_rules! quarter {
                ($a:expr, $b:expr, $c:expr, $d:expr) => {{
                    let (a, b, c, d) = ($a, $b, $c, $d);
                    let (ab, cd) = (_mm256_unpacklo_epi32(a, b), _mm256_unpacklo_epi32(c, d));
                    let (ef, gh) = (_mm256_unpackhi_epi32(a, b), _mm256_unpackhi_epi32(c, d));
                    [
                        _mm256_unpacklo_epi64(ab, cd),
                        _mm256_unpackhi_epi64(ab, cd),
                        _mm256_unpacklo_epi64(ef, gh),
                        _mm256_unpackhi_epi64(ef, gh),
                    ]
                }};
            }
            // SAFETY: the caller made sure of AVX2, and each load is from an array of 32 readable bytes.
            unsafe {
                let r = [
                    row!(0),
                    row!(1),
                    row!(2),
                    row!(3),
                    row!(4),
                    row!(5),
                    row!(6),
                    row!(7),
                ];
                let x = quarter!(r[0], r[1], r[2], r[3]);
                let y = quarter!(r[4], r[5], r[6], r[7]);
                [
                    Avx2(_mm256_permute2x128_si256::<0x20>(x[0], y[0])),
                    Avx2(_mm256_permute2x128_si256::<0x20>(x[1], y[1])),
                    Avx2(_mm256_permute2x128_si256::<0x20>(x[2], y[2])),
                    Avx2(_mm256_permute2x128_si256::<0x20>(x[3], y[3])),
                    Avx2(_mm256_permute2x128_si256::<0x31>(x[0], y[0])),
                    Avx2(_mm256_permute2x128_si256::<0x31>(x[1], y[1])),
                    Avx2(_mm256_permute2x128_si256::<0x31>(x[2], y[2])),
                    Avx2(_mm256_permute2x128_si256::<0x31>(x[3], y[3])),
                ]
            }
        }
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod imp {
    use super::{Lanes, Row};

    #[derive(Clone, Copy)]
    pub struct Four([u32; 4]);

    impl Lanes for Four {
        const N: usize = 4;
        fn splat(w: u32) -> Four {
            Four([w; 4])
        }
        fn load(w: &[u32]) -> Four {
            Four(w[..4].try_into().expect("a slice of 4"))
        }
        fn store(self, w: &mut [u32]) {
            w[..4].copy_from_slice(&self.0);
        }
        fn add(self, o: Four) -> Four {
            Four(std::array::from_fn(|i| self.0[i].wrapping_add(o.0[i])))
        }
        fn xor(self, o: Four) -> Four {
            Four(std::array::from_fn(|i| self.0[i] ^ o.0[i]))
        }
        fn rot16(self) -> Four {
            Four(self.0.map(|w| w.rotate_right(16)))
        }
        fn rot12(self) -> Four {
            Four(self.0.map(|w| w.rotate_right(12)))
        }
        fn rot8(self) -> Four {
            Four(self.0.map(|w| w.rotate_right(8)))
        }
        fn rot7(self) -> Four {
            Four(self.0.map(|w| w.rotate_right(7)))
        }
        fn blocks(d: &[u8], at: usize) -> [Four; 16] {
            let row = |b: &[u8; 16]| {
                let (w, _) = b.as_chunks::<4>();
                Four(std::array::from_fn(|i| u32::from_le_bytes(w[i])))
            };
            super::blocks_of_four(d, at, row, |r| {
                std::array::from_fn(|i| Four(r.map(|r| r.0[i])))
            })
        }
    }

    impl Row for Four {
        fn turn1(self) -> Four {
            Four(std::array::from_fn(|i| self.0[(i + 1) % 4]))
        }
        fn turn2(self) -> Four {
            Four(std::array::from_fn(|i| self.0[(i + 2) % 4]))
        }
        fn turn3(self) -> Four {
            Four(std::array::from_fn(|i| self.0[(i + 3) % 4]))
        }
    }
}

/// [`Lanes::blocks`] for four lanes: a load for each quarter of each block, and four transposes.
#[inline(always)]
fn blocks_of_four<V: Copy>(
    d: &[u8],
    at: usize,
    load: impl Fn(&[u8; 16]) -> V,
    transpose: impl Fn([V; 4]) -> [V; 4],
) -> [V; 16] {
    let quarter = |q: usize| {
        let row = |k: usize| {
            let from = at + k * 1024 + q * 16;
            load(d[from..from + 16].try_into().expect("a slice of 16"))
        };
        transpose([row(0), row(1), row(2), row(3)])
    };
    let q = [quarter(0), quarter(1), quarter(2), quarter(3)];
    std::array::from_fn(|i| q[i / 4][i % 4])
}

#[cfg(target_arch = "x86_64")]
pub use imp::Avx2;
pub use imp::Four;

/// Twice the lanes of `V`.
#[derive(Clone, Copy)]
pub struct Pair<V>(V, V);

impl<V: Lanes> Lanes for Pair<V> {
    const N: usize = 2 * V::N;
    #[inline(always)]
    fn splat(w: u32) -> Self {
        Pair(V::splat(w), V::splat(w))
    }
    #[inline(always)]
    fn load(w: &[u32]) -> Self {
        Pair(V::load(w), V::load(&w[V::N..]))
    }
    #[inline(always)]
    fn store(self, w: &mut [u32]) {
        let (a, b) = w.split_at_mut(V::N);
        self.0.store(a);
        self.1.store(b);
    }
    #[inline(always)]
    fn add(self, o: Self) -> Self {
        Pair(self.0.add(o.0), self.1.add(o.1))
    }
    #[inline(always)]
    fn xor(self, o: Self) -> Self {
        Pair(self.0.xor(o.0), self.1.xor(o.1))
    }
    #[inline(always)]
    fn rot16(self) -> Self {
        Pair(self.0.rot16(), self.1.rot16())
    }
    #[inline(always)]
    fn rot12(self) -> Self {
        Pair(self.0.rot12(), self.1.rot12())
    }
    #[inline(always)]
    fn rot8(self) -> Self {
        Pair(self.0.rot8(), self.1.rot8())
    }
    #[inline(always)]
    fn rot7(self) -> Self {
        Pair(self.0.rot7(), self.1.rot7())
    }
    #[inline(always)]
    fn blocks(d: &[u8], at: usize) -> [Self; 16] {
        let (a, b) = (V::blocks(d, at), V::blocks(d, at + V::N * 1024));
        std::array::from_fn(|i| Pair(a[i], b[i]))
    }
}
