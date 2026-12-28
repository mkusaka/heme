//! `pkg/tui/engine/raster.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum PaintAxis {
Stack,
Row,
Col,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RawRect {
pub(crate) x: i64,
pub(crate) y: i64,
pub(crate) w: u64,
pub(crate) h: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WidgetPaint {
pub(crate) idx: u64,
pub(crate) st: TuiStyle,
pub(crate) ff: u8,
pub(crate) eff_bg: u32,
pub(crate) inner: RawRect,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct NodePaint {
pub(crate) iu: u32,
pub(crate) ox: i64,
pub(crate) oy: i64,
pub(crate) parent_bg: u32,
pub(crate) depth: u64,
pub(crate) in_selected: bool,
pub(crate) bg_clean: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ChildPaintPass {
pub(crate) parent_idx: u64,
pub(crate) ox: i64,
pub(crate) oy: i64,
pub(crate) bg: u32,
pub(crate) depth: u64,
pub(crate) in_selected: bool,
pub(crate) axis: PaintAxis,
pub(crate) parent_clips: bool,
pub(crate) inner_clean: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct PartialBg {
pub(crate) border: u8,
pub(crate) raw: RawRect,
pub(crate) clip: RawRect,
pub(crate) eff_bg: u32,
pub(crate) fill_attr: u16,
pub(crate) is_ov: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct SurfaceSpec {
pub(crate) kind: NodeKind,
pub(crate) st: TuiStyle,
pub(crate) ff: u8,
pub(crate) parent_bg: u32,
pub(crate) bg_clean: bool,
pub(crate) partial_border: bool,
pub(crate) low_sel_attr: u16,
pub(crate) fill_attr: u16,
pub(crate) rect: RawRect,
pub(crate) vis: heme_ui_tokens::Area,
}

#[derive(Clone, Debug)]
pub(crate) struct BorderSpec {
pub(crate) border: u8,
pub(crate) border_fg: u32,
pub(crate) ff: u8,
pub(crate) parent_bg: u32,
pub(crate) eff_bg: u32,
pub(crate) fill_attr: u16,
pub(crate) is_ov: bool,
pub(crate) rect: RawRect,
pub(crate) vis: heme_ui_tokens::Area,
pub(crate) cols_i: i64,
pub(crate) rows_i: i64,
}

#[derive(Clone, Debug)]
pub(crate) struct LeafSpec {
pub(crate) ixu: u64,
pub(crate) kind: NodeKind,
pub(crate) st_leaf: TuiStyle,
pub(crate) ff: u8,
pub(crate) eff_bg: u32,
pub(crate) rect: RawRect,
pub(crate) cur_clip: heme_ui_tokens::Area,
}

pub(crate) fn paint_children(d: &Decl, l: &Laid, theme: &Theme, g: &mut heme_terminal::Grid, pass: ChildPaintPass, sc: &mut PaintScratch) -> bool {
let parent_idx = pass.parent_idx;
if pass.depth + 1 >= MAX_TREE_DEPTH {
return true;
}
let mut ch = d.first_child[parent_idx as usize];
let mut steps = 0u64;
let n = d.len();
if !pass.inner_clean && pass.parent_clips {
while ch != NO_NODE && steps < n {
let ci = ch as u64;
if ci >= n {
break;
}
if !matches!(d.kind[ci as usize], NodeKind::Overlay) {
let _ = paint_node(d, l, theme, g, NodePaint { iu: ch, ox: pass.ox, oy: pass.oy, parent_bg: pass.bg, depth: pass.depth + 1, in_selected: pass.in_selected, bg_clean: false }, sc);
}
ch = d.next_sibling[ci as usize];
steps += 1;
}
return true;
}
let in_ok = parent_idx < l.in_x.len() as u64 && parent_idx < l.in_y.len() as u64 && parent_idx < l.inner.len() as u64;
let ix0 = if in_ok {
l.in_x[parent_idx as usize]
} else {
0
};
let iy0 = if in_ok {
l.in_y[parent_idx as usize]
} else {
0
};
let iw0 = if in_ok {
l.inner[parent_idx as usize].w as i64
} else {
0
};
let ih0 = if in_ok {
l.inner[parent_idx as usize].h as i64
} else {
0
};
let has_in = in_ok && ix0 <= i64::MAX - iw0 && iy0 <= i64::MAX - ih0;
let ix1 = if has_in {
ix0 + iw0
} else {
0
};
let iy1 = if has_in {
iy0 + ih0
} else {
0
};
let mut has_prev = false;
let mut prev_end = 0i64;
let mut prev_contained = true;
let mut all_in_inner = true;
while ch != NO_NODE && steps < n {
let ci = ch as u64;
if ci >= n {
break;
}
if !matches!(d.kind[ci as usize], NodeKind::Overlay) {
let pos_ok = ci < l.pos_x.len() as u64 && ci < l.pos_y.len() as u64 && ci < l.rect.len() as u64;
let cx0 = if pos_ok {
l.pos_x[ci as usize]
} else {
0
};
let cy0 = if pos_ok {
l.pos_y[ci as usize]
} else {
0
};
let cw0 = if pos_ok {
l.rect[ci as usize].w as i64
} else {
0
};
let ch0 = if pos_ok {
l.rect[ci as usize].h as i64
} else {
0
};
let has_pos = pos_ok && cx0 <= i64::MAX - cw0 && cy0 <= i64::MAX - ch0;
let cx1 = if has_pos {
cx0 + cw0
} else {
0
};
let cy1 = if has_pos {
cy0 + ch0
} else {
0
};
let c_in_inner = has_in && has_pos && cx0 >= ix0 && cy0 >= iy0 && cx1 <= ix1 && cy1 <= iy1;
let c_bounded = pass.parent_clips || c_in_inner;
let disjoint = !has_prev || (prev_contained && has_pos && (match pass.axis {
PaintAxis::Row => cx0 >= prev_end,
PaintAxis::Col => cy0 >= prev_end,
PaintAxis::Stack => false,
}));
let c_clean = pass.inner_clean && c_bounded && disjoint;
let c_ok = paint_node(d, l, theme, g, NodePaint { iu: ch, ox: pass.ox, oy: pass.oy, parent_bg: pass.bg, depth: pass.depth + 1, in_selected: pass.in_selected, bg_clean: c_clean }, sc);
if !c_ok || !has_pos {
prev_contained = false;
}
if !c_in_inner {
all_in_inner = false;
}
if has_pos {
match pass.axis {
PaintAxis::Row => if !has_prev || cx1 > prev_end {
prev_end = cx1;
},
PaintAxis::Col => if !has_prev || cy1 > prev_end {
prev_end = cy1;
},
PaintAxis::Stack => {},
}
}
has_prev = true;
}
ch = d.next_sibling[ci as usize];
steps += 1;
}
pass.parent_clips || (prev_contained && all_in_inner)
}

pub fn clips_children(st: TuiStyle, kind: NodeKind) -> bool {
(st.flags & SFLAG_CLIP) != 0 || matches!(kind, NodeKind::Scroll | NodeKind::Input | NodeKind::Overlay)
}

#[inline(always)]
pub(crate) fn scroll_slot(d: &Decl, node: u64) -> Option<ScrollSlot> {
if node < d.slot.len() as u64 {
let sidx = d.slot[node as usize] as u64;
if sidx < d.scrolls.len() as u64 {
return Some(d.scrolls[sidx as usize]);
}
}
None
}

pub(crate) fn apply_scroll(d: &Decl, node: u64, kind: NodeKind, ox: i64, oy: i64) -> (i64, i64) {
if matches!(kind, NodeKind::Scroll) {
if let Some(sl) = scroll_slot(d, node) {
return (ox - sl.offset_x as i64, oy - sl.offset_y as i64);
}
}
(ox, oy)
}

/// Paints a 1-row overlay partial border across `[vx0, vx1)` at `ryo` without heap allocations,
/// preserving each cell's underlying background (including split wide-glyph continuations and
/// uncovered neighbor cells blanked on the left or right boundary) while honoring `g.clip`.
pub(crate) fn ov_hline(g: &mut heme_terminal::Grid, vx0: i64, vx1: i64, ryo: u64, cp: u32, bstyle: heme_terminal::Style) {
let clip = heme_terminal::clip_rect(g);
if clip.is_empty() || ryo >= g.rows || ryo < clip.y as u64 || ryo >= clip.bottom() {
return;
}
let x0_raw = if vx0 < 0 {
0u64
} else {
vx0 as u64
};
let x1_raw = if vx1 <= 0 {
0u64
} else {
vx1 as u64
};
let cx0 = clip.x as u64;
let cx1 = clip.right();
let x0 = if x0_raw < cx0 {
cx0
} else {
x0_raw
};
let x1_cap = if cx1 < g.cols {
cx1
} else {
g.cols
};
let x1 = if x1_raw > x1_cap {
x1_cap
} else {
x1_raw
};
if x0 >= x1 {
return;
}
// Write each width-1 border cell via `put_lanes` so split wide partners on either edge and
// remaining columns of the same wide cluster blank while keeping each cell's own bg.
let fg_raw = heme_terminal::pack_color(bstyle.fg) as u64;
let la: [u64; 1] = [heme_terminal::pack_cell_a(cp, bstyle.attr, 1)];
let mut lb: [u64; 1] = [0];
for cx in x0..x1 {
lb[0] = fg_raw | ((heme_terminal::unpack_bg_raw(heme_terminal::cell(g, cx, ryo).b) as u64) << 32);
let _ = heme_terminal::put_lanes(g, ryo, cx, &la, &lb);
}
}

/// Paints a 1-column overlay partial border across `[vy0, vy1)` at `cx` without heap allocations,
/// preserving each cell's underlying background (including split wide-glyph continuations and
/// uncovered neighbor cells blanked on the left or right boundary) while honoring `g.clip`.
pub(crate) fn ov_vline(g: &mut heme_terminal::Grid, cx: u64, vy0: i64, vy1: i64, cp: u32, bstyle: heme_terminal::Style) {
let clip = heme_terminal::clip_rect(g);
if clip.is_empty() || cx >= g.cols || cx < clip.x as u64 || cx >= clip.right() {
return;
}
let y0_raw = if vy0 < 0 {
0u64
} else {
vy0 as u64
};
let y1_raw = if vy1 <= 0 {
0u64
} else {
vy1 as u64
};
let cy0 = clip.y as u64;
let cy1 = clip.bottom();
let y0 = if y0_raw < cy0 {
cy0
} else {
y0_raw
};
let y1_cap = if cy1 < g.rows {
cy1
} else {
g.rows
};
let y1 = if y1_raw > y1_cap {
y1_cap
} else {
y1_raw
};
if y0 >= y1 {
return;
}
let fg_raw = heme_terminal::pack_color(bstyle.fg) as u64;
let la: [u64; 1] = [heme_terminal::pack_cell_a(cp, bstyle.attr, 1)];
let mut lb: [u64; 1] = [0];
for ryo in y0..y1 {
lb[0] = fg_raw | ((heme_terminal::unpack_bg_raw(heme_terminal::cell(g, cx, ryo).b) as u64) << 32);
let _ = heme_terminal::put_lanes(g, ryo, cx, &la, &lb);
}
}

/// Clears `area` for an overlay without erasing the background of uncovered wide-glyph halves
/// split across the rectangle's left or right edge (unlike `terminal.clear_rect`, `put_lanes` blanks
/// split neighbors with `tb_blank_keep_bg`).
pub(crate) fn ov_clear_rect(g: &mut heme_terminal::Grid, area: heme_ui_tokens::Area, style: heme_terminal::Style) {
let clip = heme_terminal::clip_rect(g);
if clip.is_empty() || area.w == 0 || area.h == 0 {
return;
}
let x0 = (area.x as u64).max(clip.x as u64);
let y0 = (area.y as u64).max(clip.y as u64);
let x1_cap = clip.right().min(g.cols);
let y1_cap = clip.bottom().min(g.rows);
let x1 = (area.x as u64 + area.w as u64).min(x1_cap);
let y1 = (area.y as u64 + area.h as u64).min(y1_cap);
if x0 >= x1 || y0 >= y1 {
return;
}
let la: [u64; 1] = [heme_terminal::pack_cell_a(32, style.attr, 1)];
let lb: [u64; 1] = [heme_terminal::pack_cell_b(style.fg, style.bg)];
let has_left = x0 > 0;
let rx = x1 - 1;
let has_right = x1 < g.cols && (!has_left || rx > x0);
if has_left || has_right {
for ryo in y0..y1 {
if has_left {
let _ = heme_terminal::put_lanes(g, ryo, x0, &la, &lb);
}
if has_right {
let _ = heme_terminal::put_lanes(g, ryo, rx, &la, &lb);
}
}
}
heme_terminal::clear_rect(g, area, style);
}

/// Clears the interior of a node with a partial border (strictly inside its border strips).
pub(crate) fn clear_partial_bg(g: &mut heme_terminal::Grid, spec: &PartialBg) {
let (bt, br, bb, bl) = border_insets(spec.border);
let fx0 = (spec.raw.x + bl as i64).max(spec.clip.x);
let fy0 = (spec.raw.y + bt as i64).max(spec.clip.y);
let fx1 = (spec.raw.x + spec.raw.w as i64 - br as i64).min(spec.clip.x + spec.clip.w as i64);
let fy1 = (spec.raw.y + spec.raw.h as i64 - bb as i64).min(spec.clip.y + spec.clip.h as i64);
if fx1 > fx0 && fy1 > fy0 {
let fill_a = heme_ui_tokens::Area::new(fx0 as u16, fy0 as u16, (fx1 - fx0) as u16, (fy1 - fy0) as u16);
let fill_st = raw_to_term_style(0, spec.eff_bg, spec.fill_attr);
if spec.is_ov {
ov_clear_rect(g, fill_a, fill_st);
} else {
heme_terminal::clear_rect(g, fill_a, fill_st);
}
}
}

/// Resolves a node's effective background color and clears its visible surface when needed.
/// Returns `(eff_bg, need_bg)`.
pub(crate) fn clear_surface(g: &mut heme_terminal::Grid, theme: &Theme, spec: &SurfaceSpec) -> (u32, bool) {
let eff_bg = if spec.st.bg != 0 {
spec.st.bg
} else if (spec.ff & FOCUS_SELECTED) != 0 && !theme.selected.is_default() {
theme.selected.raw()
} else if matches!(spec.kind, NodeKind::Button) && (spec.ff & FOCUS_DISABLED) == 0 && (spec.ff & FOCUS_PRIMARY) != 0 && !theme.accent.foreground.is_default() {
theme.accent.foreground.raw()
} else if matches!(spec.kind, NodeKind::Button) && (spec.ff & FOCUS_DISABLED) == 0 && (spec.ff & FOCUS_ACTIVE) != 0 && !theme.selected.is_default() {
theme.selected.raw()
} else if matches!(spec.kind, NodeKind::Overlay) && !theme.overlay.is_default() {
theme.overlay.raw()
} else {
spec.parent_bg
};
let own_sel = (spec.ff & FOCUS_SELECTED) != 0;
let is_ov_node = matches!(spec.kind, NodeKind::Overlay);
let need_bg = eff_bg != spec.parent_bg || (spec.st.bg != 0 && !spec.bg_clean) || (own_sel && spec.low_sel_attr != 0) || is_ov_node || matches!(spec.kind, NodeKind::Input);
if need_bg {
if spec.partial_border {
// Overlay partial borders paint before the interior clear so `put_lanes`
// captures each split wide-glyph cell's bg before `clear_rect` blanks it.
if !is_ov_node {
clear_partial_bg(g, &PartialBg { border: spec.st.border, raw: spec.rect, clip: RawRect { x: spec.vis.x as i64, y: spec.vis.y as i64, w: spec.vis.w as u64, h: spec.vis.h as u64 }, eff_bg, fill_attr: spec.fill_attr, is_ov: false });
}
} else if is_ov_node {
ov_clear_rect(g, spec.vis, raw_to_term_style(0, eff_bg, spec.fill_attr));
} else {
heme_terminal::clear_rect(g, spec.vis, raw_to_term_style(0, eff_bg, spec.fill_attr));
}
}
(eff_bg, need_bg)
}

/// Draws a full node border whose unclipped bounds fall outside `u16` `Area` range, clipping
/// edges and corners against `[0, cols_i) x [0, rows_i)`.
pub(crate) fn draw_clipped_border(g: &mut heme_terminal::Grid, border: u8, bstyle: heme_terminal::Style, raw_x: i64, raw_y: i64, raw_w: u64, raw_h: u64, vis: heme_ui_tokens::Area, cols_i: i64, rows_i: i64) {
let x0 = raw_x;
let y0 = raw_y;
let x1 = raw_x + raw_w as i64 - 1;
let y1 = raw_y + raw_h as i64 - 1;
let is_ascii = matches!(g.glyphs, heme_terminal::Glyphs::Ascii);
let gl = heme_terminal::border_glyphs(border_kind(border));
let ch_h = rt::text::Char(if is_ascii {
45
} else {
gl.horizontal
});
let ch_v = rt::text::Char(if is_ascii {
124
} else {
gl.vertical
});
let ch_tl = rt::text::Char(if is_ascii {
43
} else {
gl.top_left
});
let ch_tr = rt::text::Char(if is_ascii {
43
} else {
gl.top_right
});
let ch_bl = rt::text::Char(if is_ascii {
43
} else {
gl.bottom_left
});
let ch_br = rt::text::Char(if is_ascii {
43
} else {
gl.bottom_right
});
if raw_h == 1 {
if y0 >= 0 && y0 < rows_i {
heme_terminal::fill_rect(g, heme_ui_tokens::Area::new(vis.x, y0 as u16, vis.w, 1), ch_h, bstyle);
}
} else if raw_w == 1 {
if x0 >= 0 && x0 < cols_i {
heme_terminal::fill_rect(g, heme_ui_tokens::Area::new(x0 as u16, vis.y, 1, vis.h), ch_v, bstyle);
}
} else {
let hx0 = (x0 + 1).max(0);
let hx1 = x1.min(cols_i);
if hx1 > hx0 {
if y0 >= 0 && y0 < rows_i {
heme_terminal::fill_rect(g, heme_ui_tokens::Area::new(hx0 as u16, y0 as u16, (hx1 - hx0) as u16, 1), ch_h, bstyle);
}
if y1 >= 0 && y1 < rows_i {
heme_terminal::fill_rect(g, heme_ui_tokens::Area::new(hx0 as u16, y1 as u16, (hx1 - hx0) as u16, 1), ch_h, bstyle);
}
}
let hy0 = (y0 + 1).max(0);
let hy1 = y1.min(rows_i);
if hy1 > hy0 {
if x0 >= 0 && x0 < cols_i {
heme_terminal::fill_rect(g, heme_ui_tokens::Area::new(x0 as u16, hy0 as u16, 1, (hy1 - hy0) as u16), ch_v, bstyle);
}
if x1 >= 0 && x1 < cols_i {
heme_terminal::fill_rect(g, heme_ui_tokens::Area::new(x1 as u16, hy0 as u16, 1, (hy1 - hy0) as u16), ch_v, bstyle);
}
}
if x0 >= 0 && x0 < cols_i && y0 >= 0 && y0 < rows_i {
heme_terminal::put_char(g, x0 as u64, y0 as u64, ch_tl, bstyle);
}
if x1 >= 0 && x1 < cols_i && y0 >= 0 && y0 < rows_i {
heme_terminal::put_char(g, x1 as u64, y0 as u64, ch_tr, bstyle);
}
if x0 >= 0 && x0 < cols_i && y1 >= 0 && y1 < rows_i {
heme_terminal::put_char(g, x0 as u64, y1 as u64, ch_bl, bstyle);
}
if x1 >= 0 && x1 < cols_i && y1 >= 0 && y1 < rows_i {
heme_terminal::put_char(g, x1 as u64, y1 as u64, ch_br, bstyle);
}
}
}

/// Resolves border foreground contrast and attributes, then paints partial, full, or clipped
/// borders (plus the deferred interior clear for partial-bordered overlays).
/// Caller ensures `!is_divider && border != BORDER_NONE` and a non-empty visible rectangle `vis`.
pub(crate) fn draw_border(g: &mut heme_terminal::Grid, theme: &Theme, spec: &BorderSpec) {
let partial_border = border_is_partial(spec.border);
let is_active = (spec.ff & FOCUS_ACTIVE) != 0;
let explicit_bfg = partial_border && spec.border_fg != 0;
let from_focus = !explicit_bfg && is_active && !theme.border_focus.is_default();
let bfg_raw = if explicit_bfg {
spec.border_fg
} else if from_focus {
theme.border_focus.raw()
} else if spec.border_fg != 0 {
spec.border_fg
} else {
theme.border.raw()
};
let border_bg = if partial_border {
spec.parent_bg
} else {
spec.eff_bg
};
let bfg = if !partial_border && (from_focus || spec.border_fg == 0) && border_bg != 0 && bfg_raw == border_bg {
let alt = if border_bg == theme.accent.foreground.raw() {
primary_contrast_fg(theme)
} else {
0
};
if alt != 0 && alt != border_bg {
alt
} else if theme.text.foreground.raw() != border_bg {
theme.text.foreground.raw()
} else {
bfg_raw
}
} else {
bfg_raw
};
let battr = (if is_active && !explicit_bfg {
heme_ui_tokens::ATTR_BOLD
} else {
0
}) | spec.fill_attr;
let bstyle = raw_to_term_style(bfg, border_bg, battr);
if partial_border {
let vx0 = spec.vis.x as i64;
let vy0 = spec.vis.y as i64;
let vx1 = vx0 + spec.vis.w as i64;
let vy1 = vy0 + spec.vis.h as i64;
let is_ascii = matches!(g.glyphs, heme_terminal::Glyphs::Ascii);
let (bt, br, _bb, bl) = border_insets(spec.border);
if bt > 0 && spec.rect.y >= 0 && spec.rect.y < spec.rows_i {
let cp_h = if is_ascii {
45u32
} else {
0x2500
};
if spec.is_ov {
ov_hline(g, vx0, vx1, spec.rect.y as u64, cp_h, bstyle);
} else {
heme_terminal::fill_rect(g, heme_ui_tokens::Area::new(spec.vis.x, spec.rect.y as u16, spec.vis.w, 1), rt::text::Char(cp_h), bstyle);
}
}
if bl > 0 && spec.rect.x >= 0 && spec.rect.x < spec.cols_i {
let cp_l = if is_ascii {
124u32
} else if spec.border == BORDER_LEFT_THIN {
0x2502
} else {
0x2503
};
if spec.is_ov {
ov_vline(g, spec.rect.x as u64, vy0, vy1, cp_l, bstyle);
} else {
heme_terminal::fill_rect(g, heme_ui_tokens::Area::new(spec.rect.x as u16, spec.vis.y, 1, spec.vis.h), rt::text::Char(cp_l), bstyle);
}
}
if br > 0 {
let rx = spec.rect.x + spec.rect.w as i64 - 1;
if rx >= 0 && rx < spec.cols_i {
let cp_r = if is_ascii {
124u32
} else {
0x2503
};
if spec.is_ov {
ov_vline(g, rx as u64, vy0, vy1, cp_r, bstyle);
} else {
heme_terminal::fill_rect(g, heme_ui_tokens::Area::new(rx as u16, spec.vis.y, 1, spec.vis.h), rt::text::Char(cp_r), bstyle);
}
}
}
if spec.is_ov {
clear_partial_bg(g, &PartialBg { border: spec.border, raw: spec.rect, clip: RawRect { x: vx0, y: vy0, w: spec.vis.w as u64, h: spec.vis.h as u64 }, eff_bg: spec.eff_bg, fill_attr: spec.fill_attr, is_ov: true });
}
} else if spec.rect.x >= 0 && spec.rect.y >= 0 && (spec.rect.x + spec.rect.w as i64) <= 65535 && (spec.rect.y + spec.rect.h as i64) <= 65535 {
let raw_area = heme_ui_tokens::Area::new(spec.rect.x as u16, spec.rect.y as u16, spec.rect.w as u16, spec.rect.h as u16);
if matches!(g.glyphs, heme_terminal::Glyphs::Ascii) {
ascii_box(g, raw_area, bstyle);
} else {
heme_terminal::draw_box(g, raw_area, border_kind(spec.border), bstyle);
}
} else {
draw_clipped_border(g, spec.border, bstyle, spec.rect.x, spec.rect.y, spec.rect.w, spec.rect.h, spec.vis, spec.cols_i, spec.rows_i);
}
}

/// Dispatches visible leaf-node widgets to their specialized `tpnt_paint_*` routines.
pub(crate) fn paint_leaf(d: &Decl, theme: &Theme, g: &mut heme_terminal::Grid, sc: &mut PaintScratch, spec: &LeafSpec) {
match spec.kind {
NodeKind::Text => {
if has_visible_area(spec.rect.x, spec.rect.y, spec.rect.w, spec.rect.h, spec.cur_clip, g.cols, g.rows) {
paint_text(d, theme, g, spec.ixu, spec.st_leaf, spec.eff_bg, spec.rect.x, spec.rect.y, spec.rect.w, spec.rect.h);
}
},
NodeKind::RichText => {
if has_visible_area(spec.rect.x, spec.rect.y, spec.rect.w, spec.rect.h, spec.cur_clip, g.cols, g.rows) {
paint_rich(d, theme, g, spec.ixu, spec.st_leaf, spec.eff_bg, spec.rect.x, spec.rect.y, spec.rect.w, spec.rect.h);
}
},
NodeKind::Divider | NodeKind::DividerV => {
if has_visible_area(spec.rect.x, spec.rect.y, spec.rect.w, spec.rect.h, spec.cur_clip, g.cols, g.rows) {
paint_divider(d, theme, g, spec.ixu, spec.st_leaf, spec.eff_bg, spec.rect.x, spec.rect.y, spec.rect.w, spec.rect.h);
}
},
NodeKind::Button => {
if has_visible_area(spec.rect.x, spec.rect.y, spec.rect.w, spec.rect.h, spec.cur_clip, g.cols, g.rows) {
paint_button(d, theme, g, WidgetPaint { idx: spec.ixu, st: spec.st_leaf, ff: spec.ff, eff_bg: spec.eff_bg, inner: spec.rect });
}
},
NodeKind::Badge => {
if has_visible_area(spec.rect.x, spec.rect.y, spec.rect.w, 1, spec.cur_clip, g.cols, g.rows) {
paint_badge(d, theme, g, spec.ixu, spec.st_leaf, spec.eff_bg, spec.rect.x, spec.rect.y, spec.rect.w);
}
},
NodeKind::Progress => {
if has_visible_area(spec.rect.x, spec.rect.y, spec.rect.w, 1, spec.cur_clip, g.cols, g.rows) {
paint_progress(d, theme, g, spec.ixu, spec.st_leaf, spec.eff_bg, spec.rect.x, spec.rect.y, spec.rect.w);
}
},
NodeKind::Input => {
if has_visible_area(spec.rect.x, spec.rect.y, spec.rect.w, spec.rect.h, spec.cur_clip, g.cols, g.rows) {
paint_input(d, theme, g, WidgetPaint { idx: spec.ixu, st: spec.st_leaf, ff: spec.ff, eff_bg: spec.eff_bg, inner: spec.rect }, sc);
}
},
NodeKind::Box | NodeKind::Row | NodeKind::Col | NodeKind::Scroll | NodeKind::Overlay | NodeKind::Spacer | NodeKind::Canvas => {},
}
}

pub(crate) fn paint_node(d: &Decl, l: &Laid, theme: &Theme, g: &mut heme_terminal::Grid, node: NodePaint, sc: &mut PaintScratch) -> bool {
let iu = node.iu;
let ox = node.ox;
let oy = node.oy;
let parent_bg = node.parent_bg;
let depth = node.depth;
let in_selected = node.in_selected;
let bg_clean = node.bg_clean;
let ixu = iu as u64;
if depth >= MAX_TREE_DEPTH || ixu >= d.len() || ixu >= l.rect.len() as u64 || ixu >= l.inner.len() as u64 {
return true;
}
let kind = d.kind[ixu as usize];
if matches!(kind, NodeKind::Overlay) && depth > 0 {
return true;
}
let rect = l.rect[ixu as usize];
let inner = l.inner[ixu as usize];
let raw_x = sat_add(ox, l.pos_x[ixu as usize]);
let raw_y = sat_add(oy, l.pos_y[ixu as usize]);
let raw_w = rect.w as u64;
let raw_h = rect.h as u64;
let raw_x_ok = add_ok(ox, l.pos_x[ixu as usize]) && add_ok(raw_x, raw_w as i64);
let raw_y_ok = add_ok(oy, l.pos_y[ixu as usize]) && add_ok(raw_y, raw_h as i64);
let raw_x1 = sat_add(raw_x, raw_w as i64);
let raw_y1 = sat_add(raw_y, raw_h as i64);
let cols_i = if g.cols > 65535 {
65535i64
} else {
g.cols as i64
};
let rows_i = if g.rows > 65535 {
65535i64
} else {
g.rows as i64
};
let vx0 = raw_x.max(0);
let vy0 = raw_y.max(0);
let vx1 = raw_x1.min(cols_i);
let vy1 = raw_y1.min(rows_i);
if raw_w == 0 || raw_h == 0 || vx1 <= vx0 || vy1 <= vy0 {
return true;
}
let vis = heme_ui_tokens::Area::new(vx0 as u16, vy0 as u16, (vx1 - vx0) as u16, (vy1 - vy0) as u16);
let st = d.style[ixu as usize];
let ff = d.focus_flags[ixu as usize];
let is_divider = matches!(kind, NodeKind::Divider | NodeKind::DividerV);
let partial_border = !is_divider && border_is_partial(st.border);
let is_ov_node = matches!(kind, NodeKind::Overlay);
let child_sel = if is_ov_node {
false
} else {
in_selected || (ff & FOCUS_SELECTED) != 0
};
let low_sel_attr = text_low_sel_attr(theme, child_sel);
let fill_attr = if low_sel_attr != 0 {
heme_ui_tokens::ATTR_REVERSE
} else {
0
};
let (eff_bg, need_bg) = clear_surface(g, theme, &SurfaceSpec { kind, st, ff, parent_bg, bg_clean, partial_border, low_sel_attr, fill_attr, rect: RawRect { x: raw_x, y: raw_y, w: raw_w, h: raw_h }, vis });
if !is_divider && st.border != BORDER_NONE {
draw_border(g, theme, &BorderSpec { border: st.border, border_fg: d.aux_color[ixu as usize], ff, parent_bg, eff_bg, fill_attr, is_ov: is_ov_node, rect: RawRect { x: raw_x, y: raw_y, w: raw_w, h: raw_h }, vis, cols_i, rows_i });
}
let ix = sat_add(ox, l.in_x[ixu as usize]);
let iy = sat_add(oy, l.in_y[ixu as usize]);
let inner_w = inner.w as u64;
let inner_h = inner.h as u64;
let clip_a = shifted_clip(ix, iy, inner_w, inner_h, vis);
let need_clip = clips_children(st, kind);
if need_clip {
heme_terminal::push_clip(g, clip_a);
}
let mut st_leaf = st;
st_leaf.attr = st.attr | low_sel_attr;
let ix_end_ok = add_ok(ox, l.in_x[ixu as usize]) && add_ok(oy, l.in_y[ixu as usize]) && add_ok(ix, inner_w as i64) && add_ok(iy, inner_h as i64);
let inner_in_rect = raw_x_ok && raw_y_ok && ix_end_ok && ix >= raw_x && iy >= raw_y && (ix + inner_w as i64) <= raw_x1 && (iy + inner_h as i64) <= raw_y1;
let (cbt, cbr, cbb, cbl) = if !is_divider && st.border != BORDER_NONE {
border_insets(st.border)
} else {
(0, 0, 0, 0)
};
let inner_in_clear = inner_in_rect && raw_w >= cbl as u64 + cbr as u64 && raw_h >= cbt as u64 + cbb as u64 && ix >= raw_x + cbl as i64 && iy >= raw_y + cbt as i64 && (ix + inner_w as i64) <= raw_x1 - cbr as i64 && (iy + inner_h as i64) <= raw_y1 - cbb as i64;
let base_clean = (need_bg || bg_clean) && inner_in_clear;
let mut contained = need_clip || (inner_in_rect && (!matches!(kind, NodeKind::Badge | NodeKind::Progress) || iy < raw_y1));
let cur_clip = heme_terminal::clip_rect(g);
match kind {
NodeKind::Text | NodeKind::RichText | NodeKind::Divider | NodeKind::DividerV | NodeKind::Button | NodeKind::Badge | NodeKind::Progress | NodeKind::Input => {
paint_leaf(d, theme, g, sc, &LeafSpec { ixu, kind, st_leaf, ff, eff_bg, rect: RawRect { x: ix, y: iy, w: inner_w, h: inner_h }, cur_clip });
},
NodeKind::Scroll => {
if !clip_a.is_empty() && !cur_clip.is_empty() {
// Match tpnt_node_bounds and tlay_hit_node: a missing slot uses zero scroll offset and no scrollbar.
let (child_ox, child_oy) = apply_scroll(d, ixu, kind, ox, oy);
let content_w = tui_scroll_content_w(d, l, ixu, inner_w, inner_h);
if content_w < inner_w {
let cclip = shifted_clip(ix, iy, content_w, inner_h, vis);
heme_terminal::push_clip(g, cclip);
let _ = paint_children(d, l, theme, g, ChildPaintPass { parent_idx: ixu, ox: child_ox, oy: child_oy, bg: eff_bg, depth, in_selected: child_sel, axis: PaintAxis::Col, parent_clips: true, inner_clean: base_clean }, sc);
heme_terminal::pop_clip(g);
} else {
let _ = paint_children(d, l, theme, g, ChildPaintPass { parent_idx: ixu, ox: child_ox, oy: child_oy, bg: eff_bg, depth, in_selected: child_sel, axis: PaintAxis::Col, parent_clips: true, inner_clean: base_clean }, sc);
}
if let Some(slot) = scroll_slot(d, ixu) {
paint_scrollbar(d, g, theme, l, ixu, slot, eff_bg, fill_attr, ix, iy, inner_w, inner_h);
}
}
},
NodeKind::Box => {
contained = paint_children(d, l, theme, g, ChildPaintPass { parent_idx: ixu, ox, oy, bg: eff_bg, depth, in_selected: child_sel, axis: PaintAxis::Stack, parent_clips: need_clip, inner_clean: base_clean }, sc) && (need_clip || inner_in_rect);
},
NodeKind::Row => {
contained = paint_children(d, l, theme, g, ChildPaintPass { parent_idx: ixu, ox, oy, bg: eff_bg, depth, in_selected: child_sel, axis: PaintAxis::Row, parent_clips: need_clip, inner_clean: base_clean }, sc) && (need_clip || inner_in_rect);
},
NodeKind::Col => {
contained = paint_children(d, l, theme, g, ChildPaintPass { parent_idx: ixu, ox, oy, bg: eff_bg, depth, in_selected: child_sel, axis: PaintAxis::Col, parent_clips: need_clip, inner_clean: base_clean }, sc) && (need_clip || inner_in_rect);
},
NodeKind::Overlay => {
let _ = paint_children(d, l, theme, g, ChildPaintPass { parent_idx: ixu, ox, oy, bg: eff_bg, depth, in_selected: false, axis: PaintAxis::Col, parent_clips: true, inner_clean: base_clean }, sc);
},
NodeKind::Spacer | NodeKind::Canvas => {},
}
if need_clip {
heme_terminal::pop_clip(g);
}
contained
}
