//! `try_crypto_sha1_blocks`: the compression of SHA-1 with the instructions of the processor.
//! Blood's compiler makes this code (`compiler/llvm/crypto/sha1.blood`). The compression without
//! them is `std.crypto` itself, so nothing here falls back to it.

/// Adds every whole block of 64 bytes to `state` and returns `true`. Without the instructions,
/// `state` stays as it is and the result is `false`.
///
/// Blood stops the program for a `state` of fewer than five words, and so does this.
#[inline]
pub fn blocks(state: &mut [u32], blocks: &[u8]) -> bool {
    let state: &mut [u32; 5] = state.first_chunk_mut().expect("five words");
    let blocks = blocks.as_chunks::<64>().0;
    // `sha2` stands for the instructions of both SHA-1 and SHA-256.
    #[cfg(target_arch = "aarch64")]
    if std::arch::is_aarch64_feature_detected!("sha2") {
        // SAFETY: the processor has the instructions.
        unsafe { arm(state, blocks) };
        return true;
    }
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("sha")
        && is_x86_feature_detected!("ssse3")
        && is_x86_feature_detected!("sse4.1")
    {
        // SAFETY: the processor has the instructions.
        unsafe { sha_ni(state, blocks) };
        return true;
    }
    let _ = (state, blocks);
    false
}

/// `@__blood_sha1_arm`.
///
/// # Safety
/// The processor has the SHA-1 instructions.
#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon,sha2")]
#[allow(unused_assignments, reason = "the last steps make no new schedule")]
unsafe fn arm(state: &mut [u32; 5], blocks: &[[u8; 64]]) {
    use std::arch::aarch64::*;
    // SAFETY: every load and store stays within an array of the length in its type.
    unsafe {
        let mut abcd = vld1q_u32(state.as_ptr());
        // The fifth word stays in a vector register between the blocks.
        let mut e = vdup_n_u32(state[4]);
        for block in blocks {
            let (abcd0, e0) = (abcd, e);
            let load =
                |i: usize| vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(block.as_ptr().add(16 * i))));
            let (mut w0, mut w1, mut w2, mut w3) = (load(0), load(1), load(2), load(3));
            let mut e1 = vget_lane_u32::<0>(e);
            macro_rules! step {
                ($s:literal, $op:ident, $k:ident, $w0:ident, $w1:ident, $w2:ident, $w3:ident) => {{
                    let wk = vaddq_u32($w0, $k);
                    let next = vsha1h_u32(vgetq_lane_u32::<0>(abcd));
                    abcd = $op(abcd, e1, wk);
                    e1 = next;
                    if $s < 16 {
                        $w0 = vsha1su1q_u32(vsha1su0q_u32($w0, $w1, $w2), $w3);
                    }
                }};
            }
            let k = vdupq_n_u32(0x5a82_7999);
            step!(0, vsha1cq_u32, k, w0, w1, w2, w3);
            step!(1, vsha1cq_u32, k, w1, w2, w3, w0);
            step!(2, vsha1cq_u32, k, w2, w3, w0, w1);
            step!(3, vsha1cq_u32, k, w3, w0, w1, w2);
            step!(4, vsha1cq_u32, k, w0, w1, w2, w3);
            let k = vdupq_n_u32(0x6ed9_eba1);
            step!(5, vsha1pq_u32, k, w1, w2, w3, w0);
            step!(6, vsha1pq_u32, k, w2, w3, w0, w1);
            step!(7, vsha1pq_u32, k, w3, w0, w1, w2);
            step!(8, vsha1pq_u32, k, w0, w1, w2, w3);
            step!(9, vsha1pq_u32, k, w1, w2, w3, w0);
            let k = vdupq_n_u32(0x8f1b_bcdc);
            step!(10, vsha1mq_u32, k, w2, w3, w0, w1);
            step!(11, vsha1mq_u32, k, w3, w0, w1, w2);
            step!(12, vsha1mq_u32, k, w0, w1, w2, w3);
            step!(13, vsha1mq_u32, k, w1, w2, w3, w0);
            step!(14, vsha1mq_u32, k, w2, w3, w0, w1);
            let k = vdupq_n_u32(0xca62_c1d6);
            step!(15, vsha1pq_u32, k, w3, w0, w1, w2);
            step!(16, vsha1pq_u32, k, w0, w1, w2, w3);
            step!(17, vsha1pq_u32, k, w1, w2, w3, w0);
            step!(18, vsha1pq_u32, k, w2, w3, w0, w1);
            step!(19, vsha1pq_u32, k, w3, w0, w1, w2);
            abcd = vaddq_u32(abcd, abcd0);
            e = vadd_u32(vdup_n_u32(e1), e0);
        }
        vst1q_u32(state.as_mut_ptr(), abcd);
        state[4] = vget_lane_u32::<0>(e);
    }
}

