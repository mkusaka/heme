//! `pkg/tui/engine/place.blood`.
use crate::*;

pub(crate) fn place_stack(d: &Decl, l: &mut Laid, i: u64, in_x: i64, in_y: i64, in_w: u64, in_h: u64, horizontal: bool, depth: u64) {
let st = d.style[i as usize];
let align = st.cross_align();
let justify = st.justify();
let gap = st.gap as u64;
let inner_main = if horizontal {
in_w
} else {
in_h
};
let inner_cross = if horizontal {
in_h
} else {
in_w
};
let origin_main = if horizontal {
in_x
} else {
in_y
};
let origin_cross = if horizontal {
in_y
} else {
in_x
};
let first = d.first_child[i as usize];
let (count, gap_eff, gaps_eff, total_main) = solve_main_axis(d, l, first, inner_main, inner_cross, gap, align, horizontal, depth + 1);
let extra_space = inner_main.saturating_sub(total_main);
let is_around = justify == JUSTIFY_AROUND && count > 0;
let start_off = if justify == JUSTIFY_CENTER {
extra_space / 2
} else if justify == JUSTIFY_END {
extra_space
} else {
0
};
let extra_gap = if justify == JUSTIFY_BETWEEN && count > 1 {
extra_space / (count - 1)
} else {
0
};
let extra_gap_rem = if justify == JUSTIFY_BETWEEN && count > 1 {
extra_space % (count - 1)
} else {
0
};
let mut pos = origin_main + start_off as i64;
let mut max_cross = 0u64;
let mut sum_main = 0u64;
let mut child_idx = 0u64;
if first != NO_NODE {
let mut c = first;
loop {
let cu = c as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let ms = l.main_sz[cu as usize];
let pref_cross = if horizontal && matches!(d.h[cu as usize], Sizing::Hug) && !(align == ALIGN_STRETCH && is_container(d.kind[cu as usize])) {
height_for_width(d, l, cu, ms, depth + 1)
} else if horizontal {
l.pref_h[cu as usize] as u64
} else if matches!(d.w[cu as usize], Sizing::Hug) && has_w_dep_h(l, cu) && !(align == ALIGN_STRETCH && is_container(d.kind[cu as usize])) {
width_for_height(d, l, cu, ms, depth + 1)
} else {
l.pref_w[cu as usize] as u64
};
let (cross_pos, cross_size) = cross_span_with_pref(d, cu, pref_cross, inner_cross, origin_cross, align, horizontal, true);
let child_pos = if is_around {
let raw_off = (extra_space * (2 * child_idx + 1) + count) / (2 * count);
let around_off = if raw_off > extra_space {
extra_space
} else {
raw_off
};
pos + around_off as i64
} else {
pos
};
if horizontal {
layout_place(d, l, cu, child_pos, cross_pos, ms, cross_size, depth + 1);
} else {
layout_place(d, l, cu, cross_pos, child_pos, cross_size, ms, depth + 1);
}
if cross_size > max_cross {
max_cross = cross_size;
}
sum_main += ms;
let bonus = if child_idx < extra_gap_rem {
1u64
} else {
0
};
pos = pos + (ms + gap_eff + extra_gap + bonus) as i64;
child_idx += 1;
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
c = nx;
}
}
}
let content_main = sum_main + gaps_eff;
if horizontal {
l.content_w[i as usize] = content_main;
l.content_h[i as usize] = max_cross;
} else {
l.content_w[i as usize] = max_cross;
l.content_h[i as usize] = content_main;
}
}

/// Whether `Scroll` node `i` is explicitly constrained in height rather than deriving it from content.
pub(crate) fn scroll_has_definite_h(d: &Decl, i: u64) -> bool {
!matches!(d.h[i as usize], Sizing::Hug)
}

/// Shared height rule for one child of a `Scroll` across intrinsic measurement, scrollbar probing,
/// and placement: relative heights (`Fill`/`Percent`) resolve against `inner_h` only when `definite_h`
/// is true, and otherwise use intrinsic `pref_h`.
pub(crate) fn scroll_child_h(d: &Decl, l: &mut Laid, cu: u64, cross_w: u64, inner_h: u64, definite_h: bool, depth: u64) -> u64 {
let h_raw = match d.h[cu as usize] {
Sizing::Fixed(cells) => cells as u64,
Sizing::Percent(percent) => if definite_h {
(inner_h * percent as u64) / 100
} else {
l.pref_h[cu as usize] as u64
},
Sizing::Fill | Sizing::FillWeight(_) => if definite_h {
inner_h
} else {
l.pref_h[cu as usize] as u64
},
Sizing::Hug => height_for_width(d, l, cu, cross_w, depth + 1),
};
clamp_axis(h_raw, d.min_h[cu as usize] as u64, d.max_h[cu as usize] as u64)
}

