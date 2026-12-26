//! Key extraction, the exact C-locale comparators, and 64-bit sort prefixes.
use crate::cli::{Flags, Key, Mode, Options};
use crate::general::general;
use crate::simd;
use std::cmp::Ordering;
use std::hash::{BuildHasher, RandomState};
use std::sync::LazyLock;

/// GNU's blank class: `\v`, `\f` and `\r` are not blank.
#[inline(always)]
fn is_blank(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n')
}

fn skip_blanks(s: &[u8]) -> &[u8] {
    let n = s.iter().take_while(|b| is_blank(**b)).count();
    &s[n..]
}

/// Applies `-d` / `-i` and `-f` to one byte; `None` when it is filtered out.
#[inline(always)]
fn normalize(b: u8, f: Flags) -> Option<u8> {
    let keep = if f.dictionary {
        is_blank(b) || b.is_ascii_alphanumeric()
    } else {
        !f.printable || matches!(b, 32..=126)
    };
    keep.then(|| if f.fold { b.to_ascii_uppercase() } else { b })
}

fn normalized(s: &[u8], f: Flags) -> impl Iterator<Item = u8> {
    s.iter().filter_map(move |b| normalize(*b, f))
}

// --- extraction -----------------------------------------------------------

fn skip_blank_fields(data: &[u8], mut at: usize, eol: usize, count: usize) -> usize {
    for _ in 0..count {
        if at >= eol {
            break;
        }
        while at < eol && is_blank(data[at]) {
            at += 1;
        }
        while at < eol && !is_blank(data[at]) {
            at += 1;
        }
    }
    at
}

/// `-t SEP -k N,N` within the first 64 bytes of a record: both ends of the field
/// come out of one mask. `None` when the field may reach further.
#[inline(always)]
fn whole_field(data: &[u8], lo: usize, eol: usize, n: usize, sep: u8) -> Option<(usize, usize)> {
    let mut mask = simd::mask64(data[lo..].first_chunk()?, sep);
    let short = eol - lo < 64;
    if short {
        mask &= (1 << (eol - lo)) - 1;
    }
    let mut start = lo;
    for _ in 1..n {
        if mask == 0 {
            return short.then_some((eol, eol));
        }
        start = lo + mask.trailing_zeros() as usize + 1;
        mask &= mask - 1;
    }
    match mask {
        0 => short.then_some((start, eol)),
        _ => Some((start, lo + mask.trailing_zeros() as usize)),
    }
}

/// The bytes `key` selects in the record `data[lo..eol]`, clamped to it.
#[inline]
pub fn extract(data: &[u8], lo: usize, eol: usize, key: &Key, sep: Option<u8>) -> (usize, usize) {
    if let Some(s) = sep
        && key.end_field == key.start_field
        && key.end_char == 0
        && key.start_char <= 1
        && !key.flags.blanks_start
        && let Some(span) = whole_field(data, lo, eol, key.start_field, s)
    {
        return span;
    }
    let skip = |from: usize, n: usize| match sep {
        Some(s) => simd::after_nth(data, from, eol, s, n),
        None => skip_blank_fields(data, from, eol, n),
    };
    let first = key.start_field - 1;
    let field = skip(lo, first);
    let mut start = field;
    if key.flags.blanks_start {
        while start < eol && is_blank(data[start]) {
            start += 1;
        }
    }
    start = start
        .saturating_add(key.start_char.saturating_sub(1))
        .min(eol);
    let end = if key.end_field == 0 {
        eol
    } else if key.end_char == 0 {
        // Continue from the start field when the end does not precede it.
        let (from, done) = if key.end_field > first {
            (field, first)
        } else {
            (lo, 0)
        };
        match sep {
            Some(s) => simd::find(data, skip(from, key.end_field - 1 - done), eol, s),
            None => skip(from, key.end_field - done),
        }
    } else {
        let mut at = skip(lo, key.end_field - 1);
        if key.flags.blanks_end {
            while at < eol && is_blank(data[at]) {
                at += 1;
            }
        }
        at.saturating_add(key.end_char).min(eol)
    };
    (start, end.max(start))
}

