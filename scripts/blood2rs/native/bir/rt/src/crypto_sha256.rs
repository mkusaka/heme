//! SHA-256 block compression adapted from `crates/heme-rt/src/sha256.rs`.
//! Retain its ARM, SHA-NI, AVX2 and scalar paths in the standalone BIR runtime.

use crate::{Slice, memory::views::invalid_raw_parts};

/// Compress whole blocks into the first eight checked state words.
#[inline]
pub fn sha256_blocks(state: Slice<u32>, bytes: Slice<u8>) {
    let len = bytes.len & !63;
    if len == 0 {
        return;
    }
    if len > isize::MAX as u64 {
        invalid_raw_parts();
    }
    let home = state.data.project::<[u32; 8]>(0);
    let mut words = home.read();
    {
        // SAFETY: The checked byte slice lends all initialized input bytes. The bound
        // above covers Rust's slice limit, and `words` is a separate stack copy of
        // the checked state, so the compressor cannot write through the input loan.
        let input = unsafe { core::slice::from_raw_parts(bytes.data.as_raw(), len as usize) };
        blocks(&mut words, input);
    }
    home.write(words);
    wipe_schedule(&mut words);
}

fn wipe_schedule(schedule: &mut [u32]) {
    for word in schedule {
        // SAFETY: Each element is an initialized, uniquely borrowed schedule word.
        unsafe { core::ptr::write_volatile(word, 0) };
    }
}

#[repr(align(16))]
struct Table([u32; 64]);

static K: Table = Table([
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
]);

/// Adds every whole block of 64 bytes to `state`.
#[inline]
fn blocks(state: &mut [u32; 8], blocks: &[u8]) {
    let blocks = blocks.as_chunks::<64>().0;
    #[cfg(target_arch = "aarch64")]
    if std::arch::is_aarch64_feature_detected!("sha2") {
        // SAFETY: the processor has the instructions.
        return unsafe { arm(state, blocks) };
    }
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("sha")
        && is_x86_feature_detected!("ssse3")
        && is_x86_feature_detected!("sse4.1")
    {
        // SAFETY: the processor has the instructions.
        return unsafe { sha_ni(state, blocks) };
    }
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2")
        && is_x86_feature_detected!("bmi1")
        && is_x86_feature_detected!("bmi2")
    {
        // SAFETY: the processor has the instructions.
        return unsafe { avx2::blocks(state, blocks) };
    }
    scalar(state, blocks);
}

/// FIPS 180-4, 6.2.2.
#[inline]
fn scalar(state: &mut [u32; 8], blocks: &[[u8; 64]]) {
    let mut w = [0u32; 64];
    for block in blocks {
        for (w, b) in w.iter_mut().zip(block.as_chunks::<4>().0) {
            *w = u32::from_be_bytes(*b);
        }
        for i in 16..64 {
            let (a, b) = (w[i - 15], w[i - 2]);
            let s0 = a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3);
            let s1 = b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for (w, k) in w.iter().zip(&K.0) {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(*k)
                .wrapping_add(*w);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & (b | c)) | (b & c);
            (h, g, f, e) = (g, f, e, d.wrapping_add(t1));
            (d, c, b, a) = (c, b, a, t1.wrapping_add(s0).wrapping_add(maj));
        }
        for (s, n) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(n);
        }
    }
    // The schedule tells about the message.
    wipe_schedule(&mut w);
}

