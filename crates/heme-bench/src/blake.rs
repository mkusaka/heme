//! BLAKE3 with upstream's leaf kernel: 16 chunks at a time, eight lanes wide, parents included.
//! The `blake3` crate hashes four lanes at a time on ARM64, which is about 10% slower. It still
//! provides the upper tree levels and the tail. x86-64 uses the crate alone, which has wider kernels.
use blake3::hazmat::{HasherExt, Mode, merge_subtrees_non_root, merge_subtrees_root};
use std::arch::aarch64::*;

/// Eight parallel lanes in two registers. Working on both at once hides the latency of each step.
type Lanes = [uint32x4_t; 2];
type Cv = [u8; 32];

const CHUNK: usize = 1024;
/// The unit of the kernel: 16 chunks.
const BATCH: usize = 16 * CHUNK;
const IV: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];
const CHUNK_START: u32 = 1;
const CHUNK_END: u32 = 2;
const PARENT: u32 = 4;
const PERMUTATION: [usize; 16] = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8];

// Every ARM64 target has NEON, so its intrinsics are always available here. The functions up to
// `quarter` are the only ones that call them.

#[inline(always)]
fn splat(x: u32) -> Lanes {
    // SAFETY: NEON is available, see above.
    unsafe { [vdupq_n_u32(x); 2] }
}

#[inline(always)]
fn add(a: Lanes, b: Lanes) -> Lanes {
    // SAFETY: NEON is available, see above.
    unsafe { [vaddq_u32(a[0], b[0]), vaddq_u32(a[1], b[1])] }
}

#[inline(always)]
fn xor(a: Lanes, b: Lanes) -> Lanes {
    // SAFETY: NEON is available, see above.
    unsafe { [veorq_u32(a[0], b[0]), veorq_u32(a[1], b[1])] }
}

#[inline(always)]
fn rotate16(x: Lanes) -> Lanes {
    // SAFETY: NEON is available, see above.
    x.map(|v| unsafe { vreinterpretq_u32_u16(vrev32q_u16(vreinterpretq_u16_u32(v))) })
}

#[inline(always)]
fn rotate8(x: Lanes) -> Lanes {
    const ORDER: [u8; 16] = [1, 2, 3, 0, 5, 6, 7, 4, 9, 10, 11, 8, 13, 14, 15, 12];
    // SAFETY: NEON is available, see above, and `ORDER` has the 16 bytes that are read.
    unsafe {
        let order = vld1q_u8(ORDER.as_ptr());
        x.map(|v| vreinterpretq_u32_u8(vqtbl1q_u8(vreinterpretq_u8_u32(v), order)))
    }
}

/// Rotates right by `R`; `L` is `32 - R`.
#[inline(always)]
fn rotate<const R: i32, const L: i32>(x: Lanes) -> Lanes {
    // SAFETY: NEON is available, see above.
    x.map(|v| unsafe { vsriq_n_u32::<R>(vshlq_n_u32::<L>(v), v) })
}

#[inline(always)]
fn load(b: &[u8; 16]) -> uint32x4_t {
    // SAFETY: NEON is available, see above, and `b` has the 16 bytes that are read. ARM64 targets
    // of this crate are little-endian, like the message words.
    unsafe { vreinterpretq_u32_u8(vld1q_u8(b.as_ptr())) }
}

#[inline(always)]
fn four(w: [u32; 4]) -> uint32x4_t {
    // SAFETY: NEON is available, see above, and `w` has the 4 words that are read.
    unsafe { vld1q_u32(w.as_ptr()) }
}

#[inline(always)]
fn first_lane(x: Lanes) -> u32 {
    // SAFETY: NEON is available, see above.
    unsafe { vgetq_lane_u32::<0>(x[0]) }
}

/// The lanes with an even and with an odd index.
#[inline(always)]
fn unzip(x: Lanes) -> [uint32x4_t; 2] {
    // SAFETY: NEON is available, see above.
    unsafe { [vuzp1q_u32(x[0], x[1]), vuzp2q_u32(x[0], x[1])] }
}

