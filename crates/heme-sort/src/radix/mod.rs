//! In-memory sorting by 64-bit words.
//!
//! Workers index delimiter-aligned stripes of the input, exchange buckets so
//! that each holds a range of keys, and finish those independently. Different
//! words prove the order of two records. Equal words are looked at again:
//! longer prefixes, the next key, and at last the whole record.
pub mod check;
pub mod index;
pub mod keys;
pub mod msd;
pub mod refine;
pub mod repack;
pub mod ties;
pub mod version;

use crate::cli::{Flags, Key, Mode, Options};
use crate::engine::for_each_slot;
use crate::external::MAX_RUN;
use crate::key::{extract, sep_field, skip_blanks};
pub use check::{find_parallel, first_bad, plain_disorder, prev_start, split};
use keys::bytes_word;

/// Bytes per worker below which another one does not pay.
const PAR_BYTES: usize = 4 * PAR_MIN;
pub const PAR_MIN: usize = 32_768;
/// Prefixes shared by a whole run are skipped up to here; then records are compared.
const MAX_SKIP: usize = 96;

/// An index entry. The offset also is the original rank.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rec {
    pub key: u64,
    pub off: u32,
    pub len: u32,
}

impl Rec {
    pub const BLANK: Rec = Rec {
        key: 0,
        off: 0,
        len: 0,
    };

    #[inline(always)]
    pub fn range(self) -> (usize, usize) {
        (self.off as usize, self.off as usize + self.len as usize)
    }

    #[inline]
    pub fn line(self, data: &[u8]) -> &[u8] {
        let (lo, hi) = self.range();
        &data[lo..hi]
    }
}

/// One key resolved for the word functions.
#[derive(Clone, Copy)]
pub struct Primary {
    /// Position among the `-k` options.
    index: usize,
    pub key: Key,
    /// No `-k`: the record is the key.
    whole: bool,
    sep: Option<u8>,
    shape: Shape,
    /// Whole records in unmodified byte order.
    plain: bool,
    /// Zero padding cannot be mistaken for data.
    pub no_nul: bool,
    /// All records fit into their words.
    all_le8: bool,
    /// Words of `-M` that carry part of the last resort.
    pub tie_month: bool,
    seed: u64,
}

/// Byte-mode keys that can be found without the general field scanner.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Plain,
    /// `-t SEP -kF,F`.
    SepField {
        field: usize,
        sep: u8,
    },
    /// `-kF,F`.
    BlankField {
        field: usize,
        skip_blanks: bool,
    },
    /// `-b`, perhaps with `-f`.
    BlankLead {
        fold: bool,
    },
    /// `-f`.
    Fold,
    /// Anything else, including all other modes.
    General,
}

impl Primary {
    fn new(o: &Options, index: usize) -> Primary {
        let whole = o.keys.is_empty();
        let key = o.keys.get(index).copied().unwrap_or(Key {
            start_field: 1,
            start_char: 0,
            end_field: 0,
            end_char: 0,
            flags: o.global,
        });
        let f = key.flags;
        let shape = if whole && f.mode == Mode::Byte && !f.filters() {
            match (f.blanks_start, f.fold) {
                (true, fold) => Shape::BlankLead { fold },
                (false, true) => Shape::Fold,
                (false, false) => Shape::Plain,
            }
        } else if whole || !f.is_plain_byte() {
            Shape::General
        } else if key.is_blank_field(o.sep) {
            Shape::BlankField {
                field: key.start_field,
                skip_blanks: f.blanks_start,
            }
        } else {
            match o.sep {
                Some(sep) if key.is_sep_field(o.sep) => Shape::SepField {
                    field: key.start_field,
                    sep,
                },
                _ => Shape::General,
            }
        };
        Primary {
            index,
            key,
            whole,
            sep: o.sep,
            shape,
            plain: shape == Shape::Plain,
            no_nul: false,
            all_le8: false,
            tie_month: false,
            seed: o.seed,
        }
    }

    #[cfg(test)]
    fn for_tests(flags: Flags) -> Primary {
        let mut o = crate::cli::test_options();
        o.global = flags;
        Primary::new(&o, 0)
    }

    fn flags(&self) -> Flags {
        self.key.flags
    }

    /// XORed onto every word, so that reversed keys sort upwards too.
    #[inline(always)]
    fn reversal(&self) -> u64 {
        if self.key.flags.reverse { u64::MAX } else { 0 }
    }

    /// No other `-k` follows.
    fn is_last(&self, o: &Options) -> bool {
        self.whole || self.index + 1 >= o.keys.len()
    }

    /// The bytes of this key in the record `data[lo..hi]`.
    #[inline]
    fn text<'a>(&self, data: &'a [u8], lo: usize, hi: usize) -> &'a [u8] {
        if self.whole {
            let line = &data[lo..hi];
            return if self.key.flags.blanks_start {
                skip_blanks(line)
            } else {
                line
            };
        }
        let (lo, hi) = match self.sep {
            Some(s) if self.key.is_sep_field(self.sep) => {
                sep_field(data, lo, hi, self.key.start_field, s)
            }
            _ => extract(data, lo, hi, &self.key, self.sep),
        };
        &data[lo..hi]
    }

    fn record_text<'a>(&self, data: &'a [u8], r: Rec) -> &'a [u8] {
        let (lo, hi) = r.range();
        self.text(data, lo, hi)
    }

    /// The word of a record that is not part of an indexed buffer.
    pub fn word(&self, line: &[u8], scratch: &mut Vec<u8>) -> u64 {
        if self.plain {
            return bytes_word(line, 0, line.len()) ^ self.reversal();
        }
        keys::pack(
            self.text(line, 0, line.len()),
            self.key.flags,
            self.seed,
            0,
            scratch,
        )
    }
}

