//! Finding records and packing their first words in one pass.
use super::keys::{
    bytes_word, dictionary_word, human_word, month_tie_word, number_word, pack, text_word,
};
use super::version::version_word;
use super::{Primary, Rec, Shape, Stripe};
use crate::cli::Mode;
use crate::compare::{fold_word, month, month_of};
use crate::general::general;
use crate::key::{after_blanks, blank_field, sep_field};
use crate::simd::{Block, LaneMin};

/// How many records `data` holds. A tail without a delimiter is one.
pub fn count_lines(data: &[u8], delim: u8) -> usize {
    let tail = data.last().is_some_and(|b| *b != delim);
    memchr::memchr_iter(delim, data).count() + usize::from(tail)
}

/// `count_lines` from four samples of 4 KiB, with an eighth on top.
pub fn estimate_lines(data: &[u8], delim: u8) -> usize {
    const SAMPLE: usize = 4_096;
    if data.len() <= 65_536 {
        return count_lines(data, delim);
    }
    let last = data.len() - SAMPLE;
    let hits: usize = [0, last / 3, last / 3 * 2, last]
        .iter()
        .map(|at| memchr::memchr_iter(delim, &data[*at..at + SAMPLE]).count())
        .sum();
    if hits == 0 {
        return 256;
    }
    let guess = (hits as u64 * data.len() as u64 / (4 * SAMPLE) as u64) as usize;
    (guess + guess / 8 + 128).min(data.len())
}

/// Indexes the records of `data[lo..hi]`, which must end at a record boundary.
pub fn index(
    data: &[u8],
    (lo, hi): (usize, usize),
    delim: u8,
    plan: &Primary,
    lines: usize,
) -> Stripe {
    let f = plan.key.flags;
    let rev = plan.reversal();
    let range = (lo, hi, delim, lines);
    // One loop per kind of key, so that none is chosen again for each record.
    macro_rules! scan {
        (|$start:ident, $end:ident| $word:expr) => {
            scan(data, range, None, |$start, $end, _| $word ^ rev)
        };
    }
    match plan.shape {
        Shape::Plain => return scan!(|s, e| bytes_word(data, s, e)),
        Shape::Fold => return scan!(|s, e| fold_word(bytes_word(data, s, e))),
        Shape::BlankLead { fold } => {
            return scan!(|s, e| {
                let w = bytes_word(data, after_blanks(data, s, e), e);
                if fold { fold_word(w) } else { w }
            });
        }
        Shape::BlankField { field, skip_blanks } => {
            return scan!(|s, e| {
                let (a, b) = blank_field(data, s, e, field, skip_blanks);
                bytes_word(data, a, b)
            });
        }
        Shape::SepField { field, sep } => {
            return scan(data, range, Some(sep), |s, e, masks| {
                let (a, b) = masks
                    .and_then(|m| m.field(s, e, field))
                    .unwrap_or_else(|| sep_field(data, s, e, field, sep));
                bytes_word(data, a, b) ^ rev
            });
        }
        Shape::General => {}
    }
    if plan.whole {
        match f.mode {
            Mode::Numeric => return scan!(|s, e| number_word(data, s, e)),
            Mode::General => return scan!(|s, e| general(&data[s..e]).0),
            Mode::Human => return scan!(|s, e| human_word(&data[s..e], f.fold)),
            Mode::Month if plan.tie_month => return scan!(|s, e| month_tie_word(data, s, e)),
            Mode::Month => {
                return scan!(|s, e| match data[s..e] {
                    [a, b, c, ..] if a > b' ' =>
                        u64::from(month_of(u32::from_be_bytes([0, a, b, c]))),
                    _ => u64::from(month(&data[s..e])),
                });
            }
            Mode::Version if !f.blanks_start && !f.modified() => {
                return scan!(|s, e| version_word(&data[s..e], 0).0);
            }
            Mode::Byte if !f.blanks_start && f.dictionary => {
                return scan!(|s, e| dictionary_word(data, s, e, f));
            }
            Mode::Byte if !f.blanks_start => return scan!(|s, e| text_word(&data[s..e], f, 0)),
            _ => {}
        }
    }
    if let Some(sep) = plan.sep
        && plan.key.is_sep_field(plan.sep)
        && f.mode == Mode::Numeric
    {
        let field = plan.key.start_field;
        return scan!(|s, e| {
            let (a, b) = sep_field(data, s, e, field, sep);
            number_word(data, a, b)
        });
    }
    let mut scratch = Vec::new();
    scan(data, range, None, |s, e, _| {
        pack(plan.text(data, s, e), f, plan.seed, 0, &mut scratch)
    })
}

/// Separator masks of the current and the previous block.
#[derive(Default)]
pub struct Masks {
    pub at: usize,
    pub now: u64,
    pub before: Option<u64>,
}

impl Masks {
    /// Field `n` (1..=4) of the record `start..end`, which ends in this block.
    #[inline(always)]
    pub fn field(&self, start: usize, end: usize, n: usize) -> Option<(usize, usize)> {
        let len = end - start;
        if n > 4 || len >= 64 {
            return None;
        }
        let mut m = if start >= self.at {
            self.now.checked_shr((start - self.at) as u32)?
        } else {
            let back = self.at - start;
            if back >= 64 {
                return None;
            }
            self.before? >> (64 - back) | self.now << back
        };
        m &= (1 << len) - 1;
        let mut from = start;
        for _ in 1..n {
            if m == 0 {
                return Some((end, end));
            }
            from = start + m.trailing_zeros() as usize + 1;
            m &= m - 1;
        }
        let to = if m == 0 {
            end
        } else {
            start + m.trailing_zeros() as usize
        };
        Some((from, to))
    }
}

/// The bytes of a block, and so the most rows that one can end.
const BLOCK: usize = 64;

