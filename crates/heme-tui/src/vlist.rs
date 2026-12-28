//! `pkg/tui/vlist.blood`.
use crate::*;

/// Result of `VList.seek`: a row index and the y offset of that row's top edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seek {
pub row: u64,
pub top: i64,
}
rt::shown_piece!(Seek);
impl std::fmt::Display for Seek {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Seek {{ row: {}, top: {} }}", self.row, self.top)
}
}

/// Half-open visible row window plus the effective viewport y offset and total height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisibleRange {
pub first: u64,
pub end: u64,
pub first_y: i64,
pub offset_y: i64,
pub total_rows: i64,
pub at_bottom: bool,
}
rt::shown_piece!(VisibleRange);
impl std::fmt::Display for VisibleRange {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "VisibleRange {{ first: {}, end: {}, first_y: {}, offset_y: {}, total_rows: {}, at_bottom: {} }}", self.first, self.end, self.first_y, self.offset_y, self.total_rows, self.at_bottom)
}
}

/// Variable-height virtualized list with an exact Fenwick tree over `i64` row heights.
#[derive(Clone, Debug)]
pub struct VList {
pub(crate) heights: Vec<i64>,
pub(crate) bit: Vec<i64>,
pub(crate) cap: u64,
pub(crate) lo: u64,
pub(crate) hi: u64,
pub(crate) offset_y: i64,
pub(crate) total: i64,
pub(crate) follow_tail: bool,
}

pub(crate) fn lowbit(i: u64) -> u64 {
i & 0u64.wrapping_sub(i)
}

pub(crate) fn pow2_at_least(n: u64) -> u64 {
let mut c = 16u64;
while c < n && c < 0x4000_0000_0000_0000 {
c *= 2;
}
c
}

pub(crate) fn clamp_i64(v: i64, lo: i64, hi: i64) -> i64 {
if v < lo {
lo
} else if v > hi {
hi
} else {
v
}
}

pub(crate) fn clamp_viewport_h(viewport_h: i64) -> i64 {
if viewport_h < 0 {
0
} else {
viewport_h
}
}

pub(crate) fn max_offset(total: i64, viewport_h: i64) -> i64 {
if total > viewport_h {
total - viewport_h
} else {
0
}
}

pub(crate) fn bit_add(bit: &mut Vec<i64>, cap: u64, slot: u64, delta: i64) {
let mut i = slot + 1;
while i <= cap {
bit[i as usize] = bit[i as usize].saturating_add(delta);
i += lowbit(i);
}
}

pub(crate) fn bit_prefix(bit: &Vec<i64>, count: u64) -> i64 {
let mut acc = 0i64;
let mut i = count;
while i > 0 {
acc = acc.saturating_add(bit[i as usize]);
i -= lowbit(i);
}
acc
}

pub(crate) fn rebuild_bit(l: &mut VList) {
let cap = l.cap;
for i in 0..(cap + 1) {
l.bit[i as usize] = 0;
}
for s in l.lo..l.hi {
l.bit[(s + 1) as usize] = l.heights[s as usize];
}
for i in 1..(cap + 1) {
let parent = i + lowbit(i);
if parent <= cap {
l.bit[parent as usize] = l.bit[parent as usize].saturating_add(l.bit[i as usize]);
}
}
}

pub(crate) fn recenter(l: &mut VList) {
let cap = l.cap;
let old_lo = l.lo;
let count = l.hi - old_lo;
let new_lo = (cap - count) / 2;
if new_lo > old_lo {
let mut k = count;
while k > 0 {
k -= 1;
l.heights[(new_lo + k) as usize] = l.heights[(old_lo + k) as usize];
}
} else if new_lo < old_lo {
for k in 0..count {
l.heights[(new_lo + k) as usize] = l.heights[(old_lo + k) as usize];
}
}
let new_hi = new_lo + count;
for s in 0..new_lo {
l.heights[s as usize] = 0;
}
for s in new_hi..cap {
l.heights[s as usize] = 0;
}
l.lo = new_lo;
l.hi = new_hi;
rebuild_bit(l);
}

pub(crate) fn ensure_space(l: &mut VList) {
let count = l.hi - l.lo;
if l.cap >= 16 && count <= l.cap / 2 {
recenter(l);
} else {
grow(l);
}
}

pub(crate) fn grow(l: &mut VList) {
let old_cap = l.cap;
let new_cap = old_cap * 2;
let new_lo = new_cap / 4;
let count = l.hi - l.lo;
let old_lo = l.lo;
let mut new_heights: Vec<i64> = vec![0; new_cap as usize];
let new_bit: Vec<i64> = vec![0; (new_cap + 1) as usize];
for k in 0..count {
new_heights[(new_lo + k) as usize] = l.heights[(old_lo + k) as usize];
}
l.heights = new_heights;
l.bit = new_bit;
l.cap = new_cap;
l.lo = new_lo;
l.hi = new_lo + count;
rebuild_bit(l);
}

