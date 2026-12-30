//! `pkg/tui/engine/surface.blood`.
use crate::*;

/// Paints the root background and every non-overlay root node into `g` using `sc` for any
/// overlapping/unsorted `Input` spans (clearing the cursor and clip stack first).
/// Zero-alloc on warm frames once `sc` and `g.pool` have reached capacity.
pub fn paint_base_with_scratch(d: &Decl, l: &Laid, theme: &Theme, g: &mut heme_terminal::Grid, sc: &mut PaintScratch) {
let link_gen = heme_terminal::link_generation(g);
paint_base_once(d, l, theme, g, sc);
// Repaint at most once if a mid-frame OSC 8 link-table rollover cleared earlier cells.
if heme_terminal::link_generation(g) != link_gen {
paint_base_once(d, l, theme, g, sc);
}
}

pub(crate) fn paint_base_once(d: &Decl, l: &Laid, theme: &Theme, g: &mut heme_terminal::Grid, sc: &mut PaintScratch) {
heme_terminal::hide_cursor(g);
heme_terminal::reset_clips(g);
if !theme.base.is_default() {
let fw = if g.cols > 65535 {
65535u16
} else {
g.cols as u16
};
let fh = if g.rows > 65535 {
65535u16
} else {
g.rows as u16
};
heme_terminal::clear_rect(g, heme_ui_tokens::Area::new(0, 0, fw, fh), raw_to_term_style(0, theme.base.raw(), 0));
} else {
heme_terminal::clear(g);
}
let n = d.len();
let mut root_clean = true;
for i in 0..n {
if d.parent[i as usize] == NO_NODE && !matches!(d.kind[i as usize], NodeKind::Overlay) {
let _ = paint_node(d, l, theme, g, NodePaint { iu: i as u32, ox: 0, oy: 0, parent_bg: theme.base.raw(), depth: 0, in_selected: false, bg_clean: root_clean }, sc);
root_clean = false;
}
}
}

/// Paints the root background and every non-overlay root node into `g` (clearing the cursor and
/// clip stack first). Pair with `paint_overlays` when direct canvas drawing sits underneath modals.
/// Zero-alloc on warm frames for `View`-built or sorted-disjoint `Decl`s once `g.pool` has
/// interned any new multi-scalar or width-uncertain grapheme cluster; callers painting
/// manually-mutated overlapping `Decl.spans` repeatedly should reuse `PaintScratch` via
/// `paint_base_with_scratch`.
pub fn paint_base(d: &Decl, l: &Laid, theme: &Theme, g: &mut heme_terminal::Grid) {
let mut sc = PaintScratch::new();
paint_base_with_scratch(d, l, theme, g, &mut sc);
}

#[inline]
pub(crate) fn dim_color(raw: u32, keep: u32) -> u32 {
if (raw >> 24u32) == heme_ui_tokens::COLOR_TAG_RGB {
let r = ((((raw >> 16u32) & 255) * keep + 127) / 255) as u8;
let g = ((((raw >> 8u32) & 255) * keep + 127) / 255) as u8;
let b = (((raw & 255) * keep + 127) / 255) as u8;
heme_ui_tokens::PackedColor::rgb(r, g, b).raw()
} else {
raw
}
}

pub(crate) fn dim_backdrop(g: &mut heme_terminal::Grid, alpha: u8) {
if alpha == 0 || g.cols == 0 || g.rows == 0 {
return;
}
let keep = (255 - alpha) as u32;
let dim_bit = (heme_ui_tokens::ATTR_DIM as u64) << heme_ui_tokens::CELL_ATTR_SHIFT;
let cols = g.cols;
let rows = g.rows;
let total = g.next_b.len() as u64;
let total_a = g.next_a.len() as u64;
let rgb_tag = heme_ui_tokens::COLOR_TAG_RGB;
for r in 0..rows {
let base = r * cols;
if base >= total {
break;
}
let rem_b = total - base;
let row_b = if rem_b < cols {
rem_b
} else {
cols
};
let row_a = if base < total_a {
let rem_a = total_a - base;
if rem_a < row_b {
rem_a
} else {
row_b
}
} else {
0
};
let a_lo = if base < total_a {
base
} else {
total_a
};
let mut changed = false;
{
let nb_sl = &mut g.next_b[base as usize..(base + row_b) as usize];
let na_sl = &mut g.next_a[a_lo as usize..(a_lo + row_a) as usize];
for c in 0..row_b {
let ob = nb_sl[c as usize];
let fg = ob as u32;
let bg = (ob >> 32) as u32;
let is_placeholder = c < row_a && heme_terminal::is_kitty_placeholder(&g.pool, na_sl[c as usize]);
let fg_is_rgb = (fg >> 24) == rgb_tag;
let dim_fg = fg_is_rgb && !is_placeholder;
let bg_is_rgb = (bg >> 24) == rgb_tag;
if dim_fg || bg_is_rgb {
let nfg = if dim_fg {
dim_color(fg, keep)
} else {
fg
};
let nbg = if bg_is_rgb {
dim_color(bg, keep)
} else {
bg
};
let nb = nfg as u64 | ((nbg as u64) << 32);
if nb != ob {
nb_sl[c as usize] = nb;
changed = true;
}
}
if !fg_is_rgb && !is_placeholder && c < row_a {
let oa = na_sl[c as usize];
let na = oa | dim_bit;
if na != oa {
na_sl[c as usize] = na;
changed = true;
}
}
}
}
if changed {
heme_terminal::mark_row_damaged(g, r);
}
}
}