/// # Safety
/// The processor has the SHA-256 instructions.
#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon,sha2")]
#[allow(unused_assignments, reason = "the last steps make no new schedule")]
unsafe fn arm(state: &mut [u32; 8], blocks: &[[u8; 64]]) {
    use std::arch::aarch64::*;
    // SAFETY: every load and store stays within an array of the length in its type.
    unsafe {
        let mut abcd = vld1q_u32(state.as_ptr());
        let mut efgh = vld1q_u32(state.as_ptr().add(4));
        for block in blocks {
            let (abcd0, efgh0) = (abcd, efgh);
            let load =
                |i: usize| vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(block.as_ptr().add(16 * i))));
            let (mut m0, mut m1, mut m2, mut m3) = (load(0), load(1), load(2), load(3));
            macro_rules! step {
                ($g:literal, $m0:ident, $m1:ident, $m2:ident, $m3:ident) => {{
                    let wk = vaddq_u32($m0, vld1q_u32(K.0.as_ptr().add(4 * $g)));
                    if $g < 12 {
                        $m0 = vsha256su1q_u32(vsha256su0q_u32($m0, $m1), $m2, $m3);
                    }
                    let before = abcd;
                    abcd = vsha256hq_u32(abcd, efgh, wk);
                    efgh = vsha256h2q_u32(efgh, before, wk);
                }};
            }
            step!(0, m0, m1, m2, m3);
            step!(1, m1, m2, m3, m0);
            step!(2, m2, m3, m0, m1);
            step!(3, m3, m0, m1, m2);
            step!(4, m0, m1, m2, m3);
            step!(5, m1, m2, m3, m0);
            step!(6, m2, m3, m0, m1);
            step!(7, m3, m0, m1, m2);
            step!(8, m0, m1, m2, m3);
            step!(9, m1, m2, m3, m0);
            step!(10, m2, m3, m0, m1);
            step!(11, m3, m0, m1, m2);
            step!(12, m0, m1, m2, m3);
            step!(13, m1, m2, m3, m0);
            step!(14, m2, m3, m0, m1);
            step!(15, m3, m0, m1, m2);
            abcd = vaddq_u32(abcd, abcd0);
            efgh = vaddq_u32(efgh, efgh0);
        }
        vst1q_u32(state.as_mut_ptr(), abcd);
        vst1q_u32(state.as_mut_ptr().add(4), efgh);
    }
}

/// # Safety
/// The processor has SHA, SSSE3 and SSE4.1.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sha,ssse3,sse4.1")]
#[allow(unused_assignments, reason = "the last steps make no new schedule")]
unsafe fn sha_ni(state: &mut [u32; 8], blocks: &[[u8; 64]]) {
    use std::arch::x86_64::*;
    // SAFETY: every load and store stays within an array of the length in its type.
    unsafe {
        let swap = _mm_set_epi64x(0x0c0d_0e0f_0809_0a0b, 0x0405_0607_0001_0203);
        let low = _mm_shuffle_epi32::<0xb1>(_mm_loadu_si128(state.as_ptr().cast()));
        let high = _mm_shuffle_epi32::<0x1b>(_mm_loadu_si128(state.as_ptr().add(4).cast()));
        let mut abef = _mm_alignr_epi8::<8>(low, high);
        let mut cdgh = _mm_blend_epi16::<0xf0>(high, low);
        for block in blocks {
            let (abef0, cdgh0) = (abef, cdgh);
            let load = |i: usize| {
                _mm_shuffle_epi8(_mm_loadu_si128(block.as_ptr().add(16 * i).cast()), swap)
            };
            let (mut m0, mut m1, mut m2, mut m3) = (load(0), load(1), load(2), load(3));
            macro_rules! step {
                ($g:literal, $m0:ident, $m1:ident, $m2:ident, $m3:ident) => {{
                    let wk = _mm_add_epi32($m0, _mm_load_si128(K.0.as_ptr().add(4 * $g).cast()));
                    if $g < 12 {
                        let next = _mm_sha256msg1_epu32($m0, $m1);
                        let next = _mm_add_epi32(next, _mm_alignr_epi8::<4>($m3, $m2));
                        $m0 = _mm_sha256msg2_epu32(next, $m3);
                    }
                    cdgh = _mm_sha256rnds2_epu32(cdgh, abef, wk);
                    abef = _mm_sha256rnds2_epu32(abef, cdgh, _mm_shuffle_epi32::<0x0e>(wk));
                }};
            }
            step!(0, m0, m1, m2, m3);
            step!(1, m1, m2, m3, m0);
            step!(2, m2, m3, m0, m1);
            step!(3, m3, m0, m1, m2);
            step!(4, m0, m1, m2, m3);
            step!(5, m1, m2, m3, m0);
            step!(6, m2, m3, m0, m1);
            step!(7, m3, m0, m1, m2);
            step!(8, m0, m1, m2, m3);
            step!(9, m1, m2, m3, m0);
            step!(10, m2, m3, m0, m1);
            step!(11, m3, m0, m1, m2);
            step!(12, m0, m1, m2, m3);
            step!(13, m1, m2, m3, m0);
            step!(14, m2, m3, m0, m1);
            step!(15, m3, m0, m1, m2);
            abef = _mm_add_epi32(abef, abef0);
            cdgh = _mm_add_epi32(cdgh, cdgh0);
        }
        let low = _mm_shuffle_epi32::<0x1b>(abef);
        let high = _mm_shuffle_epi32::<0xb1>(cdgh);
        _mm_storeu_si128(
            state.as_mut_ptr().cast(),
            _mm_blend_epi16::<0xf0>(low, high),
        );
        _mm_storeu_si128(
            state.as_mut_ptr().add(4).cast(),
            _mm_alignr_epi8::<8>(high, low),
        );
    }
}

