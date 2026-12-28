//! `pkg/tui/engine/scratch.blood`.
use crate::*;

#[derive(Clone, Debug)]
pub(crate) struct ScrolledSpanSpec {
pub(crate) x: i64,
pub(crate) y: i64,
pub(crate) max_cols: u64,
pub(crate) base_off: u64,
pub(crate) from: u64,
pub(crate) to: u64,
pub(crate) skip_cols: u64,
pub(crate) base_fg: u32,
pub(crate) base_bg: u32,
pub(crate) base_attr: u16,
pub(crate) limit_s: u64,
pub(crate) sorted_disjoint: bool,
pub(crate) cursor_in: u64,
}

#[inline(always)]
pub(crate) fn add_ok(a: i64, b: i64) -> bool {
if b >= 0 {
a <= i64::MAX - b
} else {
a >= i64::MIN - b
}
}

#[inline(always)]
pub(crate) fn sat_add(a: i64, b: i64) -> i64 {
if b >= 0 {
if a > i64::MAX - b {
i64::MAX
} else {
a + b
}
} else {
if a < i64::MIN - b {
i64::MIN
} else {
a + b
}
}
}

/// Magnitude `|a|` for a negative `i64`, avoiding overflow on `std.i64.MIN`.
#[inline(always)]
pub(crate) fn neg_mag(a: i64) -> u64 {
if a == i64::MIN {
0x8000_0000_0000_0000
} else {
(-a) as u64
}
}

/// Saturating `a + b` for a signed origin and unsigned extent without overflowing `i64`.
#[inline(always)]
pub(crate) fn sat_add_u64(a: i64, b: u64) -> i64 {
let max_i = 0x7fff_ffff_ffff_ffffu64;
if a >= 0 {
let au = a as u64;
if b >= max_i - au {
i64::MAX
} else {
(au + b) as i64
}
} else {
let neg = neg_mag(a);
if b >= neg {
let d = b - neg;
if d >= max_i {
i64::MAX
} else {
d as i64
}
} else if b == 0 {
a
} else {
-((neg - b) as i64)
}
}
}

/// Whether `[ix, ix + w) x [iy, iy + h)` intersects `clip` and `[0, min(cols, 65535)) x [0, min(rows, 65535))`.
/// For `w, h <= 65535`, returning `true` implies both `ix` and `iy` lie in `[-65534, 65534]`.
#[inline(always)]
pub(crate) fn has_visible_area(ix: i64, iy: i64, w: u64, h: u64, clip: heme_ui_tokens::Area, cols: u64, rows: u64) -> bool {
if w == 0 || h == 0 || clip.is_empty() {
return false;
}
let ci = if cols > 65535 {
65535i64
} else {
cols as i64
};
let ri = if rows > 65535 {
65535i64
} else {
rows as i64
};
let x0 = ix.max(clip.x as i64);
let y0 = iy.max(clip.y as i64);
let x1_max = (clip.right() as i64).min(ci);
let y1_max = (clip.bottom() as i64).min(ri);
let x1 = sat_add_u64(ix, w).min(x1_max);
let y1 = sat_add_u64(iy, h).min(y1_max);
x1 > x0 && y1 > y0
}

pub(crate) fn shifted_clip(ix: i64, iy: i64, iw_u: u64, ih_u: u64, vis: heme_ui_tokens::Area) -> heme_ui_tokens::Area {
let iw = iw_u as i64;
let ih = ih_u as i64;
let x0 = ix.max(vis.x as i64);
let y0 = iy.max(vis.y as i64);
let x1 = sat_add(ix, iw).min(vis.right() as i64);
let y1 = sat_add(iy, ih).min(vis.bottom() as i64);
if x1 <= x0 || y1 <= y0 {
heme_ui_tokens::Area::zero()
} else {
heme_ui_tokens::Area::new(x0 as u16, y0 as u16, (x1 - x0) as u16, (y1 - y0) as u16)
}
}

