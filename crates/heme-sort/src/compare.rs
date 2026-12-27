//! `apps/bsort/compare.blood`.
use crate::*;

// C-locale byte, string-numeric, human, version, month and random comparison.
// General numeric parsing lives in general.blood. This is the exact path
// shared by checks, merge, radix collisions and unique.
// ---------------------------------------------------------------------------
// Plain bytewise order
// ---------------------------------------------------------------------------
/// Unsigned lexicographic byte order. Defers to `std.bytes.cmp` for its word and SIMD
/// common-prefix scan, so long shared keys are skipped in wide blocks.
#[inline]
pub(crate) fn cmp_bytes_fast(a: &[u8], b: &[u8]) -> Ordering {
rt::bytes::cmp(a, b)
}

/// Bytewise order with ASCII case folded (`-f`), for a key with no `-d` or `-i` filter.
/// Eight bytes that are already identical fold to identical bytes, so a whole big-endian
/// word of them is skipped before the bytewise fold loop takes over.
pub(crate) fn cmp_bytes_fold_simd(a: &[u8], b: &[u8], common: u64) -> Ordering {
assert!(common <= a.len() as u64 && common <= b.len() as u64);
let s97 = U8x32::splat(97);
let s25 = U8x32::splat(25);
let s32 = U8x32::splat(32);
let mut i: u64 = 0;
while i.wrapping_add(32) <= common {
let va = U8x32::load(a, i as usize);
let vb = U8x32::load(b, i as usize);
let fa = (va - s97).le(s25).select(va - s32, va);
let fb = (vb - s97).le(s25).select(vb - s32, vb);
let m: u32 = (!fa.eq(fb)).bitmask();
if m != 0 {
let p = i.wrapping_add(m.trailing_zeros() as u32 as u64);
return key_to_upper(a[p as usize]).cmp(&key_to_upper(b[p as usize]));
}
i = i.wrapping_add(32);
}
while i < common {
let fa: u8 = key_to_upper(a[i as usize]);
let fb: u8 = key_to_upper(b[i as usize]);
if fa != fb {
return fa.cmp(&fb);
}
i = i.wrapping_add(1);
}
(a.len() as u64).cmp(&(b.len() as u64))
}

pub(crate) fn cmp_bytes_fold_fast(a: &[u8], b: &[u8]) -> Ordering {
let common: u64 = if a.len() < b.len() {
a.len() as u64
} else {
b.len() as u64
};
if common >= 32 {
let fa0: u8 = key_to_upper(a[0]);
let fb0: u8 = key_to_upper(b[0]);
if fa0 != fb0 {
return fa0.cmp(&fb0);
}
return cmp_bytes_fold_simd(a, b, common);
}
let mut i: u64 = 0;
while i + 8 <= common {
if load_u64_be(a, i) != load_u64_be(b, i) {
break;
}
i += 8;
}
while i < common {
let fa: u8 = key_to_upper(a[i as usize]);
let fb: u8 = key_to_upper(b[i as usize]);
if fa != fb {
return fa.cmp(&fb);
}
i += 1;
}
(a.len() as u64).cmp(&(b.len() as u64))
}

// ---------------------------------------------------------------------------
// -n: exact arbitrary-precision decimals ("numcompare")
// ---------------------------------------------------------------------------
/// One `-n` field: the sign, plus the integer and fraction digit runs, with leading zeros
/// of the integer part and trailing zeros of the fraction part trimmed away. `zero` says
/// both runs are empty, which is the only way the value is exactly zero, sign ignored.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CmpNum {
pub(crate) neg: bool,
pub(crate) zero: bool,
pub(crate) int_lo: u64,
pub(crate) int_hi: u64,
pub(crate) frac_lo: u64,
pub(crate) frac_hi: u64,
}