/// Turns four rows of four words into columns.
#[inline(always)]
fn transpose(r: [uint32x4_t; 4]) -> [uint32x4_t; 4] {
    // SAFETY: NEON is available, see above.
    unsafe {
        let (a, b) = (vtrnq_u32(r[0], r[1]), vtrnq_u32(r[2], r[3]));
        let wide = |v| vreinterpretq_u64_u32(v);
        let low = |x, y| vreinterpretq_u32_u64(vtrn1q_u64(wide(x), wide(y)));
        let high = |x, y| vreinterpretq_u32_u64(vtrn2q_u64(wide(x), wide(y)));
        [low(a.0, b.0), low(a.1, b.1), high(a.0, b.0), high(a.1, b.1)]
    }
}

/// One quarter round on the state words `a`, `b`, `c` and `d`.
#[inline(always)]
fn quarter(v: &mut [Lanes; 16], [a, b, c, d]: [usize; 4], x: Lanes, y: Lanes) {
    v[a] = add(add(v[a], x), v[b]);
    v[d] = rotate16(xor(v[d], v[a]));
    v[c] = add(v[c], v[d]);
    v[b] = rotate::<12, 20>(xor(v[b], v[c]));
    v[a] = add(add(v[a], y), v[b]);
    v[d] = rotate8(xor(v[d], v[a]));
    v[c] = add(v[c], v[d]);
    v[b] = rotate::<7, 25>(xor(v[b], v[c]));
}

/// Compresses one 64-byte block in every lane.
#[inline(always)]
fn compress(cv: &[Lanes; 8], block: &[Lanes; 16], counter: [Lanes; 2], flags: u32) -> [Lanes; 8] {
    let [c0, c1, c2, c3, c4, c5, c6, c7] = *cv;
    let k = |i: usize| splat(IV[i]);
    #[rustfmt::skip]
    let mut v = [
        c0, c1, c2, c3, c4, c5, c6, c7,
        k(0), k(1), k(2), k(3), counter[0], counter[1], splat(64), splat(flags),
    ];
    // Word `i` of the current round is word `m[i]` of the block.
    let mut m: [usize; 16] = std::array::from_fn(|i| i);
    for _ in 0..7 {
        let w = |i: usize| block[m[i]];
        quarter(&mut v, [0, 4, 8, 12], w(0), w(1));
        quarter(&mut v, [1, 5, 9, 13], w(2), w(3));
        quarter(&mut v, [2, 6, 10, 14], w(4), w(5));
        quarter(&mut v, [3, 7, 11, 15], w(6), w(7));
        quarter(&mut v, [0, 5, 10, 15], w(8), w(9));
        quarter(&mut v, [1, 6, 11, 12], w(10), w(11));
        quarter(&mut v, [2, 7, 8, 13], w(12), w(13));
        quarter(&mut v, [3, 4, 9, 14], w(14), w(15));
        m = PERMUTATION.map(|i| m[i]);
    }
    std::array::from_fn(|i| xor(v[i], v[i + 8]))
}

/// Chaining values of eight chunks, as eight words of eight lanes.
fn eight_chunks(input: &[u8; 8 * CHUNK], first: u64) -> [Lanes; 8] {
    let index = |l: usize| first + l as u64;
    let words =
        |f: fn(u64) -> u32| [0, 4].map(|base| four(std::array::from_fn(|l| f(index(base + l)))));
    let counter = [words(|i| i as u32), words(|i| (i >> 32) as u32)];
    // Sixteen bytes of chunk `l`.
    let row = |l: usize, at: usize| {
        let b = input[l * CHUNK + at..].first_chunk();
        load(b.expect("inside a chunk"))
    };
    let mut cv = IV.map(splat);
    for b in 0..16 {
        let mut block = [splat(0); 16];
        for q in 0..4 {
            let at = b * 64 + q * 16;
            let [lo, hi] = [0, 4].map(|l| transpose(std::array::from_fn(|i| row(l + i, at))));
            for (w, lanes) in lo.into_iter().zip(hi).enumerate() {
                block[q * 4 + w] = [lanes.0, lanes.1];
            }
        }
        let start = if b == 0 { CHUNK_START } else { 0 };
        let end = if b == 15 { CHUNK_END } else { 0 };
        cv = compress(&cv, &block, counter, start | end);
    }
    cv
}