/// Non-placing vertical extent of `Scroll` node `i` at `avail_w` using unclamped logical cross widths.
/// Delegates child heights to `scroll_child_h` with `definite_h`. When `stop_on_overflow` is
/// true, returns early once the accumulated height exceeds `inner_h` (for scrollbar reservation).
pub(crate) fn scroll_measure_h(d: &Decl, l: &mut Laid, i: u64, avail_w: u64, inner_h: u64, definite_h: bool, stop_on_overflow: bool, depth: u64) -> u64 {
let st = d.style[i as usize];
let align = st.cross_align();
let gap = st.gap as u64;
let mut sum_h = 0u64;
let mut count = 0u64;
let first = d.first_child[i as usize];
if first != NO_NODE {
let mut c = first;
loop {
let cu = c as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let (_cx, cross_w) = cross_span_opt(d, l, cu, avail_w, 0, align, false, false);
let h_sz = scroll_child_h(d, l, cu, cross_w, inner_h, definite_h, depth);
sum_h += h_sz;
count += 1;
if stop_on_overflow {
let gaps_so_far = if count > 1 {
gap * (count - 1)
} else {
0
};
if sum_h + gaps_so_far > inner_h {
return sum_h + gaps_so_far;
}
}
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
c = nx;
}
}
}
let gaps = if count > 1 {
gap * (count - 1)
} else {
0
};
sum_h + gaps
}

/// Whether `Scroll` node `i` reserves a vertical scrollbar column inside `inner_w x inner_h`.
/// Shared between intrinsic auto-width measurement and `place_scroll`.
pub(crate) fn scroll_needs_bar(d: &Decl, l: &mut Laid, i: u64, inner_w: u64, inner_h: u64, definite_h: bool, depth: u64) -> bool {
if inner_w == 0 || inner_h == 0 || !scroll_bar_enabled(d, i) {
return false;
}
let est_h = scroll_measure_h(d, l, i, inner_w, inner_h, definite_h, true, depth);
if est_h > inner_h {
// Only reserve the scrollbar column when narrowing still leaves overflow; otherwise
// a 1-cell wrapped child collapses to 0 height and neither content nor bar paints.
scroll_measure_h(d, l, i, inner_w - 1, inner_h, definite_h, true, depth) > inner_h
} else {
false
}
}

/// Returns `1` when `Scroll` node `i` (content width `maxw`, vertical chrome `ch`) requires a
/// vertical scrollbar column at allocated outer height `alloc_h`, else `0`.
pub(crate) fn scroll_bar_extra_w(d: &Decl, l: &mut Laid, i: u64, maxw: u64, alloc_h: u64, ch: u64, depth: u64) -> u64 {
if alloc_h > ch && depth < MAX_TREE_DEPTH {
let inner_h = alloc_h - ch;
let definite_h = scroll_has_definite_h(d, i);
if scroll_needs_bar(d, l, i, maxw + 1, inner_h, definite_h, depth) {
return 1;
}
}
0
}

/// Whether `Scroll` node `i`'s intrinsic width includes an active vertical scrollbar when measured
/// inside an `Auto`-width ancestor (`Auto` or default `Fill` width with scrollbar enabled).
#[inline]
pub(crate) fn scroll_w_expands(d: &Decl, i: u64) -> bool {
matches!(d.w[i as usize], Sizing::Hug | Sizing::Fill | Sizing::FillWeight(_)) && scroll_bar_enabled(d, i)
}

/// Whether node `i`'s intrinsic width can vary with its allocated outer height (contains an
/// auto- or fill-width `Scroll` with scrollbar enabled reachable without crossing a fixed `Cells` width).
#[inline]
pub(crate) fn has_w_dep_h(l: &Laid, i: u64) -> bool {
i < l.w_dep_h.len() as u64 && l.w_dep_h[i as usize] != 0
}