pub(crate) fn effective_offset(l: &VList, vh: i64) -> i64 {
let max_off = max_offset(l.total, vh);
if l.follow_tail && l.total > vh {
l.total - vh
} else {
clamp_i64(l.offset_y, 0, max_off)
}
}

impl VList {
/// Creates an empty virtualized list with power-of-two capacity `>= 16` and front slack
/// (`lo = cap / 4`, `hi = lo`) so prepends are O(log N) immediately.
pub fn new(cap: u64) -> VList {
let c = pow2_at_least(cap);
let heights: Vec<i64> = vec![0; c as usize];
let bit: Vec<i64> = vec![0; (c + 1) as usize];
let lo = c / 4;
VList { heights, bit, cap: c, lo, hi: lo, offset_y: 0, total: 0, follow_tail: false }
}
}

impl VList {
/// Clears all rows and tree state in place, keeping allocated capacity.
pub fn clear(&mut self) {
let cap_now = self.cap;
let bit_n = cap_now + 1;
for i in 0..cap_now {
self.heights[i as usize] = 0;
}
for i in 0..bit_n {
self.bit[i as usize] = 0;
}
let lo = cap_now / 4;
self.lo = lo;
self.hi = lo;
self.offset_y = 0;
self.total = 0;
self.follow_tail = false;
}
}

impl VList {
/// Number of live rows.
pub fn len(&self) -> u64 {
self.hi - self.lo
}
}

impl VList {
/// Sum of all live row heights.
pub fn total_rows(&self) -> i64 {
self.total
}
}

impl VList {
/// Stored vertical scroll offset.
pub fn offset(&self) -> i64 {
self.offset_y
}
}

impl VList {
/// Whether the list is pinned to its bottom edge.
pub fn is_following_tail(&self) -> bool {
self.follow_tail
}
}

impl VList {
/// Enables or disables tail following; enabling snaps `offset_y` to the bottom for `viewport_h`.
pub fn set_follow_tail(&mut self, on: bool, viewport_h: i64) {
let vh = clamp_viewport_h(viewport_h);
if !on && self.follow_tail {
self.offset_y = effective_offset(self, vh);
}
self.follow_tail = on;
if on {
self.offset_y = max_offset(self.total, vh);
}
}
}

impl VList {
/// Height of `row` in cells, or 0 when out of range.
pub fn height(&self, row: u64) -> i64 {
if row >= self.hi - self.lo {
0
} else {
self.heights[(self.lo + row) as usize]
}
}
}

impl VList {
/// Sum of heights of rows `0..row`, clamped to `total`.
pub fn top(&self, row: u64) -> i64 {
let n = self.hi - self.lo;
if row == 0 {
0
} else if row >= n {
self.total
} else {
let s = bit_prefix(&self.bit, self.lo + row);
if s > self.total {
self.total
} else if s < 0 {
0
} else {
s
}
}
}
}

impl VList {
/// Appends a row of height `h` (clamped to `>= 0`), growing the buffer when full.
/// Returns `true` when applied, or `false` without mutating `l` if appending would overflow
/// the exact `i64` total height.
pub fn push(&mut self, h: i64) -> bool {
let hv = if h < 0 {
0i64
} else {
h
};
if hv > 9223372036854775807 - self.total {
return false;
}
if self.hi == self.cap {
ensure_space(self);
}
let s = self.hi;
let cap_now = self.cap;
self.heights[s as usize] = hv;
bit_add(&mut self.bit, cap_now, s, hv);
self.hi = s + 1;
self.total += hv;
true
}
}

impl VList {
/// Prepends a row of height `h` (clamped to `>= 0`), growing with front slack when needed.
/// When not following the tail, shifts `offset_y` by `h` so visible content stays anchored.
/// Returns `true` when applied, or `false` without mutating `l` if prepending would overflow
/// the exact `i64` total height.
pub fn prepend(&mut self, h: i64) -> bool {
let hv = if h < 0 {
0i64
} else {
h
};
if hv > 9223372036854775807 - self.total {
return false;
}
if self.lo == 0 {
ensure_space(self);
}
let s = self.lo - 1;
let cap_now = self.cap;
self.lo = s;
self.heights[s as usize] = hv;
bit_add(&mut self.bit, cap_now, s, hv);
self.total += hv;
if !self.follow_tail {
self.offset_y = self.offset_y.saturating_add(hv);
}
true
}
}

impl VList {
/// Removes the tail row in O(log N) Fenwick rollback; returns `false` when empty.
/// Clamps `offset_y` to `total` when not following the tail.
pub fn pop(&mut self) -> bool {
if self.hi == self.lo {
return false;
}
let s = self.hi - 1;
let cap_now = self.cap;
let old = self.heights[s as usize];
self.hi = s;
bit_add(&mut self.bit, cap_now, s, 0 - old);
self.heights[s as usize] = 0;
self.total -= old;
if !self.follow_tail && self.offset_y > self.total {
self.offset_y = self.total;
}
true
}
}