// --- comparators ----------------------------------------------------------

fn cmp_fold(a: &[u8], b: &[u8]) -> Ordering {
    a.iter()
        .map(u8::to_ascii_uppercase)
        .cmp(b.iter().map(u8::to_ascii_uppercase))
}

struct Decimal<'a> {
    neg: bool,
    int: &'a [u8],
    frac: &'a [u8],
    /// What follows the number, for `-h` suffixes.
    rest: &'a [u8],
}

fn split_digits(s: &[u8]) -> (&[u8], &[u8]) {
    s.split_at(s.iter().take_while(|c| c.is_ascii_digit()).count())
}

impl<'a> Decimal<'a> {
    fn parse(s: &'a [u8]) -> Self {
        let s = skip_blanks(s);
        let neg = s.first() == Some(&b'-');
        let (int, mut rest) = split_digits(&s[usize::from(neg)..]);
        let mut frac: &[u8] = &[];
        if let Some(tail) = rest.strip_prefix(b".") {
            (frac, rest) = split_digits(tail);
        }
        let zeros = int.iter().take_while(|c| **c == b'0').count();
        let frac = &frac[..frac.iter().rposition(|c| *c != b'0').map_or(0, |i| i + 1)];
        Decimal {
            neg,
            int: &int[zeros..],
            frac,
            rest,
        }
    }

    fn is_zero(&self) -> bool {
        self.int.is_empty() && self.frac.is_empty()
    }

    fn cmp(&self, other: &Self) -> Ordering {
        let sign = |d: &Self| match (d.is_zero(), d.neg) {
            (true, _) => 0,
            (_, true) => -1,
            _ => 1,
        };
        let order = sign(self).cmp(&sign(other)).then_with(|| {
            let mag = (self.int.len().cmp(&other.int.len()))
                .then_with(|| self.int.cmp(other.int))
                .then_with(|| self.frac.cmp(other.frac));
            if self.neg { mag.reverse() } else { mag }
        });
        if self.is_zero() && other.is_zero() {
            Ordering::Equal
        } else {
            order
        }
    }

    /// Order of the unit suffix, negated for negative numbers; zero has no unit.
    fn unit(&self, fold: bool) -> i8 {
        if self.is_zero() {
            return 0;
        }
        let Some(&c) = self.rest.first() else {
            return 0;
        };
        let c = if fold || c == b'k' {
            c.to_ascii_uppercase()
        } else {
            c
        };
        let order = b"KMGTPEZYRQ"
            .iter()
            .position(|u| *u == c)
            .map_or(0, |i| i as i8 + 1);
        if self.neg { -order } else { order }
    }
}

/// Weight of a byte in a non-digit run of a version: `~`, the end, digits,
/// letters, everything else.
fn version_weight(c: Option<&u8>) -> i32 {
    match c {
        None => -1,
        Some(b'~') => -2,
        Some(c) if c.is_ascii_digit() => 0,
        Some(c) if c.is_ascii_alphabetic() => i32::from(*c),
        Some(c) => i32::from(*c) + 256,
    }
}

fn cmp_version_runs(a: &[u8], b: &[u8]) -> Ordering {
    let digit = |s: &[u8], i: usize| s.get(i).is_some_and(u8::is_ascii_digit);
    let text = |s: &[u8], i: usize| s.get(i).is_some_and(|c| !c.is_ascii_digit());
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        while text(a, i) || text(b, j) {
            match version_weight(a.get(i)).cmp(&version_weight(b.get(j))) {
                Ordering::Equal => {}
                other => return other,
            }
            i += 1;
            j += 1;
        }
        while a.get(i) == Some(&b'0') {
            i += 1;
        }
        while b.get(j) == Some(&b'0') {
            j += 1;
        }
        let mut diff = Ordering::Equal;
        while digit(a, i) && digit(b, j) {
            diff = diff.then(a[i].cmp(&b[j]));
            i += 1;
            j += 1;
        }
        let order = digit(a, i).cmp(&digit(b, j)).then(diff);
        if order.is_ne() {
            return order;
        }
    }
    Ordering::Equal
}