/// Unexpanded intrinsic width recorded before height-cap scrollbar expansion so repeated
/// `width_for_height` probes stay idempotent and never drop a required scrollbar column.
#[inline]
pub(crate) fn layout_base_pref_w(l: &Laid, i: u64) -> u64 {
if i < l.base_pref_w.len() as u64 {
l.base_pref_w[i as usize] as u64
} else {
l.pref_w[i as usize] as u64
}
}

/// Returns `(has_cap, cap_h)` when node `i` declares an explicit `Cells` height or `max_h < 65535`.
pub(crate) fn height_cap(d: &Decl, i: u64) -> (bool, u64) {
let has_cap = match d.h[i as usize] {
Sizing::Fixed(_) => true,
_ => d.max_h[i as usize] < 65535,
};
if !has_cap {
return (false, 0);
}
let cap_raw = match d.h[i as usize] {
Sizing::Fixed(cells) => cells as u64,
_ => d.max_h[i as usize] as u64,
};
(true, clamp_axis(cap_raw, d.min_h[i as usize] as u64, d.max_h[i as usize] as u64))
}

pub(crate) fn child_width_for_height(d: &Decl, l: &mut Laid, cu: u64, alloc_h: u64, depth: u64) -> u64 {
let pw = if !matches!(d.w[cu as usize], Sizing::Fixed(_)) && has_w_dep_h(l, cu) {
width_for_height(d, l, cu, alloc_h, depth + 1)
} else {
l.pref_w[cu as usize] as u64
};
clamp_axis(pw, d.min_w[cu as usize] as u64, d.max_w[cu as usize] as u64)
}