impl VList {
/// Pops tail rows until `l.hi - l.lo <= new_len`.
pub fn truncate(&mut self, new_len: u64) {
while self.hi - self.lo > new_len {
let _ = VList::pop(self);
}
}
}

impl VList {
/// Replaces row `row`'s height (clamped to `>= 0`). Rows above the viewport keep the viewport
/// anchored by adjusting `offset_y` when not following the tail.
/// Returns `true` when applied (including an unchanged in-bounds row), or `false` without mutating
/// `l` when `row >= len` or the increase would overflow the exact `i64` total height.
pub fn set_height(&mut self, row: u64, h: i64) -> bool {
let n = self.hi - self.lo;
if row >= n {
return false;
}
let nh = if h < 0 {
0i64
} else {
h
};
let s = self.lo + row;
let old = self.heights[s as usize];
let delta = nh - old;
if delta == 0 {
return true;
}
if delta > 0 && delta > 9223372036854775807 - self.total {
return false;
}
let anchor = bit_prefix(&self.bit, s);
let cap_now = self.cap;
self.heights[s as usize] = nh;
bit_add(&mut self.bit, cap_now, s, delta);
self.total += delta;
if !self.follow_tail {
if anchor + old <= self.offset_y {
let adjusted = self.offset_y.saturating_add(delta);
self.offset_y = if adjusted < 0 {
0
} else {
adjusted
};
} else if anchor < self.offset_y {
let max_in_row = if nh > 0 {
anchor + nh - 1
} else {
anchor
};
if self.offset_y > max_in_row {
self.offset_y = max_in_row;
}
}
}
true
}
}

impl VList {
/// O(log N) Fenwick binary lifting: largest `row` in `0..len` whose `top(row) <= y`.
/// Empty lists or `y <= 0` yield `{ row: 0, top: 0 }`; `y >= total` yields `{ len, total }`.
pub fn seek(&self, y: i64) -> Seek {
let n = self.hi - self.lo;
if n == 0 || y <= 0 {
return Seek { row: 0, top: 0 };
}
if y >= self.total {
return Seek { row: n, top: self.total };
}
seek_raw(self, y)
}
}

/// O(log N) Fenwick binary lifting for the unique positive-height row covering `y`
/// (`0 <= y < l.total`), skipping zero-height rows whose `top == y` (including at `y == 0`).
pub(crate) fn seek_raw(l: &VList, y: i64) -> Seek {
let limit = l.hi;
let mut idx = 0u64;
let mut acc = 0i64;
let mut step = l.cap;
while step > 0 {
let next = idx + step;
if next <= limit {
let cand = acc.saturating_add(l.bit[next as usize]);
if cand <= y {
idx = next;
acc = cand;
}
}
step = step >> 1;
}
Seek { row: idx - l.lo, top: acc }
}

impl VList {
/// Scrolls to `y`, clamped to `0..=max(0, total - viewport_h)`; pins tail following at bottom.
pub fn scroll_to(&mut self, y: i64, viewport_h: i64) {
let vh = clamp_viewport_h(viewport_h);
let max_off = max_offset(self.total, vh);
let clamped = clamp_i64(y, 0, max_off);
self.offset_y = clamped;
self.follow_tail = clamped >= max_off;
}
}

impl VList {
/// Scrolls by `dy` cells. An upward scroll always disengages tail following.
pub fn scroll_by(&mut self, dy: i64, viewport_h: i64) {
let vh = clamp_viewport_h(viewport_h);
let eff = effective_offset(self, vh);
let target = eff.saturating_add(dy);
if dy < 0 {
self.follow_tail = false;
VList::scroll_to(self, target, vh);
self.follow_tail = false;
} else {
VList::scroll_to(self, target, vh);
}
}
}

impl VList {
/// Current visible row window plus the effective viewport offset and tail state.
pub fn visible_range(&self, viewport_h: i64, overscan: u64) -> VisibleRange {
let n = self.hi - self.lo;
let vh = clamp_viewport_h(viewport_h);
let max_off = max_offset(self.total, vh);
let eff = effective_offset(self, vh);
let (first_raw, end_raw) = if n == 0 || vh == 0 || self.total == 0 || eff >= self.total {
let r = VList::seek(self, eff).row;
(r, r)
} else {
let bottom = eff.saturating_add(vh);
let vis_end = if bottom > self.total {
self.total
} else {
bottom
};
let fr = seek_raw(self, eff).row;
let er = seek_raw(self, vis_end - 1).row + 1;
(fr, er)
};
let first = if first_raw > overscan {
first_raw - overscan
} else {
0
};
let er_cl = if end_raw > n {
n
} else {
end_raw
};
let end = if overscan >= n - er_cl {
n
} else {
er_cl + overscan
};
let first_y = VList::top(self, first);
VisibleRange { first, end, first_y, offset_y: eff, total_rows: self.total, at_bottom: eff >= max_off }
}
}