/// Length of the name without its suffix `(\.[A-Za-z~][A-Za-z0-9~]*)*`, which
/// never covers the whole name.
fn version_stem(s: &[u8]) -> usize {
    let word = |c: &u8| c.is_ascii_alphanumeric() || *c == b'~';
    let (mut stem, mut i) = (0, 0);
    while i < s.len() {
        i += 1;
        stem = i;
        while i + 1 < s.len()
            && s[i] == b'.'
            && (s[i + 1].is_ascii_alphabetic() || s[i + 1] == b'~')
        {
            i += 2;
            while s.get(i).is_some_and(word) {
                i += 1;
            }
        }
    }
    stem
}

/// The empty name, `.`, `..`, other dotfiles, then everything else.
fn version_class(s: &[u8]) -> u8 {
    match s {
        b"" => 0,
        b"." => 1,
        b".." => 2,
        [b'.', ..] => 3,
        _ => 4,
    }
}

fn cmp_version(a: &[u8], b: &[u8]) -> Ordering {
    let class = version_class(a);
    class.cmp(&version_class(b)).then_with(|| {
        if class < 3 || a == b {
            return Ordering::Equal;
        }
        let (stem_a, stem_b) = (version_stem(a), version_stem(b));
        cmp_version_runs(&a[..stem_a], &b[..stem_b]).then_with(|| cmp_version_runs(a, b))
    })
}

fn month(s: &[u8]) -> u8 {
    const NAMES: &[u8; 36] = b"JANFEBMARAPRMAYJUNJULAUGSEPOCTNOVDEC";
    let Some(head) = skip_blanks(s).first_chunk::<3>() else {
        return 0;
    };
    let head = head.map(|b| b.to_ascii_uppercase());
    let (names, _) = NAMES.as_chunks::<3>();
    names
        .iter()
        .position(|n| *n == head)
        .map_or(0, |i| i as u8 + 1)
}

/// Per-process random keys: equal fields hash alike within one run only.
static SEEDS: LazyLock<[RandomState; 2]> =
    LazyLock::new(|| [RandomState::new(), RandomState::new()]);

fn random_hash(seed: usize, s: &[u8], f: Flags) -> u64 {
    if f.fold || f.filters() {
        SEEDS[seed].hash_one(normalized(s, f).collect::<Vec<u8>>())
    } else {
        SEEDS[seed].hash_one(s)
    }
}

/// Compares two extracted fields under one key's flags.
pub fn cmp_field(a: &[u8], b: &[u8], f: Flags) -> Ordering {
    let order = match f.mode {
        Mode::Byte if f.filters() => normalized(a, f).cmp(normalized(b, f)),
        Mode::Byte if f.fold => cmp_fold(a, b),
        Mode::Byte => a.cmp(b),
        Mode::Numeric => Decimal::parse(a).cmp(&Decimal::parse(b)),
        Mode::General => general(a).cmp(&general(b)),
        Mode::Human => {
            let (a, b) = (Decimal::parse(a), Decimal::parse(b));
            a.unit(f.fold).cmp(&b.unit(f.fold)).then_with(|| a.cmp(&b))
        }
        Mode::Version if f.fold || f.filters() => {
            let clean = |s| normalized(s, f).collect::<Vec<u8>>();
            cmp_version(&clean(a), &clean(b))
        }
        Mode::Version => cmp_version(a, b),
        Mode::Month => month(a).cmp(&month(b)),
        Mode::Random if a == b => Ordering::Equal,
        Mode::Random => random_hash(0, a, f)
            .cmp(&random_hash(0, b, f))
            .then_with(|| random_hash(1, a, f).cmp(&random_hash(1, b, f))),
    };
    if f.reverse { order.reverse() } else { order }
}

// --- sort prefixes --------------------------------------------------------