/// Splits an `-n` field into its sign and trimmed digit runs. No `'+'`, no exponent: `+5`
/// and `1e5` parse as `0` and `1`, exactly like GNU.
#[inline(always)]
pub(crate) fn cmp_num_parse(s: &[u8]) -> CmpNum {
let mut i: u64 = 0;
while i < s.len() as u64 && key_is_blank(s[i as usize]) {
i += 1;
}
let mut neg: bool = false;
if i < s.len() as u64 && s[i as usize] == b'-' {
neg = true;
i += 1;
}
let raw_lo: u64 = i;
while i < s.len() as u64 && key_is_digit(s[i as usize]) {
i += 1;
}
let int_hi: u64 = i;
let mut int_lo: u64 = raw_lo;
while int_lo < int_hi && s[int_lo as usize] == b'0' {
int_lo += 1;
}
let mut frac_lo: u64 = i;
let mut frac_hi: u64 = i;
if i < s.len() as u64 && s[i as usize] == b'.' {
i += 1;
frac_lo = i;
while i < s.len() as u64 && key_is_digit(s[i as usize]) {
i += 1;
}
frac_hi = i;
while frac_hi > frac_lo && s[(frac_hi - 1) as usize] == b'0' {
frac_hi -= 1;
}
}
let zero: bool = int_lo == int_hi && frac_lo == frac_hi;
CmpNum { neg, zero, int_lo, int_hi, frac_lo, frac_hi }
}

/// Compares the magnitudes of two non-zero parsed decimals: the longer integer digit run
/// wins, then the integer digits, then the fraction digits (a shorter fraction is smaller
/// when it is a prefix).
pub(crate) fn cmp_num_mag(a: &[u8], b: &[u8], pa: CmpNum, pb: CmpNum) -> Ordering {
let la: u64 = pa.int_hi - pa.int_lo;
let lb: u64 = pb.int_hi - pb.int_lo;
if la != lb {
return la.cmp(&lb);
}
let ints: Ordering = cmp_bytes_fast(&a[pa.int_lo as usize..pa.int_hi as usize], &b[pb.int_lo as usize..pb.int_hi as usize]);
if !matches!(ints, Ordering::Equal) {
return ints;
}
let fa: u64 = pa.frac_hi - pa.frac_lo;
let fb: u64 = pb.frac_hi - pb.frac_lo;
let common: u64 = if fa < fb {
fa
} else {
fb
};
let fracs: Ordering = cmp_bytes_fast(&a[pa.frac_lo as usize..(pa.frac_lo + common) as usize], &b[pb.frac_lo as usize..(pb.frac_lo + common) as usize]);
if !matches!(fracs, Ordering::Equal) {
return fracs;
}
fa.cmp(&fb)
}

/// `-n`: arbitrary-precision decimal order. A field with no digits at all is zero, so
/// `abc`, `+5`, `-`, `.` and `-0.0` all equal `0`; otherwise the sign decides and equal
/// signs compare magnitudes, reversed when negative.
#[inline(always)]
pub(crate) fn cmp_numeric(a: &[u8], b: &[u8]) -> Ordering {
let pa: CmpNum = cmp_num_parse(a);
let pb: CmpNum = cmp_num_parse(b);
if pa.zero && pb.zero {
return Ordering::Equal;
}
if pa.zero {
return if pb.neg {
Ordering::Greater
} else {
Ordering::Less
};
}
if pb.zero {
return if pa.neg {
Ordering::Less
} else {
Ordering::Greater
};
}
if pa.neg != pb.neg {
return if pa.neg {
Ordering::Less
} else {
Ordering::Greater
};
}
let mag: Ordering = cmp_num_mag(a, b, pa, pb);
if pa.neg {
mag.reverse()
} else {
mag
}
}

