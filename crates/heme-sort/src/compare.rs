//! The exact C-locale comparators, shared by checks, merges and prefix ties.
use crate::cli::{Flags, Mode, Options};
use crate::general::general;
use crate::key::{extract, filter, skip_blanks, with_normalized};
use crate::radix::Rec;
use std::cmp::Ordering;

/// Equal words fold to equal words, so only the rest is folded byte by byte.
fn cmp_fold(a: &[u8], b: &[u8]) -> Ordering {
    let (wa, _) = a.as_chunks::<8>();
    let (wb, _) = b.as_chunks::<8>();
    let same = |(x, y): &(&[u8; 8], &[u8; 8])| {
        fold_word(u64::from_ne_bytes(**x)) == fold_word(u64::from_ne_bytes(**y))
    };
    let skip = 8 * wa.iter().zip(wb).take_while(same).count();
    a[skip..]
        .iter()
        .map(u8::to_ascii_uppercase)
        .cmp(b[skip..].iter().map(u8::to_ascii_uppercase))
}

/// Uppercases the ASCII letters of eight bytes at once.
#[inline(always)]
pub fn fold_word(w: u64) -> u64 {
    const LOW: u64 = 0x7F7F_7F7F_7F7F_7F7F;
    const HIGH: u64 = 0x8080_8080_8080_8080;
    let low = w & LOW;
    let from_a = low + 0x1F1F_1F1F_1F1F_1F1F;
    let past_z = low + 0x0505_0505_0505_0505;
    w ^ ((from_a & !past_z & !w & HIGH) >> 2)
}

pub struct Decimal<'a> {
    pub neg: bool,
    pub int: &'a [u8],
    pub frac: &'a [u8],
    /// What follows the number, for `-h` suffixes.
    rest: &'a [u8],
}

fn split_digits(s: &[u8]) -> (&[u8], &[u8]) {
    s.split_at(s.iter().take_while(|c| c.is_ascii_digit()).count())
}