/// `compiler/llvm/crypto/sha256_avx2.blood`: the schedules of eight blocks at once, or of four, while
/// the rounds of the blocks before them run on the integer units.
#[cfg(target_arch = "x86_64")]
mod avx2 {
    use super::K;
    use std::arch::x86_64::*;

    /// One word of eight blocks in each row.
    #[repr(C, align(32))]
    struct Eight([[u32; 8]; 64]);
    /// One word of four blocks in each row.
    #[repr(C, align(16))]
    struct Four([[u32; 4]; 64]);

    /// Eight rounds, with `$wk` as the sum of schedule and constant for a round. The names turn by one
    /// with each round, so that nothing moves.
    macro_rules! eight_rounds {
        ($s:ident, $wk:expr) => {{
            let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = $s;
            eight_rounds!(@ $wk, 0, a b c d e f g h);
            eight_rounds!(@ $wk, 1, h a b c d e f g);
            eight_rounds!(@ $wk, 2, g h a b c d e f);
            eight_rounds!(@ $wk, 3, f g h a b c d e);
            eight_rounds!(@ $wk, 4, e f g h a b c d);
            eight_rounds!(@ $wk, 5, d e f g h a b c);
            eight_rounds!(@ $wk, 6, c d e f g h a b);
            eight_rounds!(@ $wk, 7, b c d e f g h a);
            $s = [a, b, c, d, e, f, g, h];
        }};
        (@ $wk:expr, $k:literal, $a:ident $b:ident $c:ident $d:ident $e:ident $f:ident $g:ident $h:ident) => {
            let s1 = $e.rotate_right(6) ^ $e.rotate_right(11) ^ $e.rotate_right(25);
            let ch = ($e & $f) ^ (!$e & $g);
            let t1 = $h.wrapping_add($wk($k)).wrapping_add(ch).wrapping_add(s1);
            let s0 = $a.rotate_right(2) ^ $a.rotate_right(13) ^ $a.rotate_right(22);
            let maj = ($a & ($b | $c)) | ($b & $c);
            $d = $d.wrapping_add(t1);
            $h = t1.wrapping_add(s0.wrapping_add(maj));
        };
    }

    fn add(state: &mut [u32; 8], more: [u32; 8]) {
        for (s, n) in state.iter_mut().zip(more) {
            *s = s.wrapping_add(n);
        }
    }

    macro_rules! rotate {
        ($srl:ident, $sll:ident, $or:ident, $v:expr, $n:literal) => {
            $or($srl::<$n>($v), $sll::<{ 32 - $n }>($v))
        };
    }

    #[inline]
    #[target_feature(enable = "avx2,bmi1,bmi2")]
    fn swap() -> __m128i {
        _mm_set_epi64x(0x0c0d_0e0f_0809_0a0b, 0x0405_0607_0001_0203)
    }

