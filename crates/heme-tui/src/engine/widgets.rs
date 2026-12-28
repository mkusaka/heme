//! `pkg/tui/engine/widgets.blood`.
use crate::*;

/// Partial-block glyphs for the 1..7 eighths of a progress cell.
pub(crate) const EIGHTHS: [u32; 7] = [0x258f, 0x258e, 0x258d, 0x258c, 0x258b, 0x258a, 0x2589];

pub(crate) fn ascii_box(g: &mut heme_terminal::Grid, r: heme_ui_tokens::Area, ts: heme_terminal::Style) {
if r.w == 0 || r.h == 0 {} else if r.h == 1 {
heme_terminal::fill_rect(g, r, rt::text::Char(45), ts);
} else if r.w == 1 {
heme_terminal::fill_rect(g, r, rt::text::Char(124), ts);
} else {
let x0 = r.x as u64;
let y0 = r.y as u64;
let x1 = r.right() - 1;
let y1 = r.bottom() - 1;
let plus = rt::text::Char(43);
heme_terminal::put_char(g, x0, y0, plus, ts);
heme_terminal::put_char(g, x1, y0, plus, ts);
heme_terminal::put_char(g, x0, y1, plus, ts);
heme_terminal::put_char(g, x1, y1, plus, ts);
if r.w > 2 {
let mid_w = r.w as u64 - 2;
heme_terminal::fill_rect(g, heme_ui_tokens::Area::new((x0 + 1) as u16, r.y, mid_w as u16, 1), rt::text::Char(45), ts);
heme_terminal::fill_rect(g, heme_ui_tokens::Area::new((x0 + 1) as u16, y1 as u16, mid_w as u16, 1), rt::text::Char(45), ts);
}
if r.h > 2 {
let mid_h = r.h as u64 - 2;
heme_terminal::fill_rect(g, heme_ui_tokens::Area::new(r.x, (y0 + 1) as u16, 1, mid_h as u16), rt::text::Char(124), ts);
heme_terminal::fill_rect(g, heme_ui_tokens::Area::new(x1 as u16, (y0 + 1) as u16, 1, mid_h as u16), rt::text::Char(124), ts);
}
}
}

pub(crate) fn paint_divider(d: &Decl, theme: &Theme, g: &mut heme_terminal::Grid, idx: u64, st: TuiStyle, eff_bg: u32, ix: i64, iy: i64, inner_w: u64, inner_h: u64) {
if inner_w == 0 || inner_h == 0 {} else {
let fg = if st.fg != 0 {
st.fg
} else {
theme.border.raw()
};
let ts = raw_to_term_style(fg, eff_bg, st.attr);
let a = clipped_area(ix, iy, inner_w, inner_h, g.cols, g.rows);
if a.is_empty() {} else if matches!(d.kind[idx as usize], NodeKind::DividerV) {
if matches!(g.glyphs, heme_terminal::Glyphs::Ascii) {
heme_terminal::fill_rect(g, heme_ui_tokens::Area::new(a.x, a.y, 1, a.h), rt::text::Char(124), ts);
} else {
heme_terminal::vline(g, a.x as u64, a.y as u64, a.h as u64, border_kind(st.border), ts);
}
} else {
if matches!(g.glyphs, heme_terminal::Glyphs::Ascii) {
heme_terminal::fill_rect(g, heme_ui_tokens::Area::new(a.x, a.y, a.w, 1), rt::text::Char(45), ts);
} else {
heme_terminal::hline(g, a.x as u64, a.y as u64, a.w as u64, border_kind(st.border), ts);
}
}
}
}

/// Contrasting ground color for accent-filled primary buttons (falls back to `theme.sunken`
/// when `theme.base` is default under `ground.follow == true`; stays `0` on C16/Mono).
#[inline]
pub(crate) fn primary_contrast_fg(theme: &Theme) -> u32 {
if !theme.base.is_default() {
theme.base.raw()
} else {
theme.sunken.raw()
}
}

