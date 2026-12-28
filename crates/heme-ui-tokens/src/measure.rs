//! `pkg/ui_tokens/measure.blood`.
use crate::*;

/// Where a run of text is cut to fit: draw `from..head`, then `…` when `dots`, then
/// `tail..to`. Every boundary is a cluster boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trim {
pub head: u64,
pub tail: u64,
pub dots: bool,
}
rt::shown_piece!(Trim);
impl std::fmt::Display for Trim {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Trim {{ head: {}, tail: {}, dots: {} }}", self.head, self.tail, self.dots)
}
}

/// The end of the fitting clusters of `s[from..to]` within `cols` cells before a trailing `…`,
/// omitting trailing standalone single-byte ASCII space clusters and trailing clusters whose final
/// scalar would join onto the following `…` under UAX #29 (such as a `Prepend` cluster before a
/// control or slice boundary), while preserving multi-byte clusters such as Prepend + space or
/// space + combining mark intact.
pub(crate) fn head_end_trimmed(s: &str, from: u64, to: u64, cols: u64, method: WidthMethod) -> u64 {
let end: u64 = if to > s.len() as u64 {
s.len() as u64
} else {
to
};
{
let (mut i, mut w, mut keep): (u64, u64, u64) = (from, 0, from);
loop {
if i >= end {
break keep;
}
let b: u8 = s.as_bytes()[i as usize];
if b >= b' ' && b < 127 && ui_ends_plain_cluster(s, i + 1, end) {
if w >= cols {
break keep;
}
{
(i, w, keep) = (i + 1, w + 1, if b == b' ' {
keep
} else {
i + 1
});
continue;
};
}
if b >= 128 {
let n: u64 = ui_plain_w1_len(s, i, end);
if n != 0 && ui_ends_plain_cluster(s, i + n, end) {
if w >= cols {
break keep;
}
{
(i, w, keep) = (i + n, w + 1, i + n);
continue;
};
}
}
let c = rt::text::cluster_bounded(s, i, end);
if c.end <= i {
break keep;
}
let cw = cluster_width_with(s, i, c.end, method);
if cw > cols - w {
break keep;
} else {
let drop_trail = is_standalone_space_end(s, i, c.end) || cluster_joins_following_ellipsis(s, i, c.end);
{
(i, w, keep) = (c.end, w + cw, if drop_trail {
keep
} else {
c.end
});
continue;
};
}
}
}
}

/// The first cluster boundary from which the rest of `from..to` (`total` cells) takes at most
/// `cols` cells.
pub(crate) fn tail_start(s: &str, from: u64, to: u64, total: u64, cols: u64, method: WidthMethod) -> u64 {
let end: u64 = if to > s.len() as u64 {
s.len() as u64
} else {
to
};
{
let (mut i, mut w): (u64, u64) = (from, total);
loop {
if i >= end || w <= cols {
break i;
}
let b: u8 = s.as_bytes()[i as usize];
if b >= b' ' && b < 127 && ui_ends_plain_cluster(s, i + 1, end) {
{
(i, w) = (i + 1, w - 1);
continue;
};
}
if b >= 128 {
let n: u64 = ui_plain_w1_len(s, i, end);
if n != 0 && ui_ends_plain_cluster(s, i + n, end) {
{
(i, w) = (i + n, w - 1);
continue;
};
}
}
let c = rt::text::cluster_bounded(s, i, end);
if c.end <= i {
break i;
}
let cw = cluster_width_with(s, i, c.end, method);
{
(i, w) = (c.end, if cw >= w {
0
} else {
w - cw
});
continue;
};
}
}
}

/// Whether the first scalar of `s[at..to]` joins onto a preceding `…` (U+2026) under UAX #29
/// (Extend, ZWJ, or SpacingMark). ASCII scalars never join `…`.
pub(crate) fn joins_ellipsis(s: &str, at: u64, to: u64) -> bool {
if at >= to || at >= s.len() as u64 || s.as_bytes()[at as usize] < 128 {
return false;
}
let d: Decoded = rt::text::decode_char_bounded(s, at, to);
if d.len == 0 {
return false;
}
// At most 3 + 4 = 7 bytes, so `concat` and `from_scalar` stay inline (SSO, zero heap alloc).
let probe: Str = rt::str_concat("…", &rt::text::from_scalar(d.c));
rt::text::cluster_bounded(&probe, 0, probe.len() as u64).end > 3
}

