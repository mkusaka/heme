//! Runs of ASCII class bytes: `[a-b]+` and `[...]+`.
use crate::buf::Buf;
use crate::needle::{FAST_SPARE_LIMIT, spare_cap};
use crate::simd::{self, AsciiClass, Padded, replace_runs};
use heme_regex::Span;

/// A set of ASCII bytes; the upper half stays empty.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AsciiBits([u64; 4]);

impl AsciiBits {
    #[inline(always)]
    pub fn has(&self, b: u8) -> bool {
        self.0[usize::from(b >> 6)] >> (b & 63) & 1 != 0
    }

    pub fn insert(&mut self, b: u8) {
        assert!(b.is_ascii());
        self.0[usize::from(b >> 6)] |= 1 << (b & 63);
    }

    pub fn range(lo: u8, hi: u8) -> Self {
        let mut s = Self::default();
        (lo..=hi).for_each(|b| s.insert(b));
        s
    }

    pub fn union(&mut self, other: Self) {
        self.0.iter_mut().zip(other.0).for_each(|(a, b)| *a |= b);
    }

    pub fn is_empty(&self) -> bool {
        self.0 == [0; 4]
    }

    pub fn is_disjoint(&self, other: &Self) -> bool {
        self.0.iter().zip(other.0).all(|(a, b)| a & b == 0)
    }
}

/// `[lo-hi]+`.
pub struct ClassRange {
    pub lo: u8,
    pub hi: u8,
    pub repl: Vec<u8>,
}

/// `[...]+` with any ASCII members.
pub struct ClassAscii {
    pub set: AsciiBits,
    tables: AsciiClass,
    pub repl: Vec<u8>,
}

/// The most that replacing every run can write.
fn fast_class_spare_max(n: usize, repl: usize) -> Option<usize> {
    if repl <= 1 {
        return (n <= FAST_SPARE_LIMIT).then_some(n);
    }
    let cap = spare_cap(n);
    let runs = n.div_ceil(2);
    (n < cap && repl - 1 <= (cap - n) / runs.max(1)).then(|| n + runs * (repl - 1))
}

/// Replaces the runs that `mask` marks in a block and `has` knows byte by byte. Without a run
/// `out` keeps what it had.
#[inline(always)]
fn replace_class(
    d: &[u8],
    repl: &[u8],
    max: u64,
    out: &mut Buf,
    mask: impl Fn(&[u8; 64]) -> u64,
    has: impl Fn(u8) -> bool,
) -> u64 {
    let mut at = 0;
    while let Some(b) = simd::block(d, at)
        && mask(b) == 0
    {
        at += 64;
    }
    let Some(first) = d[at..].iter().position(|b| has(*b)) else {
        return 0;
    };
    let first = at + first;
    let mut count = 0;
    if max == 0
        && repl.len() <= 32
        && let Some(room) = fast_class_spare_max(d.len(), repl.len())
    {
        let repl = Padded::new(repl);
        let len = replace_runs(d, first, out.room(room), mask, |dst, op, _, _| {
            count += 1;
            repl.emit(dst, op)
        });
        out.filled(len);
        return count;
    }
    out.clear();
    out.reserve(d.len());
    let mut done = 0;
    for sp in runs(d, first, has).take(limit(max)) {
        out.push(&d[done..sp.lo]);
        out.push(repl);
        done = sp.hi;
        count += 1;
    }
    out.push(&d[done..]);
    count
}

/// `max` as a count for `take`; 0 means all.
pub fn limit(max: u64) -> usize {
    if max == 0 {
        return usize::MAX;
    }
    usize::try_from(max).unwrap_or(usize::MAX)
}

fn runs(d: &[u8], from: usize, has: impl Fn(u8) -> bool) -> impl Iterator<Item = Span> {
    let mut at = from;
    std::iter::from_fn(move || {
        let lo = at + d[at..].iter().position(|b| has(*b))?;
        let len = d[lo..].iter().position(|b| !has(*b));
        at = len.map_or(d.len(), |n| lo + n);
        Some(Span { lo, hi: at })
    })
}

impl ClassRange {
    pub fn replace_into(&self, d: &[u8], max: u64, out: &mut Buf) -> u64 {
        let (lo, span) = (self.lo, self.hi - self.lo);
        let mask = |b: &[u8; 64]| simd::range(b, lo, span);
        replace_class(d, &self.repl, max, out, mask, |b| {
            b.wrapping_sub(lo) <= span
        })
    }

    pub fn spans(&self, d: &[u8], max: u64, out: &mut Vec<Span>) {
        let has = |b| (self.lo..=self.hi).contains(&b);
        out.extend(runs(d, 0, has).take(limit(max)));
    }
}

impl ClassAscii {
    pub fn new(set: AsciiBits, repl: Vec<u8>) -> Self {
        let table = std::array::from_fn(|b| set.has(b as u8));
        Self {
            set,
            tables: AsciiClass::new(&table).expect("AsciiBits only holds ASCII"),
            repl,
        }
    }

    pub fn replace_into(&self, d: &[u8], max: u64, out: &mut Buf) -> u64 {
        let mask = |b: &[u8; 64]| simd::class(b, &self.tables);
        replace_class(d, &self.repl, max, out, mask, |b| self.set.has(b))
    }

    pub fn spans(&self, d: &[u8], max: u64, out: &mut Vec<Span>) {
        out.extend(runs(d, 0, |b| self.set.has(b)).take(limit(max)));
    }
}
