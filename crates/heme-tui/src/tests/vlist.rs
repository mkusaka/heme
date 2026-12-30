//! `pkg/tui/vlist_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_budget::*;
#[allow(unused_imports)]
use crate::tests_harness::*;
#[allow(unused_imports)]
use crate::tests_input_widget::*;
#[allow(unused_imports)]
use crate::tests_link::*;
#[allow(unused_imports)]
use crate::tests_paint::*;
#[allow(unused_imports)]
use crate::tests_r10::*;
#[allow(unused_imports)]
use crate::tests_r11::*;
#[allow(unused_imports)]
use crate::tests_runtime::*;
#[allow(unused_imports)]
use crate::tests_spine::*;
#[allow(unused_imports)]
use crate::tests_table::*;
#[allow(unused_imports)]
use crate::tests_widgets::*;

pub(crate) fn expected_seek(pref: &Vec<i64>, n: u64, y: i64) -> (u64, i64) {
let total: i64 = pref[n as usize];
if n == 0 || y <= 0 {
return (0, 0);
}
if y >= total {
return (n, total);
}
let mut lo: u64 = 0;
let mut hi: u64 = n;
while lo < hi {
let mid: u64 = lo + (hi - lo) / 2;
if pref[mid as usize] <= y {
lo = mid + 1;
} else {
hi = mid;
}
}
let r: u64 = lo - 1;
(r, pref[r as usize])
}

#[test]
fn tui_vlist_push_10000_matches_prefix_and_seek() {
rt::testing::check(|| {
let n: u64 = 10_000;
let mut l: VList = VList::new(16);
let mut pref: Vec<i64> = vec![0; (n + 1) as usize];
for i in 0..n {
let h: i64 = ((i * 13 + 5) % 11) as i64;
VList::push(&mut l, h);
pref[(i + 1) as usize] = pref[i as usize] + h;
}
let total: i64 = pref[n as usize];
assert_eq!(VList::len(&l), n);
assert_eq!(VList::total_rows(&l), total);
assert!(total > 0);
for i in 0..n {
let h: i64 = ((i * 13 + 5) % 11) as i64;
assert_eq!(VList::height(&l, i), h);
assert_eq!(VList::top(&l, i), pref[i as usize]);
let (exp_row_i, exp_top_i) = expected_seek(&pref, n, pref[i as usize]);
let got_i: Seek = VList::seek(&l, pref[i as usize]);
assert!(got_i.row == exp_row_i && got_i.top == exp_top_i);
}
assert_eq!(VList::top(&l, n), total);
assert_eq!(VList::top(&l, n + 500), total);
let ys: u64 = (total + 11) as u64;
for k in 0..ys {
let y: i64 = k as i64 - 5;
let (exp_row, exp_top) = expected_seek(&pref, n, y);
let got: Seek = VList::seek(&l, y);
assert!(got.row == exp_row && got.top == exp_top);
}
Ok(())
});
}

#[test]
fn tui_vlist_prepend_grows_and_anchors_offset() {
rt::testing::check(|| {
let mut l: VList = VList::new(16);
VList::push(&mut l, 10);
VList::push(&mut l, 20);
VList::push(&mut l, 30);
VList::push(&mut l, 40);
VList::scroll_to(&mut l, 25, 5);
assert!(VList::offset(&l) == 25 && !VList::is_following_tail(&l));
let mut off: i64 = 25;
let mut total: i64 = 100;
let mut count: u64 = 4;
for k in 0..300u64 {
let h: i64 = (k % 5) as i64 + 1;
VList::prepend(&mut l, h);
off = off + h;
total = total + h;
count = count + 1;
assert_eq!(VList::offset(&l), off);
assert_eq!(VList::len(&l), count);
assert_eq!(VList::total_rows(&l), total);
assert_eq!(VList::height(&l, 0), h);
}
assert_eq!(VList::height(&l, 0), 5);
assert_eq!(VList::height(&l, 1), 4);
assert_eq!(VList::height(&l, 2), 3);
assert_eq!(VList::top(&l, 0), 0);
assert_eq!(VList::top(&l, 1), 5);
assert_eq!(VList::top(&l, 2), 9);
assert_eq!(VList::top(&l, 3), 12);
assert_eq!(VList::height(&l, 300), 10);
assert_eq!(VList::height(&l, 303), 40);
assert_eq!(VList::top(&l, 304), total);
VList::prepend(&mut l, -9);
assert_eq!(VList::height(&l, 0), 0);
assert_eq!(VList::offset(&l), off);
assert_eq!(VList::total_rows(&l), total);
assert_eq!(VList::len(&l), count + 1);
Ok(())
});
}

