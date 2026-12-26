//! Resolving equal words bucket by bucket, small groups in batches, and `-u`.
use super::msd::{blank_rows, sort};
use super::refine::{Whole, next_tie, sort_words};
use super::repack::{Stats, all_equal, cmp_plain, plain_word, same_bytes};
use super::{MAX_SKIP, Primary, Rec, Shape, Stripe};
use crate::cli::{Mode, Options};
use crate::compare::cmp_keys;
use crate::engine::for_each_slot;

/// What a worker needs to order ties.
pub struct Pass<'a> {
    pub data: &'a [u8],
    pub o: &'a Options,
    pub scratch: Vec<u8>,
}

/// Small runs of equal words, collected so that the cache misses of their next
/// words overlap.
pub struct Groups {
    ranges: [(u32, u32); 128],
    len: usize,
    rows: usize,
}

impl Default for Groups {
    fn default() -> Self {
        Groups {
            ranges: [(0, 0); 128],
            len: 0,
            rows: 0,
        }
    }
}

impl Groups {
    /// Longer runs are refined on their own.
    pub const MAX_ROWS: usize = 64;

    pub fn is_full(&self, more: usize) -> bool {
        self.len == self.ranges.len() || self.rows + more > 256
    }

    pub fn push(&mut self, lo: usize, hi: usize) {
        self.ranges[self.len] = (lo as u32, hi as u32);
        self.len += 1;
        self.rows += hi - lo;
    }

    fn iter(&self) -> impl Iterator<Item = (usize, usize)> {
        let ranges = self.ranges[..self.len].iter();
        ranges.map(|(lo, hi)| (*lo as usize, *hi as usize))
    }

    fn clear(&mut self) {
        (self.len, self.rows) = (0, 0);
    }
}

impl Primary {
    /// Month words already hold the first bytes of the record.
    pub fn last_resort_skip(&self) -> usize {
        if self.tie_month && self.no_nul { 7 } else { 0 }
    }
}

