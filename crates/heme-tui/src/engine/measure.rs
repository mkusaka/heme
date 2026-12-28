//! `pkg/tui/engine/measure.blood`.
use crate::*;

/// Intrinsic height of node `c` given its allocated outer width `alloc_w`, propagating
/// wrapped `Text` line counts through auto-height `Box`, `Row`, `Col`, and `Scroll` containers.
/// Uses `l.main_sz` / `l.main_frozen` only for direct children of `Row` nodes (disjoint from
/// any enclosing stack's siblings).
pub(crate) fn height_for_width(d: &Decl, l: &mut Laid, c: u64, alloc_w: u64, depth: u64) -> u64 {
if depth >= MAX_TREE_DEPTH {
return l.pref_h[c as usize] as u64;
}
let memo_key: Option<u64> = if l.probe_on {
probe_key(false, c, alloc_w, depth)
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
let inner_w = alloc_w.saturating_sub(cw);
let res = match kind {
NodeKind::Text => {
if (stc.flags & SFLAG_WRAP) != 0 {
wrapped_height(d, c, inner_w, l.width_method)
} else {
l.pref_h[c as usize] as u64
}
},
NodeKind::RichText => {
if (stc.flags & SFLAG_WRAP) != 0 {
rich_wrapped_height(d, c, inner_w, l.width_method)
} else {
l.pref_h[c as usize] as u64
}
},
NodeKind::Box => {
let mut maxh = 0u64;
let first = d.first_child[c as usize];
if first != NO_NODE {
let mut ch_i = first;
loop {
let cu = ch_i as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let ow = resolve_child_axis(d.w[cu as usize], l.pref_w[cu as usize] as u64, inner_w, d.min_w[cu as usize] as u64, d.max_w[cu as usize] as u64);
let ow_c = if ow > inner_w {
inner_w
} else {
ow
};
let ph = if matches!(d.h[cu as usize], Sizing::Hug) {
height_for_width(d, l, cu, ow_c, depth + 1)
} else {
l.pref_h[cu as usize] as u64
};
let oh = clamp_axis(ph, d.min_h[cu as usize] as u64, d.max_h[cu as usize] as u64);
if oh > maxh {
maxh = oh;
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
maxh + ch
},
NodeKind::Row => {
let first = d.first_child[c as usize];
if first == NO_NODE || !row_has_width_dependent_child(d, first) {
l.probe_truncated = was_trunc;
return l.pref_h[c as usize] as u64;
}
let align = stc.cross_align();
let gap = stc.gap as u64;
let min_h_c = d.min_h[c as usize] as u64;
let max_h_c = d.max_h[c as usize] as u64;
let mut probe_cross = 0u64;
let mut best_h = 0u64;
let has_w_dep = row_has_w_dep(d, l, first);
let prev_probe = l.probe_on;
if has_w_dep {
l.probe_on = true;
}
let reprobe_budget = (d.len() * MAX_TREE_DEPTH).max(16384);
// Re-probe with the resolved cross-height (at most twice, keeping the monotone max)
// so height-dependent auto-width children (e.g. Scroll reserving a scrollbar) account
// for the width they take from wrapped siblings without oscillating.
for pass in 0u64..3 {
if pass > 0 {
if l.reprobe_steps >= reprobe_budget {
l.probe_truncated = true;
break;
}
l.reprobe_steps += 1;
}
let _ = solve_main_axis(d, l, first, inner_w, probe_cross, gap, align, true, depth + 1);
let mut maxh = 0u64;
let mut ch_i = first;
while ch_i != NO_NODE {
let cu = ch_i as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let child_w = l.main_sz[cu as usize];
let ph = if matches!(d.h[cu as usize], Sizing::Hug) {
height_for_width(d, l, cu, child_w, depth + 1)
} else {
l.pref_h[cu as usize] as u64
};
let oh = clamp_axis(ph, d.min_h[cu as usize] as u64, d.max_h[cu as usize] as u64);
if oh > maxh {
maxh = oh;
}
}
ch_i = d.next_sibling[cu as usize];
}
if maxh > best_h {
best_h = maxh;
}
if !has_w_dep || depth + 1 >= MAX_TREE_DEPTH {
break;
}
let outer_h = clamp_axis(best_h + ch, min_h_c, max_h_c);
let next_cross = outer_h.saturating_sub(ch);
if next_cross == probe_cross || next_cross == 0 {
break;
}
probe_cross = next_cross;
}
l.probe_on = prev_probe;
best_h + ch
},
NodeKind::Col | NodeKind::Overlay => {
let align = stc.cross_align();
let gap = stc.gap as u64;
let mut sum = 0u64;
let mut cnt = 0u64;
let first = d.first_child[c as usize];
if first != NO_NODE {
let mut ch_i = first;
loop {
let cu = ch_i as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let (_cx, child_w) = cross_span_opt(d, l, cu, inner_w, 0, align, false, true);
let ph = if matches!(d.h[cu as usize], Sizing::Hug) {
height_for_width(d, l, cu, child_w, depth + 1)
} else {
l.pref_h[cu as usize] as u64
};
let oh = clamp_axis(ph, d.min_h[cu as usize] as u64, d.max_h[cu as usize] as u64);
sum += oh;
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
sum + gaps + ch
},
NodeKind::Scroll => scroll_measure_h(d, l, c, inner_w, 0, false, false, depth) + ch,
_ => l.pref_h[c as usize] as u64,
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

/// Auto main-axis size of child `c` in a vertical stack, honouring wrapped `Text` height.
pub(crate) fn col_auto_height(d: &Decl, l: &mut Laid, c: u64, inner_cross: u64, parent_align: u8, depth: u64) -> u64 {
let (_cx, cw) = cross_span_opt(d, l, c, inner_cross, 0, parent_align, false, true);
height_for_width(d, l, c, cw, depth)
}

/// Whether a horizontal stack child's cross-axis height depends on its resolved width
/// (auto-height and not stretched across the row as a container).
#[inline]
pub(crate) fn row_child_uses_wrapped_h(d: &Decl, c: u64, parent_align: u8) -> bool {
matches!(d.h[c as usize], Sizing::Hug) && !(parent_align == ALIGN_STRETCH && is_container(d.kind[c as usize]))
}

/// Cross-axis height of child `c` in a horizontal stack of inner height `inner_h` when probed at
/// outer width `probe_w`, honouring wrapped `Text` expansion for non-stretched auto-height
/// children (matching `place_stack`).
pub(crate) fn row_child_height(d: &Decl, l: &mut Laid, c: u64, probe_w: u64, inner_h: u64, parent_align: u8, depth: u64) -> u64 {
let pref_h = if row_child_uses_wrapped_h(d, c, parent_align) {
height_for_width(d, l, c, probe_w, depth)
} else {
l.pref_h[c as usize] as u64
};
let (_cy, ch_sz) = cross_span_with_pref(d, c, pref_h, inner_h, 0, parent_align, true, true);
ch_sz
}

/// Resolves one child's cross-axis span `(coordinate, size)` inside `inner_cross`.
/// When `clamp_cross` is false (used inside `Scroll`), children retain their logical width for
/// horizontal scrolling and are clipped during painting.
pub(crate) fn cross_span_opt(d: &Decl, l: &Laid, c: u64, inner_cross: u64, origin: i64, parent_align: u8, horizontal_parent: bool, clamp_cross: bool) -> (i64, u64) {
let pref = if horizontal_parent {
l.pref_h[c as usize] as u64
} else {
l.pref_w[c as usize] as u64
};
cross_span_with_pref(d, c, pref, inner_cross, origin, parent_align, horizontal_parent, clamp_cross)
}

pub(crate) fn cross_span_with_pref(d: &Decl, c: u64, pref: u64, inner_cross: u64, origin: i64, parent_align: u8, horizontal_parent: bool, clamp_cross: bool) -> (i64, u64) {
let cl = if horizontal_parent {
d.h[c as usize]
} else {
d.w[c as usize]
};
let minv = if horizontal_parent {
d.min_h[c as usize] as u64
} else {
d.min_w[c as usize] as u64
};
let maxv = if horizontal_parent {
d.max_h[c as usize] as u64
} else {
d.max_w[c as usize] as u64
};
let kind = d.kind[c as usize];
let size = match cl {
Sizing::Fixed(cells) => clamp_axis(cells as u64, minv, maxv),
Sizing::Percent(percent) => clamp_axis((inner_cross * percent as u64) / 100, minv, maxv),
Sizing::Fill | Sizing::FillWeight(_) => clamp_axis(inner_cross, minv, maxv),
Sizing::Hug => {
if parent_align == ALIGN_STRETCH && is_container(kind) {
clamp_axis(inner_cross, minv, maxv)
} else {
clamp_axis(pref, minv, maxv)
}
},
};
let sz = if clamp_cross && size > inner_cross {
inner_cross
} else {
size
};
let off = if parent_align == ALIGN_CENTER {
if inner_cross > sz {
(inner_cross - sz) / 2
} else {
0
}
} else if parent_align == ALIGN_END {
inner_cross.saturating_sub(sz)
} else {
0
};
(origin + off as i64, sz)
}

/// Resolves a regular (non-main) length against `avail` and clamps to `minv..=maxv`.
pub(crate) fn resolve_child_axis(lenv: Sizing, pref: u64, avail: u64, minv: u64, maxv: u64) -> u64 {
let raw = match lenv {
Sizing::Hug => pref,
Sizing::Fixed(cells) => cells as u64,
Sizing::Percent(percent) => (avail * percent as u64) / 100,
Sizing::Fill | Sizing::FillWeight(_) => avail,
};
clamp_axis(raw, minv, maxv)
}

/// Resolves an overlay's width or height against the viewport, clamped to `min..=max` and viewport.
pub(crate) fn resolve_overlay_axis(lenv: Sizing, pref: u64, viewport: u64, minv: u64, maxv: u64) -> u64 {
let clamped = resolve_child_axis(lenv, pref, viewport, minv, maxv);
if clamped > viewport {
viewport
} else {
clamped
}
}

/// Reverses `xs[from..to]` in place so newly discovered overlays pop in DFS declaration order.
pub(crate) fn reverse_u32(xs: &mut Vec<u32>, from: u64, to: u64) {
if to <= from || to - from <= 1 {
return;
}
let mut lo = from;
let mut hi = to - 1;
while lo < hi {
let tmp = xs[lo as usize];
xs[lo as usize] = xs[hi as usize];
xs[hi as usize] = tmp;
lo += 1;
hi -= 1;
}
}

/// Recursive post-order measure pass within one root or overlay layer. Writes intrinsic sizes into
/// `l.pref_w`/`l.pref_h` and queues reachable nested `Overlay` children into `l.ov_stack` so
/// `layout` measures each overlay starting at depth 0 without unbounded stack recursion.
pub(crate) fn layout_measure(d: &Decl, l: &mut Laid, i: u64, depth: u64) {
if depth >= MAX_TREE_DEPTH {
return;
}
let kind = d.kind[i as usize];
let first = d.first_child[i as usize];
if first != NO_NODE {
let mut c = first;
loop {
let cu = c as u64;
if matches!(d.kind[cu as usize], NodeKind::Overlay) {
if depth + 1 < MAX_TREE_DEPTH {
l.ov_stack.push(c);
}
} else {
layout_measure(d, l, cu, depth + 1);
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
c = nx;
}
}
}
let st = d.style[i as usize];
let (it, ir, ib, il) = layout_insets(d, i);
let cw = il + ir;
let ch = it + ib;
let mut raw_w = 0u64;
let mut raw_h = 0u64;
let mut child_w_dep = false;
match kind {
NodeKind::Text => {
if !matches!(d.w[i as usize], Sizing::Fixed(_)) || !matches!(d.h[i as usize], Sizing::Fixed(_)) {
let (tw, th) = text_metrics(d, i, l.width_method);
raw_w = tw;
raw_h = th;
}
},
NodeKind::RichText => {
if !matches!(d.w[i as usize], Sizing::Fixed(_)) || !matches!(d.h[i as usize], Sizing::Fixed(_)) {
let (contig, rs, re) = tui_rich_text_span(d, i);
if contig {
let (tw, th) = range_metrics(&d.text, rs, re, l.width_method);
raw_w = tw;
raw_h = th;
} else {
let s = &d.text;
let bytes = s.as_bytes();
let sp0 = d.span_off[i as usize] as u64;
let spn = d.span_len[i as usize] as u64;
let total_sp = d.spans.len() as u64;
let sp_end = if sp0 > total_sp {
total_sp
} else if spn > total_sp - sp0 {
total_sp
} else {
sp0 + spn
};
let mut tw = 0u64;
for k in sp0..sp_end {
let sp = d.spans[k as usize];
let so = sp.off as u64;
let so_cl = if so > s.len() as u64 {
s.len() as u64
} else {
so
};
let sl = sp.len as u64;
let se_cl = if sl > s.len() as u64 - so_cl {
s.len() as u64
} else {
so_cl + sl
};
if tui_is_printable_ascii(bytes, so_cl, se_cl) {
tw = tw + (se_cl - so_cl);
} else {
tw += heme_ui_tokens::str_width_range_with(s, so_cl, se_cl, l.width_method, 0);
}
}
raw_w = tw;
raw_h = 1;
}
}
},
NodeKind::Button => {
if !matches!(d.w[i as usize], Sizing::Fixed(_)) {
let (tw, _th) = text_metrics(d, i, l.width_method);
raw_w = tw + cw;
}
if !matches!(d.h[i as usize], Sizing::Fixed(_)) {
raw_h = 1 + ch;
}
},
NodeKind::Badge => {
if !matches!(d.w[i as usize], Sizing::Fixed(_)) {
let (tw, _th) = text_metrics(d, i, l.width_method);
let (_pt, pr, _pb, pl) = d.node_pad_sides(i);
raw_w = tw + pl as u64 + pr as u64;
}
raw_h = 1;
},
NodeKind::Progress => {
raw_w = 10;
raw_h = 1;
},
NodeKind::Divider | NodeKind::DividerV => {
raw_w = 1;
raw_h = 1;
},
NodeKind::Spacer | NodeKind::Canvas => {
raw_w = cw;
raw_h = ch;
},
NodeKind::Input => {
let si = d.slot[i as usize] as u64;
let has_slot = si < d.inputs.len() as u64;
if has_slot && d.inputs[si as usize].multiline {
let (tw, th) = text_metrics(d, i, l.width_method);
raw_w = tw + 1 + cw;
raw_h = th + ch;
} else {
let (start, end) = text_bounds(d, i);
let target_line = if has_slot {
d.inputs[si as usize].scroll_y as u64
} else {
0
};
let mut pos = start;
let mut line_no = 0u64;
let mut line_w = 0u64;
while pos <= end {
let (le, nl) = line_bounds(&d.text, pos, end);
if line_no == target_line {
line_w = heme_ui_tokens::str_width_range_with(&d.text, pos, le, l.width_method, 0);
break;
}
line_no += 1;
if nl < end {
pos = nl + 1;
} else {
pos = end + 1;
}
}
raw_w = line_w + 1 + cw;
raw_h = 1 + ch;
}
},
NodeKind::Row => {
let mut sumw = 0u64;
let mut maxh = 0u64;
let mut count = 0u64;
if first != NO_NODE {
let mut c = first;
loop {
let cu = c as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
sumw += l.pref_w[cu as usize] as u64;
let ph = l.pref_h[cu as usize] as u64;
if ph > maxh {
maxh = ph;
}
if !matches!(d.w[cu as usize], Sizing::Fixed(_)) && has_w_dep_h(l, cu) {
child_w_dep = true;
}
count += 1;
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
c = nx;
}
}
}
let g = if count > 1 {
st.gap as u64 * (count - 1)
} else {
0
};
raw_w = sumw + g + cw;
raw_h = maxh + ch;
},
NodeKind::Col | NodeKind::Scroll | NodeKind::Overlay => {
let mut maxw = 0u64;
let mut sumh = 0u64;
let mut count = 0u64;
if first != NO_NODE {
let mut c = first;
loop {
let cu = c as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let pw = l.pref_w[cu as usize] as u64;
if pw > maxw {
maxw = pw;
}
sumh += l.pref_h[cu as usize] as u64;
if !matches!(d.w[cu as usize], Sizing::Fixed(_)) && has_w_dep_h(l, cu) {
child_w_dep = true;
}
count += 1;
}
let nx = d.next_sibling[cu as usize];
if nx == NO_NODE {
break;
} else {
c = nx;
}
}
}
let g = if count > 1 {
st.gap as u64 * (count - 1)
} else {
0
};
raw_w = maxw + cw;
raw_h = sumh + g + ch;
},
NodeKind::Box => {
let mut maxw = 0u64;
let mut maxh = 0u64;
if first != NO_NODE {
let mut c = first;
loop {
let cu = c as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let pw = l.pref_w[cu as usize] as u64;
let ph = l.pref_h[cu as usize] as u64;
if pw > maxw {
maxw = pw;
}
if ph > maxh {
maxh = ph;
}
if !matches!(d.w[cu as usize], Sizing::Fixed(_)) && has_w_dep_h(l, cu) {
child_w_dep = true;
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
raw_w = maxw + cw;
raw_h = maxh + ch;
},
}
let fw = match d.w[i as usize] {
Sizing::Fixed(cells) => cells as u64,
_ => raw_w,
};
let fh = match d.h[i as usize] {
Sizing::Fixed(cells) => cells as u64,
_ => raw_h,
};
let init_w = layout_to_u16(clamp_axis(fw, d.min_w[i as usize] as u64, d.max_w[i as usize] as u64));
l.pref_w[i as usize] = init_w;
if i < l.base_pref_w.len() as u64 {
l.base_pref_w[i as usize] = init_w;
}
l.pref_h[i as usize] = layout_to_u16(clamp_axis(fh, d.min_h[i as usize] as u64, d.max_h[i as usize] as u64));
let self_w_dep = matches!(kind, NodeKind::Scroll) && scroll_w_expands(d, i);
if !matches!(d.w[i as usize], Sizing::Fixed(_)) && (self_w_dep || child_w_dep) {
if i < l.w_dep_h.len() as u64 {
l.w_dep_h[i as usize] = 1;
}
let (has_cap, cap_h) = height_cap(d, i);
if has_cap {
let cw_h = width_for_height(d, l, i, cap_h, depth);
l.pref_w[i as usize] = layout_to_u16(clamp_axis(cw_h, d.min_w[i as usize] as u64, d.max_w[i as usize] as u64));
}
}
}