    /// Words `at..at + 4` of the blocks, big-endian.
    #[inline]
    #[target_feature(enable = "avx2,bmi1,bmi2")]
    fn load(block: &[u8; 64], at: usize) -> __m128i {
        let part: &[u8; 16] = block[4 * at..].first_chunk().expect("16 bytes");
        // SAFETY: `part` has 16 bytes.
        _mm_shuffle_epi8(unsafe { _mm_loadu_si128(part.as_ptr().cast()) }, swap())
    }

    /// `push_load_transpose8_group`: words `at..at + 4` of eight blocks, plain and with the constant.
    #[inline]
    #[target_feature(enable = "avx2,bmi1,bmi2")]
    fn load8(blocks: &[[u8; 64]; 8], at: usize, w: &mut Eight, wk: &mut Eight) {
        let pair = |i: usize| {
            _mm256_inserti128_si256::<1>(
                _mm256_castsi128_si256(load(&blocks[i], at)),
                load(&blocks[i + 4], at),
            )
        };
        let u = [pair(0), pair(1), pair(2), pair(3)];
        let t0 = _mm256_unpacklo_epi32(u[0], u[1]);
        let t1 = _mm256_unpacklo_epi32(u[2], u[3]);
        let t2 = _mm256_unpackhi_epi32(u[0], u[1]);
        let t3 = _mm256_unpackhi_epi32(u[2], u[3]);
        let q = [
            _mm256_unpacklo_epi64(t0, t1),
            _mm256_unpackhi_epi64(t0, t1),
            _mm256_unpacklo_epi64(t2, t3),
            _mm256_unpackhi_epi64(t2, t3),
        ];
        for (r, q) in q.into_iter().enumerate() {
            put8(w, wk, at + r, q);
        }
    }

    #[inline]
    #[target_feature(enable = "avx2,bmi1,bmi2")]
    fn put8(w: &mut Eight, wk: &mut Eight, at: usize, v: __m256i) {
        let sum = _mm256_add_epi32(v, _mm256_set1_epi32(K.0[at] as i32));
        let (w, wk) = (&mut w.0[at], &mut wk.0[at]);
        // SAFETY: a row has 32 bytes and is aligned to them.
        unsafe {
            _mm256_store_si256(w.as_mut_ptr().cast(), v);
            _mm256_store_si256(wk.as_mut_ptr().cast(), sum);
        }
    }

    /// `push_expand8_step`: word `u` of eight schedules.
    #[inline]
    #[target_feature(enable = "avx2,bmi1,bmi2")]
    fn expand8(w: &mut Eight, wk: &mut Eight, u: usize) {
        let get = |back: usize| {
            let row = &w.0[u - back];
            // SAFETY: a row has 32 bytes and is aligned to them.
            unsafe { _mm256_load_si256(row.as_ptr().cast()) }
        };
        let (w15, w2, w16, w7) = (get(15), get(2), get(16), get(7));
        macro_rules! ror {
            ($v:expr, $n:literal) => {
                rotate!(
                    _mm256_srli_epi32,
                    _mm256_slli_epi32,
                    _mm256_or_si256,
                    $v,
                    $n
                )
            };
        }
        let s0 = _mm256_xor_si256(
            _mm256_xor_si256(ror!(w15, 7), ror!(w15, 18)),
            _mm256_srli_epi32::<3>(w15),
        );
        let s1 = _mm256_xor_si256(
            _mm256_xor_si256(ror!(w2, 17), ror!(w2, 19)),
            _mm256_srli_epi32::<10>(w2),
        );
        let v = _mm256_add_epi32(_mm256_add_epi32(w16, s0), _mm256_add_epi32(w7, s1));
        put8(w, wk, u, v);
    }

