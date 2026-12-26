//! 64-bit order-preserving words for every ordering mode.
use super::Primary;
use super::version::version_word;
use crate::cli::{Flags, Mode};
use crate::compare::{Decimal, fold_word, month, wyhash};
use crate::general::general;
use crate::key::{filter, normalize, parse8, with_normalized};
use crate::simd::dictionary32;

/// First eight bytes of `data[lo..hi]`, big-endian and zero-padded, so that
/// words order like the bytes. A NUL and the padding look the same.
#[inline(always)]
pub fn bytes_word(data: &[u8], lo: usize, hi: usize) -> u64 {
    let Some(w) = data.get(lo..).and_then(|s| s.first_chunk::<8>()) else {
        return bytes_tail(data, lo, hi);
    };
    let w = u64::from_be_bytes(*w);
    match hi - lo {
        0 => 0,
        n @ 1..8 => w & (u64::MAX << (64 - 8 * n)),
        _ => w,
    }
}

#[cold]
fn bytes_tail(data: &[u8], lo: usize, hi: usize) -> u64 {
    let mut w = [0; 8];
    let n = hi.saturating_sub(lo).min(8);
    w[..n].copy_from_slice(&data[lo..lo + n]);
    u64::from_be_bytes(w)
}

/// Eight bytes that a filter table keeps, after the first `skip` of them.
#[inline]
pub fn filtered_word(s: &[u8], table: &[u8; 256], skip: usize) -> u64 {
    if skip == 0 {
        return first_filtered(s, table);
    }
    let stop = skip + 8;
    let (mut word, mut kept) = (0u64, 0);
    for b in s {
        let b = table[usize::from(*b)];
        if b != 0 {
            if kept >= skip {
                word = word << 8 | u64::from(b);
            }
            kept += 1;
            if kept == stop {
                return word;
            }
        }
    }
    if kept > skip {
        word << (8 * (stop - kept))
    } else {
        0
    }
}

/// The first word, without branches: dropped bytes neither shift nor count.
#[inline]
fn first_filtered(s: &[u8], table: &[u8; 256]) -> u64 {
    let (mut word, mut kept) = (0u64, 0);
    for b in s {
        let b = table[usize::from(*b)];
        let keep = u32::from(b != 0);
        word = (word << (8 * keep)) | u64::from(b);
        kept += keep;
        if kept == 8 {
            return word;
        }
    }
    if kept > 0 {
        word << (8 * (8 - kept))
    } else {
        0
    }
}

/// `text_word` with `-d` for `data[lo..hi]`, which picks the first kept bytes
/// through a mask where 32 bytes can be read.
#[inline(always)]
pub fn dictionary_word(data: &[u8], lo: usize, hi: usize, f: Flags) -> u64 {
    let slow = || filtered_word(&data[lo..hi], filter(f), 0);
    let Some(block) = data[lo..].first_chunk::<32>() else {
        return slow();
    };
    let len = hi - lo;
    let mut mask = dictionary32(block);
    if len < 32 {
        mask &= (1 << len) - 1;
    }
    let word = if mask & 0xFF == 0xFF {
        u64::from_be_bytes(*block.first_chunk().expect("32 bytes"))
    } else {
        let (mut word, mut kept) = (0u64, 0);
        while mask != 0 && kept < 8 {
            word = word << 8 | u64::from(block[mask.trailing_zeros() as usize]);
            kept += 1;
            mask &= mask - 1;
        }
        match kept {
            8 => word,
            _ if len > 32 => return slow(),
            0 => 0,
            _ => word << (64 - 8 * kept),
        }
    };
    if f.fold { fold_word(word) } else { word }
}

/// Eight bytes that are all kept by `-i`.
#[inline(always)]
pub fn all_printable(w: u64) -> bool {
    const HIGH: u64 = 0x8080_8080_8080_8080;
    let below = w.wrapping_sub(0x2020_2020_2020_2020);
    let delete = w.wrapping_add(0x0101_0101_0101_0101);
    (w | below | delete) & HIGH == 0
}

/// Byte-mode word after `skip` normalized bytes.
#[inline]
pub fn text_word(s: &[u8], f: Flags, skip: usize) -> u64 {
    let fold = |w| if f.fold { fold_word(w) } else { w };
    if !f.filters() {
        return fold(bytes_word(s, skip.min(s.len()), s.len()));
    }
    if !f.dictionary
        && skip == 0
        && let Some(w) = s.first_chunk().map(|w| u64::from_be_bytes(*w))
        && all_printable(w)
    {
        return fold(w);
    }
    filtered_word(s, filter(f), skip)
}

