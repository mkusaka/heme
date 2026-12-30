//! `pkg/tui/leaves.blood`.
use crate::*;

impl<Msg> View<Msg> {
/// Declares a plain text leaf with optional sizing, wrapping, truncation, alignment, and ink options.
pub fn text(&mut self, s: &str, options: TextOptions) {
let (off, len) = view_push_text(self, s);
let _ = view_push_text_node(self, off, len, options);
}
}

impl<Msg> View<Msg> {
/// Declares a plain text leaf from `s` immediately followed by `suffix` in one contiguous `Decl.text`
/// range (preserving warm-frame zero allocation without requiring callers to concatenate).
pub fn text_with_suffix(&mut self, s: &str, suffix: &str, options: TextOptions) {
let off = self.decl.text.len() as u64;
self.decl.text.push_str(s);
self.decl.text.push_str(suffix);
let _ = { let item_1__ = off as u32; let len = (self.decl.text.len() as u64 - off) as u32; view_push_text_node(self, item_1__, len, options) };
}
}

/// Appends valid UTF-8 bytes to `dst` in scalar-aligned `<= 23`-byte slices so each
/// `std.text.push_utf8` call stays inline (SSO) with zero temporary heap allocation.
pub(crate) fn view_push_utf8_chunks(dst: &mut Str, src: &[u8]) {
let n = src.len() as u64;
if n == 0 {
return;
}
rt::text_reserve(dst, n);
let mut pos = 0u64;
while pos < n {
let rem = n - pos;
let mut end = if rem > 23 {
pos + 23
} else {
n
};
while end > pos && end < n && (src[end as usize] & 0xC0) == 0x80 {
end -= 1;
}
if end == pos {
break;
}
match rt::text::push_utf8(dst, &src[pos as usize..end as usize]) { Ok(()) => {}, Err(Malformed { .. }) => dst.push_str(&rt::text::from_utf8_lossy(&src[pos as usize..end as usize])), };
pos = end;
}
}

impl<Msg> View<Msg> {
/// Declares an untrusted text leaf: strips terminal escape sequences and C0/C1/BiDi hazards.
/// Fast-paths clean strings (`!terminal.has_term_hazard(s)`) and reuses `View.sanitize_buf` via
/// `terminal.push_sanitized` so warm rebuilds perform zero heap allocations even with hazards.
pub fn text_untrusted(&mut self, s: &str, options: TextOptions) {
if !heme_terminal::has_term_hazard(s) {
self.text(s, options);
return;
}
self.sanitize_buf.clear();
heme_terminal::push_sanitized(&mut self.sanitize_buf, s, true);
let off = self.decl.text.len() as u64;
view_push_utf8_chunks(&mut self.decl.text, &self.sanitize_buf);
self.sanitize_buf.clear();
let _ = { let item_4__ = off as u32; let len = (self.decl.text.len() as u64 - off) as u32; view_push_text_node(self, item_4__, len, options) };
}
}

impl<Msg> View<Msg> {
/// Appends one styled span to the currently open `RichText` leaf.
pub fn span(&mut self, s: &str, style: Style) {
require_rich_ok(self.active_rich != NO_NODE);
let (off, len) = view_push_text(self, s);
self.decl.spans.push(RichSpan { off, len, fg: style.foreground.raw(), bg: style.background.raw() });
self.decl.span_attr.push(style.resolved_attributes());
}
}

impl<Msg> View<Msg> {
/// Appends one styled span with an OSC 8 hyperlink `url` to the currently open `RichText` leaf.
/// An empty `url` (or one stripped to empty by terminal sanitization) stays unlinked; empty `url`
/// avoids touching the link arena.
pub fn link_span(&mut self, s: &str, url: &str, style: Style) {
let span_idx = self.decl.spans.len() as u64 as u32;
self.span(s, style);
if url.is_empty() {
return;
}
let off = self.decl.link_text.len() as u64;
self.decl.link_text.push_str(url);
let len = (self.decl.link_text.len() as u64 - off) as u32;
self.decl.span_links.push(SpanLink { span: span_idx, off: off as u32, len });
}
}