// ---------------------------------------------------------------------------
// -h: human-readable units ("find_unit_order" then "numcompare")
// ---------------------------------------------------------------------------
/// Builds a 256-byte lookup table mapping `-h` unit suffixes to `1..=10` (else `0`).
pub(crate) const fn cmp_build_unit_lut(fold: bool) -> [u8; 256] {
let mut lut: [u8; 256] = [0u8; 256];
let mut i_next__: u64 = 0u64;
while i_next__ < 256 {
let i = i_next__;
i_next__ += 1;

let b: u8 = if fold {
key_to_upper(i as u8)
} else {
i as u8
};
lut[i as usize] = if b == b'k' || b == b'K' {
1
} else if b == b'M' {
2
} else if b == b'G' {
3
} else if b == b'T' {
4
} else if b == b'P' {
5
} else if b == b'E' {
6
} else if b == b'Z' {
7
} else if b == b'Y' {
8
} else if b == b'R' {
9
} else if b == b'Q' {
10
} else {
0
};
}
lut
}

pub(crate) const CMP_UNIT_LUT: [u8; 256] = cmp_build_unit_lut(false);

pub(crate) const CMP_UNIT_LUT_FOLD: [u8; 256] = cmp_build_unit_lut(true);

/// The unit order `-h` sorts by: the decimal exponent of the single byte adjacent to the
/// numeric prefix, 0 when no `1`-`9` digit appears at all, and negated after a `'-'`.
pub(crate) fn cmp_human_unit_order_fold(s: &[u8], fold: bool) -> i32 {
let n: u64 = s.len() as u64;
let mut i: u64 = 0;
while i < n && key_is_blank(s[i as usize]) {
i = i.wrapping_add(1);
}
let mut neg: bool = false;
if i < n && s[i as usize] == b'-' {
neg = true;
i = i.wrapping_add(1);
}
let mut nonzero: bool = false;
while i < n && key_is_digit(s[i as usize]) {
if s[i as usize] != b'0' {
nonzero = true;
}
i = i.wrapping_add(1);
}
if i < n && s[i as usize] == b'.' {
i = i.wrapping_add(1);
while i < n && key_is_digit(s[i as usize]) {
if s[i as usize] != b'0' {
nonzero = true;
}
i = i.wrapping_add(1);
}
}
if !nonzero || i >= n {
return 0;
}
let raw: u8 = if fold {
CMP_UNIT_LUT_FOLD[s[i as usize] as u64 as usize]
} else {
CMP_UNIT_LUT[s[i as usize] as u64 as usize]
};
let order: i32 = raw as i32;
if neg {
0i32.wrapping_sub(order)
} else {
order
}
}

pub(crate) fn cmp_human_numeric(a: &[u8], b: &[u8], fold: bool) -> Ordering {
let oa: i32 = cmp_human_unit_order_fold(a, fold);
let ob: i32 = cmp_human_unit_order_fold(b, fold);
if oa != ob {
return oa.cmp(&ob);
}
cmp_numeric(a, b)
}

/// Whether the bytes at `at` match `lit` ignoring ASCII case.
pub(crate) fn cmp_eq_ci(s: &[u8], at: u64, lit: &str) -> bool {
if at > s.len() as u64 || s.len() as u64 - at < lit.len() as u64 {
return false;
}
rt::bytes::eq_ignore_ascii_case(s, at, at + lit.len() as u64, lit)
}

// ---------------------------------------------------------------------------
// -V: GNU "filevercmp" ("verrevcmp" after suffix stripping)
// ---------------------------------------------------------------------------
/// The `verrevcmp` weight of the byte at `i`: `'~'` is -2, the end of the string is -1
/// (so `'~'` sorts before the end), a digit is 0, a letter is its own byte, and any other
/// byte is 256 above it.
pub(crate) fn cmp_ver_order(s: &[u8], i: u64) -> i32 {
if i >= s.len() as u64 {
return -1;
}
let c: u8 = s[i as usize];
if c == b'~' {
return -2;
}
if key_is_digit(c) {
return 0;
}
if key_is_alpha(c) {
return c as i32;
}
c as i32 + 256
}