/// `@__blood_sha1_shani`: the first word of each vector of the state and of the schedule is in the
/// highest lane.
///
/// # Safety
/// The processor has SHA, SSSE3 and SSE4.1.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sha,ssse3,sse4.1")]
#[allow(unused_assignments, reason = "the last steps make no new schedule")]
unsafe fn sha_ni(state: &mut [u32; 5], blocks: &[[u8; 64]]) {
    use std::arch::x86_64::*;
    // SAFETY: every load and store stays within an array of the length in its type.
    unsafe {
        let swap = _mm_set_epi64x(0x0001_0203_0405_0607, 0x0809_0a0b_0c0d_0e0f);
        let mut abcd = _mm_shuffle_epi32::<0x1b>(_mm_loadu_si128(state.as_ptr().cast()));
        let mut e = _mm_set_epi32(state[4] as i32, 0, 0, 0);
        for block in blocks {
            let (abcd0, e0) = (abcd, e);
            let load = |i: usize| {
                _mm_shuffle_epi8(_mm_loadu_si128(block.as_ptr().add(16 * i).cast()), swap)
            };
            let (mut m0, mut m1, mut m2, mut m3) = (load(0), load(1), load(2), load(3));
            let mut ew = _mm_add_epi32(e0, m0);
            macro_rules! step {
                ($s:literal, $m0:ident, $m1:ident, $m2:ident, $m3:ident) => {{
                    let before = abcd;
                    abcd = _mm_sha1rnds4_epu32::<{ $s / 5 }>(before, ew);
                    ew = _mm_sha1nexte_epu32(before, if $s < 19 { $m1 } else { e0 });
                    if $s < 16 {
                        let next = _mm_xor_si128(_mm_sha1msg1_epu32($m0, $m1), $m2);
                        $m0 = _mm_sha1msg2_epu32(next, $m3);
                    }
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
            step!(16, m0, m1, m2, m3);
            step!(17, m1, m2, m3, m0);
            step!(18, m2, m3, m0, m1);
            step!(19, m3, m0, m1, m2);
            abcd = _mm_add_epi32(abcd, abcd0);
            e = ew;
        }
        _mm_storeu_si128(state.as_mut_ptr().cast(), _mm_shuffle_epi32::<0x1b>(abcd));
        state[4] = _mm_extract_epi32::<3>(e) as u32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FIPS 180-4, 6.1.2.
    fn plain(state: &mut [u32; 5], blocks: &[[u8; 64]]) {
        for block in blocks {
            let mut w = [0u32; 80];
            for (w, b) in w.iter_mut().zip(block.as_chunks::<4>().0) {
                *w = u32::from_be_bytes(*b);
            }
            for i in 16..80 {
                w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
            }
            let [mut a, mut b, mut c, mut d, mut e] = *state;
            for (i, w) in w.iter().enumerate() {
                let (f, k) = match i / 20 {
                    0 => ((b & c) | (!b & d), 0x5a82_7999u32),
                    1 => (b ^ c ^ d, 0x6ed9_eba1),
                    2 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdc),
                    _ => (b ^ c ^ d, 0xca62_c1d6),
                };
                let t = a
                    .rotate_left(5)
                    .wrapping_add(f)
                    .wrapping_add(e)
                    .wrapping_add(k)
                    .wrapping_add(*w);
                (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
            }
            for (s, n) in state.iter_mut().zip([a, b, c, d, e]) {
                *s = s.wrapping_add(n);
            }
        }
    }

    /// The instructions of the processor and the definition have to agree.
    #[test]
    fn the_instructions_make_the_same_state() {
        let mut data = vec![0u8; 64 * 41 + 68];
        let mut n = 1u32;
        for round in 0..400 {
            for b in &mut data {
                n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *b = (n >> 24) as u8;
            }
            // The bytes after the last whole block do not count.
            let part = &data[round % 5..][..round % 41 * 64 + round % 64];
            let start: [u32; 5] = std::array::from_fn(|i| n.wrapping_mul(i as u32 | 1));
            let (mut fast, mut want) = (start, start);
            if blocks(&mut fast, part) {
                plain(&mut want, part.as_chunks().0);
            }
            assert_eq!(fast, want);
        }
    }

    #[test]
    #[should_panic = "five words"]
    fn a_short_state_stops() {
        blocks(&mut [0; 4], &[0; 64]);
    }
}