/// Returns the nearest enclosing `Overlay` node index for `node`, or `NO_NODE` when `node`
/// belongs to the base layer (or the ancestor chain exceeds the 128-node depth cap).
pub fn canvas_owner_overlay(d: &Decl, node: u32) -> u32 {
let n = d.len();
let mut cur = node;
let mut steps = 0u64;
while cur != NO_NODE && steps < MAX_TREE_DEPTH {
let cu = cur as u64;
if cu >= n {
return NO_NODE;
}
if matches!(d.kind[cu as usize], NodeKind::Overlay) {
return cur;
}
cur = d.parent[cu as usize];
steps += 1;
}
NO_NODE
}

pub(crate) fn paint_overlay_node_with_scratch(d: &Decl, l: &Laid, theme: &Theme, g: &mut heme_terminal::Grid, ov: u32, sc: &mut PaintScratch) {
heme_terminal::reset_clips(g);
let ovu = ov as u64;
if ovu >= d.len() {
return;
}
let si = d.slot[ovu as usize] as u64;
if si < d.overlays.len() as u64 && (d.style[ovu as usize].flags & SFLAG_BACKDROP) != 0 {
let alpha = d.overlays[si as usize].backdrop_alpha;
if alpha > 0 {
dim_backdrop(g, alpha);
}
}
if g.cursor_visible && ovu < l.rect.len() as u64 && ovu < l.pos_x.len() as u64 && ovu < l.pos_y.len() as u64 {
let or = l.rect[ovu as usize];
let (cx, cy) = (g.cursor_col as i64, g.cursor_row as i64);
if or.w > 0 && or.h > 0 && box_contains(l.pos_x[ovu as usize], l.pos_y[ovu as usize], or.w, or.h, cx, cy) {
heme_terminal::hide_cursor(g);
}
}
let _ = paint_node(d, l, theme, g, NodePaint { iu: ov, ox: 0, oy: 0, parent_bg: theme.base.raw(), depth: 0, in_selected: false, bg_clean: false }, sc);
}

/// Paints a single declared overlay `ov` (including its optional backdrop dim) on top of `g`.
pub fn paint_overlay_node(d: &Decl, l: &Laid, theme: &Theme, g: &mut heme_terminal::Grid, ov: u32) {
let mut sc = PaintScratch::new();
paint_overlay_node_with_scratch(d, l, theme, g, ov, &mut sc);
}

/// Paints every declared overlay on top of `g` in declaration order, reusing `sc` for any
/// overlapping/unsorted `Input` spans. Zero-alloc on warm frames once `sc` and `g.pool` have
/// reached capacity.
pub fn paint_overlays_with_scratch(d: &Decl, l: &Laid, theme: &Theme, g: &mut heme_terminal::Grid, sc: &mut PaintScratch) {
heme_terminal::reset_clips(g);
let m = l.overlays.len() as u64;
for k in 0..m {
paint_overlay_node_with_scratch(d, l, theme, g, l.overlays[k as usize], sc);
}
}

/// Paints every declared overlay on top of `g` in declaration order.
/// Zero-alloc on warm frames for `View`-built or sorted-disjoint `Decl`s once `g.pool` has
/// interned any new pooled grapheme cluster; callers painting manually-mutated overlapping
/// `Decl.spans` repeatedly should reuse `PaintScratch` via `paint_overlays_with_scratch`.
pub fn paint_overlays(d: &Decl, l: &Laid, theme: &Theme, g: &mut heme_terminal::Grid) {
let mut sc = PaintScratch::new();
paint_overlays_with_scratch(d, l, theme, g, &mut sc);
}

/// Paints the whole declared frame into `g` using `sc` for any overlapping/unsorted `Input` spans:
/// root grid background, every non-overlay root node, then every layout overlay in order on top.
/// Clears the hardware cursor and clip stack first. Zero-alloc on warm frames once `sc` and
/// `g.pool` have reached capacity.
pub fn paint_with_scratch(d: &Decl, l: &Laid, theme: &Theme, g: &mut heme_terminal::Grid, sc: &mut PaintScratch) {
let link_gen = heme_terminal::link_generation(g);
paint_base_once(d, l, theme, g, sc);
paint_overlays_with_scratch(d, l, theme, g, sc);
// Repaint both layers at most once if either base or an overlay rolled over `g.links`.
if heme_terminal::link_generation(g) != link_gen {
paint_base_once(d, l, theme, g, sc);
paint_overlays_with_scratch(d, l, theme, g, sc);
}
}