/// The Debian version comparison `verrevcmp`: alternating non-digit runs (by weight) and
/// digit runs (leading zeros dropped, then length, then the first differing digit).
pub(crate) fn cmp_verrevcmp(s1: &[u8], s2: &[u8]) -> Ordering {
let mut i1: u64 = 0;
let mut i2: u64 = 0;
while i1 < s1.len() as u64 || i2 < s2.len() as u64 {
let mut first_diff: i32 = 0;
while (i1 < s1.len() as u64 && !key_is_digit(s1[i1 as usize])) || (i2 < s2.len() as u64 && !key_is_digit(s2[i2 as usize])) {
let o1: i32 = cmp_ver_order(s1, i1);
let o2: i32 = cmp_ver_order(s2, i2);
if o1 != o2 {
return o1.cmp(&o2);
}
i1 += 1;
i2 += 1;
}
while i1 < s1.len() as u64 && s1[i1 as usize] == b'0' {
i1 += 1;
}
while i2 < s2.len() as u64 && s2[i2 as usize] == b'0' {
i2 += 1;
}
while i1 < s1.len() as u64 && i2 < s2.len() as u64 && key_is_digit(s1[i1 as usize]) && key_is_digit(s2[i2 as usize]) {
if first_diff == 0 {
first_diff = s1[i1 as usize] as i32 - s2[i2 as usize] as i32;
}
i1 += 1;
i2 += 1;
}
if i1 < s1.len() as u64 && key_is_digit(s1[i1 as usize]) {
return Ordering::Greater;
}
if i2 < s2.len() as u64 && key_is_digit(s2[i2 as usize]) {
return Ordering::Less;
}
if first_diff != 0 {
return first_diff.cmp(&0);
}
}
Ordering::Equal
}

/// The length of the prefix of `s` that `filevercmp` compares on its own: everything
/// before the longest suffix matching `(\.[A-Za-z~][A-Za-z0-9~]*)*` that is not all of
/// `s`. This is GNU's `file_prefixlen`, which scans suffix runs from the left.
pub(crate) fn cmp_file_prefixlen(s: &[u8]) -> u64 {
let n: u64 = s.len() as u64;
let mut prefixlen: u64 = 0;
let mut i: u64 = 0;
let mut done: bool = false;
while !done {
if i == n {
done = true;
} else {
i += 1;
prefixlen = i;
while i + 1 < n && s[i as usize] == b'.' && (key_is_alpha(s[(i + 1) as usize]) || s[(i + 1) as usize] == b'~') {
i += 2;
while i < n && (key_is_alnum(s[i as usize]) || s[i as usize] == b'~') {
i += 1;
}
}
}
}
prefixlen
}

/// The suffix-stripping half of `-V`: `file_prefixlen` on both names, `verrevcmp` of the
/// prefixes and, only when those tie, `verrevcmp` of the whole names.
pub(crate) fn cmp_version_prefix(a: &[u8], b: &[u8]) -> Ordering {
let ap: u64 = cmp_file_prefixlen(a);
let bp: u64 = cmp_file_prefixlen(b);
let one_pass: bool = ap == a.len() as u64 && bp == b.len() as u64;
let pr: Ordering = cmp_verrevcmp(&a[..ap as usize], &b[..bp as usize]);
if !matches!(pr, Ordering::Equal) {
return pr;
}
if one_pass {
return Ordering::Equal;
}
cmp_verrevcmp(a, b)
}

/// The two digit runs of `a` and `b` that both start at `at`, compared exactly as
/// `verrevcmp` compares them: leading zeros dropped, then the longer run, then the digits.
pub(crate) fn cmp_ver_digit_runs(a: &[u8], b: &[u8], at: u64) -> Ordering {
let mut i1: u64 = at;
let mut i2: u64 = at;
while i1 < a.len() as u64 && a[i1 as usize] == b'0' {
i1 += 1;
}
while i2 < b.len() as u64 && b[i2 as usize] == b'0' {
i2 += 1;
}
let mut first_diff: i32 = 0;
while i1 < a.len() as u64 && i2 < b.len() as u64 && key_is_digit(a[i1 as usize]) && key_is_digit(b[i2 as usize]) {
if first_diff == 0 {
first_diff = a[i1 as usize] as i32 - b[i2 as usize] as i32;
}
i1 += 1;
i2 += 1;
}
if i1 < a.len() as u64 && key_is_digit(a[i1 as usize]) {
return Ordering::Greater;
}
if i2 < b.len() as u64 && key_is_digit(b[i2 as usize]) {
return Ordering::Less;
}
if first_diff != 0 {
return first_diff.cmp(&0);
}
Ordering::Equal
}