impl<Msg> View<Msg> {
/// Declares an empty flexible or fixed spacer.
pub fn spacer(&mut self, width: Sizing, height: Sizing) {
let _ = view_push_node(self, &NodeSpec { kind: NodeKind::Spacer, w: width, h: height, id: Id::none(), style: TuiStyle { fg: 0, bg: 0, attr: 0, border: 0, gap: 0, align: 0, flags: 0 }, min_w: 0, max_w: 65535, min_h: 0, max_h: 65535, text_off: 0, text_len: 0, span_off: 0, span_len: 0, aux_color: 0, slot: 0, pad_sides: 0, msg_idx: NO_MSG, ff0: 0 });
}
}

impl<Msg> View<Msg> {
/// Declares a horizontal or vertical 1-cell divider line.
pub fn divider(&mut self, options: DividerOptions) {
let st = TuiStyle { fg: options.foreground.raw(), bg: options.background.raw(), attr: options.attributes, border: pack_border(options.border), gap: 0, align: 0, flags: 0 };
let vertical = matches!(options.axis, Axis::Vertical);
let kind = if vertical {
NodeKind::DividerV
} else {
NodeKind::Divider
};
let w = if vertical {
Sizing::fixed(1)
} else {
Sizing::Fill
};
let h = if vertical {
Sizing::Fill
} else {
Sizing::fixed(1)
};
let _ = view_push_node(self, &NodeSpec { kind, style: st, w, h, id: Id::none(), min_w: 0, max_w: 65535, min_h: 0, max_h: 65535, text_off: 0, text_len: 0, span_off: 0, span_len: 0, aux_color: 0, slot: 0, pad_sides: 0, msg_idx: NO_MSG, ff0: 0 });
}
}

impl<Msg> View<Msg> {
/// Declares a focusable, clickable button dispatching `on_press` when activated.
pub fn button(&mut self, key: &str, label: &str, on_press: Msg, options: ButtonOptions) {
let id = self.child_id(key);
let (off, len) = view_push_text(self, label);
let msg_i = if options.disabled {
NO_MSG
} else {
let mi = self.msgs.len() as u64 as i32;
self.msgs.push(on_press);
mi
};
let st = TuiStyle { fg: options.foreground.raw(), bg: options.background.raw(), attr: options.resolved_attributes(), border: pack_border(options.border), gap: 0, align: 0, flags: 0 };
let ff = FOCUS_CAN | (if options.disabled {
FOCUS_DISABLED
} else {
0
}) | (if matches!(options.emphasis, Emphasis::Primary) {
FOCUS_PRIMARY
} else {
0
});
let bi = options.border.insets();
let h = Sizing::fixed(1 + bi.top as u16 + bi.bottom as u16 + options.padding.top as u16 + options.padding.bottom as u16);
let _ = view_push_node(self, &NodeSpec { id, kind: NodeKind::Button, style: st, w: options.width, h, text_off: off, text_len: len, aux_color: options.border_color.raw(), pad_sides: pack_insets(options.padding), msg_idx: msg_i, ff0: ff, min_w: 0, max_w: 65535, min_h: 0, max_h: 65535, span_off: 0, span_len: 0, slot: 0 });
}
}

impl<Msg> View<Msg> {
/// Declares a compact inline badge/pill (`label` with 1-cell horizontal padding when `background` is set).
pub fn badge(&mut self, label: &str, style: Style) {
let (off, len) = view_push_text(self, label);
let st = TuiStyle { fg: style.foreground.raw(), bg: style.background.raw(), attr: style.resolved_attributes(), border: 0, gap: 0, align: 0, flags: 0 };
let pad = pack_insets(if style.background.is_default() {
Insets::zero()
} else {
Insets::x(1)
});
let _ = view_push_node(self, &NodeSpec { kind: NodeKind::Badge, style: st, w: Sizing::Hug, h: Sizing::fixed(1), min_h: 1, max_h: 1, text_off: off, text_len: len, pad_sides: pad, id: Id::none(), min_w: 0, max_w: 65535, span_off: 0, span_len: 0, aux_color: 0, slot: 0, msg_idx: NO_MSG, ff0: 0 });
}
}