/// Whether the final scalar of `s[from..end_raw]` joins onto a following `…` (U+2026) under
/// UAX #29 (GB9b, a trailing `Prepend` scalar). ASCII scalars and truncated trailing UTF-8 bytes
/// never join `…`.
pub(crate) fn cluster_joins_following_ellipsis(s: &str, from: u64, end_raw: u64) -> bool {
let end: u64 = if end_raw > s.len() as u64 {
s.len() as u64
} else {
end_raw
};
if from >= end || s.as_bytes()[(end - 1) as usize] < 128 {
return false;
}
let lead: u64 = {
let mut p: u64 = end - 1;
loop {
if p <= from || (s.as_bytes()[p as usize] & 192) != 128 {
break p;
} else {
{
p = p - 1;
continue;
};
}
}
};
let d: Decoded = rt::text::decode_char_bounded(s, lead, end);
if d.len == 0 || lead + d.len < end {
return false;
}
// At most 4 + 3 = 7 bytes, so `from_scalar` and `concat` stay inline (SSO, zero heap alloc).
let last: Str = rt::text::from_scalar(d.c);
let probe: Str = rt::str_concat(&last, "…");
rt::text::cluster_bounded(&probe, 0, probe.len() as u64).end > last.len() as u64
}

/// Drops leading standalone single-byte ASCII space clusters and leading clusters that would join
/// onto a preceding `…` (such as a lone VS16 or combining mark after a control boundary, so `…`
/// stays one cell and every cut remains a cluster boundary), keeping a space carrying a combining
/// mark or other grapheme extender intact.
pub(crate) fn trim_front(s: &str, at: u64, to: u64) -> u64 {
{
let mut b: u64 = at;
loop {
if is_standalone_space(s, b, to) {
{
b = b + 1;
continue;
};
} else if joins_ellipsis(s, b, to) {
let c = rt::text::cluster_bounded(s, b, to);
if c.end <= b {
break b;
}
{
b = c.end;
continue;
};
} else {
break b;
}
}
}
}

/// How `s[from..to]` fits in `cols` cells: whole when it fits, else cut at cluster boundaries
/// with one `…` (one cell) where `cut` says. `to_raw` is clamped to `s.len()` and reversed ranges
/// (`from_raw > to`) collapse to empty at `to`; callers pass UTF-8 scalar boundaries. `cols == 0`
/// always yields an empty range (even for zero-cell combining marks). A wide cluster that would
/// straddle the edge goes too, so a cut may end a cell short.
/// Measures grapheme clusters with `method`.
pub fn trim_with(s: &str, from_raw: u64, to_raw: u64, cols: u64, cut: Cut, method: WidthMethod) -> Trim {
let to = if to_raw > s.len() as u64 {
s.len() as u64
} else {
to_raw
};
let from = if from_raw > to {
to
} else {
from_raw
};
if cols == 0 {
return Trim { head: from, tail: to, dots: false };
}
if matches!(cut, Cut::Right) {
let bs = s.as_bytes();
let mut i: u64 = from;
let mut w: u64 = 0;
while i < to {
let b: u8 = bs[i as usize];
if b == b'\t' {
i += 1;
continue;
}
if b >= b' ' && b < 127 {
if w >= cols {
return Trim { head: head_end_trimmed(s, from, to, cols - 1, method), tail: to, dots: true };
}
let rem: u64 = cols - w;
let scan_lim: u64 = if to - i > rem {
i + rem
} else {
to
};
let mut j: u64 = ui_ascii_run_end(bs, i, scan_lim);
if j < to && bs[j as usize] >= 128 && ui_plain_w1_len(s, j, to) == 0 && j > i {
j -= 1;
}
if j > i {
w += j - i;
i = j;
continue;
}
}
if b >= 128 {
let n: u64 = ui_plain_w1_len(s, i, to);
if n != 0 && ui_ends_plain_cluster(s, i + n, to) {
if w >= cols {
return Trim { head: head_end_trimmed(s, from, to, cols - 1, method), tail: to, dots: true };
}
w += 1;
i += n;
continue;
}
}
let cl_end: u64 = rt::text::cluster_bounded(s, i, to).end;
if cl_end <= i {
break;
}
let cw: u64 = cluster_width_with(s, i, cl_end, method);
if cw > cols - w {
return Trim { head: head_end_trimmed(s, from, to, cols - 1, method), tail: to, dots: true };
}
w += cw;
i = cl_end;
}
return Trim { head: to, tail: to, dots: false };
}
let total = str_width_range_with(s, from, to, method, 0);
if total <= cols {
Trim { head: to, tail: to, dots: false }
} else {
let room = cols - 1;
match cut {
Cut::Right => Trim { head: head_end_trimmed(s, from, to, room, method), tail: to, dots: true },
Cut::Left => Trim { head: from, tail: trim_front(s, tail_start(s, from, to, total, room, method), to), dots: true },
Cut::Middle => {
let back = room / 2;
let head = head_end_trimmed(s, from, to, room - back, method);
Trim { head, tail: trim_front(s, tail_start(s, from, to, total, back, method), to), dots: true }
},
}
}
}

/// How `s[from..to]` fits in `cols` cells under `WidthMethod.Unicode`; see `trim_with` for the
/// full range-clamping and cluster-boundary contract.
pub fn trim(s: &str, from: u64, to: u64, cols: u64, cut: Cut) -> Trim {
trim_with(s, from, to, cols, cut, WidthMethod::Unicode)
}