/// `-V`: GNU `filevercmp`. The empty name is least, a leading `.` makes a dotfile sort
/// first (`.` before `..` before the rest), then the suffixes are stripped and the prefixes
/// compare, and only when those tie do the whole names compare.
///
/// Two plain names are settled in one pass first: while their bytes agree there is no
/// `'.'` and no digit, so neither name's `file_prefixlen` can cut inside that run and a
/// first difference -- or a differing digit run, which no suffix can start in -- is already
/// the final `verrevcmp` verdict. Only a tie, a `'.'` or an equal digit run falls back to
/// the suffix-stripping comparison.
pub(crate) fn cmp_version(a: &[u8], b: &[u8]) -> Ordering {
if a.is_empty() && b.is_empty() {
return Ordering::Equal;
}
if a.is_empty() {
return Ordering::Less;
}
if b.is_empty() {
return Ordering::Greater;
}
if a[0] == b'.' {
if b[0] != b'.' {
return Ordering::Less;
}
let a_one: bool = a.len() == 1;
let b_one: bool = b.len() == 1;
if a_one {
return if b_one {
Ordering::Equal
} else {
Ordering::Less
};
}
if b_one {
return Ordering::Greater;
}
let mut a_two: bool = false;
if a.len() == 2 {
if a[1] == b'.' {
a_two = true;
}
}
let mut b_two: bool = false;
if b.len() == 2 {
if b[1] == b'.' {
b_two = true;
}
}
if a_two {
return if b_two {
Ordering::Equal
} else {
Ordering::Less
};
}
if b_two {
return Ordering::Greater;
}
return cmp_version_prefix(a, b);
}
if b[0] == b'.' {
return Ordering::Greater;
}
let common: u64 = if a.len() < b.len() {
a.len() as u64
} else {
b.len() as u64
};
let mut i: u64 = 0;
while i < common {
let ca: u8 = a[i as usize];
let cb: u8 = b[i as usize];
if ca == cb {
if ca == b'.' {
if i + 1 < common && key_is_digit(a[(i + 1) as usize]) && key_is_digit(b[(i + 1) as usize]) {
i += 1;
continue;
}
break;
}
if key_is_digit(ca) {
let r: Ordering = cmp_ver_digit_runs(a, b, i);
if !matches!(r, Ordering::Equal) {
return r;
}
let mut ea: u64 = i;
while ea < a.len() as u64 && key_is_digit(a[ea as usize]) {
ea += 1;
}
let mut eb: u64 = i;
while eb < b.len() as u64 && key_is_digit(b[eb as usize]) {
eb += 1;
}
if ea != eb {
break;
}
i = ea;
continue;
}
i += 1;
} else if ca == b'.' || cb == b'.' {
break;
} else if key_is_digit(ca) && key_is_digit(cb) {
let r: Ordering = cmp_ver_digit_runs(a, b, i);
if !matches!(r, Ordering::Equal) {
return r;
}
break;
} else {
return cmp_ver_order(a, i).cmp(&cmp_ver_order(b, i));
}
}
if i == common && a.len() == b.len() {
return Ordering::Equal;
}
cmp_version_prefix(a, b)
}