/// Intrinsic outer width of node `c` given its allocated outer height `alloc_h`, propagating
/// active vertical scrollbar widths recursively through `Box`, `Row`, `Col`, `Overlay`, and
/// `Scroll` containers (without double-counting any scrollbar column probed during `layout_measure`).
pub(crate) fn width_for_height(d: &Decl, l: &mut Laid, c: u64, alloc_h: u64, depth: u64) -> u64 {
if depth >= MAX_TREE_DEPTH || !has_w_dep_h(l, c) {
return l.pref_w[c as usize] as u64;
}
let memo_key: Option<u64> = if l.probe_on {
probe_key(true, c, alloc_h, depth)
} else {
None
};
if let Some(mk) = memo_key {
if let Some(hit) = probe_get(l, mk) {
return hit;
}
}
let was_trunc = l.probe_truncated;
l.probe_truncated = false;
let kind = d.kind[c as usize];
let stc = d.style[c as usize];
let (it, ir, ib, il) = layout_insets(d, c);
let cw = il + ir;
let ch = it + ib;
let inner_h = alloc_h.saturating_sub(ch);
let res = match kind {
NodeKind::Scroll => {
let definite_h = scroll_has_definite_h(d, c);
let mut maxw = 0u64;
let first = d.first_child[c as usize];
if first != NO_NODE {
let mut ch_i = first;
loop {
let cu = ch_i as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let h_sz = if !matches!(d.w[cu as usize], Sizing::Fixed(_)) && has_w_dep_h(l, cu) {
{ let cross_w = l.pref_w[cu as usize] as u64; scroll_child_h(d, l, cu, cross_w, inner_h, definite_h, depth) }
} else {
0
};
let pw = child_width_for_height(d, l, cu, h_sz, depth);
if pw > maxw {
maxw = pw;
}
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
ch_i = nx;
}
}
}
let extra = if scroll_w_expands(d, c) {
scroll_bar_extra_w(d, l, c, maxw, alloc_h, ch, depth)
} else {
0
};
maxw + cw + extra
},
NodeKind::Box => {
let bp = layout_base_pref_w(l, c);
let base_w = bp.saturating_sub(cw);
let mut maxw = 0u64;
let first = d.first_child[c as usize];
if first != NO_NODE {
let mut ch_i = first;
loop {
let cu = ch_i as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let oh_c = if !matches!(d.w[cu as usize], Sizing::Fixed(_)) && has_w_dep_h(l, cu) {
let ow = resolve_child_axis(d.w[cu as usize], l.pref_w[cu as usize] as u64, base_w, d.min_w[cu as usize] as u64, d.max_w[cu as usize] as u64);
let ow_c = if ow > base_w {
base_w
} else {
ow
};
let pref_h = if matches!(d.h[cu as usize], Sizing::Hug) {
height_for_width(d, l, cu, ow_c, depth + 1)
} else {
l.pref_h[cu as usize] as u64
};
let oh = resolve_child_axis(d.h[cu as usize], pref_h, inner_h, d.min_h[cu as usize] as u64, d.max_h[cu as usize] as u64);
if oh > inner_h {
inner_h
} else {
oh
}
} else {
0
};
let pw = child_width_for_height(d, l, cu, oh_c, depth);
if pw > maxw {
maxw = pw;
}
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
ch_i = nx;
}
}
}
maxw + cw
},
NodeKind::Row => {
let align = stc.cross_align();
let gap = stc.gap as u64;
let first = d.first_child[c as usize];
let mut needs_widths = false;
if inner_h > 0 && depth + 1 < MAX_TREE_DEPTH {
let mut check_i = first;
while check_i != NO_NODE {
let cu = check_i as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) && !matches!(d.w[cu as usize], Sizing::Fixed(_)) && has_w_dep_h(l, cu) && row_child_uses_wrapped_h(d, cu, align) {
needs_widths = true;
break;
}
check_i = d.next_sibling[cu as usize];
}
}
if needs_widths {
let bp = layout_base_pref_w(l, c);
let base_w = bp.saturating_sub(cw);
let _ = solve_main_axis(d, l, first, base_w, 0, gap, align, true, depth + 1);
}
let mut sumw = 0u64;
let mut cnt = 0u64;
if first != NO_NODE {
let mut ch_i = first;
loop {
let cu = ch_i as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let child_h = if inner_h > 0 && !matches!(d.w[cu as usize], Sizing::Fixed(_)) && has_w_dep_h(l, cu) {
let probe_w = if needs_widths {
l.main_sz[cu as usize]
} else {
0
};
row_child_height(d, l, cu, probe_w, inner_h, align, depth + 1)
} else {
0
};
let pw = child_width_for_height(d, l, cu, child_h, depth);
sumw += pw;
cnt += 1;
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
ch_i = nx;
}
}
}
let gaps = if cnt > 1 {
gap * (cnt - 1)
} else {
0
};
sumw + gaps + cw
},
NodeKind::Col | NodeKind::Overlay => {
let first = d.first_child[c as usize];
if first == NO_NODE {
l.probe_truncated = was_trunc;
return l.pref_w[c as usize] as u64;
}
let bp = layout_base_pref_w(l, c);
let base_w = bp.saturating_sub(cw);
let _ = solve_main_axis(d, l, first, inner_h, base_w, stc.gap as u64, stc.cross_align(), false, depth + 1);
let mut maxw = 0u64;
let mut ch_i = first;
while ch_i != NO_NODE {
let cu = ch_i as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let child_h = l.main_sz[cu as usize];
let pw = child_width_for_height(d, l, cu, child_h, depth);
if pw > maxw {
maxw = pw;
}
}
ch_i = d.next_sibling[cu as usize];
}
maxw + cw
},
_ => l.pref_w[c as usize] as u64,
};
let truncated = l.probe_truncated;
if l.probe_on && !truncated {
if let Some(mk) = memo_key {
probe_put(l, mk, res);
}
}
l.probe_truncated = was_trunc || truncated;
res
}