#[test]
fn tui_vlist_set_height_anchor_and_no_shift() {
rt::testing::check(|| {
let mut l: VList = VList::new(64);
for _i in 0..20u64 {
VList::push(&mut l, 10);
}
VList::scroll_to(&mut l, 40, 5);
assert!(VList::offset(&l) == 40 && !VList::is_following_tail(&l));
VList::set_height(&mut l, 2, 16);
assert_eq!(VList::offset(&l), 46);
assert_eq!(VList::height(&l, 2), 16);
assert_eq!(VList::top(&l, 3), 36);
assert_eq!(VList::total_rows(&l), 206);
VList::set_height(&mut l, 2, 10);
assert_eq!(VList::offset(&l), 40);
assert_eq!(VList::total_rows(&l), 200);
VList::set_height(&mut l, 15, 25);
assert_eq!(VList::offset(&l), 40);
assert_eq!(VList::height(&l, 15), 25);
VList::set_height(&mut l, 15, -4);
assert_eq!(VList::height(&l, 15), 0);
assert_eq!(VList::offset(&l), 40);
let before_total: i64 = VList::total_rows(&l);
let before_off: i64 = VList::offset(&l);
assert!(!VList::set_height(&mut l, 99, 7));
assert!(VList::total_rows(&l) == before_total && VList::offset(&l) == before_off);
VList::scroll_to(&mut l, 5, 5);
assert!(VList::offset(&l) == 5 && !VList::is_following_tail(&l));
VList::set_height(&mut l, 0, 2);
assert_eq!(VList::offset(&l), 1);
assert_eq!(VList::height(&l, 0), 2);
Ok(())
});
}

#[test]
fn tui_vlist_follow_tail_pins_and_disengages() {
rt::testing::check(|| {
let mut l: VList = VList::new(16);
for _i in 0..20u64 {
VList::push(&mut l, 10);
}
VList::set_follow_tail(&mut l, true, 5);
assert!(VList::is_following_tail(&l));
assert_eq!(VList::offset(&l), 195);
let v0: VisibleRange = VList::visible_range(&l, 5, 0);
assert!(v0.offset_y == 195 && v0.total_rows == 200 && v0.at_bottom);
assert!(v0.first == 19 && v0.end == 20);
VList::push(&mut l, 12);
assert!(VList::is_following_tail(&l));
let v1: VisibleRange = VList::visible_range(&l, 5, 0);
assert!(v1.offset_y == 207 && v1.total_rows == 212 && v1.at_bottom);
assert!(v1.first == 20 && v1.end == 21);
VList::scroll_by(&mut l, -1, 5);
assert!(!VList::is_following_tail(&l));
assert_eq!(VList::offset(&l), 206);
let v2: VisibleRange = VList::visible_range(&l, 5, 0);
assert!(v2.offset_y == 206 && !v2.at_bottom);
VList::scroll_by(&mut l, 1, 5);
assert!(VList::is_following_tail(&l));
assert_eq!(VList::offset(&l), 207);
assert!(VList::visible_range(&l, 5, 0).at_bottom);
VList::scroll_by(&mut l, -10, 5);
assert!(!VList::is_following_tail(&l) && VList::offset(&l) == 197);
VList::scroll_by(&mut l, 1000, 5);
assert!(VList::is_following_tail(&l) && VList::offset(&l) == 207);
VList::set_follow_tail(&mut l, false, 5);
assert!(!VList::is_following_tail(&l) && VList::offset(&l) == 207);
Ok(())
});
}

