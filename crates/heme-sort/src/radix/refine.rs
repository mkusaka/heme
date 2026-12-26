//! Ordering runs of records whose words are equal.
use super::msd::{LEAF, insertion, sort_between};
use super::repack::{Stats, all_equal, cmp_plain, repack_plain, same_bytes};
use super::ties::{Groups, Pass};
use super::{MAX_SKIP, Primary, Rec, Shape};
use crate::cli::Mode;
use crate::compare::{cmp_field, cmp_rows};
use crate::key::{blank_field, sep_field};
use std::cmp::Ordering;

/// Runs up to this length are not worth a check whether they are in order.
const SHORT: usize = 32;

/// How to compare whole records, as the only key or as the last resort.
#[derive(Clone, Copy)]
pub struct Whole {
    pub reverse: bool,
    pub no_nul: bool,
}

impl Whole {
    pub fn reversal(self) -> u64 {
        if self.reverse { u64::MAX } else { 0 }
    }

    /// Equal words prove that the records end there.
    pub fn exact(self, word: u64) -> bool {
        self.no_nul && (word ^ self.reversal()) & 0xFF == 0
    }
}

/// Sorts by the words just loaded.
#[inline]
pub fn sort_words(rows: &mut [Rec], tmp: &mut [Rec], st: &Stats) {
    if st.sorted {
    } else if rows.len() <= LEAF {
        insertion(rows);
    } else {
        sort_between(rows, tmp, false, st.min, st.max);
    }
}

