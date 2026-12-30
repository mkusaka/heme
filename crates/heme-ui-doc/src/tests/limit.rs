//! `pkg/ui_doc/limit_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_doc::*;

pub(crate) fn make_limit_sample(seed: u64, step: &mut u64, max_atoms: u64) -> Str {
let atoms: [Str; 18] = [Str::lit("a"), Str::lit(" "), Str::lit("\r"), Str::lit("\n"), Str::lit("\u{0301}"), Str::lit("\u{200d}"), Str::lit("\u{fe0f}"), Str::lit("\u{0600}"), Str::lit("\u{0915}"), Str::lit("\u{094d}"), Str::lit("\u{0937}"), Str::lit("\u{1f1fa}"), Str::lit("\u{1f1f8}"), Str::lit("\u{1f468}"), Str::lit("\u{1f469}"), Str::lit("\u{1f3fb}"), Str::lit("日"), Str::lit("\u{1f600}")];
let mut out: Str = Str::new();
let k = rt::rand::splitmix_word(seed, *step) % (max_atoms + 1);
*step += 1;
for _ in 0..k {
let idx = rt::rand::splitmix_word(seed, *step) % 18;
*step += 1;
out.push_str(&atoms[idx as usize]);
}
out
}

pub(crate) fn limit_zero_alloc_probe(base: &str, ins: &str) -> u64 {
let _budget = AllocBudget::new(0);
let u16_lim = LengthLimit { unit: Unit::Utf16, max: 20 };
let g_lim = LengthLimit { unit: Unit::Graphemes, max: 20 };
let b_lim = LengthLimit { unit: Unit::Bytes, max: 20 };
let m = u16_lim.measure(base) + g_lim.measure(base) + b_lim.measure(base);
let p = u16_lim.fit_prefix(base) + g_lim.fit_prefix(base) + b_lim.fit_prefix(base);
let sel = Selection { anchor: 2, caret: 20 };
let r = u16_lim.fit_replace(base, sel, ins) + g_lim.fit_replace(base, sel, ins);
let f: u64 = if u16_lim.fits(base) || g_lim.fits(base) || b_lim.fits(base) {
1
} else {
0
};
m + p + r + f
}

#[test]
fn length_limit_preserves_grapheme_clusters_across_utf_16_byte_and_grapheme_units() {
rt::testing::check(|| {
let utf16_cases: [(Str, u64, u64, Str, Str); 17] = [(Str::lit("hello world"), 5, 0, Str::new(), Str::lit("hello")), (Str::lit("abc"), 5, 0, Str::lit("defg"), Str::lit("abcde")), (Str::lit("abc"), 3, 0, Str::lit("d"), Str::lit("abc")), (Str::lit("hello"), 5, 2, Str::lit("xyz"), Str::lit("helxy")), (Str::lit("日本語"), 2, 0, Str::new(), Str::lit("日本")), (Str::lit("😀😀"), 2, 0, Str::new(), Str::lit("😀")), (Str::lit("ab😀"), 3, 0, Str::new(), Str::lit("ab")), (Str::lit("hel日😀"), 5, 0, Str::new(), Str::lit("hel日")), (Str::lit("hell"), 5, 0, Str::lit("😀"), Str::lit("hell")), (Str::lit("hel"), 5, 0, Str::lit("😀"), Str::lit("hel😀")), (Str::lit("ab😀"), 4, 1, Str::lit("xyz"), Str::lit("abxy")), (Str::lit("a界"), 2, 1, Str::lit("xy"), Str::lit("ax")), (Str::lit("ae\u{0301}"), 3, 1, Str::lit("xyz"), Str::lit("axy")), (Str::lit("a\nbc"), 3, 0, Str::new(), Str::lit("abc")), (Str::lit("a\u{1f1fa}\u{1f1f8}"), 3, 0, Str::new(), Str::lit("a")), (Str::lit("a\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}"), 4, 0, Str::new(), Str::lit("a")), (Str::lit("ae\u{0301}"), 2, 0, Str::new(), Str::lit("a"))];
for (val, max, sel_n, ins, want) in utf16_cases.iter() {
let lim = LengthLimit { unit: Unit::Utf16, max: *max };
// Callers strip/normalize line breaks before cutting.
let clean_val = rt::text::replace(val, "\n", "");
let cur: Str = Str::from(&clean_val[..lim.fit_prefix(&clean_val) as usize]);
let mut start = cur.len() as u64;
for _ in 0..*sel_n {
if start > 0 {
start = rt::text::prev_grapheme(&cur, start);
}
}
let sel = Selection { anchor: cur.len() as u64, caret: start };
let cut = lim.fit_replace(&cur, sel, ins);
let mut got: Str = Str::from(&cur[..start as usize]);
got.push_str(&ins[..cut as usize]);
assert_eq!(&*got, AsRef::<str>::as_ref(&want));
assert!(lim.fits(&got));
}
// CRLF and multi-byte clusters never split under Bytes or Graphemes.
assert_eq!((LengthLimit { unit: Unit::Bytes, max: 2 }).fit_prefix("a\r\nb"), 1);
assert_eq!((LengthLimit { unit: Unit::Bytes, max: 3 }).fit_prefix("a\r\nb"), 3);
assert_eq!((LengthLimit { unit: Unit::Bytes, max: 5 }).fit_prefix("a\u{1f1fa}\u{1f1f8}"), 1);
assert_eq!((LengthLimit { unit: Unit::Graphemes, max: 2 }).fit_prefix("a\r\nb"), 3);
assert!(!(LengthLimit { unit: Unit::Utf16, max: 1 }).fits("😀"));
assert!(!(LengthLimit { unit: Unit::Graphemes, max: 1 }).fits("ab"));
let one_g = LengthLimit { unit: Unit::Graphemes, max: 1 };
assert_eq!(one_g.fit_replace("a", Selection { anchor: 1, caret: 1 }, "\u{0301}"), 0);
// Over-limit base still allows shrinking (returns 0 inserted bytes) and clamps OOB selections.
let small = LengthLimit { unit: Unit::Bytes, max: 2 };
assert_eq!(small.fit_replace("abcdef", Selection { anchor: 4, caret: 6 }, "x"), 0);
assert_eq!(small.fit_replace("abcdef", Selection { anchor: 1, caret: 99 }, "xyz"), 1);
assert!(!small.fits("abc"));
Ok(())
});
}

