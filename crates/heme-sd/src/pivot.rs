//! `([L]+)P([R]+)` around one separator byte.
use crate::buf::Buf;
use crate::class::AsciiBits;
use crate::needle::{FAST_SPARE_LIMIT, spare_cap};
use crate::replace::CapPart;
use crate::simd::{self, copy_wild, each_byte};
use heme_regex::Span;
use memchr::memchr;

/// The two classes and the separator, which is in neither.
pub struct Pivot {
    pub left: AsciiBits,
    pub byte: u8,
    pub right: AsciiBits,
    /// Set for `$1c$2`: only the separator changes.
    pub swap: Option<u8>,
    pub parts: Vec<CapPart>,
}

/// A match and its separator.
#[derive(Clone, Copy)]
struct Hit {
    lo: usize,
    at: usize,
    hi: usize,
}

pub fn detect_pivot_swap_byte(parts: &[CapPart]) -> Option<u8> {
    match parts {
        [CapPart::Group(1), CapPart::Literal(t), CapPart::Group(2)] if t.len() == 1 => Some(t[0]),
        _ => None,
    }
}

impl Pivot {
    /// Whether the bytes next to a separator at `p`, which has neighbours, belong to the classes.
    #[inline(always)]
    fn fits(&self, d: &[u8], p: usize) -> bool {
        self.left.has(d[p - 1]) && self.right.has(d[p + 1])
    }

    #[inline(always)]
    fn right_end(&self, d: &[u8], p: usize) -> usize {
        let mut hi = p + 2;
        while hi < d.len() && self.right.has(d[hi]) {
            hi += 1;
        }
        hi
    }

    /// The match around the separator at `p`. Bytes before `floor` belong to an earlier one.
    #[inline(always)]
    fn hit(&self, d: &[u8], p: usize, floor: usize) -> Hit {
        let mut lo = p - 1;
        while lo > floor && self.left.has(d[lo - 1]) {
            lo -= 1;
        }
        let hi = self.right_end(d, p);
        Hit { lo, at: p, hi }
    }

    /// Replaces the separator byte in place. When the classes are disjoint neither side of a
    /// match needs scanning.
    pub fn patch_byte(&self, d: &mut [u8], with: u8, max: u64) -> u64 {
        let disjoint = self.left.is_disjoint(&self.right);
        let (mut count, mut floor) = (0, 0);
        let Some(last) = d.len().checked_sub(1) else {
            return 0;
        };
        let Some(first) = memchr(self.byte, d) else {
            return 0;
        };
        let mut at = first;
        while at < last {
            let mut m = simd::mask_at(d, at, |b| simd::eq(b, self.byte));
            while m != 0 {
                let p = at + m.trailing_zeros() as usize;
                m &= m - 1;
                if p > floor && p < last && self.fits(d, p) {
                    d[p] = with;
                    count += 1;
                    if count == max {
                        return count;
                    }
                    if !disjoint {
                        floor = self.right_end(d, p);
                    }
                }
            }
            at += 64;
        }
        count
    }

    fn spare_max(&self, n: usize) -> Option<usize> {
        let mut groups = [0; 3];
        let mut literal = 0usize;
        for part in &self.parts {
            match part {
                CapPart::Literal(t) => literal = literal.saturating_add(t.len()),
                CapPart::Group(g) => groups[*g] += 1,
            }
        }
        let [whole, left, right] = groups;
        if whole == 0 && left <= 1 && right <= 1 && literal <= 1 {
            return (n <= FAST_SPARE_LIMIT).then_some(n);
        }
        let base = n.checked_mul((whole + left.max(right)).max(1))?;
        let most = base.checked_add((n / 3).checked_mul(literal)?)?;
        (most <= spare_cap(n)).then_some(most)
    }