pub(crate) fn clipped_area(ix: i64, iy: i64, w: u64, h: u64, cols: u64, rows: u64) -> heme_ui_tokens::Area {
let ci = if cols > 65535 {
65535i64
} else {
cols as i64
};
let ri = if rows > 65535 {
65535i64
} else {
rows as i64
};
let x0 = ix.max(0);
let y0 = iy.max(0);
let x1 = sat_add(ix, w as i64).min(ci);
let y1 = sat_add(iy, h as i64).min(ri);
if x1 <= x0 || y1 <= y0 {
heme_ui_tokens::Area::zero()
} else {
heme_ui_tokens::Area::new(x0 as u16, y0 as u16, (x1 - x0) as u16, (y1 - y0) as u16)
}
}

/// Advances `from` inside `s[from..to]` until at least `skip_cols` columns are consumed, stepping
/// by drawable pieces via `terminal.next_cluster_piece` under `Wcwidth` / `NoZwj` and whole grapheme
/// clusters otherwise. Returns `(next_byte, skipped_cols, last_nonzero_piece_start)`.
pub(crate) fn paint_skip_cols(s: &str, from: u64, to: u64, skip_cols: u64, method: heme_ui_tokens::WidthMethod) -> (u64, u64, u64) {
let split = matches!(method, heme_ui_tokens::WidthMethod::Wcwidth | heme_ui_tokens::WidthMethod::NoZwj);
let mut i = from;
let mut prev_i = from;
let mut skipped = 0u64;
while i < to && skipped < skip_cols {
let cl = rt::text::cluster_in(s, i, to);
if cl.end <= i {
break;
}
if !split {
let cw = heme_ui_tokens::cluster_width_with(s, i, cl.end, method);
if cw > 0 {
prev_i = i;
}
skipped += cw;
i = cl.end;
} else {
let mut p = i;
while p < cl.end && skipped < skip_cols {
let (ps, _pe, cw, next_p) = heme_terminal::next_cluster_piece(s, p, cl.end, method);
if next_p <= p {
break;
}
if cw > 0 {
prev_i = ps;
}
skipped += cw;
p = next_p;
}
if p < cl.end {
let (ps, _pe, cw, next_p) = heme_terminal::next_cluster_piece(s, p, cl.end, method);
p = if cw == 0 {
next_p
} else {
ps
};
}
if p <= i {
break;
}
i = p;
}
}
(i, skipped, prev_i)
}

/// Draws `s[from..to]` at signed `(sx, sy)` in at most `max_cols` cells and returns the signed
/// end column. A negative `sx` skips clusters (or `Wcwidth`/`NoZwj` pieces) until column zero.
pub fn put_range(g: &mut heme_terminal::Grid, sx: i64, sy: i64, max_cols: u64, s: &str, from: u64, to: u64, ts: heme_terminal::Style) -> i64 {
if to <= from || max_cols == 0 || sy < 0 {
return sx;
}
let row = sy as u64;
if sx >= 0 {
let e = heme_terminal::put_str_range(g, sx as u64, row, max_cols, s, from, to, ts);
return e as i64;
}
let need = neg_mag(sx);
let (i, consumed_u, _prev_i) = paint_skip_cols(s, from, to, need, g.width_method);
if consumed_u > need && max_cols > need {
let lim = if consumed_u < max_cols {
consumed_u
} else {
max_cols
};
for p in 0..(lim - need) {
heme_terminal::put_char(g, p, row, rt::text::Char(32), ts);
}
}
if consumed_u >= max_cols {
return sat_add_u64(sx, max_cols);
}
if i >= to {
return sat_add_u64(sx, consumed_u);
}
let rem = max_cols - consumed_u;
let col = if consumed_u > need {
consumed_u - need
} else {
0
};
let e2 = heme_terminal::put_str_range(g, col, row, rem, s, i, to, ts);
e2 as i64
}