/// Paints the whole declared frame into `g`: root grid background, every non-overlay root node,
/// then every layout overlay in order on top. Clears the hardware cursor and clip stack first.
/// Zero-alloc on warm frames for `View`-built or sorted-disjoint `Decl`s once `g.pool` has
/// interned any new pooled grapheme cluster; callers painting manually-mutated overlapping
/// `Decl.spans` repeatedly should reuse `PaintScratch` via `paint_with_scratch`.
pub fn paint(d: &Decl, l: &Laid, theme: &Theme, g: &mut heme_terminal::Grid) {
let mut sc = PaintScratch::new();
paint_with_scratch(d, l, theme, g, &mut sc);
}

/// Fills `chain` from `node` up to its root or enclosing `Overlay` when `l` covers `d` and the
/// ancestor chain fits within `MAX_TREE_DEPTH`. Returns the populated length, or `0` when invalid.
pub(crate) fn collect_ancestor_chain(d: &Decl, l: &Laid, node: u64, chain: &mut [u32; 128]) -> u64 {
let n = d.len();
if node >= n || (l.rect.len() as u64) < n || (l.inner.len() as u64) < n || (l.pos_x.len() as u64) < n || (l.pos_y.len() as u64) < n || (l.in_x.len() as u64) < n || (l.in_y.len() as u64) < n {
return 0;
}
let mut len = 0u64;
let mut cur = node as u32;
while cur != NO_NODE && len < MAX_TREE_DEPTH {
let cu = cur as u64;
if cu >= n {
return 0;
}
chain[len as usize] = cur;
len += 1;
if matches!(d.kind[cu as usize], NodeKind::Overlay) {
return len;
}
cur = d.parent[cu as usize];
}
if cur == NO_NODE {
len
} else {
0
}
}

/// Computes `(inner_origin_x, inner_origin_y, visible_rect, visible_inner)` for `node` in grid
/// coordinates by walking clipping and `Scroll` ancestors from its root or enclosing `Overlay`.
/// Zero heap allocations (uses a 128-entry stack chain matching the painter's depth cap).
pub fn node_bounds(d: &Decl, l: &Laid, node: u64) -> (i64, i64, heme_ui_tokens::Area, heme_ui_tokens::Area) {
let zero = heme_ui_tokens::Area::zero();
let mut chain: [u32; 128] = [0u32; 128];
let len = collect_ancestor_chain(d, l, node, &mut chain);
if len == 0 {
return (0, 0, zero, zero);
}
let mut ox = 0i64;
let mut oy = 0i64;
let mut clip = heme_ui_tokens::Area::new(0, 0, l.cols, l.rows);
let mut k = len;
while k > 1 {
k -= 1;
let a = chain[k as usize] as u64;
let st = d.style[a as usize];
let kind = d.kind[a as usize];
let r = l.rect[a as usize];
let inner = l.inner[a as usize];
let vis_a = shifted_clip(sat_add(ox, l.pos_x[a as usize]), sat_add(oy, l.pos_y[a as usize]), r.w as u64, r.h as u64, clip);
if clips_children(st, kind) {
let clip_w = if matches!(kind, NodeKind::Scroll) {
tui_scroll_content_w(d, l, a, inner.w as u64, inner.h as u64)
} else {
inner.w as u64
};
clip = shifted_clip(sat_add(ox, l.in_x[a as usize]), sat_add(oy, l.in_y[a as usize]), clip_w, inner.h as u64, vis_a);
}
let (nox, noy) = apply_scroll(d, a, kind, ox, oy);
ox = nox;
oy = noy;
}
let nr = l.rect[node as usize];
let ni = l.inner[node as usize];
let vis_rect = shifted_clip(sat_add(ox, l.pos_x[node as usize]), sat_add(oy, l.pos_y[node as usize]), nr.w as u64, nr.h as u64, clip);
let ix = sat_add(ox, l.in_x[node as usize]);
let iy = sat_add(oy, l.in_y[node as usize]);
let vis_inner = shifted_clip(ix, iy, ni.w as u64, ni.h as u64, vis_rect);
(ix, iy, vis_rect, vis_inner)
}

/// Returns the visible inner content rectangle of `node` after scroll offsets and ancestor clips.
pub fn node_visible_inner_rect(d: &Decl, l: &Laid, node: u64) -> heme_ui_tokens::Area {
let (_ix, _iy, _vis_rect, vis_inner) = node_bounds(d, l, node);
vis_inner
}

/// Half-open `[lo, hi)` slice of `d.canvases` active for the current layered paint invocation:
/// the single selected `active_canvas_slot` in O(1), an empty range when out of bounds, or all
/// declared canvases when unfiltered.
pub fn active_canvas_range(d: &Decl) -> (u64, u64) {
let n = d.canvases.len() as u64;
if d.active_canvas_slot == NO_NODE {
return (0, n);
}
let i = d.active_canvas_slot as u64;
if i < n {
(i, i + 1)
} else {
(n, n)
}
}
