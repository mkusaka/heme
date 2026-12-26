//! Substring search in names, which are short: it compares two rare bytes of the needle at sixteen
//! positions at once and then verifies the rest four bytes at a time.

use memchr::arch::all::packedpair;

/// A needle, compared exactly or with ASCII case folded.
///
/// Folding uses a mask per byte: `0x20` for a lowercase letter and 0 for any other byte. Then
/// `(byte | mask) == needle` is the folded comparison, without a branch. An exact needle has only
/// zero masks.
#[derive(Clone, Debug)]
pub(crate) struct Pair {
    /// Lowercase when `exact` is false.
    pub(crate) needle: Box<[u8]>,
    pub(crate) exact: bool,
    /// The positions of the two rare bytes, those bytes, and their masks.
    at: [usize; 2],
    rare: [u8; 2],
    rare_mask: [u8; 2],
    /// The first and last four bytes and their masks, for a needle of at least four.
    ends: [u32; 2],
    end_masks: [u32; 2],
}

/// `0x20` for a lowercase ASCII letter, else 0.
#[inline(always)]
pub(crate) fn alpha_mask(c: u8) -> u8 {
    if c.is_ascii_lowercase() { 32 } else { 0 }
}

#[inline(always)]
pub(crate) fn load_u32(bytes: &[u8], at: usize) -> u32 {
    let mut word = [0; 4];
    word.copy_from_slice(&bytes[at..at + 4]);
    u32::from_le_bytes(word)
}

/// The masks of the four bytes at `at`.
pub(crate) fn fold_word_mask(lower: &[u8], at: usize) -> u32 {
    let masks: [u8; 4] = std::array::from_fn(|i| alpha_mask(lower[at + i]));
    u32::from_le_bytes(masks)
}

/// Whether `buf` is `lower` when ASCII case is folded. Both have one length.
#[inline]
pub(crate) fn eq_folded_lower(buf: &[u8], lower: &[u8]) -> bool {
    buf.iter()
        .zip(lower)
        .all(|(b, &want)| b.to_ascii_lowercase() == want)
}

impl Pair {
    /// `needle` must not be empty, and must be lowercase unless `exact` is set.
    fn new(needle: Vec<u8>, exact: bool) -> Pair {
        let len = needle.len();
        let mask = |at: usize| if exact { 0 } else { alpha_mask(needle[at]) };
        let at = match packedpair::Pair::new(&needle) {
            Some(pair) => [usize::from(pair.index1()), usize::from(pair.index2())],
            None => [0, 0],
        };
        let (ends, end_masks) = if len >= 4 {
            let word_mask = |at| {
                if exact {
                    0
                } else {
                    fold_word_mask(&needle, at)
                }
            };
            (
                [load_u32(&needle, 0), load_u32(&needle, len - 4)],
                [word_mask(0), word_mask(len - 4)],
            )
        } else {
            ([0; 2], [0; 2])
        };
        Pair {
            at,
            rare: at.map(|at| needle[at]),
            rare_mask: at.map(mask),
            ends,
            end_masks,
            needle: needle.into(),
            exact,
        }
    }

    pub(crate) fn exact(needle: &[u8]) -> Pair {
        Pair::new(needle.to_vec(), true)
    }

    pub(crate) fn folded(needle: &[u8]) -> Pair {
        Pair::new(needle.to_ascii_lowercase(), false)
    }

    /// Whether `buf` starts with the needle from `off` on.
    pub(crate) fn rest_starts(&self, off: usize, buf: &[u8]) -> bool {
        let rest = &self.needle[off..];
        buf.get(..rest.len()).is_some_and(|head| {
            if self.exact {
                head == rest
            } else {
                eq_folded_lower(head, rest)
            }
        })
    }

    /// Whether the needle is at `at`, given that its rare bytes are.
    #[inline(always)]
    fn verify(&self, buf: &[u8], at: usize) -> bool {
        let len = self.needle.len();
        let same = |from: usize, to: usize| {
            let (a, b) = (&buf[at + from..at + to], &self.needle[from..to]);
            if self.exact {
                a == b
            } else {
                eq_folded_lower(a, b)
            }
        };
        if len <= 3 {
            // Both rare bytes are all of a needle of two.
            return len <= 2 || same(0, 3);
        }
        load_u32(buf, at) | self.end_masks[0] == self.ends[0]
            && load_u32(buf, at + len - 4) | self.end_masks[1] == self.ends[1]
            && (len <= 8 || same(4, len - 4))
    }