/// The word that merges and runs sort by.
pub fn primary(o: &Options) -> Primary {
    Primary::new(o, 0)
}

/// Rows of one part of the input, or later of one part of the key range.
pub struct Stripe {
    pub rows: Vec<Rec>,
    /// Bucket boundaries.
    pub ends: Vec<usize>,
    pub min: u64,
    pub max: u64,
    pub has_nul: bool,
    /// The words still are the complete records.
    pub all_le8: bool,
}

impl Default for Stripe {
    fn default() -> Self {
        Stripe {
            rows: vec![],
            ends: vec![],
            min: u64::MAX,
            max: 0,
            has_nul: true,
            all_le8: false,
        }
    }
}

pub enum Sorted {
    /// The input already is the output.
    Input,
    /// The output is the input backwards.
    Reversed {
        workers: usize,
    },
    Indexed(Vec<Stripe>),
}

/// The shift that leaves the eight highest differing bits.
fn shift_for(min: u64, max: u64) -> u32 {
    56u32.saturating_sub((max - min).leading_zeros())
}

pub fn all_le8(rows: &[Rec]) -> bool {
    rows.iter().all(|r| r.len <= 8)
}

/// Counting exactly is only needed where a wrong guess could break a budget.
pub fn may_estimate(len: usize, o: &Options, max_rows: usize) -> bool {
    o.buffer == 0 && len <= max_rows.min(MAX_RUN / 33)
}

/// Sorts `data` unless its index would exceed `max_rows`.
pub fn sort(data: &[u8], o: &Options, workers: usize, max_rows: usize) -> Option<Sorted> {
    if data.is_empty() {
        return Some(Sorted::Input);
    }
    let mut plan = primary(o);
    plan.tie_month = plan.whole && plan.flags().mode == Mode::Month && !o.keeps_order();
    let delim = o.delim();
    let w = workers.min(data.len() / PAR_BYTES).max(1);
    let first = find_parallel(data, delim, w);
    if first + 1 >= data.len() {
        return (o.buffer == 0 || max_rows > 0).then_some(Sorted::Input);
    }
    let cuts = split(data, delim, w, first);
    if plan.plain {
        let reverse = o.global.reverse;
        for (reverse, sorted) in [
            (reverse, Sorted::Input),
            (!reverse, Sorted::Reversed { workers: w }),
        ] {
            if let Some(n) = check::all_ordered(data, &cuts, delim, first, reverse, o.unique) {
                return (o.buffer == 0 || n <= max_rows).then_some(sorted);
            }
        }
    }

    let ranges: Vec<(usize, usize)> = cuts.windows(2).map(|c| (c[0], c[1])).collect();
    let guess = may_estimate(data.len(), o, max_rows);
    let mut counts = vec![0; w];
    for_each_slot(&mut counts, |i, n| {
        let part = &data[ranges[i].0..ranges[i].1];
        *n = if guess {
            index::estimate_lines(part, delim)
        } else {
            index::count_lines(part, delim)
        };
    });
    if !guess && counts.iter().sum::<usize>() > max_rows {
        return None;
    }
    let mut parts: Vec<Stripe> = counts.iter().map(|_| Stripe::default()).collect();
    for_each_slot(&mut parts, |i, part| {
        *part = index::index(data, ranges[i], delim, &plan, counts[i]);
    });
    plan.no_nul = parts.iter().all(|p| !p.has_nul);
    plan.all_le8 = plan.plain && plan.no_nul && parts.iter().all(|p| all_le8(&p.rows));
    let unstable = !o.stable && (!o.unique || plan.plain);
    if let [part] = &mut parts[..] {
        sort_single(data, plan, o, part, unstable);
        return Some(Sorted::Indexed(parts));
    }

    let skip = ties::skip_common(data, &plan, &mut parts, 8);
    plan.all_le8 &= skip == 8;
    let (stripes, mut spares) = msd::transpose(parts, unstable);
    let stripes = msd::balance(stripes, &mut spares, w, 2 * PAR_MIN);
    let mut work: Vec<(Stripe, Vec<Rec>)> = (stripes.into_iter())
        .map(|stripe| (stripe, spares.pop().unwrap_or_default()))
        .collect();
    drop(spares);
    for_each_slot(&mut work, |_, (stripe, spare)| {
        ties::sort_buckets(data, &plan, o, skip, stripe, std::mem::take(spare));
        stripe.all_le8 = plan.all_le8;
    });
    Some(Sorted::Indexed(
        work.into_iter().map(|(stripe, _)| stripe).collect(),
    ))
}

pub fn sort_single(data: &[u8], plan: Primary, o: &Options, part: &mut Stripe, unstable: bool) {
    let n = part.rows.len();
    let mut skip = 8;
    if unstable && plan.plain && !plan.all_le8 && n >= 4_096 {
        if part.min == part.max
            && !plan.exact(part.min)
            && let Some(jump) = ties::jump_prefix(data, &mut part.rows, plan.reversal())
        {
            (skip, part.min, part.max) = jump;
        }
        skip = ties::skip_common(data, &plan, std::slice::from_mut(part), skip);
    }
    part.all_le8 = plan.all_le8 && skip == 8;
    part.ends = if unstable && part.min < part.max && n >= 4_096 {
        // Without a stable order to keep, only the largest bucket needs scratch.
        msd::partition_in_place(&mut part.rows, part.min, shift_for(part.min, part.max))
    } else {
        vec![0, n]
    };
    ties::sort_buckets(data, &plan, o, skip, part, Vec::new());
}