/// First eight bytes at `lo`, big-endian and zero-padded.
#[inline(always)]
fn word_at(data: &[u8], lo: usize, hi: usize) -> u64 {
    if let Some(w) = data.get(lo..).and_then(|s| s.first_chunk::<8>()) {
        let w = u64::from_be_bytes(*w);
        return match hi - lo {
            0 => 0,
            n @ 1..8 => w & (u64::MAX << (64 - 8 * n)),
            _ => w,
        };
    }
    let mut w = [0; 8];
    let n = hi.saturating_sub(lo).min(8);
    w[..n].copy_from_slice(&data[lo..lo + n]);
    u64::from_be_bytes(w)
}

/// Uppercases the ASCII letters of eight bytes at once.
#[inline(always)]
fn fold_word(w: u64) -> u64 {
    const LOW: u64 = 0x7F7F_7F7F_7F7F_7F7F;
    const HIGH: u64 = 0x8080_8080_8080_8080;
    let low = w & LOW;
    let from_a = low + 0x1F1F_1F1F_1F1F_1F1F;
    let past_z = low + 0x0505_0505_0505_0505;
    w ^ ((from_a & !past_z & !w & HIGH) >> 2)
}

const SIGN: u64 = 1 << 63;

/// `-n` as fixed point: 14 integer and 4 fraction digits. Bit 0 marks a
/// truncated magnitude, so equal even words are exactly equal numbers.
fn magnitude(d: &Decimal, int_digits: usize) -> Result<u64, usize> {
    let number = |s: &[u8]| s.iter().fold(0u64, |n, c| n * 10 + u64::from(c - b'0'));
    if d.int.len() > int_digits {
        return Err(d.int.len() - int_digits);
    }
    let head = &d.frac[..d.frac.len().min(4)];
    let frac = number(head) * 10u64.pow(4 - head.len() as u32);
    Ok(((number(d.int) * 10_000 + frac) << 1) | u64::from(d.frac.len() > 4))
}

#[inline]
fn numeric_word(s: &[u8]) -> u64 {
    // Plain integers of up to 14 digits need no general parse.
    let (neg, digits) = match s {
        [b'-', rest @ ..] => (true, rest),
        _ => (false, s),
    };
    if (1..=14).contains(&digits.len()) {
        let (mut n, mut bad) = (0u64, false);
        for c in digits {
            let d = c.wrapping_sub(b'0');
            bad |= d > 9;
            n = n.wrapping_mul(10).wrapping_add(u64::from(d));
        }
        if !bad {
            let mag = n * 20_000;
            return if neg { SIGN - mag } else { SIGN + mag };
        }
    }
    let d = Decimal::parse(s);
    let mag = magnitude(&d, 14).unwrap_or_else(|extra| {
        if extra >= 1 << 14 {
            return SIGN - 1;
        }
        let head = d.int[..14]
            .iter()
            .fold(0, |n, c| n * 10 + u64::from(c - b'0'));
        ((1_000_000_000_000_000_000 + ((extra as u64) << 47) + head) << 1) | 1
    });
    if d.neg { SIGN - mag } else { SIGN + mag }
}

/// `-h`: the signed unit in the top bits, then a fixed-point magnitude.
fn human_word(s: &[u8], fold: bool) -> u64 {
    const MID: u64 = 1 << 58;
    let d = Decimal::parse(s);
    let mag = magnitude(&d, 13).unwrap_or_else(|extra| {
        if extra >= 1 << 11 {
            return MID - 1;
        }
        let head = d.int[..13]
            .iter()
            .fold(0, |n, c| n * 10 + u64::from(c - b'0'));
        ((100_000_000_000_000_000 + ((extra as u64) << 44) + head) << 1) | 1
    });
    let unit = (10 + i64::from(d.unit(fold))) as u64;
    (unit << 59) + if d.neg { MID - mag } else { MID + mag }
}