impl<Msg> View<Msg> {
/// Declares a 1-row progress bar (`options.permille` clamped to `0..=1000`).
pub fn progress(&mut self, options: ProgressOptions) {
let pm = if options.permille > 1000 {
1000u32
} else {
options.permille as u32
};
let st = TuiStyle { fg: options.foreground.raw(), bg: options.background.raw(), attr: options.attributes, border: 0, gap: 0, align: 0, flags: 0 };
let _ = view_push_node(self, &NodeSpec { kind: NodeKind::Progress, style: st, w: options.width, h: Sizing::fixed(1), min_h: 1, max_h: 1, aux_color: options.track_color.raw(), slot: pm, id: Id::none(), min_w: 0, max_w: 65535, text_off: 0, text_len: 0, span_off: 0, span_len: 0, pad_sides: 0, msg_idx: NO_MSG, ff0: 0 });
}
}

impl<Msg> View<Msg> {
/// Declares a `Canvas` escape hatch; resolve its translated visible area via `canvas_area` or
/// `canvas_area_by_tag` after layout and paint via `paint_canvas` / `paint_each_canvas` (or in
/// single-canvas `render_with_canvas` / `paint_with_canvas`, where clipping is pre-applied).
/// Read `v.last_id()` (or `v.child_id(key)`) when you need its identity.
pub fn canvas(&mut self, key: &str, options: CanvasOptions) {
let id = self.child_id(key);
let slot = self.decl.canvases.len() as u64 as u32;
let st = TuiStyle { bg: options.background.raw(), flags: SFLAG_CLIP, fg: 0, attr: 0, border: 0, gap: 0, align: 0 };
let ff = if options.focusable {
FOCUS_CAN
} else {
0
};
let node = view_push_node(self, &NodeSpec { id, kind: NodeKind::Canvas, style: st, w: options.width, h: options.height, slot, ff0: ff, min_w: 0, max_w: 65535, min_h: 0, max_h: 65535, text_off: 0, text_len: 0, span_off: 0, span_len: 0, aux_color: 0, pad_sides: 0, msg_idx: NO_MSG });
self.decl.canvases.push(CanvasSlot { id, node, tag: options.tag });
}
}

impl<Msg> View<Msg> {
/// Declares a text input box showing `display_text` (or placeholder when `options.is_placeholder`).
/// Read `v.last_id()` (or `v.child_id(key)`) when you need its identity.
pub fn input_box(&mut self, key: &str, display_text: &str, options: InputOptions) {
let id = self.child_id(key);
let (off, len) = view_push_text(self, display_text);
let slot = self.decl.inputs.len() as u64 as u32;
let fg = if options.is_placeholder {
options.placeholder_color.raw()
} else {
options.foreground.raw()
};
let st = TuiStyle { fg, bg: options.background.raw(), attr: options.resolved_attributes(), border: pack_border(options.border), flags: SFLAG_CLIP, gap: 0, align: 0 };
let ff = FOCUS_CAN | (if options.disabled {
FOCUS_DISABLED
} else {
0
});
let node = view_push_node(self, &NodeSpec { id, kind: NodeKind::Input, style: st, w: options.width, h: options.height, min_h: 1, text_off: off, text_len: len, aux_color: options.border_color.raw(), slot, pad_sides: pack_insets(options.padding), ff0: ff, min_w: 0, max_w: 65535, max_h: 65535, span_off: 0, span_len: 0, msg_idx: NO_MSG });
view_flush_input_spans(self);
self.decl.inputs.push(InputSlot { id, node, cursor_col: options.cursor_col, cursor_row: options.cursor_row, scroll_x: options.scroll_x, scroll_y: options.scroll_y, multiline: options.multiline, is_placeholder: options.is_placeholder });
self.last_input_slot = slot as i32;
}
}

