//! `pkg/tui/engine/text.blood`.
use crate::*;

/// Horizontal alignment inset for `drawn_w` cells inside `inner_w` cells.
pub(crate) fn align_offset(st: TuiStyle, inner_w: u64, drawn_w: u64) -> u64 {
if (st.flags & SFLAG_TEXT_CENTER) != 0 {
if inner_w > drawn_w {
(inner_w - drawn_w) / 2
} else {
0
}
} else if (st.flags & SFLAG_TEXT_RIGHT) != 0 {
inner_w.saturating_sub(drawn_w)
} else {
0
}
}

/// Scans printable ASCII bytes (`0x20..=0x7e`) in `bytes[pos..se]` (clamped to `lim`).
/// Leaves a trailing printable ASCII byte right before a non-ASCII byte (`>= 0x80`) inside `lim`
/// to `cluster_bounded` so combining marks (e.g. `a\u0301`) stay attached across or within spans.
pub fn ascii_run_end(bytes: &[u8], pos: u64, se: u64, lim: u64) -> u64 {
let cap = if lim > bytes.len() as u64 {
bytes.len() as u64
} else {
lim
};
let end = if se > cap {
cap
} else {
se
};
let mut i = pos;
if end >= 32 {
let lo = U8x32::splat(0x20);
let hi = U8x32::splat(0x7f);
let lim32 = end.wrapping_sub(32);
while i <= lim32 {
let v = U8x32::load(bytes, i as usize);
let bad = v.lt(lo).bitmask() | v.ge(hi).bitmask();
if bad != 0 {
i = i.wrapping_add((bad as u64).trailing_zeros() as u64);
break;
}
i = i.wrapping_add(32);
}
}
while i < end {
let b = bytes[i as usize];
if b < 0x20 || b > 0x7e {
break;
}
i = i.wrapping_add(1);
}
if i > pos && i < cap && bytes[i as usize] >= 0x80 {
i = i.wrapping_sub(1);
}
i
}

pub(crate) fn needs_align(st: TuiStyle) -> bool {
(st.flags & (SFLAG_TEXT_CENTER | SFLAG_TEXT_RIGHT)) != 0
}

pub(crate) fn trim_line(s: &str, from_raw: u64, to_raw: u64, inner_w: u64, cut: heme_ui_tokens::Cut, wm: heme_ui_tokens::WidthMethod) -> (heme_ui_tokens::Trim, bool) {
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
let bytes = s.as_bytes();
if to - from <= inner_w && tui_is_printable_ascii(bytes, from, to) {
(heme_ui_tokens::Trim { head: to, tail: to, dots: false }, true)
} else {
(heme_ui_tokens::trim_with(s, from, to, inner_w, cut, wm), false)
}
}

/// Paints a single unwrapped line `s[from..to]` trimmed with `st.cut()` and aligned by
/// `SFLAG_TEXT_CENTER` / `SFLAG_TEXT_RIGHT` inside `inner_w` cells.
pub(crate) fn paint_line(g: &mut heme_terminal::Grid, s: &str, from: u64, to: u64, st: TuiStyle, ts: heme_terminal::Style, ix: i64, ry: i64, inner_w: u64) {
if ry < 0 || inner_w == 0 {} else {
let wm = g.width_method;
let (tr, ascii_fit) = trim_line(s, from, to, inner_w, st.cut(), wm);
let off_x = if needs_align(st) {
let head_w = if ascii_fit {
tr.head - from
} else {
heme_ui_tokens::str_width_range_with(s, from, tr.head, wm, 0)
};
let dots_w = if tr.dots {
1u64
} else {
0
};
let tail_w = if tr.dots {
heme_ui_tokens::str_width_range_with(s, tr.tail, to, wm, 0)
} else {
0
};
align_offset(st, inner_w, head_w + dots_w + tail_w)
} else {
0
};
let x0 = ix + off_x as i64;
let rem = inner_w.saturating_sub(off_x);
let right_edge = x0 + rem as i64;
let x1 = put_range(g, x0, ry, rem, s, from, tr.head, ts);
if tr.dots {
if x1 >= 0 && x1 < right_edge {
heme_terminal::put_char(g, x1 as u64, ry as u64, rt::text::Char(0x2026), ts);
}
let tail_x = x1 + 1;
if tr.tail < to && tail_x < right_edge {
let avail = (right_edge - tail_x) as u64;
let _ = put_range(g, tail_x, ry, avail, s, tr.tail, to, ts);
}
}
}
}