#[test]
fn length_limit_prefix_and_replace_cuts_are_maximal_grapheme_edges_within_bound() {
rt::testing::prop("ui_doc.length limit prefix and replace cuts are maximal grapheme edges within bound", Some(0), 32, || {
let raw: u64 = rt::testing::Gen::argument("arg0");
let seed = raw ^ 0x517c_c1b7_2722_0a95;
let mut step: u64 = 0;
let units: [Unit; 3] = [Unit::Bytes, Unit::Utf16, Unit::Graphemes];
for _ in 0u64..25 {
let base = make_limit_sample(seed, &mut step, 8);
let ins = make_limit_sample(seed, &mut step, 6);
let unit = units[(rt::rand::splitmix_word(seed, step) % 3) as usize];
step += 1;
let max = rt::rand::splitmix_word(seed, step) % 20;
step += 1;
let lim = LengthLimit { unit, max };
assert!(lim.fits(&base) == (lim.measure(&base) <= max));
let cut = lim.fit_prefix(&base);
assert!(cut <= base.len() as u64);
assert_eq!(boundary(&base, cut, Edge::Before), cut);
assert!(lim.measure(&base[..cut as usize]) <= max);
if cut < base.len() as u64 {
let next = rt::text::next_grapheme(&base, cut);
assert!(lim.measure(&base[..next as usize]) > max);
}
let n = base.len() as u64;
let a = rt::rand::splitmix_word(seed, step) % (n + 2);
step += 1;
let c = rt::rand::splitmix_word(seed, step) % (n + 2);
step += 1;
let sel = Selection { anchor: a, caret: c };
let rcut = lim.fit_replace(&base, sel, &ins);
assert!(rcut <= ins.len() as u64);
assert_eq!(boundary(&ins, rcut, Edge::Before), rcut);
let lo0 = sel.start().min(n);
let hi0 = sel.end().min(n);
let lo = boundary(&base, lo0, Edge::Before);
let hi = if hi0 == lo0 {
lo
} else {
boundary(&base, hi0, Edge::After)
};
let kept = lim.measure(&base[..lo as usize]) + lim.measure(&base[hi as usize..n as usize]);
if kept <= max {
let mut merged: Str = Str::from(&base[..lo as usize]);
merged.push_str(&ins[..rcut as usize]);
merged.push_str(&base[hi as usize..n as usize]);
assert!(lim.measure(&merged) <= max);
if rcut < ins.len() as u64 {
let next = rt::text::next_grapheme(&ins, rcut);
if matches!(unit, Unit::Graphemes) {
// Exact maximality under the standalone-cluster budget.
assert!(kept + lim.measure(&ins[..next as usize]) > max);
} else {
let mut wider: Str = Str::from(&base[..lo as usize]);
wider.push_str(&ins[..next as usize]);
wider.push_str(&base[hi as usize..n as usize]);
assert!(lim.measure(&wider) > max);
}
}
} else {
assert_eq!(rcut, 0);
}
}
Ok(())
});
}