/// Draws `s[from..to]` at `(x, y)` after skipping `skip_cols` cells horizontally.
pub(crate) fn put_scrolled(g: &mut heme_terminal::Grid, x: i64, y: i64, max_cols: u64, s: &str, from: u64, to: u64, skip_cols: u64, ts: heme_terminal::Style) {
if y < 0 || max_cols == 0 {} else {
let (i, skipped, _prev_i) = paint_skip_cols(s, from, to, skip_cols, g.width_method);
let lead = if skipped > skip_cols {
skipped - skip_cols
} else {
0
};
let pad = if lead > max_cols {
max_cols
} else {
lead
};
for p in 0..pad {
let px = x + p as i64;
if px >= 0 {
heme_terminal::put_char(g, px as u64, y as u64, rt::text::Char(32), ts);
}
}
if pad < max_cols {
let _ = put_range(g, x + pad as i64, y, max_cols - pad, s, i, to, ts);
}
}
}

pub(crate) fn spans_sorted_disjoint(d: &Decl, span_off: u64, limit: u64) -> bool {
let mut prev_end = 0u64;
let mut k = span_off;
while k < limit {
let sp = d.spans[k as usize];
let a = sp.off as u64;
let b = a + sp.len as u64;
if k > span_off && a < prev_end {
return false;
}
prev_end = b;
k += 1;
}
true
}

/// Reusable scratch workspace for `O(M log M)` sweep-line flattening of overlapping or unsorted
/// `Input` rich spans. Buffers allocate lazily on first use and keep their capacity across calls,
/// so warm frames perform zero heap allocations when reused via `paint_with_scratch` (or inside
/// `View` during `finish_build`).
#[derive(Clone, Debug)]
pub struct PaintScratch {
pub(crate) run_start: Vec<u64>,
pub(crate) run_end: Vec<u64>,
pub(crate) run_fg: Vec<u32>,
pub(crate) run_bg: Vec<u32>,
pub(crate) run_attr: Vec<u16>,
pub(crate) sp_fg: Vec<u32>,
pub(crate) sp_bg: Vec<u32>,
pub(crate) sp_attr: Vec<u16>,
pub(crate) active: Vec<u8>,
pub(crate) ev_pos: Vec<u64>,
pub(crate) ev_tag: Vec<u64>,
pub(crate) fg_heap: Vec<u64>,
pub(crate) bg_heap: Vec<u64>,
}

impl PaintScratch {
/// Creates an empty reusable `PaintScratch` (zero heap allocations until first overlapping sweep).
pub fn new() -> PaintScratch {
PaintScratch { run_start: Vec::new(), run_end: Vec::new(), run_fg: Vec::new(), run_bg: Vec::new(), run_attr: Vec::new(), sp_fg: Vec::new(), sp_bg: Vec::new(), sp_attr: Vec::new(), active: Vec::new(), ev_pos: Vec::new(), ev_tag: Vec::new(), fg_heap: Vec::new(), bg_heap: Vec::new() }
}
}

impl PaintScratch {
/// Clears all buffered runs and sweep-line scratch without dropping allocated capacity.
pub fn clear(&mut self) {
self.run_start.clear();
self.run_end.clear();
self.run_fg.clear();
self.run_bg.clear();
self.run_attr.clear();
self.sp_fg.clear();
self.sp_bg.clear();
self.sp_attr.clear();
self.active.clear();
self.ev_pos.clear();
self.ev_tag.clear();
self.fg_heap.clear();
self.bg_heap.clear();
}
}

#[inline]
pub(crate) fn ev_gt(ap: u64, at: u64, bp: u64, bt: u64) -> bool {
ap > bp || (ap == bp && at > bt)
}