impl<Msg> View<Msg> {
/// Attaches a styled byte range (relative to `display_text`) to the most recently declared
/// `Input` node. Ranges are staged on `View` and flushed contiguously into `Decl.spans` on the
/// next `input_box` or `finish_build` so interleaving `RichText` stays O(n) in time and storage
/// (zero-alloc on warm frames once capacity is reached). Ignored when no `Input` has been declared
/// yet (or after `finish_build`), while a `RichText` leaf is open, when `byte_len == 0`, or when
/// `byte_off` is past the end of `display_text`.
pub fn input_span(&mut self, byte_off: u32, byte_len: u32, style: Style) {
if self.last_input_slot < 0 || self.active_rich != NO_NODE || byte_len == 0 {
return;
}
let slot = self.last_input_slot as u64;
if slot >= self.decl.inputs.len() as u64 {
return;
}
let ni = self.decl.inputs[slot as usize].node as u64;
if ni >= self.decl.kind.len() as u64 || !matches!(self.decl.kind[ni as usize], NodeKind::Input) {
return;
}
let tlen = self.decl.text_len[ni as usize];
if byte_off >= tlen {
return;
}
let rem = tlen - byte_off;
let clamped = if byte_len > rem {
rem
} else {
byte_len
};
let sp_len = self.decl.spans.len() as u64;
let pend_len = self.pending_input_spans.len() as u64;
if sp_len >= 4294967295 || pend_len >= 4294967295 - sp_len {
return;
}
if self.pending_spans_ordered {
let off64 = byte_off as u64;
if clamped == 0 || (pend_len > 0 && off64 < self.pending_spans_prev_end) {
self.pending_spans_ordered = false;
} else {
self.pending_spans_prev_end = off64 + clamped as u64;
}
}
self.pending_input_spans.push(RichSpan { off: byte_off, len: clamped, fg: style.foreground.raw(), bg: style.background.raw() });
self.pending_input_attrs.push(style.resolved_attributes());
}
}

impl<Msg> View<Msg> {
/// Attaches a click/press message to the most recently declared (or closed) node.
pub fn on_click(&mut self, msg: Msg) {
if self.last_node != NO_NODE {
let mi = self.msgs.len() as u64 as i32;
self.msgs.push(msg);
self.decl.msg_idx[self.last_node as u64 as usize] = mi;
}
}
}

impl<Msg> View<Msg> {
/// Attaches a hover-enter message to the most recently declared (or closed) node.
/// Works both right inside a container body and immediately after the container closes.
pub fn on_hover(&mut self, msg: Msg) {
if self.last_node != NO_NODE {
let mi = self.msgs.len() as u64 as i32;
self.msgs.push(msg);
self.decl.hover_msg_idx[self.last_node as u64 as usize] = mi;
}
}
}

impl<Msg> View<Msg> {
/// Attaches a message dispatched when clicking outside an `Overlay`'s backdrop.
/// Works both inside `v.overlay(...)` (or right after `open_overlay`) and immediately after `v.overlay(...)` closes;
/// calls elsewhere are a no-op (matching `on_click` and `on_hover`).
pub fn on_backdrop_click(&mut self, msg: Msg) {
let n_ov = self.decl.overlays.len() as u64;
if n_ov == 0 {
return;
}
let mut target_slot = n_ov;
if self.last_node != NO_NODE && (self.last_node as u64) < self.decl.kind.len() as u64 {
let lu = self.last_node as u64;
if matches!(self.decl.kind[lu as usize], NodeKind::Overlay) {
let si = self.decl.slot[lu as usize] as u64;
if si < n_ov {
target_slot = si;
}
}
}
if target_slot == n_ov {
{
let mut k: u64 = self.open.len() as u64;
loop {
if k == 0 {
break;
}
let nu = self.open[(k - 1) as usize] as u64;
if nu < self.decl.kind.len() as u64 && matches!(self.decl.kind[nu as usize], NodeKind::Overlay) {
let si = self.decl.slot[nu as usize] as u64;
if si < n_ov {
target_slot = si;
break;
}
}
{
k = k - 1;
continue;
};
}
}
}
if target_slot == n_ov {
return;
}
let mi = self.msgs.len() as u64 as i32;
self.msgs.push(msg);
self.decl.overlays[target_slot as usize].backdrop_msg_idx = mi;
}
}