pub(crate) fn text_low_sel_attr(theme: &Theme, selected: bool) -> u16 {
if selected && theme.selected.is_default() && (theme.depth == ColorDepth::Mono || theme.depth == ColorDepth::C16) {
heme_ui_tokens::ATTR_BOLD | heme_ui_tokens::ATTR_REVERSE
} else {
0
}
}

pub(crate) fn paint_text(d: &Decl, theme: &Theme, g: &mut heme_terminal::Grid, idx: u64, st: TuiStyle, eff_bg: u32, ix: i64, iy: i64, inner_w: u64, inner_h: u64) {
let off = d.text_off[idx as usize] as u64;
let end0 = off + d.text_len[idx as usize] as u64;
let end = if end0 > d.text.len() as u64 {
d.text.len() as u64
} else {
end0
};
if off >= end || inner_w == 0 || inner_h == 0 {
return;
}
let clip = heme_terminal::clip_rect(g);
if clip.is_empty() {
return;
}
let clip_top = clip.y as i64;
let rows_i = g.rows as i64;
let clip_bot = (clip.bottom() as i64).min(rows_i);
let fg = if st.fg != 0 {
st.fg
} else {
theme.text.foreground.raw()
};
let ts = raw_to_term_style(fg, eff_bg, st.attr);
if (st.flags & SFLAG_WRAP) != 0 {
let mut pos = off;
let mut row_i = 0u64;
while pos < end && row_i < inner_h && (iy + row_i as i64) < clip_bot {
let (content_end, para_end) = line_bounds(&d.text, pos, end);
let mut cursor = pos;
let mut more = true;
while more && row_i < inner_h && (iy + row_i as i64) < clip_bot {
let ry = iy + row_i as i64;
if cursor == content_end {
row_i += 1;
more = false;
} else {
let lb = heme_ui_tokens::wrap_break_with(&d.text, cursor, content_end, inner_w, g.width_method);
if ry >= clip_top {
let off_x = if needs_align(st) {
let bytes = d.text.as_bytes();
let drawn_w = if tui_is_printable_ascii(bytes, cursor, lb.end) {
lb.end - cursor
} else {
heme_ui_tokens::str_width_range_with(&d.text, cursor, lb.end, g.width_method, 0)
};
align_offset(st, inner_w, drawn_w)
} else {
0
};
let rem_w = inner_w.saturating_sub(off_x);
let _ = put_range(g, ix + off_x as i64, ry, rem_w, &d.text, cursor, lb.end, ts);
}
row_i += 1;
if lb.next >= content_end || lb.next <= cursor {
more = false;
} else {
cursor = lb.next;
}
}
}
if para_end < end {
pos = para_end + 1;
} else {
pos = end;
}
}
} else {
let mut cur = off;
let mut row_i = 0u64;
while cur <= end && row_i < inner_h && (iy + row_i as i64) < clip_bot {
let (le, nl) = line_bounds(&d.text, cur, end);
let ry = iy + row_i as i64;
if ry >= clip_top {
paint_line(g, &d.text, cur, le, st, ts, ix, ry, inner_w);
}
row_i += 1;
if nl < end {
cur = nl + 1;
} else {
cur = end + 1;
}
}
}
}

pub(crate) fn rich_span_style(d: &Decl, k: u64, base_fg: u32, eff_bg: u32, base_attr: u16) -> heme_terminal::Style {
let sp = d.spans[k as usize];
let sfg = if sp.fg != 0 {
sp.fg
} else {
base_fg
};
let sbg = if sp.bg != 0 {
sp.bg
} else {
eff_bg
};
let sat = if k < d.span_attr.len() as u64 {
base_attr | d.span_attr[k as usize]
} else {
base_attr
};
raw_to_term_style(sfg, sbg, sat)
}

pub(crate) fn rich_style_at(d: &Decl, sk0: u64, span_end: u64, base_fg: u32, eff_bg: u32, base_attr: u16, pos: u64) -> (heme_terminal::Style, u64) {
let start_k = if sk0 < span_end {
sk0
} else {
span_end - 1
};
let mut last_k = start_k;
for k in start_k..span_end {
let sp = d.spans[k as usize];
let so = sp.off as u64;
let se = so + sp.len as u64;
if pos >= so && pos < se {
return (rich_span_style(d, k, base_fg, eff_bg, base_attr), k);
}
if se <= pos {
last_k = k;
}
}
(rich_span_style(d, last_k, base_fg, eff_bg, base_attr), last_k)
}

