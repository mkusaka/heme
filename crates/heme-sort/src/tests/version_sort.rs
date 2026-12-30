//! `apps/bsort/version_sort_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bsort::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;

pub(crate) fn ver_test_budget_cmp(a: &[u8], b: &[u8]) -> Ordering {
let _budget = AllocBudget::new(0);
cmp_version(a, b)
}

/// Forward matcher for `(\.[A-Za-z~][A-Za-z0-9~]*)*`.
pub(crate) fn ver_ref_is_suffix(s: &[u8]) -> bool {
let mut i: u64 = 0;
let n: u64 = s.len() as u64;
while i < n {
if s[i as usize] != b'.' {
return false;
}
i += 1;
if i >= n || (!key_is_alpha(s[i as usize]) && s[i as usize] != b'~') {
return false;
}
i += 1;
while i < n && (key_is_alnum(s[i as usize]) || s[i as usize] == b'~') {
i += 1;
}
}
true
}

/// Direct left-to-right stem length: smallest `k >= 1` whose tail is a suffix.
pub(crate) fn ver_ref_stem_len(s: &[u8]) -> u64 {
let n: u64 = s.len() as u64;
for k in 1u64..n {
if ver_ref_is_suffix(&s[k as usize..n as usize]) {
return k;
}
}
n
}

pub(crate) fn ver_ref_rank(b: u8) -> i32 {
if b == b'~' {
return -1;
}
if key_is_alpha(b) {
return b as i32;
}
256 + b as i32
}

/// Direct reference natural-version comparison with no fast path.
pub(crate) fn ver_ref_natural(x: &[u8], y: &[u8]) -> Ordering {
let mut ix: u64 = 0;
let mut iy: u64 = 0;
while ix < x.len() as u64 || iy < y.len() as u64 {
while (ix < x.len() as u64 && !key_is_digit(x[ix as usize])) || (iy < y.len() as u64 && !key_is_digit(y[iy as usize])) {
let rx: i32 = if ix < x.len() as u64 && !key_is_digit(x[ix as usize]) {
ver_ref_rank(x[ix as usize])
} else {
0
};
let ry: i32 = if iy < y.len() as u64 && !key_is_digit(y[iy as usize]) {
ver_ref_rank(y[iy as usize])
} else {
0
};
if rx != ry {
return rx.cmp(&ry);
}
ix += 1;
iy += 1;
}
while ix < x.len() as u64 && x[ix as usize] == b'0' {
ix += 1;
}
while iy < y.len() as u64 && y[iy as usize] == b'0' {
iy += 1;
}
let sx: u64 = ix;
let sy: u64 = iy;
while ix < x.len() as u64 && key_is_digit(x[ix as usize]) {
ix += 1;
}
while iy < y.len() as u64 && key_is_digit(y[iy as usize]) {
iy += 1;
}
let lx: u64 = ix - sx;
let ly: u64 = iy - sy;
if lx != ly {
return lx.cmp(&ly);
}
for k in 0u64..lx {
let dx: u8 = x[(sx + k) as usize];
let dy: u8 = y[(sy + k) as usize];
if dx != dy {
return dx.cmp(&dy);
}
}
}
Ordering::Equal
}

pub(crate) fn ver_ref_class(s: &[u8]) -> u8 {
if s.is_empty() {
return 1;
}
if s.len() == 1 && s[0] == b'.' {
return 2;
}
if s.len() == 2 && s[0] == b'.' && s[1] == b'.' {
return 3;
}
if s[0] == b'.' {
return 4;
}
5
}

/// Direct three-step reference comparator (class, stem/full, natural runs).
pub(crate) fn ver_ref_cmp(a: &[u8], b: &[u8]) -> Ordering {
let ca: u8 = ver_ref_class(a);
let cb: u8 = ver_ref_class(b);
if ca != cb {
return ca.cmp(&cb);
}
if ca <= 3 {
return Ordering::Equal;
}
let sa: u64 = ver_ref_stem_len(a);
let sb: u64 = ver_ref_stem_len(b);
let r: Ordering = ver_ref_natural(&a[..sa as usize], &b[..sb as usize]);
if !matches!(r, Ordering::Equal) {
return r;
}
if sa == a.len() as u64 && sb == b.len() as u64 {
return Ordering::Equal;
}
ver_ref_natural(a, b)
}

pub(crate) const VER_TEST_ALPHA: [u8; 16] = [b'.', b'~', b'0', b'1', b'2', b'9', b'a', b'b', b'A', b'Z', b'-', b'_', 0x00, 0x7F, 0x80, 0xFF];

pub(crate) fn ver_test_fill(rng: &mut Rng, buf: &mut [u8; 24], raw: bool) -> u64 {
let n: u64 = rng.below(17);
for i in 0u64..n {
let r: u64 = rng.next();
if raw {
buf[i as usize] = (r & 255) as u8;
} else {
buf[i as usize] = VER_TEST_ALPHA[(r & 15) as usize];
}
}
n
}