/// Places a `Scroll` node's children like a vertical stack, unshifted and never shrunk to fit;
/// `content_h` records the full scrollable height including gaps.
pub(crate) fn place_scroll_pass(d: &Decl, l: &mut Laid, i: u64, in_x: i64, in_y: i64, avail_w: u64, inner_h: u64, definite_h: bool, depth: u64) {
let st = d.style[i as usize];
let align = st.cross_align();
let gap = st.gap as u64;
let mut pos = in_y;
let mut max_w = 0u64;
let mut sum_h = 0u64;
let mut count = 0u64;
let first = d.first_child[i as usize];
if first != NO_NODE {
let mut c = first;
loop {
let cu = c as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let (cross_x0, cross_w0) = cross_span_opt(d, l, cu, avail_w, in_x, align, false, false);
let h_sz = scroll_child_h(d, l, cu, cross_w0, inner_h, definite_h, depth);
let (cross_x, cross_w) = if matches!(d.w[cu as usize], Sizing::Hug) && has_w_dep_h(l, cu) && !(align == ALIGN_STRETCH && is_container(d.kind[cu as usize])) {
let pref_w = width_for_height(d, l, cu, h_sz, depth + 1);
cross_span_with_pref(d, cu, pref_w, avail_w, in_x, align, false, false)
} else {
(cross_x0, cross_w0)
};
layout_place(d, l, cu, cross_x, pos, cross_w, h_sz, depth + 1);
if cross_w > max_w {
max_w = cross_w;
}
sum_h += h_sz;
count += 1;
pos = pos + (h_sz + gap) as i64;
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
c = nx;
}
}
}
let gaps = if count > 1 {
gap * (count - 1)
} else {
0
};
let content_h = sum_h + gaps;
l.content_w[i as usize] = max_w;
l.content_h[i as usize] = content_h;
let justify = st.justify();
if justify != JUSTIFY_START && count > 0 && inner_h > content_h {
let extra_space = inner_h - content_h;
let is_around = justify == JUSTIFY_AROUND;
let start_off = if justify == JUSTIFY_CENTER {
extra_space / 2
} else if justify == JUSTIFY_END {
extra_space
} else {
0
};
let extra_gap = if justify == JUSTIFY_BETWEEN && count > 1 {
extra_space / (count - 1)
} else {
0
};
let extra_gap_rem = if justify == JUSTIFY_BETWEEN && count > 1 {
extra_space % (count - 1)
} else {
0
};
let mut accum = start_off;
let mut child_idx = 0u64;
let mut c = first;
while c != NO_NODE {
let cu = c as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let shift = if is_around {
let raw_off = (extra_space * (2 * child_idx + 1) + count) / (2 * count);
if raw_off > extra_space {
extra_space
} else {
raw_off
}
} else {
accum
};
if shift > 0 {
shift_subtree_y(d, l, cu, shift as i64, depth + 1);
}
let bonus = if child_idx < extra_gap_rem {
1u64
} else {
0
};
accum = accum + extra_gap + bonus;
child_idx += 1;
}
c = d.next_sibling[cu as usize];
}
}
}

/// Shifts a placed non-overlay subtree downward by `dy` without re-running layout or touching overlays.
pub(crate) fn shift_subtree_y(d: &Decl, l: &mut Laid, i: u64, dy: i64, depth: u64) {
if depth >= MAX_TREE_DEPTH || matches!(d.kind[i as usize], NodeKind::Overlay) {
return;
}
l.pos_y[i as usize] = l.pos_y[i as usize] + dy;
l.in_y[i as usize] = l.in_y[i as usize] + dy;
let r = l.rect[i as usize];
let ir = l.inner[i as usize];
l.rect[i as usize] = heme_ui_tokens::Area::new(r.x, i64_to_u16(l.pos_y[i as usize]), r.w, r.h);
l.inner[i as usize] = heme_ui_tokens::Area::new(ir.x, i64_to_u16(l.in_y[i as usize]), ir.w, ir.h);
let mut c = d.first_child[i as usize];
while c != NO_NODE {
let cu = c as u64;
shift_subtree_y(d, l, cu, dy, depth + 1);
c = d.next_sibling[cu as usize];
}
}

pub(crate) const SCROLL_BAR_AUTO: u8 = 0;

pub(crate) const SCROLL_BAR_OFF: u8 = 1;

pub(crate) const SCROLL_BAR_ON: u8 = 2;

pub(crate) fn place_scroll(d: &Decl, l: &mut Laid, i: u64, in_x: i64, in_y: i64, inner_w: u64, inner_h: u64, depth: u64) {
let definite_h = scroll_has_definite_h(d, i);
let reserve_bar = scroll_needs_bar(d, l, i, inner_w, inner_h, definite_h, depth);
let avail_w = if reserve_bar {
inner_w - 1
} else {
inner_w
};
place_scroll_pass(d, l, i, in_x, in_y, avail_w, inner_h, definite_h, depth);
if i < l.scroll_bar.len() as u64 {
l.scroll_bar[i as usize] = if reserve_bar && l.content_h[i as usize] > inner_h {
SCROLL_BAR_ON
} else {
SCROLL_BAR_OFF
};
}
}