pub(crate) fn rich_span_link_range(d: &Decl, k: u64) -> (u64, u64) {
let mut lo = 0u64;
let mut hi = d.span_links.len() as u64;
while lo < hi {
let mid = lo + (hi - lo) / 2;
let entry = d.span_links[mid as usize];
let es = entry.span as u64;
if es < k {
lo = mid + 1;
} else if es > k {
hi = mid;
} else {
let total = d.link_text.len() as u64;
let off = entry.off as u64;
let off_cl = if off > total {
total
} else {
off
};
let len = entry.len as u64;
let end_cl = if len > total - off_cl {
total
} else {
off_cl + len
};
return (off_cl, end_cl);
}
}
(0, 0)
}

/// Single-entry cache of the resolved OSC 8 slot for the current span within one `paint_rich`
/// call (`span == std.u64.MAX` when empty). Tracks `link_gen` so a `Grid.links` rollover
/// invalidates the cached slot; `slot == 0` also caches unlinked or sanitized-empty spans.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RichLinkCache {
pub(crate) span: u64,
pub(crate) slot: u64,
pub(crate) link_gen: u64,
}

pub(crate) fn stamp_rich_link(d: &Decl, g: &mut heme_terminal::Grid, cache: &mut RichLinkCache, k: u64, x0: i64, x1: i64, ry: i64) {
if d.span_links.is_empty() || x1 <= x0 || x1 <= 0 {
return;
}
let w = (x1 - x0) as u64;
let clip = heme_terminal::clip_rect(g);
if !has_visible_area(x0, ry, w, 1, clip, g.cols, g.rows) {
return;
}
let vis = shifted_clip(x0, ry, w, 1, clip);
if vis.is_empty() {
return;
}
let slot = if cache.span == k && cache.link_gen == heme_terminal::link_generation(g) {
cache.slot
} else {
let (lo, hi) = rich_span_link_range(d, k);
let resolved = if lo < hi {
heme_terminal::link_slot(g, &d.link_text[lo as usize..hi as usize])
} else {
0
};
cache.span = k;
cache.slot = resolved;
cache.link_gen = heme_terminal::link_generation(g);
resolved
};
if slot != 0 {
heme_terminal::set_link(g, vis.x as u64, vis.y as u64, vis.w as u64, slot);
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RichSpanRun {
pub(crate) sk0: u64,
pub(crate) span_end: u64,
pub(crate) base_fg: u32,
pub(crate) eff_bg: u32,
pub(crate) base_attr: u16,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RichLineRect {
pub(crate) x: i64,
pub(crate) ry: i64,
pub(crate) w: u64,
pub(crate) lo: u64,
pub(crate) hi: u64,
}

pub(crate) fn put_rich_range(d: &Decl, g: &mut heme_terminal::Grid, cache: &mut RichLinkCache, run: RichSpanRun, rect: RichLineRect) -> (i64, u64) {
if rect.lo >= rect.hi || rect.w == 0 {
return (rect.x, run.sk0);
}
let lim = if rect.hi > d.text.len() as u64 {
d.text.len() as u64
} else {
rect.hi
};
let bytes = d.text.as_bytes();
let right_limit = rect.x + rect.w as i64;
let mut x = rect.x;
let mut pos = rect.lo;
let mut sk = run.sk0;
while pos < lim && x < right_limit {
while sk < run.span_end {
let sp0 = d.spans[sk as usize];
let so0 = if sp0.off as u64 > d.text.len() as u64 {
d.text.len() as u64
} else {
sp0.off as u64
};
let sl0 = sp0.len as u64;
let se0 = if sl0 > d.text.len() as u64 - so0 {
d.text.len() as u64
} else {
so0 + sl0
};
if se0 > pos {
break;
}
sk += 1;
}
if sk >= run.span_end {
break;
}
let sp = d.spans[sk as usize];
let so_cl = if sp.off as u64 > d.text.len() as u64 {
d.text.len() as u64
} else {
sp.off as u64
};
if so_cl >= lim {
break;
}
if pos < so_cl {
pos = so_cl;
continue;
}
let sl = sp.len as u64;
let se_raw = if sl > d.text.len() as u64 - so_cl {
d.text.len() as u64
} else {
so_cl + sl
};
let se = if se_raw > lim {
lim
} else {
se_raw
};
let mut run_end = ascii_run_end(bytes, pos, se, lim);
let ascii_run = run_end > pos;
if !ascii_run {
let c0 = rt::text::cluster_bounded(&d.text, pos, lim);
if c0.end <= pos {
break;
}
run_end = c0.end;
// Batch whole clusters staying inside `se`; if a cluster crosses a span boundary, keep it
// intact under the style of its starting byte `pos`.
while run_end < se {
let rb = bytes[run_end as usize];
if rb >= 0x20 && rb <= 0x7e && (run_end + 1 >= lim || bytes[(run_end + 1) as usize] < 0x80) {
break;
}
let cn = rt::text::cluster_bounded(&d.text, run_end, lim);
if cn.end <= run_end || cn.end > se {
break;
}
run_end = cn.end;
}
}
let sts = rich_span_style(d, sk, run.base_fg, run.eff_bg, run.base_attr);
let avail = (right_limit - x) as u64;
let draw_end = if ascii_run && run_end - pos > avail {
pos + avail
} else {
run_end
};
let nx = put_range(g, x, rect.ry, avail, &d.text, pos, draw_end, sts);
if nx > x {
stamp_rich_link(d, g, cache, sk, x, nx, rect.ry);
}
let want_w = if ascii_run {
run_end - pos
} else {
heme_ui_tokens::str_width_range_with(&d.text, pos, run_end, g.width_method, 0)
};
let drew_w = if nx > x {
(nx - x) as u64
} else {
0
};
if nx > x {
x = nx;
}
pos = run_end;
if want_w > drew_w {
break;
}
}
(x, sk)
}

pub(crate) fn paint_rich_line(d: &Decl, g: &mut heme_terminal::Grid, cache: &mut RichLinkCache, run: RichSpanRun, st: TuiStyle, rect: RichLineRect, do_trim: bool) -> u64 {
if rect.ry < 0 || rect.w == 0 || rect.lo >= rect.hi {
return run.sk0;
}
let wm = g.width_method;
let from = rect.lo;
let to_c = if rect.hi > d.text.len() as u64 {
d.text.len() as u64
} else {
rect.hi
};
let (tr, ascii_fit) = if do_trim {
trim_line(&d.text, from, to_c, rect.w, st.cut(), wm)
} else {
(heme_ui_tokens::Trim { head: to_c, tail: to_c, dots: false }, false)
};
let off_x = if needs_align(st) {
let bytes = d.text.as_bytes();
let head_w = if ascii_fit || tui_is_printable_ascii(bytes, from, tr.head) {
tr.head - from
} else {
heme_ui_tokens::str_width_range_with(&d.text, from, tr.head, wm, 0)
};
let dots_w = if tr.dots {
1u64
} else {
0
};
let tail_w = if tr.dots {
heme_ui_tokens::str_width_range_with(&d.text, tr.tail, to_c, wm, 0)
} else {
0
};
align_offset(st, rect.w, head_w + dots_w + tail_w)
} else {
0
};
let x0 = rect.x + off_x as i64;
let rem = rect.w.saturating_sub(off_x);
let right_edge = x0 + rem as i64;
let (x1, sk1) = put_rich_range(d, g, cache, run, RichLineRect { x: x0, ry: rect.ry, w: rem, lo: from, hi: tr.head });
let mut sk = sk1;
if tr.dots {
if x1 >= 0 && x1 < right_edge {
let dot_pos = if tr.head > from {
if tr.head < to_c {
tr.head
} else {
to_c - 1
}
} else if tr.tail < to_c {
tr.tail
} else {
from
};
let (dts, sk_dot) = rich_style_at(d, sk, run.span_end, run.base_fg, run.eff_bg, run.base_attr, dot_pos);
sk = sk_dot;
heme_terminal::put_char(g, x1 as u64, rect.ry as u64, rt::text::Char(0x2026), dts);
stamp_rich_link(d, g, cache, sk_dot, x1, x1 + 1, rect.ry);
}
let tail_x = x1 + 1;
if tr.tail < to_c && tail_x < right_edge {
let avail = (right_edge - tail_x) as u64;
let (_x2, sk2) = put_rich_range(d, g, cache, RichSpanRun { sk0: sk, span_end: run.span_end, base_fg: run.base_fg, eff_bg: run.eff_bg, base_attr: run.base_attr }, RichLineRect { x: tail_x, ry: rect.ry, w: avail, lo: tr.tail, hi: to_c });
sk = sk2;
}
}
sk
}

pub(crate) fn paint_rich(d: &Decl, theme: &Theme, g: &mut heme_terminal::Grid, idx: u64, st: TuiStyle, eff_bg: u32, ix: i64, iy: i64, inner_w: u64, inner_h: u64) {
let (span_start, span_end) = span_range(d, idx);
if span_start >= span_end || inner_w == 0 || inner_h == 0 {
return;
}
let clip = heme_terminal::clip_rect(g);
if clip.is_empty() {
return;
}
let clip_top = clip.y as i64;
let rows_i = g.rows as i64;
let clip_bot = (clip.bottom() as i64).min(rows_i);
let base_fg = if st.fg != 0 {
st.fg
} else {
theme.text.foreground.raw()
};
let mut link_cache = RichLinkCache { span: u64::MAX, slot: 0, link_gen: 0 };
let (contig, off, end) = tui_rich_text_span(d, idx);
if contig {
if off >= end {
return;
}
if (st.flags & SFLAG_WRAP) != 0 {
let mut pos = off;
let mut row_i = 0u64;
let mut sk = span_start;
while pos < end && row_i < inner_h && (iy + row_i as i64) < clip_bot {
let (content_end, para_end) = line_bounds(&d.text, pos, end);
let mut cursor = pos;
let mut more = true;
while more && row_i < inner_h && (iy + row_i as i64) < clip_bot {
let ry = iy + row_i as i64;
if cursor == content_end {
row_i += 1;
more = false;
} else {
let lb = heme_ui_tokens::wrap_break_with(&d.text, cursor, content_end, inner_w, g.width_method);
if ry >= clip_top {
sk = paint_rich_line(d, g, &mut link_cache, RichSpanRun { sk0: sk, span_end, base_fg, eff_bg, base_attr: st.attr }, st, RichLineRect { x: ix, ry, w: inner_w, lo: cursor, hi: lb.end }, false);
}
row_i += 1;
if lb.next >= content_end || lb.next <= cursor {
more = false;
} else {
cursor = lb.next;
}
}
}
pos = if para_end < end {
para_end + 1
} else {
end
};
}
} else {
let mut cur = off;
let mut row_i = 0u64;
let mut sk = span_start;
while cur <= end && row_i < inner_h && (iy + row_i as i64) < clip_bot {
let (le, nl) = line_bounds(&d.text, cur, end);
let ry = iy + row_i as i64;
if ry >= clip_top {
sk = paint_rich_line(d, g, &mut link_cache, RichSpanRun { sk0: sk, span_end, base_fg, eff_bg, base_attr: st.attr }, st, RichLineRect { x: ix, ry, w: inner_w, lo: cur, hi: le }, true);
}
row_i += 1;
cur = if nl < end {
nl + 1
} else {
end + 1
};
}
}
return;
}
if iy < clip_top || iy >= clip_bot {
return;
}
let bytes = d.text.as_bytes();
let off_x = if needs_align(st) {
let mut total_w = 0u64;
for k in span_start..span_end {
let sp = d.spans[k as usize];
let so = sp.off as u64;
let so_cl = if so > d.text.len() as u64 {
d.text.len() as u64
} else {
so
};
let sl = sp.len as u64;
let se_cl = if sl > d.text.len() as u64 - so_cl {
d.text.len() as u64
} else {
so_cl + sl
};
if so_cl < se_cl {
total_w = total_w + (if tui_is_printable_ascii(bytes, so_cl, se_cl) {
se_cl - so_cl
} else {
heme_ui_tokens::str_width_range_with(&d.text, so_cl, se_cl, g.width_method, 0)
});
}
}
align_offset(st, inner_w, total_w)
} else {
0
};
let mut x = ix + off_x as i64;
let right_limit = ix + inner_w as i64;
for k in span_start..span_end {
if x >= right_limit {
break;
}
let sp = d.spans[k as usize];
let so = sp.off as u64;
let so_cl = if so > d.text.len() as u64 {
d.text.len() as u64
} else {
so
};
let sl = sp.len as u64;
let se_cl = if sl > d.text.len() as u64 - so_cl {
d.text.len() as u64
} else {
so_cl + sl
};
let sts = rich_span_style(d, k, base_fg, eff_bg, st.attr);
let avail = (right_limit - x) as u64;
let ascii_sp = so_cl < se_cl && tui_is_printable_ascii(bytes, so_cl, se_cl);
let draw_end = if ascii_sp && se_cl - so_cl > avail {
so_cl + avail
} else {
se_cl
};
let nx = put_range(g, x, iy, avail, &d.text, so_cl, draw_end, sts);
if nx > x {
stamp_rich_link(d, g, &mut link_cache, k, x, nx, iy);
}
let want_w = if ascii_sp {
se_cl - so_cl
} else if so_cl < se_cl {
heme_ui_tokens::str_width_range_with(&d.text, so_cl, se_cl, g.width_method, 0)
} else {
0
};
let drew_w = if nx > x {
(nx - x) as u64
} else {
0
};
if nx > x {
x = nx;
}
if want_w > drew_w {
break;
}
}
}