pub(crate) fn ev_sift_down(pos: &mut Vec<u64>, tag: &mut Vec<u64>, start: u64, end: u64) {
let mut root = start;
let rp = pos[root as usize];
let rt = tag[root as usize];
loop {
let child = root * 2 + 1;
if child >= end {
break;
}
let mut best = child;
let mut bp = pos[child as usize];
let mut bt = tag[child as usize];
let right = child + 1;
if right < end {
let np = pos[right as usize];
let nt = tag[right as usize];
if ev_gt(np, nt, bp, bt) {
best = right;
bp = np;
bt = nt;
}
}
if !ev_gt(bp, bt, rp, rt) {
break;
}
pos[root as usize] = bp;
tag[root as usize] = bt;
root = best;
}
pos[root as usize] = rp;
tag[root as usize] = rt;
}

/// Strictly in-place, zero-allocation heapsort on parallel `(pos, tag)` sweep-line events.
/// Deterministic because every event carries a unique `tag = (id << 1) | is_start`.
pub(crate) fn sort_span_events(pos: &mut Vec<u64>, tag: &mut Vec<u64>) {
let n = pos.len() as u64;
if n <= 1 {
return;
}
let mut start = n / 2;
while start > 0 {
start -= 1;
ev_sift_down(pos, tag, start, n);
}
let mut end = n;
while end > 1 {
end -= 1;
let tp = pos[0];
pos[0] = pos[end as usize];
pos[end as usize] = tp;
let tt = tag[0];
tag[0] = tag[end as usize];
tag[end as usize] = tt;
ev_sift_down(pos, tag, 0, end);
}
}

pub(crate) fn heap_push(h: &mut Vec<u64>, len: u64, val: u64) -> u64 {
if len < h.len() as u64 {
h[len as usize] = val;
} else {
h.push(val);
}
let mut i = len;
while i > 0 {
let p = (i - 1) / 2;
if h[p as usize] >= h[i as usize] {
break;
}
let t = h[p as usize];
h[p as usize] = h[i as usize];
h[i as usize] = t;
i = p;
}
len + 1
}

pub(crate) fn heap_pop(h: &mut Vec<u64>, len: u64) -> u64 {
let new_len = len - 1;
if new_len == 0 {
return 0;
}
h[0] = h[new_len as usize];
let mut i = 0u64;
loop {
let l = i * 2 + 1;
if l >= new_len {
break;
}
let r = l + 1;
let best = if r < new_len && h[r as usize] > h[l as usize] {
r
} else {
l
};
if h[i as usize] >= h[best as usize] {
break;
}
let t = h[i as usize];
h[i as usize] = h[best as usize];
h[best as usize] = t;
i = best;
}
new_len
}