pub const SIGN: u64 = 1 << 63;
const POW10: [u64; 5] = [10_000, 1_000, 100, 10, 1];

fn signed(neg: bool, mag: u64) -> u64 {
    if neg { SIGN - mag } else { SIGN + mag }
}

/// `-n` word of `data[lo..hi]`: 14 integer and 4 fraction digits of fixed point
/// around `SIGN`. Bit 0 marks a truncated magnitude, so equal even words are
/// exactly equal numbers. Reads past `hi` where `data` allows it.
#[inline(always)]
pub fn number_word(data: &[u8], lo: usize, hi: usize) -> u64 {
    if lo == hi {
        return SIGN;
    }
    let neg = data[lo] == b'-';
    let at = lo + usize::from(neg);
    if hi - lo <= 16
        && at < hi
        && let Some(wide) = data[at..].first_chunk::<16>()
    {
        let [a, b] =
            [0, 8].map(|i| u64::from_le_bytes(wide[i..i + 8].try_into().expect("8 bytes")));
        let n = hi - at;
        if n <= 8 {
            if let Some(v) = parse8(a, n) {
                return signed(neg, v * 20_000);
            }
        } else if n <= 14
            && let (Some(head), Some(tail)) = (parse8(a, 8), parse8(b, n - 8))
        {
            const SCALE: [u64; 7] = [1, 10, 100, 1_000, 10_000, 100_000, 1_000_000];
            return signed(neg, (head * SCALE[n - 8] + tail) * 20_000);
        }
        if let Some(mag) = decimal(a, &data[at..hi], data, at) {
            return signed(neg, mag);
        }
    }
    number_slow(&data[lo..hi])
}

/// `D.F` with 1..=7 integer and 1..=8 fraction digits. `a` holds the first
/// eight bytes at `at`.
#[inline]
fn decimal(a: u64, s: &[u8], data: &[u8], at: usize) -> Option<u64> {
    let x = a ^ 0x2E2E_2E2E_2E2E_2E2E;
    let dots = x.wrapping_sub(0x0101_0101_0101_0101) & !x & 0x8080_8080_8080_8080;
    let point = dots.trailing_zeros() as usize / 8;
    if point == 0 || point >= s.len().min(8) {
        return None;
    }
    let int = parse8(a, point)?;
    let digits = s.len() - point - 1;
    let frac = u64::from_le_bytes(*data[at + point + 1..].first_chunk()?);
    if !(1..=8).contains(&digits) {
        return None;
    }
    let head = parse8(frac, digits.min(4))?;
    let more = digits > 4 && parse8(frac >> 32, digits - 4)? != 0;
    Some(((int * 10_000 + head * POW10[digits.min(4)]) << 1) | u64::from(more))
}

/// The magnitude in units of 1/20000, or how many integer digits are too many.
fn magnitude(d: &Decimal, int_digits: usize) -> Result<u64, usize> {
    let number = |s: &[u8]| s.iter().fold(0u64, |n, c| n * 10 + u64::from(c - b'0'));
    if d.int.len() > int_digits {
        return Err(d.int.len() - int_digits);
    }
    let head = &d.frac[..d.frac.len().min(4)];
    let frac = number(head) * POW10[head.len()];
    Ok(((number(d.int) * 10_000 + frac) << 1) | u64::from(d.frac.len() > 4))
}

/// Longer numbers order by their length, then by their first digits.
fn long_magnitude(d: &Decimal, int_digits: usize, extra: usize, base: u64, shift: u32) -> u64 {
    let head = d.int[..int_digits].iter();
    let head = head.fold(0, |n, c| n * 10 + u64::from(c - b'0'));
    ((base + ((extra as u64) << shift) + head) << 1) | 1
}

#[cold]
pub fn number_slow(s: &[u8]) -> u64 {
    let d = Decimal::parse(s);
    let mag = magnitude(&d, 14).unwrap_or_else(|extra| {
        if extra >= 1 << 14 {
            SIGN - 1
        } else {
            long_magnitude(&d, 14, extra, 1_000_000_000_000_000_000, 47)
        }
    });
    signed(d.neg, mag)
}

/// Middle of the magnitude part of a `-h` word.
const HUMAN_MID: u64 = 1 << 58;