#[test]
fn tui_vlist_zero_heights_and_empty_edges() {
rt::testing::check(|| {
let e: VList = VList::new(16);
assert!(VList::len(&e) == 0 && VList::total_rows(&e) == 0 && VList::height(&e, 0) == 0);
assert!(VList::top(&e, 0) == 0 && VList::top(&e, 77) == 0);
let es0: Seek = VList::seek(&e, -9);
let es1: Seek = VList::seek(&e, 0);
let es2: Seek = VList::seek(&e, 99);
assert!(es0.row == 0 && es0.top == 0);
assert!(es1.row == 0 && es1.top == 0);
assert!(es2.row == 0 && es2.top == 0);
let er: VisibleRange = VList::visible_range(&e, 10, 2);
assert!(er.first == 0 && er.end == 0 && er.first_y == 0);
assert!(er.offset_y == 0 && er.total_rows == 0 && er.at_bottom);
let mut l: VList = VList::new(16);
VList::push(&mut l, 0);
VList::push(&mut l, 0);
VList::push(&mut l, -5);
VList::push(&mut l, 5);
VList::push(&mut l, 0);
assert!(VList::len(&l) == 5 && VList::total_rows(&l) == 5);
assert!(VList::height(&l, 0) == 0 && VList::height(&l, 3) == 5 && VList::height(&l, 9) == 0);
assert!(VList::top(&l, 0) == 0 && VList::top(&l, 1) == 0 && VList::top(&l, 2) == 0);
assert!(VList::top(&l, 3) == 0 && VList::top(&l, 4) == 5 && VList::top(&l, 5) == 5);
assert_eq!(VList::top(&l, 100), 5);
let zneg: Seek = VList::seek(&l, -1);
assert!(zneg.row == 0 && zneg.top == 0);
let zzero: Seek = VList::seek(&l, 0);
assert!(zzero.row == 0 && zzero.top == 0);
let zmid: Seek = VList::seek(&l, 3);
assert!(zmid.row == 3 && zmid.top == 0);
let ztot: Seek = VList::seek(&l, 5);
assert!(ztot.row == 5 && ztot.top == 5);
let zover: Seek = VList::seek(&l, 99);
assert!(zover.row == 5 && zover.top == 5);
Ok(())
});
}

#[test]
fn tui_vlist_visible_range_overscan_and_boundaries() {
rt::testing::check(|| {
let mut l: VList = VList::new(16);
for _i in 0..100u64 {
VList::push(&mut l, 4);
}
VList::scroll_to(&mut l, 40, 20);
assert!(VList::offset(&l) == 40 && !VList::is_following_tail(&l));
let r0: VisibleRange = VList::visible_range(&l, 20, 3);
assert!(r0.first == 7 && r0.end == 18);
assert!(r0.first_y == 28 && r0.offset_y == 40 && r0.total_rows == 400 && !r0.at_bottom);
let r1: VisibleRange = VList::visible_range(&l, 20, 100);
assert!(r1.first == 0 && r1.end == 100 && r1.first_y == 0);
let mut small: VList = VList::new(16);
for _i in 0..3u64 {
VList::push(&mut small, 4);
}
let rs: VisibleRange = VList::visible_range(&small, 100, 0);
assert!(rs.first == 0 && rs.end == 3 && rs.first_y == 0);
assert!(rs.offset_y == 0 && rs.total_rows == 12 && rs.at_bottom);
let mut p: VList = VList::new(16);
for _i in 0..5u64 {
VList::push(&mut p, 5);
}
VList::scroll_to(&mut p, 2, 4);
let rp: VisibleRange = VList::visible_range(&p, 4, 0);
assert!(rp.offset_y == 2 && rp.first == 0 && rp.end == 2);
VList::scroll_to(&mut p, 5, 5);
let rb: VisibleRange = VList::visible_range(&p, 5, 0);
assert!(rb.offset_y == 5 && rb.first == 1 && rb.end == 2);
let mut q: VList = VList::new(16);
for _i in 0..4u64 {
VList::push(&mut q, 10);
}
VList::scroll_to(&mut q, 5, 5);
let rq: VisibleRange = VList::visible_range(&q, 5, 0);
assert!(rq.offset_y == 5 && rq.first == 0 && rq.end == 1);
// Zero-height viewport with zero overscan yields an empty interval even when offset sits mid-row.
let mut z: VList = VList::new(4);
VList::push(&mut z, 5);
VList::scroll_to(&mut z, 2, 0);
let rz: VisibleRange = VList::visible_range(&z, 0, 0);
assert_eq!(rz.first, rz.end);
Ok(())
});
}