/// Flattens overlapping/unsorted `spans[span_off..limit_s]` (with parallel `attrs`) over `[lo, hi)`
/// into sorted disjoint style runs inside `sc` in `O(M log M)` time, preserving declaration-order
/// precedence (later non-zero `fg`/`bg` wins; `attrs` bits are OR'd across active spans). Clears
/// `sc` first and reuses all retained buffer capacities (zero heap allocations once warm).
pub fn flatten_spans_into_scratch(spans: &Vec<RichSpan>, attrs: &Vec<u16>, span_off: u64, limit_s: u64, lo: u64, hi: u64, base_fg: u32, base_bg: u32, base_attr: u16, sc: &mut PaintScratch) {
sc.clear();
let total = spans.len() as u64;
let limit = if limit_s <= total {
limit_s
} else {
total
};
if lo >= hi || span_off >= limit {
return;
}
let attr_len = attrs.len() as u64;
for k in span_off..limit {
let sp = spans[k as usize];
let a_raw = sp.off as u64;
let b_raw = a_raw + sp.len as u64;
if b_raw <= a_raw || b_raw <= lo || a_raw >= hi {
continue;
}
let a = if a_raw < lo {
lo
} else {
a_raw
};
let b = if b_raw > hi {
hi
} else {
b_raw
};
let id = sc.sp_fg.len() as u64;
sc.sp_fg.push(sp.fg);
sc.sp_bg.push(sp.bg);
sc.sp_attr.push(if k < attr_len {
attrs[k as usize]
} else {
0
});
sc.active.push(0);
sc.ev_pos.push(a);
sc.ev_tag.push((id << 1) | 1);
sc.ev_pos.push(b);
sc.ev_tag.push(id << 1);
}
let ev_n = sc.ev_pos.len() as u64;
if ev_n == 0 {
return;
}
sort_span_events(&mut sc.ev_pos, &mut sc.ev_tag);
let mut fg_len = 0u64;
let mut bg_len = 0u64;
let mut attr_counts = [0u32; 16];
let mut active_attr = 0u16;
let mut ev_i = 0u64;
while ev_i < ev_n {
let cur_pos = sc.ev_pos[ev_i as usize];
while ev_i < ev_n && sc.ev_pos[ev_i as usize] == cur_pos {
let tag = sc.ev_tag[ev_i as usize];
let id = tag >> 1;
let is_start = (tag & 1) != 0;
let sa = sc.sp_attr[id as usize];
if is_start {
sc.active[id as usize] = 1;
if sc.sp_fg[id as usize] != 0 {
fg_len = heap_push(&mut sc.fg_heap, fg_len, id);
}
if sc.sp_bg[id as usize] != 0 {
bg_len = heap_push(&mut sc.bg_heap, bg_len, id);
}
} else {
sc.active[id as usize] = 0;
}
if sa != 0 {
let mut rem_a = sa;
let mut b_idx = 0u64;
let mut bit = 1u16;
while rem_a != 0 {
if (rem_a & 1) != 0 {
if is_start {
if attr_counts[b_idx as usize] == 0 {
active_attr = active_attr | bit;
}
attr_counts[b_idx as usize] = attr_counts[b_idx as usize] + 1;
} else {
attr_counts[b_idx as usize] = attr_counts[b_idx as usize] - 1;
if attr_counts[b_idx as usize] == 0 {
active_attr = active_attr ^ bit;
}
}
}
rem_a = rem_a >> 1;
if b_idx < 15 {
bit = bit << 1;
}
b_idx += 1;
}
}
ev_i += 1;
}
if ev_i < ev_n {
while fg_len > 0 && sc.active[sc.fg_heap[0] as usize] == 0 {
fg_len = heap_pop(&mut sc.fg_heap, fg_len);
}
while bg_len > 0 && sc.active[sc.bg_heap[0] as usize] == 0 {
bg_len = heap_pop(&mut sc.bg_heap, bg_len);
}
let fg = if fg_len > 0 {
sc.sp_fg[sc.fg_heap[0] as usize]
} else {
base_fg
};
let bg = if bg_len > 0 {
sc.sp_bg[sc.bg_heap[0] as usize]
} else {
base_bg
};
let attr = base_attr | active_attr;
if fg != base_fg || bg != base_bg || attr != base_attr {
let next_pos = sc.ev_pos[ev_i as usize];
let rn = sc.run_start.len() as u64;
if rn > 0 && sc.run_end[(rn - 1) as usize] == cur_pos && sc.run_fg[(rn - 1) as usize] == fg && sc.run_bg[(rn - 1) as usize] == bg && sc.run_attr[(rn - 1) as usize] == attr {
sc.run_end[(rn - 1) as usize] = next_pos;
} else {
sc.run_start.push(cur_pos);
sc.run_end.push(next_pos);
sc.run_fg.push(fg);
sc.run_bg.push(bg);
sc.run_attr.push(attr);
}
}
}
}
}