    /// The first position of the needle in `buf`.
    #[inline(always)]
    pub(crate) fn find(&self, buf: &[u8]) -> Option<usize> {
        let len = self.needle.len();
        if buf.len() < len {
            return None;
        }
        if buf.len() >= 64 || len == 1 {
            return self.find_long(buf);
        }
        let positions = buf.len() - len + 1;
        let first = &buf[self.at[0]..][..positions];
        let second = &buf[self.at[1]..][..positions];
        if positions < 16 {
            return (0..positions).find(|&i| {
                first[i] | self.rare_mask[0] == self.rare[0]
                    && second[i] | self.rare_mask[1] == self.rare[1]
                    && self.verify(buf, i)
            });
        }
        let mut at = 0;
        loop {
            let (a, b) = (chunk(first, at), chunk(second, at));
            let mut hits = simd::pair_mask(a, b, self.rare, self.rare_mask);
            while hits != 0 {
                let i = at + (hits.trailing_zeros() / simd::LANE_BITS) as usize;
                if self.verify(buf, i) {
                    return Some(i);
                }
                hits &= hits - 1;
            }
            if at + 16 >= positions {
                return None;
            }
            // The last block overlaps the one before it.
            at = (at + 16).min(positions - 16);
        }
    }

    #[inline(never)]
    fn find_long(&self, buf: &[u8]) -> Option<usize> {
        if self.exact {
            return memchr::memmem::find(buf, &self.needle);
        }
        let positions = buf.len() - self.needle.len() + 1;
        let (first, rest) = (self.needle[0], &self.needle[1..]);
        let hit = |&i: &usize| eq_folded_lower(&buf[i + 1..i + self.needle.len()], rest);
        memchr::memchr2_iter(first, first.to_ascii_uppercase(), &buf[..positions]).find(hit)
    }
}

#[inline(always)]
fn chunk(buf: &[u8], at: usize) -> &[u8; 16] {
    buf[at..]
        .first_chunk()
        .expect("the caller checked the length")
}

/// Which of sixteen positions hold both rare bytes, as a mask with `LANE_BITS` bits per position
/// and one of them set.
#[cfg(target_arch = "aarch64")]
mod simd {
    use std::arch::aarch64::{
        vandq_u8, vceqq_u8, vdupq_n_u8, vget_lane_u64, vld1q_u8, vorrq_u8, vreinterpret_u64_u8,
        vreinterpretq_u16_u8, vshrn_n_u16,
    };

    pub(super) const LANE_BITS: u32 = 4;

    #[inline(always)]
    pub(super) fn pair_mask(a: &[u8; 16], b: &[u8; 16], rare: [u8; 2], mask: [u8; 2]) -> u64 {
        // SAFETY: NEON is part of the AArch64 baseline, and the loads read the two arrays.
        let lanes = unsafe {
            let eq = |chunk: &[u8; 16], i: usize| {
                let bytes = vorrq_u8(vld1q_u8(chunk.as_ptr()), vdupq_n_u8(mask[i]));
                vceqq_u8(bytes, vdupq_n_u8(rare[i]))
            };
            let both = vandq_u8(eq(a, 0), eq(b, 1));
            vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(
                both,
            ))))
        };
        lanes & 0x1111_1111_1111_1111
    }
}

#[cfg(target_arch = "x86_64")]
mod simd {
    use std::arch::x86_64::{
        _mm_and_si128, _mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_or_si128,
        _mm_set1_epi8,
    };

    pub(super) const LANE_BITS: u32 = 1;

    #[inline(always)]
    pub(super) fn pair_mask(a: &[u8; 16], b: &[u8; 16], rare: [u8; 2], mask: [u8; 2]) -> u64 {
        // SAFETY: SSE2 is part of the x86-64 baseline, and the unaligned loads read the two arrays.
        let lanes = unsafe {
            let eq = |chunk: &[u8; 16], i: usize| {
                let bytes = _mm_loadu_si128(chunk.as_ptr().cast());
                let bytes = _mm_or_si128(bytes, _mm_set1_epi8(mask[i] as i8));
                _mm_cmpeq_epi8(bytes, _mm_set1_epi8(rare[i] as i8))
            };
            _mm_movemask_epi8(_mm_and_si128(eq(a, 0), eq(b, 1)))
        };
        lanes as u64
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod simd {
    pub(super) const LANE_BITS: u32 = 1;

    #[inline(always)]
    pub(super) fn pair_mask(a: &[u8; 16], b: &[u8; 16], rare: [u8; 2], mask: [u8; 2]) -> u64 {
        (0..16).fold(0, |hits, i| {
            let hit = a[i] | mask[0] == rare[0] && b[i] | mask[1] == rare[1];
            hits | u64::from(hit) << i
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pair_search_agrees_with_a_scan_of_every_position() {
        let mut state = 7u32;
        let mut next = move |bound: usize| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (state >> 16) as usize % bound
        };
        for round in 0..20_000 {
            let mut bytes =
                |len: usize| -> Vec<u8> { (0..len).map(|_| b"aAbBk.-\xc3"[next(8)]).collect() };
            let buf = bytes(round % 90);
            let needle = bytes(1 + round % 11);
            let scan = |same: &dyn Fn(&[u8]) -> bool| buf.windows(needle.len()).position(same);
            assert_eq!(Pair::exact(&needle).find(&buf), scan(&|w| w == needle));
            assert_eq!(
                Pair::folded(&needle).find(&buf),
                scan(&|w| w.eq_ignore_ascii_case(&needle))
            );
        }
    }
}