    /// `@__blood_sha256_avx2_step`: the rounds of eight blocks from `now`, and between them the schedules
    /// of the next eight into `next`.
    #[inline(never)]
    #[target_feature(enable = "avx2,bmi1,bmi2")]
    fn step(
        state: &mut [u32; 8],
        now: &Eight,
        next: &mut Eight,
        w: &mut Eight,
        blocks: &[[u8; 64]; 8],
    ) {
        for lane in 0..2 {
            let mut s = *state;
            for half in 0..2 {
                load8(blocks, 8 * lane + 4 * half, w, next);
                for r in 0..4 {
                    let rows: &[[u32; 8]; 8] = now.0[32 * half + 8 * r..]
                        .first_chunk()
                        .expect("eight rows");
                    eight_rounds!(s, |k: usize| rows[k][lane]);
                }
            }
            add(state, s);
        }
        for lane in 2..8 {
            let mut s = *state;
            for r in 0..8 {
                expand8(w, next, 8 * lane + r);
                let rows: &[[u32; 8]; 8] = now.0[8 * r..].first_chunk().expect("eight rows");
                eight_rounds!(s, |k: usize| rows[k][lane]);
            }
            add(state, s);
        }
    }

    /// `@__blood_sha256_avx2_4`: four to seven blocks.
    #[inline(never)]
    #[target_feature(enable = "avx2,bmi1,bmi2")]
    fn four(state: &mut [u32; 8], blocks: &[[u8; 64]]) {
        let (first, rest) = blocks.split_first_chunk::<4>().expect("four blocks");
        let mut w = Four([[0; 4]; 64]);
        let put = |row: &mut [u32; 4], v: __m128i| {
            // SAFETY: a row has 16 bytes and is aligned to them.
            unsafe { _mm_store_si128(row.as_mut_ptr().cast(), v) }
        };
        let get = |row: &[u32; 4]| {
            // SAFETY: as above.
            unsafe { _mm_load_si128(row.as_ptr().cast()) }
        };
        for g in 0..4 {
            let m = [
                load(&first[0], 4 * g),
                load(&first[1], 4 * g),
                load(&first[2], 4 * g),
                load(&first[3], 4 * g),
            ];
            let (t0, t1) = (
                _mm_unpacklo_epi32(m[0], m[1]),
                _mm_unpacklo_epi32(m[2], m[3]),
            );
            let (t2, t3) = (
                _mm_unpackhi_epi32(m[0], m[1]),
                _mm_unpackhi_epi32(m[2], m[3]),
            );
            put(&mut w.0[4 * g], _mm_unpacklo_epi64(t0, t1));
            put(&mut w.0[4 * g + 1], _mm_unpackhi_epi64(t0, t1));
            put(&mut w.0[4 * g + 2], _mm_unpacklo_epi64(t2, t3));
            put(&mut w.0[4 * g + 3], _mm_unpackhi_epi64(t2, t3));
        }
        macro_rules! ror {
            ($v:expr, $n:literal) => {
                rotate!(_mm_srli_epi32, _mm_slli_epi32, _mm_or_si128, $v, $n)
            };
        }
        // `push_expand4_inplace_step`: the word that no later one needs gets its constant.
        for u in 16..64 {
            let (w15, w2, w16, w7) = (
                get(&w.0[u - 15]),
                get(&w.0[u - 2]),
                get(&w.0[u - 16]),
                get(&w.0[u - 7]),
            );
            let s0 = _mm_xor_si128(
                _mm_xor_si128(ror!(w15, 7), ror!(w15, 18)),
                _mm_srli_epi32::<3>(w15),
            );
            let s1 = _mm_xor_si128(
                _mm_xor_si128(ror!(w2, 17), ror!(w2, 19)),
                _mm_srli_epi32::<10>(w2),
            );
            put(
                &mut w.0[u],
                _mm_add_epi32(_mm_add_epi32(w16, s0), _mm_add_epi32(w7, s1)),
            );
            put(
                &mut w.0[u - 16],
                _mm_add_epi32(w16, _mm_set1_epi32(K.0[u - 16] as i32)),
            );
        }
        for u in 48..64 {
            let sum = _mm_add_epi32(get(&w.0[u]), _mm_set1_epi32(K.0[u] as i32));
            put(&mut w.0[u], sum);
        }
        for lane in 0..4 {
            let mut s = *state;
            for rows in w.0.as_chunks::<8>().0 {
                eight_rounds!(s, |k: usize| rows[k][lane]);
            }
            add(state, s);
        }
        super::wipe_schedule(w.0.as_flattened_mut());
        if !rest.is_empty() {
            super::scalar(state, rest);
        }
    }