/// Flattens overlapping or unsorted staged `Input` spans over `[lo, hi)` (with `hi <= u32.MAX`)
/// using `sc` and appends the resulting sorted, disjoint non-empty style runs (`fg != 0 || bg != 0
/// || attr != 0`) into `out_spans` and `out_attrs`. Returns the count appended (0 when empty or if
/// appending would overflow `u32`). Zero heap allocations once `sc` and outputs reach capacity.
pub fn flatten_spans_append(spans: &Vec<RichSpan>, attrs: &Vec<u16>, lo: u64, hi: u64, sc: &mut PaintScratch, out_spans: &mut Vec<RichSpan>, out_attrs: &mut Vec<u16>) -> u64 {
flatten_spans_into_scratch(spans, attrs, 0, spans.len() as u64, lo, hi, 0, 0, 0, sc);
let rn = sc.run_start.len() as u64;
let sp_len = out_spans.len() as u64;
if rn == 0 || sp_len >= 4294967295 || rn > 4294967295 - sp_len {
return 0;
}
for k in 0..rn {
let a = sc.run_start[k as usize];
let b = sc.run_end[k as usize];
out_spans.push(RichSpan { off: a as u32, len: (b - a) as u32, fg: sc.run_fg[k as usize], bg: sc.run_bg[k as usize] });
out_attrs.push(sc.run_attr[k as usize]);
}
rn
}

/// Resolves `(fg, bg, attr, next_rel, next_cursor)` for relative byte offset `rel` within either
/// `d.spans[..limit_s]` (when `sorted_disjoint`) or `sc`'s flattened sweep-line runs.
pub(crate) fn span_at(d: &Decl, sc: &PaintScratch, sorted_disjoint: bool, limit_s: u64, rel: u64, rel_end: u64, base_fg: u32, base_bg: u32, base_attr: u16, cursor_in: u64) -> (u32, u32, u16, u64, u64) {
let mut cursor_s = cursor_in;
if sorted_disjoint {
while cursor_s < limit_s && (d.spans[cursor_s as usize].off as u64 + d.spans[cursor_s as usize].len as u64) <= rel {
cursor_s += 1;
}
if cursor_s >= limit_s {
(base_fg, base_bg, base_attr, rel_end, cursor_s)
} else {
let sp = d.spans[cursor_s as usize];
let a = sp.off as u64;
let b = a + sp.len as u64;
if rel < a {
(base_fg, base_bg, base_attr, if a < rel_end {
a
} else {
rel_end
}, cursor_s)
} else {
let fg = if sp.fg != 0 {
sp.fg
} else {
base_fg
};
let bg = if sp.bg != 0 {
sp.bg
} else {
base_bg
};
let attr = if cursor_s < d.span_attr.len() as u64 {
base_attr | d.span_attr[cursor_s as usize]
} else {
base_attr
};
(fg, bg, attr, if b < rel_end {
b
} else {
rel_end
}, cursor_s)
}
}
} else {
let run_n = sc.run_start.len() as u64;
while cursor_s < run_n && sc.run_end[cursor_s as usize] <= rel {
cursor_s += 1;
}
if cursor_s >= run_n {
(base_fg, base_bg, base_attr, rel_end, cursor_s)
} else {
let r_start = sc.run_start[cursor_s as usize];
let r_end = sc.run_end[cursor_s as usize];
if rel < r_start {
(base_fg, base_bg, base_attr, if r_start < rel_end {
r_start
} else {
rel_end
}, cursor_s)
} else {
(sc.run_fg[cursor_s as usize], sc.run_bg[cursor_s as usize], sc.run_attr[cursor_s as usize], if r_end < rel_end {
r_end
} else {
rel_end
}, cursor_s)
}
}
}
}