pub(crate) fn paint_button(d: &Decl, theme: &Theme, g: &mut heme_terminal::Grid, spec: WidgetPaint) {
let off = d.text_off[spec.idx as usize] as u64;
let end0 = off + d.text_len[spec.idx as usize] as u64;
let end = if end0 > d.text.len() as u64 {
d.text.len() as u64
} else {
end0
};
if off >= end || spec.inner.w == 0 || spec.inner.h == 0 {} else {
let disabled = (spec.ff & FOCUS_DISABLED) != 0;
let active = (spec.ff & FOCUS_ACTIVE) != 0;
let primary = (spec.ff & FOCUS_PRIMARY) != 0;
let mono_like = theme.depth == heme_terminal::ColorDepth::Mono || theme.depth == heme_terminal::ColorDepth::C16;
let primary_fg = primary_contrast_fg(theme);
let fg = if disabled {
theme.faint.foreground.raw()
} else if spec.st.fg != 0 {
spec.st.fg
} else if primary && spec.eff_bg == theme.accent.foreground.raw() && primary_fg != 0 && primary_fg != spec.eff_bg {
primary_fg
} else {
theme.text.foreground.raw()
};
let attr_base = if disabled {
spec.st.attr | theme.faint.attributes | heme_ui_tokens::ATTR_DIM
} else {
let a0 = spec.st.attr | (if primary {
heme_ui_tokens::ATTR_BOLD
} else {
0
}) | (if active {
heme_ui_tokens::ATTR_BOLD | heme_ui_tokens::ATTR_UNDERLINE
} else {
0
}) | (if active && mono_like {
heme_ui_tokens::ATTR_REVERSE
} else {
0
});
a0
};
let ts = raw_to_term_style(fg, spec.eff_bg, attr_base);
let lw = heme_ui_tokens::str_width_range_with(&d.text, off, end, g.width_method, 0);
let pad_x = if spec.inner.w > lw {
(spec.inner.w - lw) / 2
} else {
0
};
let pad_y = if spec.inner.h > 1 {
(spec.inner.h - 1) / 2
} else {
0
};
let bx = spec.inner.x + pad_x as i64;
let by = spec.inner.y + pad_y as i64;
let maxc = spec.inner.w.saturating_sub(pad_x);
let _ = put_range(g, bx, by, maxc, &d.text, off, end, ts);
}
}

pub(crate) fn paint_badge(d: &Decl, theme: &Theme, g: &mut heme_terminal::Grid, idx: u64, st: TuiStyle, eff_bg: u32, ix: i64, iy: i64, inner_w: u64) {
let off = d.text_off[idx as usize] as u64;
let end0 = off + d.text_len[idx as usize] as u64;
let end = if end0 > d.text.len() as u64 {
d.text.len() as u64
} else {
end0
};
if off >= end || inner_w == 0 {} else {
let fg = if st.fg != 0 {
st.fg
} else {
theme.text.foreground.raw()
};
let ts = raw_to_term_style(fg, eff_bg, st.attr);
let _ = put_range(g, ix, iy, inner_w, &d.text, off, end, ts);
}
}