/// Calls `word` for every record and collects the entries, their range and
/// whether the input has NUL bytes.
#[inline(always)]
fn scan(
    data: &[u8],
    (lo, hi, delim, lines): (usize, usize, u8, usize),
    sep: Option<u8>,
    mut word: impl FnMut(usize, usize, Option<&Masks>) -> u64,
) -> Stripe {
    assert!(hi <= u32::MAX as usize);
    // `block` asks for room for `BLOCK` more rows. With an exact count, the last blocks would
    // double the index without that room.
    let mut rows: Vec<Rec> = Vec::with_capacity(lines.min(hi - lo + 1) + BLOCK);
    let (mut min, mut max, mut start) = (u64::MAX, 0, lo);
    let mut nul = LaneMin::new();
    let mut masks = Masks::default();
    let (blocks, tail) = data[lo..hi].as_chunks::<64>();
    let mut last = [1; 64];
    last[..tail.len()].copy_from_slice(tail);
    let mut block = |i: usize, bytes: &[u8; 64], limit: u64| {
        let b = Block::load(bytes);
        nul.add(b);
        let at = lo + i * 64;
        if let Some(sep) = sep {
            masks = Masks {
                at,
                now: b.eq(sep),
                before: (i > 0).then_some(masks.now),
            };
        }
        let mut hits = b.eq(delim) & limit;
        rows.reserve(BLOCK);
        let spare = rows.spare_capacity_mut();
        let mut n = 0;
        while hits != 0 {
            let end = at + hits.trailing_zeros() as usize;
            let key = word(start, end, Some(&masks));
            spare[n].write(Rec {
                key,
                off: start as u32,
                len: (end - start) as u32,
            });
            n += 1;
            min = min.min(key);
            max = max.max(key);
            start = end + 1;
            hits &= hits - 1;
        }
        // SAFETY: the loop wrote the first `n` spare slots.
        unsafe { rows.set_len(rows.len() + n) };
    };
    for (i, bytes) in blocks.iter().enumerate() {
        block(i, bytes, u64::MAX);
    }
    if !tail.is_empty() {
        block(blocks.len(), &last, (1 << tail.len()) - 1);
    }
    if start < hi {
        // The masks end with the last delimiter's block and say nothing about this record.
        let key = word(start, hi, None);
        rows.push(Rec {
            key,
            off: start as u32,
            len: (hi - start) as u32,
        });
        (min, max) = (min.min(key), max.max(key));
    }
    Stripe {
        rows,
        min,
        max,
        has_nul: delim != 0 && nul.has_zero(),
        ..Stripe::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Flags, Key, test_options};
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2_000))]

        #[test]
        fn indexed_words_equal_packed_ones(
            data in prop::collection::vec(prop::sample::select(&b"\n\n\n ,,ab-1.9K\t"[..]), 0..400),
            mode in 0..6usize, bits in 0..64u8, field in 0..6usize, sep: bool,
        ) {
            let mut o = test_options();
            let bit = |i: u8| bits >> i & 1 == 1;
            let flags = Flags {
                mode: [Mode::Byte, Mode::Numeric, Mode::General, Mode::Human, Mode::Version, Mode::Month][mode],
                fold: bit(0), dictionary: bit(1), printable: bit(2),
                reverse: bit(3), blanks_start: bit(4), blanks_end: bit(5), local: true,
            };
            o.global = flags;
            o.sep = sep.then_some(b',');
            if field > 0 {
                o.keys.push(Key { start_field: field, start_char: 0, end_field: field, end_char: 0, flags });
            }
            let plan = Primary::new(&o, 0);
            let stripe = index(&data, (0, data.len()), b'\n', &plan, 0);
            let mut lines: Vec<&[u8]> = data.split(|b| *b == b'\n').collect();
            lines.pop_if(|l| l.is_empty());
            prop_assert_eq!(stripe.rows.len(), lines.len());
            for (r, line) in stripe.rows.iter().zip(lines) {
                prop_assert_eq!(r.line(&data), line);
                prop_assert_eq!(r.key, plan.word(line, &mut Vec::new()), "{:?}", line);
            }
        }
    }

    /// Found by the property above. Empty masks once passed for a record without separators.
    #[test]
    fn an_unterminated_record_is_not_looked_up_in_masks() {
        for (data, words) in [
            (&b","[..], &[u64::MAX][..]),
            (b"a,9\na,1", &[!(0x61 << 56), !(0x61 << 56)]),
        ] {
            let mut o = test_options();
            o.sep = Some(b',');
            let flags = Flags {
                reverse: true,
                local: true,
                ..Flags::default()
            };
            o.keys.push(Key {
                start_field: 1,
                start_char: 0,
                end_field: 1,
                end_char: 0,
                flags,
            });
            let stripe = index(data, (0, data.len()), b'\n', &Primary::new(&o, 0), 0);
            let got: Vec<u64> = stripe.rows.iter().map(|r| r.key).collect();
            assert_eq!(got, words);
        }
    }

    #[test]
    fn an_exact_count_leaves_the_index_its_size() {
        let data = b"abc\n".repeat(10_000);
        let plan = Primary::new(&test_options(), 0);
        let stripe = index(&data, (0, data.len()), b'\n', &plan, 10_000);
        assert_eq!(stripe.rows.len(), 10_000);
        assert!(
            stripe.rows.capacity() < 10_200,
            "{}",
            stripe.rows.capacity()
        );
    }

    #[test]
    fn estimates_are_close_for_regular_lines() {
        let data = b"0123456789\n".repeat(40_000);
        let guess = estimate_lines(&data, b'\n');
        assert!((40_000..50_000).contains(&guess), "{guess}");
        assert_eq!(count_lines(b"a\nb", b'\n'), 2);
    }
}