impl Pass<'_> {
    /// Resolves queued groups by whole records.
    pub fn flush_plain(
        &mut self,
        rows: &mut [Rec],
        tmp: &mut [Rec],
        skip: usize,
        how: Whole,
        groups: &mut Groups,
    ) {
        let (data, rev) = (self.data, how.reversal());
        for (lo, hi) in groups.iter() {
            for r in &mut rows[lo..hi] {
                r.key = plain_word(data, *r, skip) ^ rev;
            }
        }
        let skip = skip + 8;
        for (lo, hi) in groups.iter() {
            let (rows, tmp) = (&mut rows[lo..hi], &mut tmp[lo..hi]);
            if let [a, b] = rows {
                if a.key > b.key
                    || a.key == b.key
                        && !how.exact(a.key)
                        && cmp_plain(data, *a, *b, skip, how.reverse).is_gt()
                {
                    std::mem::swap(a, b);
                }
                continue;
            }
            let mut st = Stats::NEW;
            rows.iter().for_each(|r| st.add(r.key, 0));
            sort_words(rows, tmp, &st);
            let mut at = 0;
            while let Some((lo, hi)) = next_tie(rows, at) {
                at = hi;
                if !how.exact(rows[lo].key) {
                    self.refine_plain(&mut rows[lo..hi], &mut tmp[lo..hi], skip, how);
                }
            }
        }
        groups.clear();
    }

    /// Resolves queued groups by the next word of their field.
    pub fn flush_field(
        &mut self,
        rows: &mut [Rec],
        tmp: &mut [Rec],
        plan: &Primary,
        skip: usize,
        groups: &mut Groups,
    ) {
        let data = self.data;
        for (lo, hi) in groups.iter() {
            plan.load_masks(data, &mut rows[lo..hi]);
        }
        for (lo, hi) in groups.iter() {
            let (rows, tmp) = (&mut rows[lo..hi], &mut tmp[lo..hi]);
            let st = plan.words_from_masks(data, rows, skip);
            if st.tied() {
                if st.long <= skip + 8 && st.short == st.long {
                    self.equal_key(rows, tmp, plan);
                } else {
                    self.refine(rows, tmp, plan, skip + 8);
                }
                continue;
            }
            sort_words(rows, tmp, &st);
            let mut at = 0;
            while let Some((lo, hi)) = next_tie(rows, at) {
                at = hi;
                let (rows, tmp) = (&mut rows[lo..hi], &mut tmp[lo..hi]);
                if plan.exact(rows[0].key) {
                    self.equal_key(rows, tmp, plan);
                } else {
                    self.refine(rows, tmp, plan, skip + 8);
                }
            }
        }
        groups.clear();
    }

    /// `refine_after_key`, without a call for the common pair.
    #[inline]
    fn equal_key(&mut self, rows: &mut [Rec], tmp: &mut [Rec], plan: &Primary) {
        if rows.len() == 2 && plan.is_last(self.o) && !self.o.keeps_order() {
            let reverse = self.o.global.reverse;
            Self::order_pair(rows, |a, b| cmp_plain(self.data, a, b, 0, reverse));
        } else {
            self.refine_after_key(rows, tmp, plan);
        }
    }

    /// Resolves the ties in rows sorted by the words of key `plan` below `skip`.
    pub fn ties(&mut self, rows: &mut [Rec], tmp: &mut [Rec], plan: &Primary, skip: usize) {
        if plan.plain {
            let how = Whole {
                reverse: plan.flags().reverse,
                no_nul: plan.no_nul,
            };
            return self.plain_ties(rows, tmp, skip, how);
        }
        let Some(mut tie) = next_tie(rows, 0) else {
            return;
        };
        let last = plan.is_last(self.o);
        let done = last && self.o.keeps_order();
        if rows.len() < 64 || done || skip >= MAX_SKIP {
            loop {
                let (lo, hi) = tie;
                let (run, tmp) = (&mut rows[lo..hi], &mut tmp[lo..hi]);
                if !plan.exact(run[0].key) {
                    self.refine(run, tmp, plan, skip);
                } else if !done {
                    self.equal_key(run, tmp, plan);
                }
                match next_tie(rows, hi) {
                    Some(next) => tie = next,
                    None => return,
                }
            }
        }
        let by_field = !matches!(plan.shape, Shape::General | Shape::Fold);
        let (mut fields, mut records) = (Groups::default(), Groups::default());
        let (whole, whole_skip) = (self.last_resort(plan), plan.last_resort_skip());
        loop {
            let (lo, hi) = tie;
            let small = hi - lo <= Groups::MAX_ROWS;
            match (plan.exact(rows[lo].key), small) {
                (true, true) if last => {
                    if records.is_full(hi - lo) {
                        self.flush_plain(rows, tmp, whole_skip, whole, &mut records);
                    }
                    records.push(lo, hi);
                }
                (true, _) => self.refine_after_key(&mut rows[lo..hi], &mut tmp[lo..hi], plan),
                (false, true) if by_field => {
                    if fields.is_full(hi - lo) {
                        self.flush_field(rows, tmp, plan, skip, &mut fields);
                    }
                    fields.push(lo, hi);
                }
                (false, _) => self.refine(&mut rows[lo..hi], &mut tmp[lo..hi], plan, skip),
            }
            match next_tie(rows, hi) {
                Some(next) => tie = next,
                None => break,
            }
        }
        self.flush_field(rows, tmp, plan, skip, &mut fields);
        self.flush_plain(rows, tmp, whole_skip, whole, &mut records);
    }

    /// Resolves ties and moves the first record of each equal run to the front.
    /// Returns how many there are.
    fn unique(&mut self, rows: &mut [Rec], tmp: &mut [Rec], plan: &Primary, skip: usize) -> usize {
        let (data, o) = (self.data, self.o);
        let same = |a: Rec, b: Rec| {
            if plan.plain {
                let tail = |r: Rec| &r.line(data)[skip.min(r.len as usize)..];
                a.len == b.len && same_bytes(tail(a), tail(b))
            } else {
                cmp_keys(a.line(data), b.line(data), o, 0).is_eq()
            }
        };
        let (mut kept, mut start) = (0, 0);
        while start < rows.len() {
            let first = rows[start];
            let mut end = start + 1;
            while end < rows.len() && rows[end].key == first.key {
                end += 1;
            }
            let run = start..end;
            start = end;
            rows[kept] = first;
            kept += 1;
            if run.len() == 1 || plan.is_last(o) && plan.exact(first.key) {
                continue;
            }
            let equal = if plan.plain {
                all_equal(data, &rows[run.clone()], skip)
            } else {
                rows[run.start + 1..run.end].iter().all(|r| same(first, *r))
            };
            // The scatter is stable, so the first of equal records comes first.
            if equal {
                continue;
            }
            self.refine(&mut rows[run.clone()], &mut tmp[..run.len()], plan, skip);
            rows[kept - 1] = rows[run.start];
            for i in run.skip(1) {
                if !same(rows[kept - 1], rows[i]) {
                    rows[kept] = rows[i];
                    kept += 1;
                }
            }
        }
        kept
    }
}