impl<'a> Decimal<'a> {
    pub fn parse(s: &'a [u8]) -> Self {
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
    pub fn unit(&self, fold: bool) -> i8 {
        if self.is_zero() {
            return 0;
        }
        let order = Self::unit_order(self.rest.first(), fold) as i8;
        if self.neg { -order } else { order }
    }

    /// 1 for `K` up to 10 for `Q`. Only `k` is accepted in lower case, unless
    /// `-f` folds the letters.
    #[inline]
    pub fn unit_order(c: Option<&u8>, fold: bool) -> u64 {
        match c.copied().unwrap_or(0) {
            b'k' | b'K' => 1,
            c => match if fold { c.to_ascii_uppercase() } else { c } {
                b'M' => 2,
                b'G' => 3,
                b'T' => 4,
                b'P' => 5,
                b'E' => 6,
                b'Z' => 7,
                b'Y' => 8,
                b'R' => 9,
                b'Q' => 10,
                _ => 0,
            },
        }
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

/// Compares the digit runs that start at `at` in both names.
fn cmp_digit_runs(a: &[u8], b: &[u8], at: usize) -> Ordering {
    let value = |s: &'_ [u8]| {
        let end = at + s[at..].iter().take_while(|c| c.is_ascii_digit()).count();
        let zeros = s[at..end].iter().take_while(|c| **c == b'0').count();
        (end, at + zeros)
    };
    let ((ea, sa), (eb, sb)) = (value(a), value(b));
    (ea - sa)
        .cmp(&(eb - sb))
        .then_with(|| a[sa..ea].cmp(&b[sb..eb]))
}

/// GNU's `filevercmp`: the empty name, `.`, `..`, other dotfiles, then the rest,
/// first without their suffixes and only then as a whole.
pub fn cmp_version(a: &[u8], b: &[u8]) -> Ordering {
    let class = |s: &[u8]| match s {
        b"" => 0,
        b"." => 1,
        b".." => 2,
        [b'.', ..] => 3,
        _ => 4,
    };
    let kind = class(a);
    match kind.cmp(&class(b)) {
        Ordering::Equal if kind < 3 => return Ordering::Equal,
        Ordering::Equal => {}
        other => return other,
    }
    // While two plain names agree without a dot, no suffix can start inside the
    // shared part, so their first difference is final.
    let common = a.len().min(b.len());
    let mut i = 0;
    while kind == 4 && i < common {
        let (x, y) = (a[i], b[i]);
        let digits = x.is_ascii_digit() && y.is_ascii_digit();
        if x == y && x == b'.' {
            let digit = |s: &[u8]| s.get(i + 1).is_some_and(u8::is_ascii_digit);
            if !(digit(a) && digit(b)) {
                break;
            }
            i += 1;
        } else if digits {
            let order = cmp_digit_runs(a, b, i);
            if order.is_ne() {
                return order;
            }
            let end = |s: &[u8]| i + s[i..].iter().take_while(|c| c.is_ascii_digit()).count();
            if x != y || end(a) != end(b) {
                break;
            }
            i = end(a);
        } else if x == y {
            i += 1;
        } else if x == b'.' || y == b'.' {
            break;
        } else {
            return version_weight(Some(&x)).cmp(&version_weight(Some(&y)));
        }
    }
    if i == common && a.len() == b.len() {
        return Ordering::Equal;
    }
    let (stem_a, stem_b) = (version_stem(a), version_stem(b));
    cmp_version_runs(&a[..stem_a], &b[..stem_b]).then_with(|| cmp_version_runs(a, b))
}

/// 1 to 12 for a field that starts with a month name, else 0.
pub fn month(s: &[u8]) -> u8 {
    match skip_blanks(s) {
        [a, b, c, ..] => month_of(u32::from_be_bytes([0, *a, *b, *c])),
        _ => 0,
    }
}

/// The month of three letters packed into the low 24 bits, in any case.
#[inline(always)]
pub fn month_of(name: u32) -> u8 {
    const NAMES: [&[u8; 3]; 12] = [
        b"JAN", b"FEB", b"MAR", b"APR", b"MAY", b"JUN", b"JUL", b"AUG", b"SEP", b"OCT", b"NOV",
        b"DEC",
    ];
    const fn pack(n: usize) -> u32 {
        let [a, b, c] = *NAMES[n - 1];
        u32::from_be_bytes([0, a, b, c])
    }
    macro_rules! find {
        ($($n:literal)*) => { match name & 0xDF_DFDF { $(x if x == const { pack($n) } => $n,)* _ => 0 } };
    }
    find!(1 2 3 4 5 6 7 8 9 10 11 12)
}

const WYP: [u64; 4] = [
    0xa076_1d64_78bd_642f,
    0xe703_7ed1_a0b4_28db,
    0x8ebc_6af0_9c88_c6e3,
    0x5899_65cc_7537_4cc3,
];

/// Blood's wyhash variant.
pub fn wyhash(s: &[u8], seed: u64) -> u64 {
    let mix = |a: u64, b: u64| {
        let w = u128::from(a) * u128::from(b);
        w as u64 ^ (w >> 64) as u64
    };
    let (words, tail) = s.as_chunks::<8>();
    let start = seed ^ mix(seed ^ WYP[0], WYP[1]);
    let acc = words
        .iter()
        .fold(start, |acc, w| mix(u64::from_le_bytes(*w) ^ WYP[1], acc));
    let mut last = acc ^ (s.len() as u64).wrapping_mul(WYP[3]);
    if !tail.is_empty() {
        let word = tail.iter().rev().fold(0, |w, b| w << 8 | u64::from(*b));
        last = mix(word ^ WYP[2], last);
    }
    mix(last ^ WYP[0], WYP[1])
}

/// `-R`: hashes decide, a second seed breaks their ties.
pub fn cmp_random(a: &[u8], b: &[u8], seed: u64) -> Ordering {
    let by = |seed: u64| wyhash(a, seed).cmp(&wyhash(b, seed));
    if a == b {
        return Ordering::Equal;
    }
    by(seed).then_with(|| by(seed ^ 0x9E37_79B9_7F4A_7C15))
}

/// Compares two extracted fields under one key's flags.
pub fn cmp_field(a: &[u8], b: &[u8], f: Flags, seed: u64) -> Ordering {
    let normalized = |cmp: &dyn Fn(&[u8], &[u8]) -> Ordering| {
        with_normalized(a, f, |x| with_normalized(b, f, |y| cmp(x, y)))
    };
    let order = match f.mode {
        Mode::Byte if f.filters() => {
            let table = filter(f);
            let text = |b: &u8| Some(table[usize::from(*b)]).filter(|b| *b != 0);
            a.iter().filter_map(text).cmp(b.iter().filter_map(text))
        }
        Mode::Byte if f.fold => cmp_fold(a, b),
        Mode::Byte => a.cmp(b),
        Mode::Numeric => Decimal::parse(a).cmp(&Decimal::parse(b)),
        Mode::General => general(a).cmp(&general(b)),
        Mode::Human => {
            let (a, b) = (Decimal::parse(a), Decimal::parse(b));
            a.unit(f.fold).cmp(&b.unit(f.fold)).then_with(|| a.cmp(&b))
        }
        Mode::Version if f.modified() => normalized(&cmp_version),
        Mode::Version => cmp_version(a, b),
        Mode::Month => month(a).cmp(&month(b)),
        Mode::Random if f.modified() => normalized(&|a, b| cmp_random(a, b, seed)),
        Mode::Random => cmp_random(a, b, seed),
    };
    if f.reverse { order.reverse() } else { order }
}

/// Compares two records by their keys from `first` on, without a tie breaker.
pub fn cmp_keys(a: &[u8], b: &[u8], o: &Options, first: usize) -> Ordering {
    cmp_keys_at((a, 0, a.len()), (b, 0, b.len()), o, first)
}

/// A record inside of a buffer. Fields of short records are found faster when
/// the bytes behind the record may be read.
type At<'a> = (&'a [u8], usize, usize);

fn cmp_keys_at((a, a0, a1): At, (b, b0, b1): At, o: &Options, first: usize) -> Ordering {
    if o.keys.is_empty() {
        let g = o.global;
        let text = |s| if g.blanks_start { skip_blanks(s) } else { s };
        return cmp_field(text(&a[a0..a1]), text(&b[b0..b1]), g, o.seed);
    }
    for key in &o.keys[first..] {
        let (al, ah) = extract(a, a0, a1, key, o.sep);
        let (bl, bh) = extract(b, b0, b1, key, o.sep);
        let order = cmp_field(&a[al..ah], &b[bl..bh], key.flags, o.seed);
        if order.is_ne() {
            return order;
        }
    }
    Ordering::Equal
}

/// The whole-record comparison that decides between equal keys.
fn last_resort(a: &[u8], b: &[u8], o: &Options) -> Ordering {
    // Unmodified byte order has already compared whole records.
    if o.keeps_order() || o.is_plain() {
        return Ordering::Equal;
    }
    let order = a.cmp(b);
    if o.global.reverse {
        order.reverse()
    } else {
        order
    }
}

pub fn cmp_records(a: &[u8], b: &[u8], o: &Options) -> Ordering {
    cmp_keys(a, b, o, 0).then_with(|| last_resort(a, b, o))
}

/// Compares indexed records from key `first` on. Where input order counts, the
/// offsets provide it, which makes this a total order.
pub fn cmp_rows(data: &[u8], a: Rec, b: Rec, o: &Options, first: usize) -> Ordering {
    let (x, y) = (a.line(data), b.line(data));
    let at = |r: Rec| (data, r.range().0, r.range().1);
    cmp_keys_at(at(a), at(b), o, first)
        .then_with(|| last_resort(x, y, o))
        .then_with(|| {
            if o.keeps_order() {
                a.off.cmp(&b.off)
            } else {
                Ordering::Equal
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn months_ignore_case_and_leading_blanks() {
        for (s, m) in [
            ("jan", 1),
            (" \tDECember", 12),
            ("ma", 0),
            ("mai", 0),
            ("\rfeb", 0),
        ] {
            assert_eq!(month(s.as_bytes()), m, "{s:?}");
        }
    }

    #[test]
    fn hashes_depend_on_every_byte_and_the_length() {
        let texts: [&[u8]; 6] = [b"", b"\0", b"\0\0", b"abcdefgh", b"abcdefgh\0", b"abcdefgi"];
        for (i, a) in texts.iter().enumerate() {
            for b in &texts[i + 1..] {
                assert_ne!(wyhash(a, 7), wyhash(b, 7));
            }
            assert_ne!(wyhash(a, 7), wyhash(a, 8));
        }
    }
}