/// Order-preserving bits of `cmp_version`'s first comparison. Each text byte
/// takes 9 bits; a digit run takes code 1, its length (4 bits) and its digits
/// (4 bits each). The end of a name behaves like an endless run of empty numbers.
fn version_word(s: &[u8]) -> u64 {
    struct Bits(u64, u32);
    impl Bits {
        fn push(&mut self, code: u64, width: u32) {
            if self.1 >= width {
                self.1 -= width;
                self.0 |= code << self.1;
            } else {
                self.0 |= code >> (width - self.1);
                self.1 = 0;
            }
        }
    }
    let mut out = Bits(0, 64);
    out.push(u64::from(version_class(s)), 3);
    if version_class(s) < 3 {
        return out.0;
    }
    let mut s = &s[..version_stem(s)];
    while out.1 > 0 {
        match s.first() {
            Some(c) if !c.is_ascii_digit() => {
                let weight = version_weight(Some(c));
                out.push(if weight < 0 { 0 } else { weight as u64 }, 9);
                s = &s[1..];
            }
            _ => {
                let (run, rest) = split_digits(s);
                let run = &run[run.iter().take_while(|c| **c == b'0').count()..];
                out.push(1, 9);
                out.push(run.len().min(15) as u64, 4);
                if run.len() >= 15 {
                    break;
                }
                for c in run {
                    out.push(u64::from(c - b'0'), 4);
                }
                s = rest;
            }
        }
    }
    out.0
}

/// The sort word of one field, skipping `depth` (normalized) bytes in byte modes.
/// Unequal words prove the order; see `exact` for equal ones.
#[inline(always)]
pub fn field_word(data: &[u8], lo: usize, hi: usize, f: Flags, depth: usize) -> u64 {
    let word = match f.mode {
        Mode::Byte if f.filters() => {
            let mut w = [0; 8];
            let tail = normalized(&data[lo..hi], f).skip(depth);
            for (slot, b) in w.iter_mut().zip(tail) {
                *slot = b;
            }
            u64::from_be_bytes(w)
        }
        Mode::Byte => {
            let w = word_at(data, (lo + depth).min(hi), hi);
            if f.fold { fold_word(w) } else { w }
        }
        Mode::Numeric => numeric_word(&data[lo..hi]),
        Mode::General => general(&data[lo..hi]).0,
        Mode::Human => human_word(&data[lo..hi], f.fold),
        Mode::Version if f.fold || f.filters() => {
            version_word(&normalized(&data[lo..hi], f).collect::<Vec<u8>>())
        }
        Mode::Version => version_word(&data[lo..hi]),
        Mode::Month => u64::from(month(&data[lo..hi])),
        Mode::Random => random_hash(0, &data[lo..hi], f),
    };
    if f.reverse { !word } else { word }
}

/// Whether equal words `word` prove that two fields compare equal. `no_nul`
/// says the input has no NUL bytes, which zero padding could imitate.
pub fn exact(word: u64, f: Flags, no_nul: bool) -> bool {
    let word = if f.reverse { !word } else { word };
    match f.mode {
        Mode::Byte => (no_nul || f.filters()) && word & 0xFF == 0,
        Mode::Numeric | Mode::Human => word & 1 == 0,
        Mode::Month => true,
        Mode::General | Mode::Version | Mode::Random => false,
    }
}

// --- whole records --------------------------------------------------------

/// The keys of a run, in order. Without `-k` the whole record is one key.
#[derive(Clone, Debug)]
pub struct Plan {
    pub keys: Vec<Key>,
    whole: bool,
    sep: Option<u8>,
    /// Compare whole records when all keys tie.
    pub last_resort: Option<Flags>,
}

impl Plan {
    pub fn new(o: &Options) -> Plan {
        let whole = o.keys.is_empty();
        let keys = if whole {
            vec![Key {
                start_field: 1,
                start_char: 0,
                end_field: 0,
                end_char: 0,
                flags: o.global,
            }]
        } else {
            o.keys.clone()
        };
        let g = o.global;
        let plain = g.mode == Mode::Byte && !g.fold && !g.filters() && !g.blanks_start;
        let decided = o.stable || o.unique || whole && plain;
        Plan {
            keys,
            whole,
            sep: o.sep,
            last_resort: (!decided).then(|| Flags {
                reverse: g.reverse,
                ..Flags::default()
            }),
        }
    }

    /// The bytes of key `i` in the record `data[lo..hi]`.
    #[inline(always)]
    pub fn field(&self, i: usize, data: &[u8], lo: usize, hi: usize) -> (usize, usize) {
        let key = &self.keys[i];
        if !self.whole {
            return extract(data, lo, hi, key, self.sep);
        }
        if key.flags.blanks_start {
            return (hi - skip_blanks(&data[lo..hi]).len(), hi);
        }
        (lo, hi)
    }