pub(crate) fn ver_test_le(a: &[u8], b: &[u8]) -> bool {
!matches!(ver_test_budget_cmp(a, b), Ordering::Greater)
}

pub(crate) fn ver_test_check_triple(a: &[u8], b: &[u8], c: &[u8]) {
let ab: Ordering = ver_test_budget_cmp(a, b);
let ba: Ordering = ver_test_budget_cmp(b, a);
assert!(ab == ba.reverse());
if ver_test_le(a, b) && ver_test_le(b, c) {
assert!(ver_test_le(a, c));
}
if matches!(ab, Ordering::Less) && ver_test_le(b, c) {
assert!(matches!(ver_test_budget_cmp(a, c), Ordering::Less));
}
if matches!(ab, Ordering::Equal) && matches!(ver_test_budget_cmp(b, c), Ordering::Equal) {
assert!(matches!(ver_test_budget_cmp(a, c), Ordering::Equal));
}
}

#[test]
fn version_sort_orders_all_five_special_classes_and_dotfile_boundaries() {
rt::testing::check(|| {
let samples: [(&[u8], u8); 15] = [(&b""[..], 1), (&b"."[..], 2), (&b".."[..], 3), (&b".~"[..], 4), (&b"..tar"[..], 4), (&b"..a"[..], 4), (&b".a"[..], 4), (&b".tar"[..], 4), (&b".tar.gz"[..], 4), (&b"..."[..], 4), (&b"~"[..], 5), (&b"0"[..], 5), (&b"a"[..], 5), (&[0x00], 5), (&[0xFF], 5)];
for i in 0u64..samples.len() as u64 {
let (ai, ci) = samples[i as usize];
assert!(matches!(ver_test_budget_cmp(ai, ai), Ordering::Equal));
for j in 0u64..samples.len() as u64 {
let (bj, cj) = samples[j as usize];
let got: Ordering = ver_test_budget_cmp(ai, bj);
if ci != cj {
assert!(got == ci.cmp(&cj));
} else if ci <= 3 {
assert!(matches!(got, Ordering::Equal));
}
assert!(got == ver_ref_cmp(ai, bj));
}
}
assert!(matches!(ver_test_budget_cmp(b".~", b"..tar"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"..tar", b".a"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"..a", b"..tar"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b".a", b"..."), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"", b"~"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b".", b"~"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"..", b".~"), Ordering::Less));
Ok(())
});
}

#[test]
fn version_sort_separates_trailing_extension_suffixes_per_contract() {
rt::testing::check(|| {
let stems: [(&[u8], u64); 15] = [(&b"a.tar.gz"[..], 1), (&b".tar"[..], 4), (&b".tar.gz"[..], 4), (&b"..tar"[..], 1), (&b"..a"[..], 1), (&b"a..b"[..], 2), (&b"a.1.b"[..], 3), (&b"a.b-1.c"[..], 5), (&b"a.~"[..], 1), (&b"a."[..], 2), (&b"a.0a"[..], 4), (&b"a.b."[..], 4), (&b"a.~0.Z9"[..], 1), (&b"a"[..], 1), (&b"..."[..], 3)];
for &(s, want) in stems.iter() {
assert_eq!(ver_stem_len(s), want);
assert_eq!(ver_ref_stem_len(s), want);
}
// Two-pass comparisons must re-compare full slices, not stripped suffixes alone.
assert!(matches!(ver_test_budget_cmp(b"a0.tar", b"a.tar"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"a0", b"a.tar.gz"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"a.x", b"a01"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"a0.z", b"a.a"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"a", b"a.~"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"a.~", b"a.a"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"a.tar", b"a.tar.gz"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"a.1", b"a.1.b"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"a.b-1.z", b"a.b-2.a"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"a..b", b"a.b"), Ordering::Greater));
assert!(matches!(ver_test_budget_cmp(b"a.", b"a..b"), Ordering::Less));
Ok(())
});
}