// ---------------------------------------------------------------------------
// -M: month names
// ---------------------------------------------------------------------------
/// The month number of one `-M` field: blanks skipped, the first three letters folded to
/// upper case and matched, 0 when they name no month.
#[inline]
pub(crate) fn cmp_month_val(s: &[u8]) -> u8 {
let n: u64 = s.len() as u64;
let mut i: u64 = 0;
while i < n && key_is_blank(s[i as usize]) {
i = i.wrapping_add(1);
}
if n.wrapping_sub(i) < 3 {
return 0;
}
let c0: u32 = key_to_upper(s[i as usize]) as u32;
let c1: u32 = key_to_upper(s[i.wrapping_add(1) as usize]) as u32;
let c2: u32 = key_to_upper(s[i.wrapping_add(2) as usize]) as u32;
match (c0 << 16u32) | (c1 << 8u32) | c2 {
0x4A_41_4E => 1,
0x46_45_42 => 2,
0x4D_41_52 => 3,
0x41_50_52 => 4,
0x4D_41_59 => 5,
0x4A_55_4E => 6,
0x4A_55_4C => 7,
0x41_55_47 => 8,
0x53_45_50 => 9,
0x4F_43_54 => 10,
0x4E_4F_56 => 11,
0x44_45_43 => 12,
_ => 0,
}
}

/// `-M`: month numbers in calendar order, unnamed fields (0) first.
pub(crate) fn cmp_month(a: &[u8], b: &[u8]) -> Ordering {
cmp_month_val(a).cmp(&cmp_month_val(b))
}

// ---------------------------------------------------------------------------
// -R: keyed random order
// ---------------------------------------------------------------------------
/// `-f`/`-d`/`-i` folded into a streaming wyhash without staging filtered bytes.
/// Feeding a local 64-byte chunk keeps the digest identical to hashing the filtered copy.
pub(crate) fn cmp_filtered_hash(s: &[u8], flags: KeyFlags, seed: u64) -> u64 {
let mut h: WyHash = rt::WyHash::new(seed);
let mut chunk: [u8; 64] = [0u8; 64];
let mut at: u64 = 0;
for i in 0..s.len() as u64 {
let Some(b) = key_normalize_byte(s[i as usize], flags) else {
continue;
};
chunk[at as usize] = b;
at += 1;
if at == 64 {
h.update(&chunk[..64]);
at = 0;
}
}
if at > 0 {
h.update(&chunk[..at as usize]);
}
h.finish()
}

/// `-R`: a hash of the key field under `seed` decides; a second independent seed breaks a
/// hash tie so the order stays total and reproducible.
pub(crate) fn cmp_random(a: &[u8], b: &[u8], seed: u64) -> Ordering {
if rt::bytes::eq(a, b) {
return Ordering::Equal;
}
let ha: u64 = rt::hash::wyhash(a, seed);
let hb: u64 = rt::hash::wyhash(b, seed);
if ha != hb {
return ha.cmp(&hb);
}
let seed2: u64 = seed ^ 0x9E37_79B9_7F4A_7C15;
let ha2: u64 = rt::hash::wyhash(a, seed2);
let hb2: u64 = rt::hash::wyhash(b, seed2);
ha2.cmp(&hb2)
}

/// `-R` with text filters: hash both streams in place, without allocating a filtered copy.
pub(crate) fn cmp_random_filtered(a: &[u8], b: &[u8], flags: KeyFlags, seed: u64) -> Ordering {
let ha: u64 = cmp_filtered_hash(a, flags, seed);
let hb: u64 = cmp_filtered_hash(b, flags, seed);
if ha != hb {
return ha.cmp(&hb);
}
let seed2: u64 = seed ^ 0x9E37_79B9_7F4A_7C15;
let ha2: u64 = cmp_filtered_hash(a, flags, seed2);
let hb2: u64 = cmp_filtered_hash(b, flags, seed2);
ha2.cmp(&hb2)
}

