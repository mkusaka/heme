//! Loading the next words of rows that tie, and comparing records whose first
//! bytes are known to be equal.
use super::keys::{bytes_word, number_word, pack};
use super::version::{Resumer, version_word};
use super::{Primary, Rec, Shape};
use crate::cli::Mode;
use crate::compare::fold_word;
use crate::key::{
    LOADED, Span, after_blanks, blank_field_at, blank_mask, normalize, sep_field_at, sep_mask,
};
use std::cmp::Ordering;

/// What a repack saw.
#[derive(Clone, Copy)]
pub struct Stats {
    pub min: u64,
    pub max: u64,
    /// Lengths of the shortest and the longest key.
    pub short: usize,
    pub long: usize,
    /// The words already are in order.
    pub sorted: bool,
    last: u64,
}

impl Stats {
    pub const NEW: Stats = Stats {
        min: u64::MAX,
        max: 0,
        short: usize::MAX,
        long: 0,
        sorted: true,
        last: 0,
    };

    #[inline(always)]
    pub fn add(&mut self, word: u64, len: usize) {
        self.min = self.min.min(word);
        self.max = self.max.max(word);
        self.short = self.short.min(len);
        self.long = self.long.max(len);
        self.sorted &= self.last <= word;
        self.last = word;
    }

    pub fn tied(&self) -> bool {
        self.min == self.max
    }
}

/// The word at `skip` of a whole record.
#[inline(always)]
pub fn plain_word(data: &[u8], r: Rec, skip: usize) -> u64 {
    let (lo, hi) = r.range();
    bytes_word(data, (lo + skip).min(hi), hi)
}

/// Loads the words at `skip` of whole records. The loads come first, so that
/// their cache misses overlap; the statistics follow while the rows are hot.
pub fn repack_plain(data: &[u8], rows: &mut [Rec], skip: usize, rev: u64) -> Stats {
    let mut st = Stats::NEW;
    for tile in rows.chunks_mut(256) {
        for r in tile.iter_mut() {
            r.key = plain_word(data, *r, skip) ^ rev;
        }
        for r in tile {
            st.add(r.key, r.len as usize);
        }
    }
    st
}

impl Primary {
    /// Numbers in `-t SEP -kF,Fn` are found like bytes.
    fn sep_number(&self) -> Option<(usize, u8)> {
        let sep = self.sep.filter(|_| self.key.is_sep_field(self.sep))?;
        (self.flags().mode == Mode::Numeric).then_some((self.key.start_field, sep))
    }

    /// Whether a repack finds this key through masks of 32 bytes.
    pub fn is_quick(&self) -> bool {
        self.sep_number().is_some()
            || matches!(
                self.shape,
                Shape::SepField { .. } | Shape::BlankField { .. }
            )
    }

    /// Replaces the words by masks of the records' first bytes. Doing nothing
    /// else, this keeps many cache misses in flight.
    #[inline]
    pub fn load_masks(&self, data: &[u8], rows: &mut [Rec]) {
        match (self.shape, self.sep_number()) {
            (Shape::SepField { sep, .. }, _) | (_, Some((_, sep))) => {
                for r in rows {
                    r.key = sep_mask(data, r.off as usize, sep);
                }
            }
            (Shape::BlankField { .. } | Shape::BlankLead { .. }, _) => {
                for r in rows {
                    r.key = blank_mask(data, r.off as usize);
                }
            }
            _ => {}
        }
    }

    /// Turns masks into the words at `skip`.
    #[inline]
    pub fn words_from_masks(&self, data: &[u8], rows: &mut [Rec], skip: usize) -> Stats {
        let rev = self.reversal();
        let bytes = |a: usize, b: usize| bytes_word(data, (a + skip).min(b), b);
        if let Some((n, sep)) = self.sep_number() {
            return words(
                rows,
                rev,
                |lo, hi, mask| sep_field_at(data, lo, hi, n, sep, mask),
                |a, b| number_word(data, a, b),
            );
        }
        match self.shape {
            Shape::SepField { field, sep } => words(
                rows,
                rev,
                |lo, hi, mask| sep_field_at(data, lo, hi, field, sep, mask),
                bytes,
            ),
            Shape::BlankField { field, skip_blanks } => words(
                rows,
                rev,
                |lo, hi, mask| blank_field_at(data, lo, hi, field, skip_blanks, mask),
                bytes,
            ),
            Shape::BlankLead { fold } => words(
                rows,
                rev,
                |lo, hi, mask| (lead_end(data, lo, hi, mask), hi),
                |a, b| {
                    if fold {
                        fold_word(bytes(a, b))
                    } else {
                        bytes(a, b)
                    }
                },
            ),
            Shape::Fold => words(
                rows,
                rev,
                |lo, hi, _| (lo, hi),
                |a, b| fold_word(bytes(a, b)),
            ),
            Shape::Plain | Shape::General => unreachable!("not found through masks"),
        }
    }