pub(crate) fn warm_reads(l: &VList, viewport_h: i64) -> i64 {
let _budget = AllocBudget::new(0);
let mut acc: i64 = 0;
let n: u64 = VList::len(l);
for i in 0..n {
let y: i64 = (i % 17) as i64 * 9 - 4;
let s: Seek = VList::seek(l, y);
let r: VisibleRange = VList::visible_range(l, viewport_h, 4);
acc = acc + s.top + s.row as i64 + r.first_y + r.offset_y + r.total_rows;
acc = acc + r.first as i64 + r.end as i64 + VList::top(l, i) + VList::height(l, i);
if VList::is_following_tail(l) {
acc += 1;
}
if r.at_bottom {
acc += 3;
}
}
acc
}

#[test]
fn tui_vlist_warm_seek_visible_range_zero_alloc() {
rt::testing::check(|| {
let mut l: VList = VList::new(32);
for i in 0..64u64 {
VList::push(&mut l, (i % 9) as i64 * 2);
}
VList::scroll_to(&mut l, 95, 20);
let first: i64 = warm_reads(&l, 20);
let second: i64 = warm_reads(&l, 20);
assert_eq!(first, second);
VList::set_follow_tail(&mut l, true, 20);
VList::clear(&mut l);
assert!(VList::len(&l) == 0 && VList::total_rows(&l) == 0);
assert!(VList::offset(&l) == 0 && !VList::is_following_tail(&l));
let e: VisibleRange = VList::visible_range(&l, 20, 4);
assert!(e.first == 0 && e.end == 0 && e.total_rows == 0 && e.offset_y == 0);
Ok(())
});
}

#[test]
fn tui_vlist_pop_and_truncate() {
rt::testing::check(|| {
let mut e: VList = VList::new(16);
assert!(!VList::pop(&mut e));
let mut l: VList = VList::new(16);
for _i in 0..5u64 {
VList::push(&mut l, 10);
}
assert!(VList::pop(&mut l) && VList::pop(&mut l));
assert!(VList::len(&l) == 3 && VList::total_rows(&l) == 30);
let s: Seek = VList::seek(&l, 15);
assert!(s.row == 1 && s.top == 10);
let r: VisibleRange = VList::visible_range(&l, 20, 0);
assert!(r.first == 0 && r.end == 2 && r.total_rows == 30 && !r.at_bottom);
VList::truncate(&mut l, 1);
assert!(VList::len(&l) == 1 && VList::total_rows(&l) == 10);
let mut c: VList = VList::new(16);
for _i in 0..5u64 {
VList::push(&mut c, 10);
}
VList::scroll_to(&mut c, 44, 5);
assert!(!VList::is_following_tail(&c) && VList::offset(&c) == 44);
assert!(VList::pop(&mut c) && VList::pop(&mut c));
assert!(VList::total_rows(&c) == 30 && VList::offset(&c) == 30);
Ok(())
});
}

#[test]
fn r8_vlist_push_prepend_and_set_height_report_overflow_and_out_of_bounds_without_mutating() {
rt::testing::check(|| {
let imax: i64 = 9223372036854775807;
let mut lp: VList = VList::new(16);
assert!(VList::push(&mut lp, imax));
assert!(!VList::push(&mut lp, 1));
assert!(VList::len(&lp) == 1 && VList::total_rows(&lp) == imax);
assert!(VList::push(&mut lp, 0) && VList::push(&mut lp, -3));
assert!(VList::len(&lp) == 3 && VList::total_rows(&lp) == imax);
let mut lf: VList = VList::new(16);
assert!(VList::push(&mut lf, imax));
VList::scroll_to(&mut lf, 42, 10);
assert!(!VList::prepend(&mut lf, 1));
assert!(VList::len(&lf) == 1 && VList::total_rows(&lf) == imax && VList::offset(&lf) == 42);
assert!(VList::prepend(&mut lf, 0));
assert!(VList::len(&lf) == 2 && VList::total_rows(&lf) == imax && VList::offset(&lf) == 42);
let mut ls: VList = VList::new(16);
assert!(VList::push(&mut ls, imax - 1) && VList::push(&mut ls, 1));
VList::scroll_to(&mut ls, 100, 10);
assert!(!VList::set_height(&mut ls, 1, 2));
assert!(VList::height(&ls, 1) == 1 && VList::total_rows(&ls) == imax && VList::offset(&ls) == 100);
assert!(VList::set_height(&mut ls, 1, 1));
assert!(!VList::set_height(&mut ls, 5, 1));
assert!(VList::set_height(&mut ls, 0, imax - 2));
assert_eq!(VList::total_rows(&ls), imax - 1);
assert!(VList::set_height(&mut ls, 1, 2));
assert!(VList::height(&ls, 1) == 2 && VList::total_rows(&ls) == imax);
Ok(())
});
}