// ---------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------
/// Filters (`-d`/`-i`) and folds (`-f`) a byte slice into a reusable scratch buffer.
/// The caller's spare capacity survives between records, so filtered radix keys allocate once
/// per stripe instead of once per line.
pub(crate) fn cmp_transform_into(s: &[u8], flags: KeyFlags, out: &mut Bytes) -> u64 {
out.clear();
write_spare(out, s.len() as u64, |w: &mut SpareWriter| {
for i in 0..s.len() as u64 {
if let Some(b) = key_normalize_byte(s[i as usize], flags) {
w.push(b);
}
}
})
}

/// Filters into a fixed stack slice; returns `out.len + 1` once the result overflows it.
pub(crate) fn cmp_filter_into(s: &[u8], flags: KeyFlags, out: &mut [u8]) -> u64 {
let mut n: u64 = 0;
for i in 0..s.len() as u64 {
let Some(b) = key_normalize_byte(s[i as usize], flags) else {
continue;
};
if n >= out.len() as u64 {
return out.len() as u64 + 1;
}
out[n as usize] = b;
n += 1;
}
n
}

/// Filters (`-d`/`-i`) and folds (`-f`) a byte slice for `-V` combined with text modifiers.
pub(crate) fn cmp_transform_bytes(s: &[u8], flags: KeyFlags) -> Vec<u8> {
let mut out: Bytes = Bytes::with_capacity(s.len());
let _ = cmp_transform_into(s, flags, &mut out);
out
}

/// `-V` with text filters. Short filtered keys stay on the stack; only a key past the
/// buffer falls back to an owned filtered copy.
pub(crate) fn cmp_version_filtered(a: &[u8], b: &[u8], flags: KeyFlags) -> Ordering {
let mut ba: [u8; 128] = [0u8; 128];
let mut bb: [u8; 128] = [0u8; 128];
let na: u64 = cmp_filter_into(a, flags, &mut ba);
if na <= 128 {
let nb: u64 = cmp_filter_into(b, flags, &mut bb);
if nb <= 128 {
return cmp_version(&ba[..na as usize], &bb[..nb as usize]);
}
}
let fa: Vec<u8> = cmp_transform_bytes(a, flags);
let fb: Vec<u8> = cmp_transform_bytes(b, flags);
cmp_version(&fa, &fb)
}

/// One key field compared by the ordering its flags select, then reversed if asked.
pub(crate) fn cmp_single_key_slices(a: &[u8], b: &[u8], flags: KeyFlags, seed: u64) -> Ordering {
let r: Ordering = if matches!(flags.mode, SortMode::Numeric) {
cmp_numeric(a, b)
} else if matches!(flags.mode, SortMode::GeneralNumeric) {
cmp_general_numeric(a, b)
} else if matches!(flags.mode, SortMode::HumanNumeric) {
cmp_human_numeric(a, b, flags.ignore_case)
} else if matches!(flags.mode, SortMode::Version) {
if types_has_text_mods(flags) {
cmp_version_filtered(a, b, flags)
} else {
cmp_version(a, b)
}
} else if matches!(flags.mode, SortMode::Month) {
cmp_month(a, b)
} else if matches!(flags.mode, SortMode::Random) {
if types_has_text_mods(flags) {
cmp_random_filtered(a, b, flags, seed)
} else {
cmp_random(a, b, seed)
}
} else if flags.dictionary || flags.ignore_nonprinting {
key_cmp_text(a, b, flags)
} else if flags.ignore_case {
cmp_bytes_fold_fast(a, b)
} else {
cmp_bytes_fast(a, b)
};
if flags.reverse {
r.reverse()
} else {
r
}
}

/// Compare every path with the same slice comparator. For a run in
/// memory, the original offset gives the stable rank when the caller
/// needs a total order; across runs the tournament uses its input slot.
#[inline]
pub(crate) fn cmp_lines_full(data: &[u8], a: LineRec, b: LineRec, opts: &Options) -> Ordering {
let ord = cmp_slices_full(rdx_line(data, a), rdx_line(data, b), opts);
if matches!(ord, Ordering::Equal) && (opts.stable || opts.unique) {
a.off.cmp(&b.off)
} else {
ord
}
}