#[test]
fn version_sort_ranks_tilde_end_of_run_letters_nul_and_high_bytes() {
rt::testing::check(|| {
// Build all 246 non-digit bytes in expected strict rank order.
let mut ordered: [u8; 246] = [0u8; 246];
let mut pos: u64 = 0;
ordered[pos as usize] = b'~';
pos += 1;
for v in 0x41u64..0x5B {
ordered[pos as usize] = v as u8;
pos += 1;
}
for v in 0x61u64..0x7B {
ordered[pos as usize] = v as u8;
pos += 1;
}
for v in 0u64..256 {
let b: u8 = v as u8;
if b != b'~' && !key_is_digit(b) && !key_is_alpha(b) {
ordered[pos as usize] = b;
pos += 1;
}
}
assert_eq!(pos, 246);
// Compare "p<b1>" vs "p<b2>" for every adjacent pair, and vs "p" and "p0".
// A trailing '.' is not a valid extension suffix, so every stem is full.
let mut pa: [u8; 2] = [b'p', 0];
let mut pb: [u8; 2] = [b'p', 0];
for i in 0u64..246 {
pa[1] = ordered[i as usize];
if i == 0 {
assert!(matches!(ver_test_budget_cmp(&pa[..2], b"p"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(&pa[..2], b"p0"), Ordering::Less));
} else {
assert!(matches!(ver_test_budget_cmp(b"p", &pa[..2]), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"p0", &pa[..2]), Ordering::Less));
}
if i + 1 < 246 {
pb[1] = ordered[(i + 1) as usize];
assert!(matches!(ver_test_budget_cmp(&pa[..2], &pb[..2]), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(&pb[..2], &pa[..2]), Ordering::Greater));
}
}
// Embedded NUL is an ordinary byte, never a terminator.
assert!(matches!(ver_test_budget_cmp(&[b'a', 0x00, b'b'], &[b'a', 0x00, b'c']), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(&[b'a', 0x00], &[b'a', 0x00, b'a']), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(&[b'a', 0x00, b'~'], &[b'a', 0x00]), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"z", &[0x00]), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(&[0x00], &[0x01]), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(&[0x7F], &[0x80]), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(&[0x80], &[0xFF]), Ordering::Less));
// Tilde interaction with empty and zero digit runs.
assert!(matches!(ver_test_budget_cmp(b"a~~", b"a~"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"a~", b"a0~"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"a0~", b"a"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"a0~", b"a0"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"a~", b"a0"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"a00~", b"a0"), Ordering::Less));
assert!(matches!(ver_test_budget_cmp(b"a00~", b"a0~"), Ordering::Equal));
Ok(())
});
}

#[test]
fn version_sort_compares_long_digit_runs_without_overflow_or_leading_zero_tie_break() {
rt::testing::check(|| {
let mut a: [u8; 220] = [b'0'; 220];
let mut b: [u8; 220] = [b'0'; 220];
a[0] = b'v';
b[0] = b'v';
// 150 significant digits, with 5 leading zeros in `a` and 40 in `b`.
let a_off: u64 = 6;
let b_off: u64 = 41;
for k in 0u64..150 {
let d: u8 = (49 + (k % 9)) as u8;
a[(a_off + k) as usize] = d;
b[(b_off + k) as usize] = d;
}
let a_len: u64 = a_off + 150;
let b_len: u64 = b_off + 150;
assert!(matches!(ver_test_budget_cmp(&a[..a_len as usize], &b[..b_len as usize]), Ordering::Equal));
// Differ only at the 150th significant digit.
b[(b_len - 1) as usize] = b'9';
a[(a_len - 1) as usize] = b'8';
assert!(matches!(ver_test_budget_cmp(&a[..a_len as usize], &b[..b_len as usize]), Ordering::Less));
// 151 significant digits beat 150 even when starting with smaller digits.
a[a_off as usize] = b'1';
b[b_off as usize] = b'9';
a[a_len as usize] = b'0';
assert!(matches!(ver_test_budget_cmp(&a[..(a_len + 1) as usize], &b[..b_len as usize]), Ordering::Greater));
// Shared-prefix 150-digit run differing near the end (exercises fast path).
for k in 0u64..150 {
a[(1 + k) as usize] = b'9';
b[(1 + k) as usize] = b'9';
}
a[150] = b'0';
b[150] = b'1';
assert!(matches!(ver_test_budget_cmp(&a[..151], &b[..151]), Ordering::Less));
a[151] = b'0';
assert!(matches!(ver_test_budget_cmp(&a[..152], &b[..151]), Ordering::Greater));
// Leading-zero ties must remain .Equal.
assert!(matches!(ver_test_budget_cmp(b"0", b"0000"), Ordering::Equal));
assert!(matches!(ver_test_budget_cmp(b"a", b"a0"), Ordering::Equal));
assert!(matches!(ver_test_budget_cmp(b"a0", b"a00"), Ordering::Equal));
assert!(matches!(ver_test_budget_cmp(b"a1", b"a01"), Ordering::Equal));
assert!(matches!(ver_test_budget_cmp(b"a001", b"a01"), Ordering::Equal));
assert!(matches!(ver_test_budget_cmp(b"a00b", b"a0b"), Ordering::Equal));
assert!(matches!(ver_test_budget_cmp(b"a01.tar", b"a1.tar"), Ordering::Equal));
assert!(matches!(ver_test_budget_cmp(b"a00.tar", b"a0.tar"), Ordering::Equal));
assert!(matches!(ver_test_budget_cmp(b"a100", b"a12"), Ordering::Greater));
assert!(matches!(ver_test_budget_cmp(b"a10", b"a1~"), Ordering::Greater));
Ok(())
});
}