/// Compresses neighbouring lanes of `a` followed by `b` as parent nodes.
fn parents(a: &[Lanes; 8], b: &[Lanes; 8]) -> [Lanes; 8] {
    let block = std::array::from_fn(|w| {
        let side = w / 8;
        [unzip(a[w % 8])[side], unzip(b[w % 8])[side]]
    });
    compress(&IV.map(splat), &block, [splat(0); 2], PARENT)
}

/// The chaining value of 16 chunks, of which the first has the index `first`.
fn batch_cv(input: &[u8; BATCH], first: u64) -> Cv {
    let (lo, hi) = input.split_at(BATCH / 2);
    let half = |b: &[u8], i| eight_chunks(b.try_into().expect("half a batch"), i);
    let mut cv = parents(&half(lo, first), &half(hi, first + 8));
    // 8 nodes become 4, 2 and 1; the other lanes repeat work whose results are unused.
    for _ in 0..3 {
        cv = parents(&cv, &cv);
    }
    let mut out = [0; 32];
    for (o, w) in out.as_chunks_mut::<4>().0.iter_mut().zip(cv) {
        *o = first_lane(w).to_le_bytes();
    }
    out
}

/// A streaming hasher. The last bytes, 1 to `BATCH` of them, are held back because the end of the
/// input is hashed differently.
#[derive(Default)]
pub struct Hasher {
    pending: Vec<u8>,
    batches: u64,
    /// Finished subtrees, largest first.
    stack: Vec<Cv>,
}

impl Hasher {
    pub fn new() -> Hasher {
        Hasher::default()
    }

    fn push(&mut self, input: &[u8; BATCH]) {
        let mut cv = batch_cv(input, self.batches * 16);
        self.batches += 1;
        // Every trailing zero of the count completes a subtree twice as large.
        for _ in 0..self.batches.trailing_zeros() {
            let left = self.stack.pop().expect("a left sibling was pushed before");
            cv = merge_subtrees_non_root(&left, &cv, Mode::Hash);
        }
        self.stack.push(cv);
    }

    pub fn update(&mut self, mut input: &[u8]) {
        if !self.pending.is_empty() {
            let take = input.len().min(BATCH - self.pending.len());
            self.pending.extend_from_slice(&input[..take]);
            input = &input[take..];
            if input.is_empty() {
                return;
            }
            let full = std::mem::take(&mut self.pending);
            self.push(full.first_chunk().expect("the buffer is full"));
            self.pending = full;
            self.pending.clear();
        }
        while input.len() > BATCH {
            let (batch, rest) = input.split_first_chunk().expect("longer than a batch");
            self.push(batch);
            input = rest;
        }
        self.pending.extend_from_slice(input);
    }

    pub fn finalize(&self) -> blake3::Hash {
        let Some((first, rest)) = self.stack.split_first() else {
            return blake3::hash(&self.pending);
        };
        let mut tail = blake3::Hasher::new();
        tail.set_input_offset(self.batches * BATCH as u64);
        let mut cv = tail.update(&self.pending).finalize_non_root();
        for left in rest.iter().rev() {
            cv = merge_subtrees_non_root(left, &cv, Mode::Hash);
        }
        merge_subtrees_root(first, &cv, Mode::Hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn matches_the_reference_at_every_boundary_and_split() {
        let mut rng = Rng::seeded(5);
        let data: Vec<u8> = (0..BATCH * 13 + 77).map(|_| rng.next() as u8).collect();
        let mut sizes = vec![0, 1, 63, 64, 65, CHUNK - 1, CHUNK, CHUNK + 1];
        for n in 1..=13 {
            sizes.extend([n * BATCH - 1, n * BATCH, n * BATCH + 1, n * BATCH + CHUNK]);
        }
        sizes.retain(|n| *n <= data.len());
        for n in sizes {
            let want = blake3::hash(&data[..n]);
            for max in [1 << 20, 65_536, 5000] {
                let mut h = Hasher::new();
                let mut rest = &data[..n];
                while !rest.is_empty() {
                    let k = 1 + rng.below(rest.len().min(max) as u64) as usize;
                    h.update(&rest[..k]);
                    rest = &rest[k..];
                }
                assert_eq!(h.finalize(), want, "{n} bytes");
            }
        }
    }
}