pub(crate) fn paint_progress(d: &Decl, theme: &Theme, g: &mut heme_terminal::Grid, idx: u64, st: TuiStyle, eff_bg: u32, ix: i64, iy: i64, inner_w: u64) {
if inner_w == 0 || iy < 0 || idx >= d.slot.len() as u64 || idx >= d.aux_color.len() as u64 {} else {
let pm0 = d.slot[idx as usize];
let pm = if pm0 > 1000 {
1000u64
} else {
pm0 as u64
};
let fg = if st.fg != 0 {
st.fg
} else {
theme.accent.foreground.raw()
};
let tfg = if d.aux_color[idx as usize] != 0 {
d.aux_color[idx as usize]
} else {
theme.faint.foreground.raw()
};
let fstyle = raw_to_term_style(fg, eff_bg, st.attr);
let tstyle = raw_to_term_style(tfg, eff_bg, st.attr);
let ascii = matches!(g.glyphs, heme_terminal::Glyphs::Ascii);
let eighths = (inner_w * 8 * pm) / 1000;
let full = eighths / 8;
let rem = eighths % 8;
let row = iy as u64;
for k in 0..inner_w {
let px = ix + k as i64;
if px >= 0 {
let filled_n = k < full;
let partial_n = k == full && rem > 0;
let cp = if ascii {
if filled_n || (k == full && rem >= 4) {
35u32
} else {
45
}
} else if filled_n {
0x2588
} else if partial_n {
let idx8 = rem - 1;
EIGHTHS[idx8 as usize]
} else {
0x2591
};
let filled = if ascii {
filled_n || (k == full && rem >= 4)
} else {
filled_n || partial_n
};
let sty = if filled {
fstyle
} else {
tstyle
};
heme_terminal::put_char(g, px as u64, row, rt::text::Char(cp), sty);
}
}
}
}

pub(crate) fn paint_input(d: &Decl, theme: &Theme, g: &mut heme_terminal::Grid, spec: WidgetPaint, sc: &mut PaintScratch) {
if spec.idx >= d.slot.len() as u64 {
return;
}
let sidx = d.slot[spec.idx as usize] as u64;
if sidx < d.inputs.len() as u64 {
let slot = d.inputs[sidx as usize];
let off = d.text_off[spec.idx as usize] as u64;
let end0 = off + d.text_len[spec.idx as usize] as u64;
let end = if end0 > d.text.len() as u64 {
d.text.len() as u64
} else {
end0
};
let disabled = (spec.ff & FOCUS_DISABLED) != 0;
let fg = if disabled {
theme.faint.foreground.raw()
} else if spec.st.fg != 0 {
spec.st.fg
} else if slot.is_placeholder {
theme.faint.foreground.raw()
} else {
theme.text.foreground.raw()
};
let attr = if disabled {
spec.st.attr | theme.faint.attributes | heme_ui_tokens::ATTR_DIM
} else {
spec.st.attr | (if slot.is_placeholder {
theme.faint.attributes
} else {
0
})
};
let ts = raw_to_term_style(fg, spec.eff_bg, attr);
if spec.inner.w > 0 && spec.inner.h > 0 && off <= end {
let max_rows = if slot.multiline {
spec.inner.h
} else {
1
};
let span_off = d.span_off[spec.idx as usize] as u64;
let span_len = d.span_len[spec.idx as usize] as u64;
let total_sp = d.spans.len() as u64;
let limit_s = if span_off > total_sp {
total_sp
} else if span_len > total_sp - span_off {
total_sp
} else {
span_off + span_len
};
let clamped_len = limit_s.saturating_sub(span_off);
let has_spans = clamped_len > 0 && !slot.is_placeholder && !disabled;
let sorted_disjoint = if has_spans {
spans_sorted_disjoint(d, span_off, limit_s)
} else {
false
};
let mut cursor_s = if sorted_disjoint {
span_off
} else {
0
};
let mut runs_built = sorted_disjoint || !has_spans;
let mut pos = off;
let mut line_no = 0u64;
let mut row_i = 0u64;
while pos <= end && row_i < max_rows {
let (le, nl) = line_bounds(&d.text, pos, end);
if line_no >= slot.scroll_y as u64 {
let wy = spec.inner.y + row_i as i64;
if has_spans {
if !runs_built && wy >= 0 && le > pos {
flatten_spans_into_scratch(&d.spans, &d.span_attr, span_off, limit_s, pos - off, end - off, fg, spec.eff_bg, attr, sc);
runs_built = true;
}
cursor_s = put_scrolled_spans(g, d, sc, &ScrolledSpanSpec { x: spec.inner.x, y: wy, max_cols: spec.inner.w, base_off: off, from: pos, to: le, skip_cols: slot.scroll_x as u64, base_fg: fg, base_bg: spec.eff_bg, base_attr: attr, limit_s, sorted_disjoint, cursor_in: cursor_s });
} else {
put_scrolled(g, spec.inner.x, wy, spec.inner.w, &d.text, pos, le, slot.scroll_x as u64, ts);
}
row_i += 1;
}
line_no += 1;
if nl < end {
pos = nl + 1;
} else {
pos = end + 1;
}
}
}
let eff_clip = heme_terminal::clip_rect(g);
if (spec.ff & FOCUS_ACTIVE) != 0 && !disabled && !eff_clip.is_empty() && (slot.multiline || slot.cursor_row == slot.scroll_y) {
let want_x = spec.inner.x + slot.cursor_col as i64 - slot.scroll_x as i64;
let want_y = spec.inner.y + slot.cursor_row as i64 - slot.scroll_y as i64;
let cx0 = eff_clip.x as i64;
let cy0 = eff_clip.y as i64;
let cx1 = eff_clip.right() as i64 - 1;
let cy1 = eff_clip.bottom() as i64 - 1;
if want_x >= cx0 && want_x <= cx1 && want_y >= cy0 && want_y <= cy1 {
heme_terminal::set_cursor(g, want_x as u64, want_y as u64, true);
}
}
}
}