    /// Loads the words at `skip`. The flag says that longer version names have
    /// more to compare.
    pub fn repack(
        &self,
        data: &[u8],
        rows: &mut [Rec],
        skip: usize,
        scratch: &mut Vec<u8>,
    ) -> (Stats, bool) {
        let f = self.flags();
        let rev = self.reversal();
        if self.plain {
            return (repack_plain(data, rows, skip, rev), false);
        }
        let mut st = Stats::NEW;
        if self.shape != Shape::General || self.sep_number().is_some() {
            for tile in rows.chunks_mut(128) {
                self.load_masks(data, tile);
                let t = self.words_from_masks(data, tile, skip);
                st.sorted &= t.sorted && st.last <= tile[0].key;
                st.last = t.last;
                (st.min, st.max) = (st.min.min(t.min), st.max.max(t.max));
                (st.short, st.long) = (st.short.min(t.short), st.long.max(t.long));
            }
            return (st, false);
        }
        if f.mode == Mode::Version && !f.modified() {
            return self.repack_versions(data, rows, skip);
        }
        let mut any_more = false;
        for r in rows {
            let text = self.record_text(data, *r);
            let word = if f.mode == Mode::Version {
                normalize(text, f, scratch);
                let (word, more) = version_word(scratch, skip);
                any_more |= more;
                word ^ rev
            } else {
                pack(text, f, self.seed, skip, scratch)
            };
            r.key = word;
            st.add(word, text.len());
        }
        (st, any_more)
    }

    fn repack_versions(&self, data: &[u8], rows: &mut [Rec], skip: usize) -> (Stats, bool) {
        let rev = self.reversal();
        let (mut st, mut any_more) = (Stats::NEW, false);
        let first = match rows {
            [first, _, _, ..] => self.record_text(data, *first),
            _ => &[],
        };
        let names = Resumer::new(first, skip);
        for tile in rows.chunks_mut(128) {
            if tile.len() > 4 {
                // Reading every start first lets the cache misses overlap.
                for r in &mut *tile {
                    r.key = data.get(r.off as usize).map_or(0, |c| u64::from(*c));
                }
            }
            for r in tile {
                let text = self.record_text(data, *r);
                let (word, more) = names.word(text, skip);
                any_more |= more;
                r.key = word ^ rev;
                st.add(r.key, text.len());
            }
        }
        (st, any_more)
    }
}

#[inline(always)]
fn words(
    rows: &mut [Rec],
    rev: u64,
    span: impl Fn(usize, usize, u64) -> Span,
    word: impl Fn(usize, usize) -> u64,
) -> Stats {
    let mut st = Stats::NEW;
    for r in rows {
        let (lo, hi) = r.range();
        let (a, b) = span(lo, hi, r.key);
        r.key = word(a, b) ^ rev;
        st.add(r.key, b - a);
    }
    st
}

/// The first non-blank of `data[lo..hi]`, from a mask of its first bytes.
#[inline(always)]
fn lead_end(data: &[u8], lo: usize, hi: usize, mask: u64) -> usize {
    let blanks = if mask & LOADED == 0 {
        0
    } else {
        (mask as u32).trailing_ones() as usize
    };
    if blanks < 32 && mask != 0 {
        hi.min(lo + blanks)
    } else {
        after_blanks(data, hi.min(lo + blanks), hi)
    }
}

/// Whether two ranges of equal length hold the same bytes. Short ones are read
/// as two overlapping words instead of through a call.
#[inline(always)]
pub fn same_bytes(a: &[u8], b: &[u8]) -> bool {
    macro_rules! ends {
        ($n:literal) => {
            a.first_chunk::<$n>() == b.first_chunk::<$n>()
                && a.last_chunk::<$n>() == b.last_chunk::<$n>()
        };
    }
    match a.len() {
        8..16 => ends!(8),
        16..32 => ends!(16),
        32..=64 => ends!(32),
        _ => a == b,
    }
}

/// Compares records that agree in their first `skip` zero-padded bytes.
#[inline]
pub fn cmp_plain(data: &[u8], a: Rec, b: Rec, skip: usize, reverse: bool) -> Ordering {
    let (la, lb) = (a.len as usize, b.len as usize);
    let turn = |o: Ordering| if reverse { o.reverse() } else { o };
    let (x, y) = (a.line(data), b.line(data));
    // Padding equals a NUL, so a record shorter than the prefix proves nothing.
    let from = match (la >= skip && lb >= skip, la == lb) {
        (true, _) => skip,
        (false, true) => return Ordering::Equal,
        (false, false) => 0,
    };
    for at in [from, from + 8] {
        let (Some(p), Some(q)) = (
            x.get(at..).and_then(|s| s.first_chunk::<8>()),
            y.get(at..).and_then(|s| s.first_chunk::<8>()),
        ) else {
            break;
        };
        let (p, q) = (u64::from_be_bytes(*p), u64::from_be_bytes(*q));
        if p != q {
            return turn(p.cmp(&q));
        }
    }
    turn(x[from..].cmp(&y[from..]))
}

/// Whether all records are the same bytes, given that they agree in the first
/// `skip`, zero-padded.
pub fn all_equal(data: &[u8], rows: &[Rec], skip: usize) -> bool {
    let first = rows[0];
    let tail = |r: &Rec| {
        let line = r.line(data);
        &line[skip.min(line.len())..]
    };
    let want = tail(&first);
    rows[1..]
        .iter()
        .all(|r| r.len == first.len && same_bytes(tail(r), want))
}