#[test]
fn version_sort_matches_direct_reference_and_radix_key_across_60000_seeded_pairs() {
fn run(seed: u64) -> TestResult {
// Use std.rand.seeded rather than std.Tape so large loops do not buffer every draw.
let mut rng: Rng = rt::rand::seeded(seed);
let mut ba: [u8; 24] = [0u8; 24];
let mut bb: [u8; 24] = [0u8; 24];
for step in 0u64..60000 {
let mode: u64 = step & 3;
let raw: bool = mode == 3;
let na: u64 = ver_test_fill(&mut rng, &mut ba, raw);
let nb: u64 = ver_test_fill(&mut rng, &mut bb, raw);
if mode == 1 || mode == 2 {
// Force a shared prefix to stress the common-prefix fast path.
let lim: u64 = if na < nb {
na
} else {
nb
};
if lim > 0 {
let p: u64 = rng.below(lim + 1);
for k in 0u64..p {
bb[k as usize] = ba[k as usize];
}
}
}
let sa = &ba[..na as usize];
let sb = &bb[..nb as usize];
let got: Ordering = ver_test_budget_cmp(sa, sb);
let want: Ordering = ver_ref_cmp(sa, sb);
assert!(got == want);
assert!(ver_test_budget_cmp(sb, sa) == got.reverse());
// Monotonicity with the 64-bit radix key encoder.
let ka: u64 = rdx_version_0(sa);
let kb: u64 = rdx_version_0(sb);
if matches!(got, Ordering::Less) {
assert!(ka <= kb);
} else if matches!(got, Ordering::Greater) {
assert!(ka >= kb);
} else {
assert_eq!(ka, kb);
}
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn version_sort_satisfies_total_preorder_axioms_on_curated_and_seeded_triples() {
fn run(seed: u64) -> TestResult {
let pool: [&[u8]; 16] = [&b""[..], &b"."[..], &b".."[..], &b".~"[..], &b"..tar"[..], &b".a"[..], &b"~"[..], &b"a~~"[..], &b"a~"[..], &b"a0~"[..], &b"a"[..], &b"a0"[..], &b"a00"[..], &b"a0.tar"[..], &b"a.tar"[..], &b"a01"[..]];
for i in 0u64..pool.len() as u64 {
assert!(matches!(ver_test_budget_cmp(pool[i as usize], pool[i as usize]), Ordering::Equal));
for j in 0u64..pool.len() as u64 {
for k in 0u64..pool.len() as u64 {
ver_test_check_triple(pool[i as usize], pool[j as usize], pool[k as usize]);
}
}
}
// Use std.rand.seeded rather than std.Tape so large loops do not buffer every draw.
let mut rng: Rng = rt::rand::seeded(seed);
let mut ba: [u8; 24] = [0u8; 24];
let mut bb: [u8; 24] = [0u8; 24];
let mut bc: [u8; 24] = [0u8; 24];
for step in 0u64..20000 {
let raw: bool = (step & 7) == 7;
let na: u64 = ver_test_fill(&mut rng, &mut ba, raw);
let nb: u64 = ver_test_fill(&mut rng, &mut bb, raw);
let nc: u64 = ver_test_fill(&mut rng, &mut bc, raw);
if (step & 1) == 0 {
let p: u64 = rng.next() & 3;
for k in 0u64..p {
if k < na && k < nb {
bb[k as usize] = ba[k as usize];
}
if k < na && k < nc {
bc[k as usize] = ba[k as usize];
}
}
}
let sa = &ba[..na as usize];
let sb = &bb[..nb as usize];
let sc = &bc[..nc as usize];
assert!(matches!(ver_test_budget_cmp(sa, sa), Ordering::Equal));
ver_test_check_triple(sa, sb, sc);
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn cli_help_text_has_trailing_newline_c_pure_ascii_and_accurate_wording() {
rt::testing::check(|| {
let h: Str = cli_help_text();
assert!(h.starts_with("hsort - sort lines of text files\n\nUsage: hsort"));
assert!(h.ends_with("\n"));
assert!(help_has_token("-C"));
assert!(h.contains("Read standard input when no FILE is given or FILE is -."));
assert!(h.contains("write output to FILE instead of stdout"));
assert!(h.contains("use up to N concurrent sort workers (N >= 1)"));
assert!(h.contains("stop C of 0 means end of field"));
assert!(h.contains("A bare scale letter (K/k, M/m, G/g, T/t, P,\nor E) means 1"));
assert!(!h.contains("Z, Y, R, Q"));
for i in 0u64..h.len() as u64 {
let b: u8 = h.as_bytes()[i as usize];
assert!(b > 0 && b < 128);
}
Ok(())
});
}
