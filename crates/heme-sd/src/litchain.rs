//! A literal followed by up to four classes, each with a literal behind it, such as
//! `user=([a-z]+);`.
use crate::buf::Buf;
use crate::class::AsciiBits;
use crate::needle::{FAST_SPARE_LIMIT, Needle, spare_cap};
use crate::replace::CapPart;
use heme_regex::Span;

pub struct Segment {
    pub set: AsciiBits,
    /// The group around the class, 0 for none.
    pub group: usize,
    /// What follows; it does not start with a member of the class.
    pub sep: Vec<u8>,
}

pub struct LitChain {
    pub lead: Needle,
    pub segments: Vec<Segment>,
    pub parts: Vec<CapPart>,
    pub min_len: usize,
}

/// The match and its four groups.
type Groups = [(usize, usize); 5];

impl LitChain {
    /// The end of the match whose lead is at `start`.
    #[inline(always)]
    fn match_at(&self, d: &[u8], start: usize, groups: &mut Groups) -> Option<usize> {
        let mut p = start + self.lead.len();
        for s in &self.segments {
            let from = p;
            while p < d.len() && s.set.has(d[p]) {
                p += 1;
            }
            if p == from {
                return None;
            }
            groups[s.group] = (from, p);
            match s.sep[..] {
                [] => {}
                [b] => {
                    if d.get(p) != Some(&b) {
                        return None;
                    }
                    p += 1;
                }
                _ => {
                    if !d[p..].starts_with(&s.sep) {
                        return None;
                    }
                    p += s.sep.len();
                }
            }
        }
        groups[0] = (start, p);
        Some(p)
    }

    fn spare_max(&self, n: usize) -> Option<usize> {
        let (mut groups, mut literal, mut repeated) = (0, 0usize, false);
        let mut seen = 0u8;
        for part in &self.parts {
            match part {
                CapPart::Literal(t) => literal = literal.saturating_add(t.len()),
                CapPart::Group(g) => {
                    repeated |= *g == 0 || seen >> g & 1 != 0;
                    seen |= 1 << g;
                    groups += 1;
                }
            }
        }
        let fixed = self.min_len - self.segments.len();
        if !repeated && literal <= fixed {
            return (n <= FAST_SPARE_LIMIT).then_some(n);
        }
        let base = n.checked_mul(groups.max(1))?;
        let extra = if repeated { literal } else { literal - fixed };
        let most = base.checked_add((n / self.min_len).checked_mul(extra)?)?;
        (most <= spare_cap(n)).then_some(most)
    }

    #[inline(always)]
    fn each(&self, d: &[u8], max: u64, mut f: impl FnMut(&Groups)) {
        let Some(starts) = (d.len() + 1).checked_sub(self.min_len) else {
            return;
        };
        let (mut groups, mut count) = ([(0, 0); 5], 0);
        self.lead.walk(d, 0, starts, |d, at| {
            let Some(end) = self.match_at(d, at, &mut groups) else {
                return Some(at + 1);
            };
            f(&groups);
            count += 1;
            (count != max).then_some(end)
        });
    }

    /// Without a match `out` keeps what it had.
    pub fn replace_into(&self, d: &[u8], max: u64, out: &mut Buf) -> u64 {
        let (mut count, mut done) = (0, 0);
        let room = self.spare_max(d.len()).unwrap_or(d.len());
        self.each(d, max, |g| {
            if count == 0 {
                out.clear();
                out.reserve(room);
            }
            count += 1;
            out.push(&d[done..g[0].0]);
            done = g[0].1;
            for p in &self.parts {
                match p {
                    CapPart::Literal(t) => out.push(t),
                    CapPart::Group(i) => out.push(&d[g[*i].0..g[*i].1]),
                }
            }
        });
        if count > 0 {
            out.push(&d[done..]);
        }
        count
    }

    pub fn spans(&self, d: &[u8], max: u64) -> Vec<Span> {
        let mut v = vec![];
        self.each(d, max, |g| {
            v.push(Span {
                lo: g[0].0,
                hi: g[0].1,
            });
        });
        v
    }

    pub fn push_repl(&self, d: &[u8], sp: Span, out: &mut Vec<u8>) {
        let mut g = [(0, 0); 5];
        self.match_at(&d[..sp.hi], sp.lo, &mut g);
        for p in &self.parts {
            match p {
                CapPart::Literal(t) => out.extend_from_slice(t),
                CapPart::Group(i) => out.extend_from_slice(&d[g[*i].0..g[*i].1]),
            }
        }
    }
}