    /// `@__blood_sha256_avx2`.
    #[target_feature(enable = "avx2,bmi1,bmi2")]
    pub fn blocks(state: &mut [u32; 8], blocks: &[[u8; 64]]) {
        let (eights, rest) = blocks.as_chunks::<8>();
        if let Some((first, more)) = eights.split_first() {
            eight(state, first, more);
        }
        if rest.len() >= 4 {
            four(state, rest);
        } else if !rest.is_empty() {
            super::scalar(state, rest);
        }
    }

    /// The part with 6 KiB of schedules.
    #[target_feature(enable = "avx2,bmi1,bmi2")]
    fn eight(state: &mut [u32; 8], first: &[[u8; 64]; 8], more: &[[[u8; 64]; 8]]) {
        let mut w = Eight([[0; 8]; 64]);
        let (mut one, mut two) = (Eight([[0; 8]; 64]), Eight([[0; 8]; 64]));
        for g in 0..4 {
            load8(first, 4 * g, &mut w, &mut one);
        }
        for u in 16..64 {
            expand8(&mut w, &mut one, u);
        }
        let (mut now, mut next) = (&mut one, &mut two);
        for blocks in more {
            step(state, now, next, &mut w, blocks);
            (now, next) = (next, now);
        }
        for lane in 0..8 {
            let mut s = *state;
            for rows in now.0.as_chunks::<8>().0 {
                eight_rounds!(s, |k: usize| rows[k][lane]);
            }
            add(state, s);
        }
        for all in [&mut w, &mut one, &mut two] {
            super::wipe_schedule(all.0.as_flattened_mut());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{P, Slot};

    #[test]
    fn checked_slice_compresses_whole_blocks_and_preserves_extra_state() {
        let initial: [u32; 9] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19, 0xdeadbeef,
        ];
        let state = Slot::with(initial);
        let state_slice = Slice {
            data: state.ptr().project(0),
            len: 9,
        };
        let mut input = [0u8; 101];
        input[..4].copy_from_slice(b"abc\x80");
        input[63] = 24;
        input[64..].fill(0x5a);
        let bytes = P::from_raw(input.as_mut_ptr());
        sha256_blocks(
            state_slice,
            Slice {
                data: bytes,
                len: 63,
            },
        );
        assert_eq!(state.ptr().read(), initial);
        sha256_blocks(
            state_slice,
            Slice {
                data: bytes,
                len: 101,
            },
        );
        assert_eq!(
            state.ptr().read(),
            [
                0xba7816bf, 0x8f01cfea, 0x414140de, 0x5dae2223, 0xb00361a3, 0x96177a9c, 0xb410ff61,
                0xf20015ad, 0xdeadbeef,
            ]
        );
    }

    /// The instructions of the processor and the plain code have to agree.
    #[test]
    fn both_paths_make_the_same_state() {
        let mut data = vec![0u8; 64 * 41 + 5];
        let mut n = 1u32;
        for round in 0..200 {
            for b in &mut data {
                n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *b = (n >> 24) as u8;
            }
            let part = &data[round % 5..][..round % 41 * 64];
            let mut fast = std::array::from_fn(|i| n.wrapping_mul(i as u32 | 1));
            let mut plain = fast;
            blocks(&mut fast, part);
            scalar(&mut plain, part.as_chunks().0);
            assert_eq!(fast, plain);
            #[cfg(target_arch = "x86_64")]
            if is_x86_feature_detected!("avx2")
                && is_x86_feature_detected!("bmi1")
                && is_x86_feature_detected!("bmi2")
            {
                let mut wide = std::array::from_fn(|i| n.wrapping_mul(i as u32 | 1));
                // SAFETY: the processor has the instructions.
                unsafe { avx2::blocks(&mut wide, part.as_chunks().0) };
                assert_eq!(wide, plain);
            }
        }
    }
}