impl Pass<'_> {
    /// Orders two records with a comparator.
    #[inline]
    pub fn order_pair(rows: &mut [Rec], cmp: impl Fn(Rec, Rec) -> Ordering) {
        if cmp(rows[0], rows[1]).is_gt() {
            rows.swap(0, 1);
        }
    }

    /// Settles everything from key `first` on by comparing records.
    fn compare(&self, rows: &mut [Rec], first: usize) {
        let cmp = |a: Rec, b: Rec| cmp_rows(self.data, a, b, self.o, first);
        if rows.len() == 2 {
            Self::order_pair(rows, cmp);
        } else {
            rows.sort_unstable_by(|a, b| cmp(*a, *b));
        }
    }

    /// Orders whole records that agree in their first `skip` bytes.
    pub fn refine_plain(&mut self, rows: &mut [Rec], tmp: &mut [Rec], skip: usize, how: Whole) {
        let data = self.data;
        let n = rows.len();
        match n {
            0 | 1 => return,
            2 => return Self::order_pair(rows, |a, b| cmp_plain(data, a, b, skip, how.reverse)),
            3 => {
                for i in 1..3 {
                    let mut j = i;
                    while j > 0 && cmp_plain(data, rows[j - 1], rows[j], skip, how.reverse).is_gt()
                    {
                        rows.swap(j - 1, j);
                        j -= 1;
                    }
                }
                return;
            }
            _ => {}
        }
        if all_equal(data, rows, skip) {
            return;
        }
        let mut skip = skip;
        while skip < MAX_SKIP {
            let st = repack_plain(data, rows, skip, how.reversal());
            skip += 8;
            if st.tied() {
                if st.long > skip {
                    continue;
                }
                if st.short == st.long {
                    return;
                }
                break;
            }
            sort_words(rows, tmp, &st);
            return self.plain_ties(rows, tmp, skip, how);
        }
        rows.sort_unstable_by(|a, b| {
            cmp_plain(data, *a, *b, skip, how.reverse).then_with(|| a.off.cmp(&b.off))
        });
    }

    /// Refines the runs of equal words in rows sorted by whole-record words.
    pub fn plain_ties(&mut self, rows: &mut [Rec], tmp: &mut [Rec], skip: usize, how: Whole) {
        let Some(mut tie) = next_tie(rows, 0) else {
            return;
        };
        // The queue is only worth its setup for longer runs with ties.
        let mut groups = (rows.len() >= 16 && skip < MAX_SKIP).then(Groups::default);
        loop {
            let (lo, hi) = tie;
            if how.exact(rows[lo].key) {
            } else if let Some(groups) = &mut groups
                && hi - lo <= Groups::MAX_ROWS
            {
                if groups.is_full(hi - lo) {
                    self.flush_plain(rows, tmp, skip, how, groups);
                }
                groups.push(lo, hi);
            } else {
                self.refine_plain(&mut rows[lo..hi], &mut tmp[lo..hi], skip, how);
            }
            match next_tie(rows, hi) {
                Some(next) => tie = next,
                None => break,
            }
        }
        if let Some(groups) = &mut groups {
            self.flush_plain(rows, tmp, skip, how, groups);
        }
    }

    /// Orders records whose key `plan` is known to be equal.
    pub fn refine_after_key(&mut self, rows: &mut [Rec], tmp: &mut [Rec], plan: &Primary) {
        let n = rows.len();
        if n < 2 {
            return;
        }
        if plan.is_last(self.o) {
            if self.o.keeps_order() || plan.plain {
                return;
            }
            return self.refine_plain(rows, tmp, plan.last_resort_skip(), self.last_resort(plan));
        }
        let index = plan.index + 1;
        if n < 4 || index > 7 {
            return self.compare(rows, index);
        }
        let mut next = Primary::new(self.o, index);
        next.no_nul = plan.no_nul;
        if n <= SHORT && !next.is_quick() {
            return self.compare(rows, index);
        }
        let (st, _) = next.repack(self.data, rows, 0, &mut self.scratch);
        if !st.tied() {
            sort_words(rows, tmp, &st);
            self.ties(rows, tmp, &next, 8);
        } else if next.exact(st.min) {
            self.refine_after_key(rows, tmp, &next);
        } else {
            self.refine(rows, tmp, &next, 8);
        }
    }

    pub fn last_resort(&self, plan: &Primary) -> Whole {
        Whole {
            reverse: self.o.global.reverse,
            no_nul: plan.no_nul,
        }
    }

    /// Orders records whose words of key `plan` below `skip` are equal, by the
    /// rest of that key and everything after it.
    pub fn refine(&mut self, rows: &mut [Rec], tmp: &mut [Rec], plan: &Primary, skip: usize) {
        let (n, mode) = (rows.len(), plan.flags().mode);
        if plan.plain {
            let how = Whole {
                reverse: plan.flags().reverse,
                no_nul: plan.no_nul,
            };
            return self.refine_plain(rows, tmp, skip, how);
        }
        if n < 2 {
            return;
        }
        let shaped = plan.shape != Shape::General;
        let is_field = matches!(
            plan.shape,
            Shape::SepField { .. } | Shape::BlankField { .. }
        );
        if n <= 3 && shaped {
            let (st, _) = plan.repack(self.data, rows, skip, &mut self.scratch);
            if !st.tied() {
                sort_words(rows, tmp, &st);
                if let Some((lo, hi)) = next_tie(rows, 0) {
                    self.compare(&mut rows[lo..hi], plan.index);
                }
                return;
            }
        }
        if n == 2 {
            return self.compare(rows, plan.index);
        }
        let quick = shaped || mode == Mode::Version;
        if (n > SHORT || !quick) && self.in_order(rows, plan, skip) {
            return;
        }
        if n >= 4 && (n > SHORT || quick) {
            if !is_field && !plan.is_last(self.o) && plan.index < 7 && self.same_key(rows, plan) {
                return self.refine_after_key(rows, tmp, plan);
            }
            if matches!(mode, Mode::Byte | Mode::Version)
                && self.refine_words(rows, tmp, plan, skip)
            {
                return;
            }
        }
        self.compare(rows, plan.index);
    }

    /// Looks for a difference in the following words. False when only comparing
    /// records can decide.
    fn refine_words(
        &mut self,
        rows: &mut [Rec],
        tmp: &mut [Rec],
        plan: &Primary,
        mut skip: usize,
    ) -> bool {
        let f = plan.flags();
        while skip < MAX_SKIP {
            let (st, more) = plan.repack(self.data, rows, skip, &mut self.scratch);
            skip += 8;
            if !st.tied() {
                sort_words(rows, tmp, &st);
                self.ties(rows, tmp, plan, skip);
                return true;
            }
            let (ended, equal) = match f.mode {
                Mode::Version => (!more, false),
                _ if f.is_plain_byte() => (st.long <= skip, st.short == st.long),
                _ => (st.long <= skip, plan.exact(st.min)),
            };
            if equal && (ended || !f.is_plain_byte()) {
                self.refine_after_key(rows, tmp, plan);
                return true;
            }
            if ended {
                return false;
            }
        }
        false
    }

    /// Whether equal words hide an equal key, however it is spelled.
    fn same_key(&self, rows: &[Rec], plan: &Primary) -> bool {
        let first = plan.record_text(self.data, rows[0]);
        rows[1..].iter().all(|r| {
            let text = plan.record_text(self.data, *r);
            first == text || cmp_field(first, text, plan.flags(), plan.seed).is_eq()
        })
    }

    /// Whether a tied run already is in its final order.
    pub fn in_order(&self, rows: &[Rec], plan: &Primary, skip: usize) -> bool {
        let (data, o) = (self.data, self.o);
        let span = |r: Rec| {
            let (lo, hi) = r.range();
            match plan.shape {
                Shape::SepField { field, sep } => Some(sep_field(data, lo, hi, field, sep)),
                Shape::BlankField { field, skip_blanks } => {
                    Some(blank_field(data, lo, hi, field, skip_blanks))
                }
                _ => None,
            }
        };
        let Some(first) = span(rows[0]) else {
            let pairs = rows.windows(2);
            return pairs
                .map(|w| cmp_rows(data, w[0], w[1], o, plan.index))
                .all(Ordering::is_le);
        };
        // The fields agree below `skip`, so only their tails are compared.
        let mut prev = (rows[0], first);
        rows[1..].iter().all(|r| {
            let (row, (a, b)) = prev;
            let (c, d) = span(*r).expect("the same shape");
            prev = (*r, (c, d));
            let order = if b - a <= skip || d - c <= skip {
                (b - a).cmp(&(d - c))
            } else {
                let (x, y) = (&data[a + skip..b], &data[c + skip..d]);
                if x.len() == y.len() && same_bytes(x, y) {
                    Ordering::Equal
                } else {
                    x.cmp(y)
                }
            };
            match if plan.flags().reverse {
                order.reverse()
            } else {
                order
            } {
                Ordering::Greater => false,
                Ordering::Less => true,
                Ordering::Equal if !plan.is_last(o) => {
                    cmp_rows(data, row, *r, o, plan.index + 1).is_le()
                }
                Ordering::Equal if o.keeps_order() => row.off < r.off,
                Ordering::Equal => cmp_plain(data, row, *r, 0, o.global.reverse).is_le(),
            }
        })
    }
}

/// The next run of equal words that starts at or after `at`.
#[inline]
pub fn next_tie(rows: &[Rec], at: usize) -> Option<(usize, usize)> {
    let mut i = at + 1;
    while i < rows.len() && rows[i].key != rows[i - 1].key {
        i += 1;
    }
    if i >= rows.len() {
        return None;
    }
    let lo = i - 1;
    while i < rows.len() && rows[i].key == rows[lo].key {
        i += 1;
    }
    Some((lo, i))
}