/// Places each non-overlay child of a `Box` inside `inner` honoring its `w`/`h`.
/// `justify` aligns horizontally (center/end); `align` aligns vertically (center/end).
pub(crate) fn place_box(d: &Decl, l: &mut Laid, i: u64, in_x: i64, in_y: i64, inner_w: u64, inner_h: u64, depth: u64) {
let st = d.style[i as usize];
let align = st.cross_align();
let justify = st.justify();
let mut max_w = 0u64;
let mut max_h = 0u64;
let first = d.first_child[i as usize];
if first != NO_NODE {
let mut c = first;
loop {
let cu = c as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let ow = resolve_child_axis(d.w[cu as usize], l.pref_w[cu as usize] as u64, inner_w, d.min_w[cu as usize] as u64, d.max_w[cu as usize] as u64);
let mut ow_c = if ow > inner_w {
inner_w
} else {
ow
};
let pref_h = if matches!(d.h[cu as usize], Sizing::Hug) {
height_for_width(d, l, cu, ow_c, depth + 1)
} else {
l.pref_h[cu as usize] as u64
};
let oh = resolve_child_axis(d.h[cu as usize], pref_h, inner_h, d.min_h[cu as usize] as u64, d.max_h[cu as usize] as u64);
let oh_c = if oh > inner_h {
inner_h
} else {
oh
};
if matches!(d.w[cu as usize], Sizing::Hug) && has_w_dep_h(l, cu) {
let pref_w = width_for_height(d, l, cu, oh_c, depth + 1);
let ow2 = resolve_child_axis(d.w[cu as usize], pref_w, inner_w, d.min_w[cu as usize] as u64, d.max_w[cu as usize] as u64);
ow_c = if ow2 > inner_w {
inner_w
} else {
ow2
};
}
let h_off = if justify == JUSTIFY_CENTER {
if inner_w > ow_c {
(inner_w - ow_c) / 2
} else {
0
}
} else if justify == JUSTIFY_END {
inner_w.saturating_sub(ow_c)
} else {
0
};
let v_off = if align == ALIGN_CENTER {
if inner_h > oh_c {
(inner_h - oh_c) / 2
} else {
0
}
} else if align == ALIGN_END {
inner_h.saturating_sub(oh_c)
} else {
0
};
layout_place(d, l, cu, in_x + h_off as i64, in_y + v_off as i64, ow_c, oh_c, depth + 1);
if ow_c > max_w {
max_w = ow_c;
}
if oh_c > max_h {
max_h = oh_c;
}
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
c = nx;
}
}
}
l.content_w[i as usize] = max_w;
l.content_h[i as usize] = max_h;
}

pub(crate) fn i64_to_u16(v: i64) -> u16 {
if v <= 0 {
0
} else if v >= 65535 {
65535
} else {
v as u16
}
}

/// Recursive pre-order placement pass. Stores wide logical coordinates (`pos_x`/`pos_y`,
/// `in_x`/`in_y`), clamped `rect`/`inner`, and dispatches container layout.
pub(crate) fn layout_place(d: &Decl, l: &mut Laid, i: u64, ax: i64, ay: i64, aw: u64, ah: u64, depth: u64) {
if depth >= MAX_TREE_DEPTH {
return;
}
l.place_visits += 1;
l.pos_x[i as usize] = ax;
l.pos_y[i as usize] = ay;
l.rect[i as usize] = heme_ui_tokens::Area::new(i64_to_u16(ax), i64_to_u16(ay), layout_to_u16(aw), layout_to_u16(ah));
let (it, ir, ib, il) = layout_insets(d, i);
let cw = il + ir;
let ch = it + ib;
let ix = ax + (if il > aw {
aw
} else {
il
}) as i64;
let iy = ay + (if it > ah {
ah
} else {
it
}) as i64;
let iw = aw.saturating_sub(cw);
let ih = ah.saturating_sub(ch);
l.in_x[i as usize] = ix;
l.in_y[i as usize] = iy;
l.inner[i as usize] = heme_ui_tokens::Area::new(i64_to_u16(ix), i64_to_u16(iy), layout_to_u16(iw), layout_to_u16(ih));
l.content_w[i as usize] = iw;
l.content_h[i as usize] = ih;
let kind = d.kind[i as usize];
match kind {
NodeKind::Row => place_stack(d, l, i, ix, iy, iw, ih, true, depth),
NodeKind::Col => place_stack(d, l, i, ix, iy, iw, ih, false, depth),
NodeKind::Overlay => place_stack(d, l, i, ix, iy, iw, ih, false, depth),
NodeKind::Scroll => place_scroll(d, l, i, ix, iy, iw, ih, depth),
NodeKind::Box => place_box(d, l, i, ix, iy, iw, ih, depth),
_ => {},
}
}