    pub fn word(&self, data: &[u8], lo: usize, hi: usize) -> u64 {
        let (lo, hi) = self.field(0, data, lo, hi);
        field_word(data, lo, hi, self.keys[0].flags, 0)
    }

    /// Compares keys from `first` on, without the last resort.
    pub fn cmp_keys(&self, a: &[u8], b: &[u8], first: usize) -> Ordering {
        for (i, key) in self.keys.iter().enumerate().skip(first) {
            let (al, ah) = self.field(i, a, 0, a.len());
            let (bl, bh) = self.field(i, b, 0, b.len());
            let order = cmp_field(&a[al..ah], &b[bl..bh], key.flags);
            if order.is_ne() {
                return order;
            }
        }
        Ordering::Equal
    }

    pub fn cmp_from(&self, a: &[u8], b: &[u8], first: usize) -> Ordering {
        self.cmp_keys(a, b, first)
            .then_with(|| match self.last_resort {
                Some(f) => cmp_field(a, b, f),
                None => Ordering::Equal,
            })
    }

    pub fn cmp(&self, a: &[u8], b: &[u8]) -> Ordering {
        self.cmp_from(a, b, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn flags(mode: Mode) -> Flags {
        Flags {
            mode,
            ..Flags::default()
        }
    }

    /// Fields dense in the bytes the comparators treat specially.
    fn field() -> impl Strategy<Value = Vec<u8>> {
        let byte = prop::sample::select(&b" \t\n\0-+.0011239~aAbBkKMGeExz_\x7f\x80\xff"[..]);
        prop::collection::vec(byte, 0..24)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(20_000))]

        #[test]
        fn words_never_contradict_the_comparator(
            a in field(), b in field(), mode in 0..6usize, bits in 0..16u8,
        ) {
            let mode = [Mode::Byte, Mode::Numeric, Mode::General, Mode::Human, Mode::Version, Mode::Month][mode];
            let f = Flags {
                fold: bits & 1 != 0,
                dictionary: bits & 2 != 0,
                printable: bits & 4 != 0,
                reverse: bits & 8 != 0,
                ..flags(mode)
            };
            let (wa, wb) = (field_word(&a, 0, a.len(), f, 0), field_word(&b, 0, b.len(), f, 0));
            let order = cmp_field(&a, &b, f);
            if wa != wb {
                prop_assert_eq!(wa.cmp(&wb), order);
            } else if exact(wa, f, !a.contains(&0) && !b.contains(&0)) {
                prop_assert_eq!(order, Ordering::Equal);
            }
        }

        #[test]
        fn comparators_are_transitive(a in field(), b in field(), c in field(), mode in 0..5usize) {
            let f = flags([Mode::Numeric, Mode::General, Mode::Human, Mode::Version, Mode::Month][mode]);
            let le = |x: &[u8], y: &[u8]| cmp_field(x, y, f).is_le();
            prop_assert_eq!(cmp_field(&a, &b, f), cmp_field(&b, &a, f).reverse());
            if le(&a, &b) && le(&b, &c) {
                prop_assert!(le(&a, &c));
            }
        }
    }

    #[test]
    fn long_numbers_keep_their_order() {
        let n = |s: &str| numeric_word(s.as_bytes());
        assert!(n("99999999999999") < n("100000000000000"));
        assert!(n("-100000000000000") < n("-99999999999999"));
        assert!(n("1") < n("1.00001") && n("1.0000") == n("1"));
        let huge = "9".repeat(20_000);
        assert!(n(&"9".repeat(16_000)) < n(&huge));
    }

    #[test]
    fn version_stems_drop_only_suffixes() {
        for (name, stem) in [
            ("a.tar.gz", 1),
            ("a-1.2.txt", 5),
            (".x", 2),
            ("a.1", 3),
            ("", 0),
        ] {
            assert_eq!(version_stem(name.as_bytes()), stem, "{name}");
        }
    }
}