    /// The first separator with both neighbours in place.
    fn first(&self, d: &[u8]) -> Option<usize> {
        let last = d.len().checked_sub(1)?;
        let inner = memchr::memchr_iter(self.byte, &d[..last]);
        inner.into_iter().find(|p| *p > 0 && self.fits(d, *p))
    }

    /// Without a match `out` keeps what it had.
    pub fn replace_into(&self, d: &[u8], max: u64, out: &mut Buf) -> u64 {
        let Some(first) = self.first(d) else { return 0 };
        if max == 0
            && let Some(room) = self.spare_max(d.len())
        {
            let (count, len) = self.fast_replace(d, first, out.room(room));
            out.filled(len);
            return count;
        }
        out.clear();
        out.reserve(d.len());
        let (mut count, mut done) = (0, 0);
        self.each(d, first, max, |h| {
            out.push(&d[done..h.lo]);
            push_parts(&self.parts, d, h, |t| out.push(t));
            done = h.hi;
            count += 1;
        });
        out.push(&d[done..]);
        count
    }

    fn fast_replace(&self, d: &[u8], first: usize, dst: &mut [u8]) -> (u64, usize) {
        let last = d.len() - 1;
        let (mut count, mut done, mut op) = (0, 0, 0);
        each_byte(d, first, self.byte, |p| {
            if p <= done || p >= last || !self.fits(d, p) {
                return;
            }
            let h = self.hit(d, p, done);
            op = copy_wild(dst, op, d, done, h.lo - done);
            for part in &self.parts {
                op = match part {
                    CapPart::Literal(t) if t.len() == 1 => {
                        dst[op] = t[0];
                        op + 1
                    }
                    CapPart::Literal(t) => copy_wild(dst, op, t, 0, t.len()),
                    CapPart::Group(g) => {
                        let (lo, hi) = h.group(*g);
                        copy_wild(dst, op, d, lo, hi - lo)
                    }
                };
            }
            done = h.hi;
            count += 1;
        });
        op = copy_wild(dst, op, d, done, d.len() - done);
        (count, op)
    }

    fn each(&self, d: &[u8], from: usize, max: u64, mut f: impl FnMut(Hit)) {
        let Some(last) = d.len().checked_sub(1) else {
            return;
        };
        let (mut scan, mut floor, mut count) = (from.max(1), 0, 0);
        while scan < last
            && let Some(p) = memchr(self.byte, &d[scan..last])
        {
            let p = scan + p;
            scan = p + 1;
            if p <= floor || !self.fits(d, p) {
                continue;
            }
            let h = self.hit(d, p, floor);
            f(h);
            count += 1;
            if count == max {
                return;
            }
            (floor, scan) = (h.hi, h.hi);
        }
    }

    pub fn spans(&self, d: &[u8], max: u64) -> Vec<Span> {
        let mut v = vec![];
        self.each(d, 0, max, |h| v.push(Span { lo: h.lo, hi: h.hi }));
        v
    }

    /// Writes the replacement of a match found by `spans`.
    pub fn push_repl(&self, d: &[u8], sp: Span, out: &mut Vec<u8>) {
        let at = memchr(self.byte, &d[sp.lo..sp.hi]).map_or(sp.hi, |p| sp.lo + p);
        let hit = Hit {
            lo: sp.lo,
            at,
            hi: sp.hi,
        };
        push_parts(&self.parts, d, hit, |t| out.extend_from_slice(t));
    }
}

impl Hit {
    #[inline(always)]
    fn group(self, g: usize) -> (usize, usize) {
        match g {
            0 => (self.lo, self.hi),
            1 => (self.lo, self.at),
            _ => (self.at + 1, self.hi),
        }
    }
}

fn push_parts(parts: &[CapPart], d: &[u8], h: Hit, mut push: impl FnMut(&[u8])) {
    for p in parts {
        match p {
            CapPart::Literal(t) => push(t),
            CapPart::Group(g) => {
                let (lo, hi) = h.group(*g);
                push(&d[lo..hi]);
            }
        }
    }
}