/// Draws `d.text[from..to]` with horizontal scrolling and inline `RichSpan` overlays, returning
/// the advanced cursor over `d.spans` (when `sorted_disjoint` holds, zero-alloc) or `sc`'s
/// flattened sweep-line runs (when spans overlap or are unsorted).
pub(crate) fn put_scrolled_spans(g: &mut heme_terminal::Grid, d: &Decl, sc: &PaintScratch, spec: &ScrolledSpanSpec) -> u64 {
if spec.y < 0 || spec.max_cols == 0 || spec.to <= spec.from {
return spec.cursor_in;
}
let (mut i, skipped, prev_i) = paint_skip_cols(&d.text, spec.from, spec.to, spec.skip_cols, g.width_method);
let lead = if skipped > spec.skip_cols {
skipped - spec.skip_cols
} else {
0
};
let pad = if lead > spec.max_cols {
spec.max_cols
} else {
lead
};
let rel_end = spec.to - spec.base_off;
let mut cursor_s = spec.cursor_in;
if pad > 0 {
let (pfg, pbg, pattr, _prel, c_pad) = span_at(d, sc, spec.sorted_disjoint, spec.limit_s, prev_i - spec.base_off, rel_end, spec.base_fg, spec.base_bg, spec.base_attr, cursor_s);
cursor_s = c_pad;
let pad_ts = raw_to_term_style(pfg, pbg, pattr);
for p in 0..pad {
let px = spec.x + p as i64;
if px >= 0 {
heme_terminal::put_char(g, px as u64, spec.y as u64, rt::text::Char(32), pad_ts);
}
}
}
let wm = g.width_method;
let mut cur_x = spec.x + pad as i64;
let mut rem_cols = spec.max_cols - pad;
let mut cl_end = 0u64;
while i < spec.to && rem_cols > 0 {
let (p_start, p_end, p_w, p_next, p_cl) = next_draw_piece(&d.text, i, spec.to, cl_end, wm);
cl_end = p_cl;
if p_end <= p_start {
break;
}
let (sfg, sbg, sattr, next_rel, c_next) = span_at(d, sc, spec.sorted_disjoint, spec.limit_s, p_start - spec.base_off, rel_end, spec.base_fg, spec.base_bg, spec.base_attr, cursor_s);
cursor_s = c_next;
let want_end = if next_rel < rel_end {
spec.base_off + next_rel
} else {
spec.to
};
let mut run_end = p_end;
let mut run_w = p_w;
let mut scan = p_next;
while scan < spec.to && run_end < want_end {
let (ns, ne, nw, nn, ncl) = next_draw_piece(&d.text, scan, spec.to, cl_end, wm);
cl_end = ncl;
if ne <= ns {
scan = spec.to;
break;
}
if ns >= want_end {
scan = ns;
break;
}
run_end = ne;
run_w += nw;
scan = nn;
}
let ts = raw_to_term_style(sfg, sbg, sattr);
let end_x = put_range(g, cur_x, spec.y, rem_cols, &d.text, p_start, run_end, ts);
let used = if end_x > cur_x {
(end_x - cur_x) as u64
} else {
0
};
if used < run_w || used >= rem_cols {
break;
}
rem_cols -= used;
cur_x = end_x;
i = scan;
}
cursor_s
}

/// Yields the next non-empty drawable piece `(p_start, p_end, p_width, next_p, cl_end)` in
/// `s[from..to]` via `terminal.next_cluster_piece`, skipping empty ZWJ/separator gaps so `Wcwidth` and
/// `NoZwj` style boundaries match horizontal scrolling while `Unicode`/`UnicodeWide` keep clusters intact.
pub(crate) fn next_draw_piece(s: &str, from: u64, to: u64, cl_end_in: u64, wm: heme_ui_tokens::WidthMethod) -> (u64, u64, u64, u64, u64) {
let mut p = from;
let mut cl_end = cl_end_in;
while p < to {
if p >= cl_end {
let cl = rt::text::cluster_in(s, p, to);
if cl.end <= p {
return (to, to, 0, to, to);
}
cl_end = cl.end;
}
let (ps, pe, pw, np) = heme_terminal::next_cluster_piece(s, p, cl_end, wm);
if np <= p {
p = cl_end;
} else if pe > ps {
return (ps, pe, pw, np, cl_end);
} else {
p = np;
}
}
(to, to, 0, to, to)
}