/// `-h` word: the signed unit in the top five bits, then a magnitude.
#[inline]
pub fn human_word(s: &[u8], fold: bool) -> u64 {
    let (neg, digits) = match s {
        [b'-', rest @ ..] => (true, rest),
        _ => (false, s),
    };
    // Up to eight digits, up to four decimals, and at most a unit after them.
    let run = |s: &[u8], max: usize| {
        let n = s
            .iter()
            .take(max + 1)
            .take_while(|c| c.is_ascii_digit())
            .count();
        (n <= max).then_some(n)
    };
    if matches!(digits.first(), Some(b'1'..=b'9'))
        && let Some(n) = run(digits, 8)
    {
        let value = |s: &[u8]| s.iter().fold(0, |v, c| v * 10 + u64::from(c - b'0'));
        let (int, mut rest) = digits.split_at(n);
        let mut mag = value(int) * 10_000;
        let mut fits = true;
        if let [b'.', tail @ ..] = rest {
            match run(tail, 4) {
                Some(n) => {
                    mag += value(&tail[..n]) * POW10[n];
                    rest = &tail[n..];
                }
                None => fits = false,
            }
        }
        if fits {
            return human_parts(neg, Decimal::unit_order(rest.first(), fold), mag << 1);
        }
    }
    human_slow(s, fold)
}

fn human_parts(neg: bool, unit: u64, mag: u64) -> u64 {
    let unit = if neg { 10 - unit } else { 10 + unit };
    let low = if neg {
        HUMAN_MID - mag
    } else {
        HUMAN_MID + mag
    };
    (unit << 59) + low
}

pub fn human_slow(s: &[u8], fold: bool) -> u64 {
    let d = Decimal::parse(s);
    let mag = magnitude(&d, 13).unwrap_or_else(|extra| {
        if extra >= 1 << 11 {
            HUMAN_MID - 1
        } else {
            long_magnitude(&d, 13, extra, 100_000_000_000_000_000, 44)
        }
    });
    human_parts(d.neg, u64::from(d.unit(fold).unsigned_abs()), mag)
}

/// `-M` with the bytes that a last resort would compare: a 4-bit month, then
/// the case of its letters and seven more bytes.
#[inline]
pub fn month_tie_word(data: &[u8], lo: usize, hi: usize) -> u64 {
    let raw = bytes_word(data, lo, hi);
    let m = u64::from(month(&data[lo..hi]));
    if m == 0 {
        return raw >> 4;
    }
    if hi - lo >= 3 && raw >> 56 > 32 {
        let case = (raw >> 61 & 1) << 2 | (raw >> 53 & 1) << 1 | raw >> 45 & 1;
        let tail = bytes_word(data, lo + 3, hi) >> 8;
        return m << 60 | 1 << 59 | case << 56 | tail;
    }
    // Leading blanks sort before every letter.
    m << 60 | raw >> 5
}

/// The word of an extracted field after `skip` bytes, for any mode. Different
/// words prove the order of two fields; see `Primary::exact` for equal ones.
pub fn pack(s: &[u8], f: Flags, seed: u64, skip: usize, scratch: &mut Vec<u8>) -> u64 {
    let word = match f.mode {
        Mode::Byte => text_word(s, f, skip),
        Mode::Numeric => number_word(s, 0, s.len()),
        Mode::General => general(s).0,
        Mode::Human => human_word(s, f.fold),
        Mode::Version if f.modified() => {
            normalize(s, f, scratch);
            version_word(scratch, skip).0
        }
        Mode::Version => version_word(s, skip).0,
        Mode::Month => u64::from(month(s)),
        Mode::Random if f.modified() => with_normalized(s, f, |s| wyhash(s, seed)),
        Mode::Random => wyhash(s, seed),
    };
    if f.reverse { !word } else { word }
}