/// Jumps over 16 or 24 shared bytes at once when four sampled records have
/// them. Returns the bytes covered by the new words, and their range. Records
/// that disagree make this fail, after which the words are undefined.
pub fn jump_prefix(data: &[u8], rows: &mut [Rec], rev: u64) -> Option<(usize, u64, u64)> {
    let word = |r: Rec, at: usize| {
        let (lo, hi) = r.range();
        data[lo..hi].get(at..).and_then(|s| s.first_chunk::<8>())
    };
    let n = rows.len();
    let samples = [n / 4, n / 2, n.checked_sub(1)?].map(|i| rows[i]);
    let shared = |at: usize| {
        let want = word(rows[0], at)?;
        samples
            .iter()
            .all(|r| word(*r, at) == Some(want))
            .then_some(want)
    };
    let second = shared(8)?;
    let third = shared(16);
    let target = if third.is_some() { 24 } else { 16 };
    let (mut min, mut max) = (u64::MAX, 0);
    for r in rows {
        if word(*r, 8) != Some(second) || third.is_some() && word(*r, 16) != third {
            return None;
        }
        r.key = plain_word(data, *r, target) ^ rev;
        (min, max) = (min.min(r.key), max.max(r.key));
    }
    Some((target + 8, min, max))
}

/// While all words are equal, loads the next ones, in parallel. Timestamps or a
/// package name would otherwise send everything to one worker.
/// `skip` bytes are covered by the words so far.
pub fn skip_common(data: &[u8], plan: &Primary, parts: &mut [Stripe], mut skip: usize) -> usize {
    if !matches!(plan.flags().mode, Mode::Byte | Mode::Version) {
        return skip;
    }
    while skip < 64 {
        let min = parts.iter().map(|p| p.min).min();
        let max = parts.iter().map(|p| p.max).max();
        if min != max || min.is_none_or(|min| plan.exact(min)) {
            break;
        }
        for_each_slot(parts, |_, part| {
            let (st, _) = plan.repack(data, &mut part.rows, skip, &mut Vec::new());
            (part.min, part.max) = (st.min, st.max);
        });
        skip += 8;
    }
    skip
}

/// Sorts every bucket of a stripe. The scratch is as large as the largest one.
pub fn sort_buckets(
    data: &[u8],
    plan: &Primary,
    o: &Options,
    skip: usize,
    stripe: &mut Stripe,
    spare: Vec<Rec>,
) {
    let largest = stripe.ends.windows(2).map(|w| w[1] - w[0]).max();
    let mut tmp = blank_rows(spare, largest.unwrap_or(0));
    let mut pass = Pass {
        data,
        o,
        scratch: vec![],
    };
    let in_words = plan.all_le8 && skip == 8;
    let rows = &mut stripe.rows;
    let mut kept = 0;
    for w in stripe.ends.windows(2) {
        let (lo, hi) = (w[0], w[1]);
        let tmp = &mut tmp[..hi - lo];
        sort(&mut rows[lo..hi], tmp, false);
        if o.unique {
            let n = pass.unique(&mut rows[lo..hi], tmp, plan, skip);
            rows.copy_within(lo..lo + n, kept);
            kept += n;
        } else if !in_words {
            pass.ties(&mut rows[lo..hi], tmp, plan, skip);
        }
    }
    if o.unique {
        rows.truncate(kept);
        stripe.ends = vec![0, kept];
    }
}