pub fn paint_scrollbar(d: &Decl, g: &mut heme_terminal::Grid, theme: &Theme, l: &Laid, idx: u64, slot: ScrollSlot, eff_bg: u32, sel_attr: u16, ix: i64, iy: i64, inner_w: u64, inner_h: u64) {
if tui_scroll_has_bar(d, l, idx, inner_w, inner_h) {
let clip = heme_terminal::clip_rect(g);
if clip.is_empty() {
return;
}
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
let clip_left = clip.x as i64;
let clip_top = clip.y as i64;
let clip_right = (clip.right() as i64).min(cols_i);
let clip_bot = (clip.bottom() as i64).min(rows_i);
if clip_left >= clip_right || clip_top >= clip_bot || iy >= clip_bot || sat_add_u64(iy, inner_h) <= clip_top {
return;
}
let total_h = l.content_h[idx as usize];
let track_x = sat_add_u64(ix, inner_w - 1);
if track_x >= clip_left && track_x < clip_right {
let max_scroll = total_h - inner_h;
let offs = slot.offset_y as u64;
let off_clamped = if offs > max_scroll {
max_scroll
} else {
offs
};
let raw_thumb = (inner_h * inner_h) / total_h;
let thumb_h = if raw_thumb < 1 {
1u64
} else if raw_thumb > inner_h {
inner_h
} else {
raw_thumb
};
let span = inner_h.saturating_sub(thumb_h);
let thumb_top = if max_scroll == 0 || span == 0 {
0u64
} else {
(off_clamped * span) / max_scroll
};
let ascii = matches!(g.glyphs, heme_terminal::Glyphs::Ascii);
let track_cp = if ascii {
124u32
} else {
0x2502
};
let thumb_cp = if ascii {
35u32
} else {
0x2588
};
let tstyle = raw_to_term_style(theme.border.raw(), eff_bg, sel_attr);
let hstyle = raw_to_term_style(theme.accent.foreground.raw(), eff_bg, sel_attr);
let col_u = track_x as u64;
for k in 0..inner_h {
let py = sat_add_u64(iy, k);
if py >= clip_bot {
break;
}
if py >= clip_top {
let is_thumb = k >= thumb_top && k < thumb_top + thumb_h;
let cp = if is_thumb {
thumb_cp
} else {
track_cp
};
let sty = if is_thumb {
hstyle
} else {
tstyle
};
heme_terminal::put_char(g, col_u, py as u64, rt::text::Char(cp), sty);
}
}
}
}
}