impl Primary {
    /// Whether equal words prove that two keys compare equal.
    #[inline]
    pub fn exact(&self, word: u64) -> bool {
        let f = self.key.flags;
        let word = word ^ self.reversal();
        match f.mode {
            Mode::Byte => self.no_nul && (self.all_le8 || word & 0xFF == 0),
            Mode::Numeric | Mode::Human => word & 1 == 0,
            Mode::Month => true,
            Mode::General | Mode::Version | Mode::Random => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare::cmp_field;
    use proptest::prelude::*;
    use std::cmp::Ordering;

    /// Fields dense in the bytes the comparators treat specially.
    fn field() -> impl Strategy<Value = Vec<u8>> {
        let byte = prop::sample::select(&b" \t\n\0-+.0011239~aAbBkKMGeExz_\x7f\x80\xff"[..]);
        prop::collection::vec(byte, 0..24)
    }

    /// Mostly well-formed numbers, to reach the wide parsers.
    fn number() -> impl Strategy<Value = Vec<u8>> {
        "-?[0-9]{1,15}(\\.[0-9]{0,9})?[KMG]?".prop_map(String::into_bytes)
    }

    const MODES: [Mode; 7] = [
        Mode::Byte,
        Mode::Numeric,
        Mode::General,
        Mode::Human,
        Mode::Version,
        Mode::Month,
        Mode::Random,
    ];

    fn check(a: &[u8], b: &[u8], f: Flags, skip: usize) -> Result<(), TestCaseError> {
        let scratch = &mut Vec::new();
        let (wa, wb) = (pack(a, f, 1, skip, scratch), pack(b, f, 1, skip, scratch));
        let order = cmp_field(a, b, f, 1);
        if wa != wb {
            prop_assert_eq!(wa.cmp(&wb), order);
        }
        let plan = Primary {
            no_nul: f.filters() || !a.contains(&0) && !b.contains(&0),
            ..Primary::for_tests(f)
        };
        if wa == wb && plan.exact(wa) {
            prop_assert_eq!(order, Ordering::Equal);
        }
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(20_000))]

        #[test]
        fn words_never_contradict_the_comparator(
            a in field(), b in field(), mode in 0..7usize, bits in 0..16u8,
        ) {
            let f = Flags {
                mode: MODES[mode],
                fold: bits & 1 != 0,
                dictionary: bits & 2 != 0,
                printable: bits & 4 != 0,
                reverse: bits & 8 != 0,
                ..Flags::default()
            };
            check(&a, &b, f, 0)?;
        }

        #[test]
        fn comparators_are_transitive(a in field(), b in field(), c in field(), mode in 1..6usize) {
            let f = Flags { mode: MODES[mode], ..Flags::default() };
            let cmp = |x: &[u8], y: &[u8]| cmp_field(x, y, f, 1);
            prop_assert_eq!(cmp(&a, &b), cmp(&b, &a).reverse());
            if cmp(&a, &b).is_le() && cmp(&b, &c).is_le() {
                prop_assert!(cmp(&a, &c).is_le());
            }
        }

        #[test]
        fn later_words_continue_the_first(a in field(), b in field(), version: bool, bits in 0..4u8) {
            let f = Flags {
                mode: if version { Mode::Version } else { Mode::Byte },
                fold: bits & 1 != 0,
                printable: bits & 2 != 0,
                ..Flags::default()
            };
            let scratch = &mut Vec::new();
            if pack(&a, f, 1, 0, scratch) == pack(&b, f, 1, 0, scratch) {
                check(&a, &b, f, 8)?;
            }
        }

        #[test]
        fn short_forms_agree_with_the_general_one(a in number(), pad in 0..20usize) {
            let wide = [&a[..], &vec![b'7'; pad]].concat();
            prop_assert_eq!(number_word(&wide, 0, a.len()), number_slow(&a));
            for b in [&b"12.5K"[..], b"-3", b"99999999.9999"] {
                let f = Flags { mode: Mode::Human, ..Flags::default() };
                check(&a, b, f, 0)?;
            }
        }
    }

    #[test]
    fn long_numbers_keep_their_order() {
        let n = |s: &str| number_word(s.as_bytes(), 0, s.len());
        assert!(n("99999999999999") < n("100000000000000"));
        assert!(n("-100000000000000") < n("-99999999999999"));
        assert!(n("1") < n("1.00001") && n("1.0000") == n("1"));
        assert!(n(&"9".repeat(16_000)) < n(&"9".repeat(20_000)));
    }

    #[test]
    fn month_words_order_like_month_then_bytes() {
        let lines: [&[u8]; 9] = [
            b"", b"foo", b"zz", b" jan", b"JAN", b"Jan", b"jan", b"jan 1", b" feb",
        ];
        for (i, a) in lines.iter().enumerate() {
            for b in &lines[i + 1..] {
                let (x, y) = (month_tie_word(a, 0, a.len()), month_tie_word(b, 0, b.len()));
                assert!(x < y, "{a:?} {b:?}");
            }
        }
    }
}