/// Computes whole-cell layout for `d` in a `cols x rows` viewport, filling `l`.
pub fn layout(d: &Decl, cols: u16, rows: u16, l: &mut Laid) {
let n = d.len();
l.prepare(n, cols, rows);
if n == 0 {
return;
}
for i in 0..n {
if d.parent[i as usize] == NO_NODE {
if matches!(d.kind[i as usize], NodeKind::Overlay) {
l.ov_stack.push(i as u32);
} else {
layout_measure(d, l, i, 0);
}
}
}
let root_ov_end = l.ov_stack.len() as u64;
reverse_u32(&mut l.ov_stack, 0, root_ov_end);
while !l.ov_stack.is_empty() {
let ov = l.ov_stack.pop().unwrap_or(NO_NODE);
if ov == NO_NODE {
break;
}
l.overlays.push(ov);
let before = l.ov_stack.len() as u64;
layout_measure(d, l, ov as u64, 0);
let after = l.ov_stack.len() as u64;
reverse_u32(&mut l.ov_stack, before, after);
}
let view_w = cols as u64;
let view_h = rows as u64;
for i in 0..n {
if d.parent[i as usize] == NO_NODE && !matches!(d.kind[i as usize], NodeKind::Overlay) {
layout_place(d, l, i, 0, 0, view_w, view_h, 0);
}
}
let ov_count = l.overlays.len() as u64;
if ov_count > 0 {
for k in 0..ov_count {
let ov = l.overlays[k as usize] as u64;
let mut ow = resolve_overlay_axis(d.w[ov as usize], l.pref_w[ov as usize] as u64, view_w, d.min_w[ov as usize] as u64, d.max_w[ov as usize] as u64);
let pref_oh = if matches!(d.h[ov as usize], Sizing::Hug) {
height_for_width(d, l, ov, ow, 0)
} else {
l.pref_h[ov as usize] as u64
};
let oh = resolve_overlay_axis(d.h[ov as usize], pref_oh, view_h, d.min_h[ov as usize] as u64, d.max_h[ov as usize] as u64);
if matches!(d.w[ov as usize], Sizing::Hug) && has_w_dep_h(l, ov) {
let pref_ow = width_for_height(d, l, ov, oh, 0);
ow = resolve_overlay_axis(d.w[ov as usize], pref_ow, view_w, d.min_w[ov as usize] as u64, d.max_w[ov as usize] as u64);
}
let max_ox = if view_w > ow {
(view_w - ow) as i64
} else {
0
};
let max_oy = if view_h > oh {
(view_h - oh) as i64
} else {
0
};
let mut anchor = OVERLAY_CENTER;
let mut off_x = 0i64;
let mut off_y = 0i64;
let si = d.slot[ov as usize] as u64;
if si < d.overlays.len() as u64 {
let sl = d.overlays[si as usize];
anchor = sl.anchor;
off_x = sl.offset_x as i64;
off_y = sl.offset_y as i64;
}
let raw_ox = if anchor == OVERLAY_TOP_RIGHT || anchor == OVERLAY_RIGHT {
view_w as i64 - ow as i64 - off_x
} else if anchor == OVERLAY_ABS {
off_x
} else {
max_ox / 2 + off_x
};
let raw_oy = if anchor == OVERLAY_TOP_CENTER || anchor == OVERLAY_TOP_RIGHT || anchor == OVERLAY_ABS {
off_y
} else {
max_oy / 2 + off_y
};
let ox = if raw_ox < 0 {
0i64
} else if raw_ox > max_ox {
max_ox
} else {
raw_ox
};
let oy = if raw_oy < 0 {
0i64
} else if raw_oy > max_oy {
max_oy
} else {
raw_oy
};
layout_place(d, l, ov, ox, oy, ow, oh, 0);
}
}
}