/// Compare two indexed records by their keys alone, without the stability or
/// whole-line tie breaker. The one line-level entry point: callers that hold
/// [[LineRec]] pairs never slice the original bytes themselves.
#[inline]
pub(crate) fn cmp_lines_keys_only(data: &[u8], a: LineRec, b: LineRec, opts: &Options) -> Ordering {
cmp_slices_keys_only(rdx_line(data, a), rdx_line(data, b), opts)
}

/// Whether two indexed records hold exactly the same bytes.
#[inline]
pub(crate) fn cmp_lines_eq(data: &[u8], a: LineRec, b: LineRec) -> bool {
rt::bytes::eq(rdx_line(data, a), rdx_line(data, b))
}

/// Compare keys starting from `start_key`, skipping earlier keys already proven equal,
/// then falling back to whole-line order or stable offset tie-break.
pub(crate) fn cmp_lines_from(data: &[u8], a: LineRec, b: LineRec, opts: &Options, start_key: u64) -> Ordering {
if opts.keys.is_empty() {
return cmp_lines_full(data, a, b, opts);
}
let oa: u64 = a.off as u64;
let ob: u64 = b.off as u64;
let la_n: u64 = a.len as u64;
let lb_n: u64 = b.len as u64;
for i in start_key..opts.keys.len() as u64 {
let spec: KeySpec = opts.keys[i as usize];
let span_a: Span = key_extract(data, oa, la_n, spec, opts.sep);
let span_b: Span = key_extract(data, ob, lb_n, spec, opts.sep);
let r: Ordering = cmp_single_key_slices(&data[span_a.lo as usize..span_a.hi as usize], &data[span_b.lo as usize..span_b.hi as usize], spec.flags, opts.random_seed);
if !matches!(r, Ordering::Equal) {
return r;
}
}
if opts.stable || opts.unique {
return a.off.cmp(&b.off);
}
let la = &data[oa as usize..(oa + la_n) as usize];
let lb = &data[ob as usize..(ob + lb_n) as usize];
let lr: Ordering = cmp_bytes_fast(la, lb);
if opts.global.reverse {
lr.reverse()
} else {
lr
}
}

/// Compare keys alone, without a stability or whole-line tie breaker.
#[inline(always)]
pub(crate) fn cmp_slices_keys_only(a: &[u8], b: &[u8], opts: &Options) -> Ordering {
if opts.keys.is_empty() {
let skip: bool = opts.global.ignore_blanks_start;
let ta = if skip {
key_skip_leading_blanks(a)
} else {
a
};
let tb = if skip {
key_skip_leading_blanks(b)
} else {
b
};
return cmp_single_key_slices(ta, tb, opts.global, opts.random_seed);
}
for i in 0..opts.keys.len() as u64 {
let spec: KeySpec = opts.keys[i as usize];
let span_a: Span = key_extract(a, 0, a.len() as u64, spec, opts.sep);
let span_b: Span = key_extract(b, 0, b.len() as u64, spec, opts.sep);
let r: Ordering = cmp_single_key_slices(&a[span_a.lo as usize..span_a.hi as usize], &b[span_b.lo as usize..span_b.hi as usize], spec.flags, opts.random_seed);
if !matches!(r, Ordering::Equal) {
return r;
}
}
Ordering::Equal
}

/// Equal keys fall back to the whole record unless -s or -u says to keep
/// their input order. For unmodified byte order the first comparison
/// already compared the whole record.
pub(crate) fn cmp_slices_full(a: &[u8], b: &[u8], opts: &Options) -> Ordering {
let kr: Ordering = cmp_slices_keys_only(a, b, opts);
if !matches!(kr, Ordering::Equal) {
return kr;
}
if opts.stable || opts.unique || (opts.keys.is_empty() && types_is_plain_byte(opts.global)) {
return kr;
}
let lr: Ordering = cmp_bytes_fast(a, b);
if opts.global.reverse {
lr.reverse()
} else {
lr
}
}
