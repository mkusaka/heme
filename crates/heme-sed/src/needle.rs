//! Literal search: the two rarest bytes of the needle are compared 64 positions at a time, and
//! the whole needle only where both are. It stands in for `pkg/regex/fast_lit.blood`.
use crate::simd;
use memchr::arch::all::packedpair::Pair;
use std::ops::Deref;

pub struct Needle {
    /// In lower case when `folded`.
    text: Vec<u8>,
    folded: bool,
    offsets: [usize; 2],
    bytes: [u8; 2],
    /// 32 for a letter of a folded needle, else 0: `b | fold` ignores case.
    folds: [u8; 2],
    /// The first and last word of a needle of 4 to 16 bytes, overlapping in the middle, each with
    /// its case bits. For three bytes, the one that is not in `bytes`.
    words: [(u64, u64); 2],
}

/// Loads `n` bytes, 4 or 8.
#[inline(always)]
fn word(d: &[u8], at: usize, n: usize) -> u64 {
    if n == 4 {
        u32::from_le_bytes(*d[at..at + 4].first_chunk().unwrap()).into()
    } else {
        u64::from_le_bytes(*d[at..at + 8].first_chunk().unwrap())
    }
}

impl Needle {
    pub fn new(text: &[u8], folded: bool) -> Self {
        let text = if folded {
            text.to_ascii_lowercase()
        } else {
            text.to_vec()
        };
        let m = text.len();
        let pair = Pair::new(&text);
        let offsets = pair.map_or([0; 2], |p| [p.index1().into(), p.index2().into()]);
        let fold = |b: u8| 32 * u8::from(folded && b.is_ascii_alphabetic());
        let bytes = offsets.map(|k| text.get(k).copied().unwrap_or(0));
        let words = [0, m.saturating_sub(Self::step(m))].map(|at| {
            if m == 3 {
                let b = text[3 - offsets[0] - offsets[1]];
                return (b.into(), fold(b).into());
            }
            if !(4..=16).contains(&m) {
                return (0, 0);
            }
            let folds: Vec<u8> = text.iter().map(|b| fold(*b)).collect();
            (
                word(&text, at, Self::step(m)),
                word(&folds, at, Self::step(m)),
            )
        });
        Self {
            folds: bytes.map(fold),
            text,
            folded,
            offsets,
            bytes,
            words,
        }
    }

    fn step(m: usize) -> usize {
        if m <= 8 { 4 } else { 8 }
    }

    fn len(&self) -> usize {
        self.text.len()
    }

    /// Whether the needle is at `at`, given that its two rare bytes are.
    #[inline(always)]
    fn verify(&self, d: &[u8], at: usize) -> bool {
        let m = self.len();
        let [a, b] = self.words;
        match m {
            0..=2 => true,
            3 => {
                let b = d[at + 3 - self.offsets[0] - self.offsets[1]];
                u64::from(b) | a.1 == a.0
            }
            4..=8 => word(d, at, 4) | a.1 == a.0 && word(d, at + m - 4, 4) | b.1 == b.0,
            9..=16 => word(d, at, 8) | a.1 == a.0 && word(d, at + m - 8, 8) | b.1 == b.0,
            _ if self.folded => d[at..at + m].eq_ignore_ascii_case(&self.text),
            _ => d[at..at + m] == self.text[..],
        }
    }

    /// Bit `i` says whether both rare bytes are in place for a match at `at + i`.
    #[inline(always)]
    fn candidates(&self, d: &[u8], at: usize) -> u64 {
        let [a, b] = self.offsets.map(|k| at + k);
        match (simd::block(d, a), simd::block(d, b)) {
            (Some(a), Some(b)) => simd::pair(a, b, self.bytes, self.folds),
            _ => {
                let mut blocks = [[0; 64]; 2];
                for (block, at) in blocks.iter_mut().zip([a, b]) {
                    let rest = &d[at.min(d.len())..];
                    let n = rest.len().min(64);
                    block[..n].copy_from_slice(&rest[..n]);
                }
                simd::pair(&blocks[0], &blocks[1], self.bytes, self.folds)
            }
        }
    }

    /// Calls `f` with every match that starts in `from..starts`. `f` returns where the next one
    /// may start, or `None` to stop.
    #[inline(always)]
    pub fn walk<D: Deref<Target = [u8]>>(
        &self,
        mut d: D,
        from: usize,
        starts: usize,
        mut f: impl FnMut(&mut D, usize) -> Option<usize>,
    ) {
        let m = self.len();
        if m == 0 || starts == 0 || starts > d.len() || m - 1 > d.len() - starts {
            return;
        }
        let (mut at, mut next) = (from, from);
        while at < starts {
            let base = at;
            let mut hits = self.candidates(&d, base);
            at += 64;
            if hits == 0 {
                // Look for the rarest byte alone until it turns up.
                let quiet = |at: usize| {
                    let b = simd::block(&d[..starts + m - 1], at + self.offsets[0]);
                    b.is_some_and(|b| !simd::has(b, self.bytes[0], self.folds[0]))
                };
                while quiet(at) && quiet(at + 64) {
                    at += 128;
                }
                continue;
            }
            while hits != 0 {
                let c = base + hits.trailing_zeros() as usize;
                hits &= hits - 1;
                if c >= starts {
                    return;
                }
                if c >= next && self.verify(&d, c) {
                    match f(&mut d, c) {
                        Some(n) => next = n,
                        None => return,
                    }
                }
            }
            at = at.max(next);
        }
    }

    /// The first match that starts in `from..starts`.
    #[inline]
    pub fn find(&self, d: &[u8], from: usize, starts: usize) -> Option<usize> {
        let mut found = None;
        self.walk(d, from, starts, |_, c| {
            found = Some(c);
            None
        });
        found
    }
}