#[test]
fn r16_vlist_visible_range_skips_leading_and_trailing_zero_height_rows() {
rt::testing::check(|| {
let mut l: VList = VList::new(16);
let _ = VList::push(&mut l, 1);
for _i in 0u64..10000 {
let _ = VList::push(&mut l, 0);
}
let _ = VList::push(&mut l, 1);
assert!(VList::len(&l) == 10002 && VList::total_rows(&l) == 2);
let r_top: VisibleRange = VList::visible_range(&l, 1, 0);
assert!(r_top.first == 0 && r_top.end == 1);
VList::scroll_to(&mut l, 1, 1);
let r_bot: VisibleRange = VList::visible_range(&l, 1, 0);
assert!(r_bot.first == 10001 && r_bot.end == 10002);
VList::scroll_to(&mut l, 0, 2);
let r_all: VisibleRange = VList::visible_range(&l, 2, 0);
assert!(r_all.first == 0 && r_all.end == 10002);
let mut mid: VList = VList::new(16);
for _i in 0u64..100 {
let _ = VList::push(&mut mid, 0);
}
let _ = VList::push(&mut mid, 3);
for _i in 0u64..100 {
let _ = VList::push(&mut mid, 0);
}
let rm0: VisibleRange = VList::visible_range(&mid, 10, 0);
assert!(rm0.first == 100 && rm0.end == 101 && rm0.first_y == 0);
let rm2: VisibleRange = VList::visible_range(&mid, 10, 2);
assert!(rm2.first == 98 && rm2.end == 103);
// Public seek at y == 0 keeps its { row: 0, top: 0 } contract.
let s0: Seek = VList::seek(&mid, 0);
assert!(s0.row == 0 && s0.top == 0);
Ok(())
});
}

#[test]
fn tvl_bit_add_and_tvl_bit_prefix_saturate_at_i64_bounds() {
rt::testing::check(|| {
let imax: i64 = 9223372036854775807;
let imin: i64 = -9223372036854775807 - 1;
let mut bit: Vec<i64> = vec![0; 5];
bit[1] = imax - 2;
bit[2] = imax - 1;
bit[4] = 10;
bit_add(&mut bit, 4, 0, 5);
assert!(bit[1] == imax && bit[2] == imax && bit[4] == 15);
let mut neg: Vec<i64> = vec![0; 5];
neg[1] = imin + 2;
neg[2] = imin + 1;
neg[4] = -10;
bit_add(&mut neg, 4, 0, -5);
assert!(neg[1] == imin && neg[2] == imin && neg[4] == -15);
let mut pos_p: Vec<i64> = vec![0; 5];
pos_p[2] = imax - 3;
pos_p[3] = 10;
assert_eq!(bit_prefix(&pos_p, 3), imax);
let mut neg_p: Vec<i64> = vec![0; 5];
neg_p[2] = imin + 3;
neg_p[3] = -10;
assert_eq!(bit_prefix(&neg_p, 3), imin);
// tvl_rebuild_bit and tvl_seek_raw share the same saturating Fenwick accumulator policy.
// With cap = 16 and lo = 4, heights [imax - 1, 0, 5] yield bit[6] = imax - 1 and bit[7] = 5,
// forcing (imax - 1).saturating_add(5) inside tvl_seek_raw while obeying 0 <= y < vl.total.
let mut vl: VList = VList::new(16);
let _ = VList::push(&mut vl, 1);
let _ = VList::push(&mut vl, 1);
let _ = VList::push(&mut vl, 1);
vl.heights[vl.lo as usize] = imax - 1;
vl.heights[(vl.lo + 1) as usize] = 0;
vl.heights[(vl.lo + 2) as usize] = 5;
vl.total = imax;
rebuild_bit(&mut vl);
assert!(vl.bit[6] == imax - 1 && vl.bit[7] == 5);
assert_eq!(bit_prefix(&vl.bit, vl.hi), imax);
let sk: Seek = seek_raw(&vl, imax - 1);
assert!(sk.row == 2 && sk.top == imax - 1);
Ok(())
});
}