#[test]
fn length_limit_performs_zero_heap_allocations_on_non_static_heap_strings() {
rt::testing::check(|| {
let mut base: Str = Str::new();
base.push_str("0123456789abcdef0123456789");
base.push_str("\r\n日😀z");
let mut ins: Str = Str::new();
ins.push_str("abcdefghijklmnopqrstuvwxyz");
ins.push_str("012345");
let before = heap_allocs();
assert!(limit_zero_alloc_probe(&base, &ins) > 0);
assert_eq!(heap_allocs(), before);
Ok(())
});
}

#[test]
fn length_limit_handles_32_byte_simd_boundaries_early_exit_and_u64_max() {
rt::testing::check(|| {
for &len in [31u64, 32, 33, 63, 64, 65].iter() {
let mut s: Str = Str::new();
for _ in 0..len {
s.push_str("a");
}
let mut comb: Str = s.clone();
comb.push_str("\u{0301}z");
assert_eq!((LengthLimit { unit: Unit::Graphemes, max: len }).fit_prefix(&comb), len + 2);
assert_eq!((LengthLimit { unit: Unit::Utf16, max: len }).fit_prefix(&comb), len - 1);
assert_eq!((LengthLimit { unit: Unit::Utf16, max: len + 1 }).fit_prefix(&comb), len + 2);
let mut crlf: Str = s.clone();
crlf.push_str("\r\nz");
assert_eq!((LengthLimit { unit: Unit::Graphemes, max: len + 1 }).fit_prefix(&crlf), len + 2);
assert_eq!((LengthLimit { unit: Unit::Utf16, max: len + 1 }).fit_prefix(&crlf), len);
let mut keycap: Str = s.clone();
keycap.push_str("#\u{fe0f}\u{20e3}z");
assert_eq!((LengthLimit { unit: Unit::Utf16, max: len + 2 }).fit_prefix(&keycap), len);
assert_eq!((LengthLimit { unit: Unit::Utf16, max: len + 3 }).fit_prefix(&keycap), len + 7);
let mut emoji: Str = s.clone();
emoji.push_str("😀日");
assert_eq!((LengthLimit { unit: Unit::Utf16, max: 0 }).measure(&emoji), len + 3);
assert!((LengthLimit { unit: Unit::Utf16, max: len + 3 }).fits(&emoji));
assert!(!(LengthLimit { unit: Unit::Utf16, max: len + 2 }).fits(&emoji));
}
let mut long: Str = Str::new();
for _ in 0u64..30 {
long.push_str("abcd日😀");
}
let full_g = LengthLimit { unit: Unit::Graphemes, max: 10 };
assert_eq!(full_g.fit_replace(&long, Selection { anchor: 100, caret: 100 }, "x"), 0);
assert!((LengthLimit { unit: Unit::Graphemes, max: 180 }).fits(&long));
assert!(!(LengthLimit { unit: Unit::Graphemes, max: 179 }).fits(&long));
let huge = LengthLimit { unit: Unit::Utf16, max: u64::MAX };
assert!(huge.fits(&long));
assert_eq!(huge.fit_replace(&long, Selection { anchor: 0, caret: 0 }, "xyz"), 3);
let zero = LengthLimit { unit: Unit::Graphemes, max: 0 };
assert_eq!(zero.fit_replace(&long, Selection { anchor: 0, caret: 0 }, "x"), 0);
assert_eq!(full_g.fit_replace(&long, Selection { anchor: 0, caret: 0 }, ""), 0);
Ok(())
});
}
