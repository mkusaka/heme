//! `pkg/tui/view.blood`.
use crate::*;

/// Linear proof that an opened container is closed exactly once via `View.end(move g)`.
/// Guards LIFO order and `View.reset` generation within a single `View` (not cross-`View` exchange).
#[derive(Debug)]
pub struct Group {
pub(crate) node: u32,
pub(crate) ids_depth: u64,
pub(crate) scope_depth: u64,
pub(crate) gen_: u64,
}

impl Group {
pub(crate) fn open(node: u32, ids_depth: u64, scope_depth: u64, gen_: u64) -> Group {
Group { node, ids_depth, scope_depth, gen_ }
}
}

impl Group {
pub(crate) fn close(self) -> (u32, u64, u64, u64) {
let Group { node, ids_depth, scope_depth, gen_ } = self;
(node, ids_depth, scope_depth, gen_)
}
}

/// Linear proof that an opened `RichText` span builder is closed via `View.end_rich(move g)`.
#[derive(Debug)]
pub struct RichGroup {
pub(crate) node: u32,
pub(crate) span_start: u32,
pub(crate) gen_: u64,
}

impl RichGroup {
pub(crate) fn open(node: u32, span_start: u32, gen_: u64) -> RichGroup {
RichGroup { node, span_start, gen_ }
}
}

impl RichGroup {
pub(crate) fn close(self) -> (u32, u32, u64) {
let RichGroup { node, span_start, gen_ } = self;
(node, span_start, gen_)
}
}

/// Pushes a keyed or indexed scope (to isolate descendant keys). Close with `View.pop_scope`.
/// Guards LIFO depth and `View.reset` generation within a single `View` (not cross-`View` exchange).
#[derive(Debug)]
pub struct IdScope {
pub(crate) depth: u64,
pub(crate) gen_: u64,
}

impl IdScope {
pub(crate) fn open(depth: u64, gen_: u64) -> IdScope {
IdScope { depth, gen_ }
}
}

impl IdScope {
pub(crate) fn close(self) -> (u64, u64) {
let IdScope { depth, gen_ } = self;
(depth, gen_)
}
}

pub(crate) fn require_lifo(got: u32, want: u32) {
assert!(got == want);

}

pub(crate) fn require_frame_gen(got: u64, want: u64) {
assert!(got == want);

}

pub(crate) fn require_scope_depth(len: u64, want: u64) {
assert!(len > 0 && len - 1 == want);

}

pub(crate) fn require_closed(open_len: u64, active_rich: u32) {
assert!(open_len == 0 && active_rich == NO_NODE);

}

pub(crate) fn require_rich_ok(ok: bool) {
assert!(ok);

}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ScopeFrame {
pub(crate) next_ordinal: u32,
pub(crate) kind: Kind,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Kind {
Pure,
Container,
}

/// Phase-1 frame builder accumulating into a reusable `tui.engine.Decl` and message table.
#[derive(Clone, Debug)]
pub struct View<Msg> {
pub decl: Decl,
pub msgs: Vec<Msg>,
pub(crate) open: Vec<u32>,
pub(crate) ids: Vec<Id>,
// One entry per distinct Id scope (pushed only by push_key, push_index, and keyed containers)
// so transparent wrappers share one ordinal counter and scope_hovered stays exact on hash collisions.
pub(crate) scopes: Vec<ScopeFrame>,
pub cols: u16,
pub rows: u16,
pub now_ns: u64,
pub focused: Id,
pub hovered: Id,
pub(crate) hover_chain: Vec<Id>,
pub mouse_col: i16,
pub mouse_row: i16,
pub last_node: u32,
pub(crate) last_input_slot: i32,
pub(crate) pending_input_spans: Vec<RichSpan>,
pub(crate) pending_spans_ordered: bool,
pub(crate) pending_spans_prev_end: u64,
pub(crate) pending_input_attrs: Vec<u16>,
pub(crate) input_span_scratch: PaintScratch,
pub(crate) sanitize_buf: Bytes,
pub active_rich: u32,
pub(crate) gen_: u64,
pub reads_viewport: bool,
pub theme: Theme,
pub width_method: heme_ui_tokens::WidthMethod,
}

impl<Msg> View<Msg> {
/// Creates a new `View<Msg>` pre-sized for `cap` nodes.
pub fn new(cap: u64, cols: u16, rows: u16, theme: &Theme) -> View<Msg> {
let mut ids = Vec::with_capacity(32);
ids.push(Id::root());
let mut scopes = Vec::with_capacity(32);
scopes.push(ScopeFrame { next_ordinal: 0, kind: Kind::Pure });
View::<Msg> { decl: Decl::new(cap), msgs: Vec::with_capacity((if cap < 16 {
16
} else {
cap / 4
}) as usize), open: Vec::with_capacity(32), ids, scopes, cols, rows, now_ns: 0, focused: Id::none(), hovered: Id::none(), hover_chain: Vec::with_capacity(16), mouse_col: -1, mouse_row: -1, last_node: NO_NODE, last_input_slot: -1, pending_input_spans: Vec::with_capacity(0), pending_spans_ordered: true, pending_spans_prev_end: 0, pending_input_attrs: Vec::with_capacity(0), input_span_scratch: PaintScratch::new(), sanitize_buf: Bytes::new(), active_rich: NO_NODE, gen_: 0, reads_viewport: false, theme: theme.clone(), width_method: heme_ui_tokens::WidthMethod::Unicode }
}
}

impl<Msg> View<Msg> {
/// Resets `v` for a new frame while retaining all heap buffers (zero allocations).
pub fn reset(&mut self, cols: u16, rows: u16, now_ns: u64, focused: Id, hovered: Id, theme: &Theme) {
self.decl.clear();
self.msgs.clear();
self.open.clear();
self.ids.clear();
self.ids.push(Id::root());
self.scopes.clear();
self.scopes.push(ScopeFrame { next_ordinal: 0, kind: Kind::Pure });
self.cols = cols;
self.rows = rows;
self.now_ns = now_ns;
self.focused = focused;
self.hovered = hovered;
self.hover_chain.clear();
if !hovered.is_none() {
self.hover_chain.push(hovered);
}
self.mouse_col = -1;
self.mouse_row = -1;
self.last_node = NO_NODE;
self.last_input_slot = -1;
self.pending_input_spans.clear();
self.pending_spans_ordered = true;
self.pending_spans_prev_end = 0;
self.pending_input_attrs.clear();
self.input_span_scratch.clear();
self.sanitize_buf.clear();
self.active_rich = NO_NODE;
self.gen_ = self.gen_.wrapping_add(1);
self.reads_viewport = false;
self.theme = theme.clone();
}
}

impl<Msg> View<Msg> {
/// Viewport width in cells (marks `reads_viewport`).
#[inline]
pub fn width(&mut self) -> u16 {
self.reads_viewport = true;
self.cols
}
}

impl<Msg> View<Msg> {
/// Viewport height in cells (marks `reads_viewport`).
#[inline]
pub fn height(&mut self) -> u16 {
self.reads_viewport = true;
self.rows
}
}

impl<Msg> View<Msg> {
/// Current frame timestamp in nanoseconds.
#[inline]
pub fn now(&self) -> u64 {
self.now_ns
}
}

impl<Msg> View<Msg> {
/// Active semantic theme for this frame (zero heap allocations; all `Theme` fields are `Copy`).
#[inline]
pub fn theme(&self) -> Theme {
self.theme.clone()
}
}

impl<Msg> View<Msg> {
/// Resolved terminal color depth of the active theme.
#[inline]
pub fn color_depth(&self) -> ColorDepth {
self.theme.depth
}
}

impl<Msg> View<Msg> {
/// Replaces the active theme with `next` and returns the previous theme.
pub fn swap_theme(&mut self, next: Theme) -> Theme {
std::mem::replace(&mut self.theme, next)
}
}

impl<Msg> View<Msg> {
/// Runs `body` with `next` installed as `v`'s active theme, restoring the previous theme on exit.
#[inline]
pub fn with_theme(&mut self, next: &Theme, body: impl FnOnce(&mut View<Msg>)) {
let cloned = next.clone();
let prev = self.swap_theme(cloned);
{
body(self);
}
let _ = self.swap_theme(prev);
}
}

impl<Msg> View<Msg> {
/// Current scope's parent `Id`.
pub fn scope_id(&self) -> Id {
let n = self.ids.len() as u64;
if n == 0 {
Id::root()
} else {
self.ids[(n - 1) as usize]
}
}
}

impl<Msg> View<Msg> {
/// Derives the child `Id` for `key` under the current scope.
#[inline]
pub fn child_id(&self, key: &str) -> Id {
self.scope_id().child(key)
}
}

impl<Msg> View<Msg> {
/// Whether the node with `id` currently holds keyboard focus.
#[inline]
pub fn is_focused(&self, id: Id) -> bool {
!id.is_none() && self.focused == id
}
}

impl<Msg> View<Msg> {
/// Identity of `v`'s most recently emitted (or closed) node, or `Id.none()` when none exists.
#[inline]
pub fn last_id(&self) -> Id {
if self.last_node != NO_NODE {
self.decl.id[self.last_node as u64 as usize]
} else {
Id::none()
}
}
}

impl<Msg> View<Msg> {
/// Whether `v`'s most recently emitted node currently holds keyboard focus.
#[inline]
pub fn last_focused(&self) -> bool {
self.last_node != NO_NODE && self.is_focused(self.decl.id[self.last_node as u64 as usize])
}
}

impl<Msg> View<Msg> {
/// Index of the most recently declared (or closed) node in `v.decl`, or `None` when none exists.
pub fn last_node_index(&self) -> Option<u32> {
if self.last_node != NO_NODE {
Some(self.last_node)
} else {
None
}
}
}

impl<Msg> View<Msg> {
/// Replaces `v`'s ancestor hover chain and pointer coordinates (reuses existing capacity).
pub fn set_hover_state(&mut self, chain: &Vec<Id>, col: i16, row: i16) {
self.hover_chain.clear();
let n = chain.len() as u64;
self.hover_chain.extend_from_slice(chain);
self.hovered = if n > 0 {
chain[0]
} else {
Id::none()
};
self.mouse_col = col;
self.mouse_row = row;
}
}

impl<Msg> View<Msg> {
/// Deepest node with an `Id` (keyed or auto-identified) currently under the pointer, or `Id.none()`.
#[inline]
pub fn hovered(&self) -> Id {
self.hovered
}
}

impl<Msg> View<Msg> {
/// Whether `id` or any of its descendants is currently hovered.
pub fn is_hovered(&self, id: Id) -> bool {
if id.is_none() {
return false;
}
let n = self.hover_chain.len() as u64;
for i in 0..n {
if self.hover_chain[i as usize] == id {
return true;
}
}
false
}
}

impl<Msg> View<Msg> {
/// Whether `id` is the exact deepest node with an `Id` currently under the pointer.
#[inline]
pub fn is_hovered_exact(&self, id: Id) -> bool {
!id.is_none() && self.hovered == id
}
}

impl<Msg> View<Msg> {
/// Whether `v`'s most recently emitted node (or a descendant) is currently hovered.
#[inline]
pub fn last_hovered(&self) -> bool {
self.last_node != NO_NODE && self.is_hovered(self.decl.id[self.last_node as u64 as usize])
}
}

impl<Msg> View<Msg> {
/// Whether the innermost keyed container matching the current scope (or a descendant) is hovered.
/// Returns `false` directly under `push_key`/`push_index` (or `keyed`/`indexed`) because those
/// scopes emit no container node, even if a sibling shares the same derived `Id` or an enclosing
/// keyed container is hovered.
pub fn scope_hovered(&self) -> bool {
matches!(self.scopes[self.scopes.len() - 1].kind, Kind::Container) && self.is_hovered(self.scope_id())
}
}

impl<Msg> View<Msg> {
/// Current pointer column in cells, or `-1` when outside the viewport / unknown.
#[inline]
pub fn mouse_col(&self) -> i16 {
self.mouse_col
}
}

impl<Msg> View<Msg> {
/// Current pointer row in cells, or `-1` when outside the viewport / unknown.
#[inline]
pub fn mouse_row(&self) -> i16 {
self.mouse_row
}
}

#[derive(Clone, Debug)]
pub(crate) struct NodeSpec {
pub(crate) kind: NodeKind,
pub(crate) w: Sizing,
pub(crate) h: Sizing,
pub(crate) id: Id,
pub(crate) style: TuiStyle,
pub(crate) min_w: u16,
pub(crate) max_w: u16,
pub(crate) min_h: u16,
pub(crate) max_h: u16,
pub(crate) text_off: u32,
pub(crate) text_len: u32,
pub(crate) span_off: u32,
pub(crate) span_len: u32,
pub(crate) aux_color: u32,
pub(crate) slot: u32,
pub(crate) pad_sides: u32,
pub(crate) msg_idx: i32,
pub(crate) ff0: u8,
}

pub(crate) fn view_push_node<Msg>(v: &mut View<Msg>, spec: &NodeSpec) -> u32 {
require_rich_ok(v.active_rich == NO_NODE);
let idx = v.decl.kind.len() as u64 as u32;
let parent = if v.open.is_empty() {
NO_NODE
} else {
v.open[v.open.len() - 1]
};
let ff = spec.ff0 | (if !spec.id.is_none() && v.focused == spec.id {
FOCUS_ACTIVE
} else {
0
}) | (if v.is_hovered(spec.id) {
FOCUS_HOVERED
} else {
0
});
v.decl.id.push(spec.id);
v.decl.kind.push(spec.kind);
v.decl.parent.push(parent);
v.decl.first_child.push(NO_NODE);
v.decl.last_child.push(NO_NODE);
v.decl.next_sibling.push(NO_NODE);
v.decl.style.push(spec.style);
v.decl.w.push(spec.w);
v.decl.h.push(spec.h);
v.decl.min_w.push(spec.min_w);
v.decl.max_w.push(spec.max_w);
v.decl.min_h.push(spec.min_h);
v.decl.max_h.push(spec.max_h);
v.decl.text_off.push(spec.text_off);
v.decl.text_len.push(spec.text_len);
v.decl.span_off.push(spec.span_off);
v.decl.span_len.push(spec.span_len);
v.decl.aux_color.push(spec.aux_color);
v.decl.slot.push(spec.slot);
v.decl.msg_idx.push(spec.msg_idx);
v.decl.hover_msg_idx.push(NO_MSG);
v.decl.pad_sides.push(spec.pad_sides);
v.decl.focus_flags.push(ff);
if parent != NO_NODE {
let pu = parent as u64;
let prev = v.decl.last_child[pu as usize];
if prev == NO_NODE {
v.decl.first_child[pu as usize] = idx;
} else {
v.decl.next_sibling[prev as u64 as usize] = idx;
}
v.decl.last_child[pu as usize] = idx;
}
v.last_node = idx;
idx
}

pub(crate) fn view_text_flags(o: TextOptions) -> u8 {
let f_wrap = if o.wrap {
SFLAG_WRAP
} else {
0
};
let f_cut = match o.cut {
heme_ui_tokens::Cut::Right => 0,
heme_ui_tokens::Cut::Left => SFLAG_CUT_LEFT,
heme_ui_tokens::Cut::Middle => SFLAG_CUT_MIDDLE,
};
let f_align = match o.align {
heme_ui_tokens::TextAlign::Start => 0,
heme_ui_tokens::TextAlign::Center => SFLAG_TEXT_CENTER,
heme_ui_tokens::TextAlign::End => SFLAG_TEXT_RIGHT,
};
f_wrap | f_cut | f_align
}

pub(crate) fn view_push_text<Msg>(v: &mut View<Msg>, s: &str) -> (u32, u32) {
let off = v.decl.text.len() as u64;
v.decl.text.push_str(s);
(off as u32, (v.decl.text.len() as u64 - off) as u32)
}

pub(crate) fn view_push_text_node<Msg>(v: &mut View<Msg>, off: u32, len: u32, o: TextOptions) -> u32 {
let st = TuiStyle { fg: o.foreground.raw(), bg: o.background.raw(), attr: o.resolved_attributes(), flags: view_text_flags(o), border: 0, gap: 0, align: 0 };
view_push_node(v, &NodeSpec { kind: NodeKind::Text, style: st, w: o.width, h: o.height, text_off: off, text_len: len, id: Id::none(), min_w: 0, max_w: 65535, min_h: 0, max_h: 65535, span_off: 0, span_len: 0, aux_color: 0, slot: 0, pad_sides: 0, msg_idx: NO_MSG, ff0: 0 })
}

/// Appends the staged spans for `v.last_input_slot` once contiguously into `v.decl.spans` and
/// `v.decl.span_attr`, then clears the staging buffers (retaining capacity). Already sorted,
/// disjoint non-empty spans are copied straight through; overlapping or unsorted spans are
/// flattened into sorted, disjoint non-empty runs via `v.input_span_scratch` so `paint` stays
/// zero-alloc on warm frames.
pub(crate) fn view_flush_input_spans<Msg>(v: &mut View<Msg>) {
let pn = v.pending_input_spans.len() as u64;
if pn == 0 {
v.pending_spans_ordered = true;
v.pending_spans_prev_end = 0;
v.pending_input_attrs.clear();
return;
}
if v.last_input_slot >= 0 && v.pending_input_attrs.len() as u64 == pn {
let slot = v.last_input_slot as u64;
if slot < v.decl.inputs.len() as u64 {
let ni = v.decl.inputs[slot as usize].node as u64;
let sp_len = v.decl.spans.len() as u64;
if ni < v.decl.kind.len() as u64 && matches!(v.decl.kind[ni as usize], NodeKind::Input) && sp_len < 4294967295 {
if v.pending_spans_ordered {
if pn <= 4294967295 - sp_len {
v.decl.span_off[ni as usize] = sp_len as u32;
for k in 0..pn {
let sp = v.pending_input_spans[k as usize];
let sa = v.pending_input_attrs[k as usize];
v.decl.spans.push(sp);
v.decl.span_attr.push(sa);
}
v.decl.span_len[ni as usize] = pn as u32;
}
} else {
let tlen = v.decl.text_len[ni as usize] as u64;
let wrote = flatten_spans_append(&v.pending_input_spans, &v.pending_input_attrs, 0, tlen, &mut v.input_span_scratch, &mut v.decl.spans, &mut v.decl.span_attr);
if wrote > 0 {
v.decl.span_off[ni as usize] = sp_len as u32;
v.decl.span_len[ni as usize] = wrote as u32;
}
}
}
}
}
v.pending_input_spans.clear();
v.pending_spans_ordered = true;
v.pending_spans_prev_end = 0;
v.pending_input_attrs.clear();
}

/// Consumes the next ordinal in the active `Id` scope and derives a domain-tag-3 auto-`Id`.
pub(crate) fn next_auto_id<Msg>(v: &mut View<Msg>) -> Id {
let top = v.scopes.len() as u64 - 1;
let frame = v.scopes[top as usize];
v.scopes[top as usize] = ScopeFrame { next_ordinal: frame.next_ordinal.wrapping_add(1), kind: frame.kind };
auto_id(v.scope_id(), frame.next_ordinal as u64)
}

impl<Msg> View<Msg> {
/// Pushes a named key scope onto `v`. Close with `View.pop_scope(move tok)`.
pub fn push_key(&mut self, key: &str) -> IdScope {
let d = self.ids.len() as u64;
let next = self.child_id(key);
self.ids.push(next);
self.scopes.push(ScopeFrame { next_ordinal: 0, kind: Kind::Pure });
IdScope::open(d, self.gen_)
}
}

impl<Msg> View<Msg> {
/// Pushes an indexed key scope onto `v`. Close with `View.pop_scope(move tok)`.
pub fn push_index(&mut self, at: u64) -> IdScope {
let d = self.ids.len() as u64;
self.ids.push(self.scope_id().index(at));
self.scopes.push(ScopeFrame { next_ordinal: 0, kind: Kind::Pure });
IdScope::open(d, self.gen_)
}
}

impl<Msg> View<Msg> {
/// Closes the innermost keyed or indexed scope, enforcing LIFO order and rejecting stale-frame tokens.
pub fn pop_scope(&mut self, tok: IdScope) {
let (want, gen_) = IdScope::close(tok);
require_frame_gen(gen_, self.gen_);
require_scope_depth(self.ids.len() as u64, want);
let _ = self.ids.pop();
let _ = self.scopes.pop();
}
}

pub(crate) fn view_open_container<Msg>(v: &mut View<Msg>, kind: NodeKind, id: Id, b: Box, gap: u8, slot: u32, extra_flags: u8, extra_ff: u8) -> (u32, Group) {
let keyed = !id.is_none();
let has_hover_background = !b.hover_background.is_default();
let node_id = if !keyed && (b.focusable || has_hover_background) {
next_auto_id(v)
} else {
id
};
let bg = if has_hover_background && v.is_hovered(node_id) {
b.hover_background.raw()
} else {
b.background.raw()
};
let st = TuiStyle { fg: 0, bg, attr: 0, border: pack_border(b.border), gap, align: pack_align_enum(b.align, b.justify), flags: extra_flags | (if b.clip {
SFLAG_CLIP
} else {
0
}) };
let ff = extra_ff | (if b.focusable {
FOCUS_CAN
} else {
0
}) | (if b.selected {
FOCUS_SELECTED
} else {
0
});
let node = view_push_node(v, &NodeSpec { id: node_id, kind, style: st, w: b.width, h: b.height, min_w: b.min_width, max_w: b.max_width, min_h: b.min_height, max_h: b.max_height, aux_color: b.border_color.raw(), slot, pad_sides: pack_insets(b.padding), ff0: ff, text_off: 0, text_len: 0, span_off: 0, span_len: 0, msg_idx: NO_MSG });
let scope = if keyed {
id
} else {
v.scope_id()
};
let ids_depth = v.ids.len() as u64;
let scope_depth = v.scopes.len() as u64;
v.open.push(node);
v.ids.push(scope);
if keyed {
v.scopes.push(ScopeFrame { next_ordinal: 0, kind: Kind::Container });
}
(node, Group::open(node, ids_depth, scope_depth, v.gen_))
}

impl<Msg> View<Msg> {
/// Opens an unkeyed single-child `Box` container (transparent to descendant `Id` scopes). Close with `View.end(move g)`.
pub fn open_box(&mut self, b: Box) -> Group {
let (_node, g) = view_open_container(self, NodeKind::Box, Id::none(), b, 0, 0, 0, 0);
g
}
}

impl<Msg> View<Msg> {
/// Opens a keyed single-child `Box` container. Close with `View.end(move g)`.
pub fn open_box_keyed(&mut self, key: &str, b: Box) -> Group {
let id = self.child_id(key);
let (_node, g) = view_open_container(self, NodeKind::Box, id, b, 0, 0, 0, 0);
g
}
}

impl<Msg> View<Msg> {
/// Opens an unkeyed horizontal stack (`Row`, transparent to descendant `Id` scopes). Close with `View.end(move g)`.
pub fn open_row(&mut self, b: Box) -> Group {
let (_node, g) = view_open_container(self, NodeKind::Row, Id::none(), b, b.gap, 0, 0, 0);
g
}
}

impl<Msg> View<Msg> {
/// Opens a keyed horizontal stack (`Row`). Close with `View.end(move g)`.
pub fn open_row_keyed(&mut self, key: &str, b: Box) -> Group {
let id = self.child_id(key);
let (_node, g) = view_open_container(self, NodeKind::Row, id, b, b.gap, 0, 0, 0);
g
}
}

impl<Msg> View<Msg> {
/// Opens an unkeyed vertical stack (`Col`, transparent to descendant `Id` scopes). Close with `View.end(move g)`.
pub fn open_col(&mut self, b: Box) -> Group {
let (_node, g) = view_open_container(self, NodeKind::Col, Id::none(), b, b.gap, 0, 0, 0);
g
}
}

impl<Msg> View<Msg> {
/// Opens a keyed vertical stack (`Col`). Close with `View.end(move g)`.
pub fn open_col_keyed(&mut self, key: &str, b: Box) -> Group {
let id = self.child_id(key);
let (_node, g) = view_open_container(self, NodeKind::Col, id, b, b.gap, 0, 0, 0);
g
}
}

impl<Msg> View<Msg> {
/// Opens a scrollable vertical container (`Scroll`). Close with `View.end(move g)`.
pub fn open_scroll(&mut self, key: &str, scroll: Scroll) -> Group {
let id = self.child_id(key);
let slot = self.decl.scrolls.len() as u64 as u32;
let b = scroll.to_box();
let (node, g) = view_open_container(self, NodeKind::Scroll, id, b, b.gap, slot, 0, 0);
self.decl.scrolls.push(ScrollSlot { id, node, offset_y: scroll.offset_y, offset_x: scroll.offset_x, scrollbar: scroll.scrollbar });
g
}
}

impl<Msg> View<Msg> {
/// Opens an overlay container (painted above normal flow). Close with `View.end(move g)`.
pub fn open_overlay(&mut self, key: &str, overlay: Overlay) -> Group {
let id = self.child_id(key);
let slot = self.decl.overlays.len() as u64 as u32;
let b = overlay.to_box();
let extra_flags = SFLAG_OVERLAY | (if overlay.backdrop {
SFLAG_BACKDROP
} else {
0
});
let extra_ff = if overlay.trap_focus {
FOCUS_TRAP
} else {
0
};
let (node, g) = view_open_container(self, NodeKind::Overlay, id, b, b.gap, slot, extra_flags, extra_ff);
self.decl.overlays.push(OverlaySlot { node, anchor: pack_anchor(overlay.anchor), backdrop_alpha: overlay.backdrop_alpha, offset_x: overlay.offset_x, offset_y: overlay.offset_y, backdrop_msg_idx: NO_MSG });
g
}
}

impl<Msg> View<Msg> {
/// Closes the innermost opened container, enforcing LIFO order and rejecting stale-frame tokens.
pub fn end(&mut self, g: Group) {
let (got, ids_depth, scope_depth, gen_) = Group::close(g);
require_frame_gen(gen_, self.gen_);
let n_open = self.open.len() as u64;
let top = if n_open == 0 {
NO_NODE
} else {
self.open[(n_open - 1) as usize]
};
require_lifo(got, top);
require_scope_depth(self.ids.len() as u64, ids_depth);
let _ = self.open.pop();
let _ = self.ids.pop();
if self.scopes.len() as u64 > scope_depth {
let _ = self.scopes.pop();
}
self.last_node = got;
}
}

impl<Msg> View<Msg> {
/// Opens an inline multi-span `RichText` leaf. Add spans via `View.span` and close with
/// `View.end_rich(move g)`.
pub fn open_rich(&mut self, options: TextOptions) -> RichGroup {
require_rich_ok(self.active_rich == NO_NODE);
let st = TuiStyle { fg: options.foreground.raw(), bg: options.background.raw(), attr: options.resolved_attributes(), flags: view_text_flags(options), border: 0, gap: 0, align: 0 };
let span_start = self.decl.spans.len() as u64 as u32;
let node = view_push_node(self, &NodeSpec { kind: NodeKind::RichText, style: st, w: options.width, h: options.height, span_off: span_start, id: Id::none(), min_w: 0, max_w: 65535, min_h: 0, max_h: 65535, text_off: 0, text_len: 0, span_len: 0, aux_color: 0, slot: 0, pad_sides: 0, msg_idx: NO_MSG, ff0: 0 });
self.active_rich = node;
RichGroup::open(node, span_start, self.gen_)
}
}

impl<Msg> View<Msg> {
/// Finishes an open `RichText` leaf, rejecting nested or stale-frame tokens.
pub fn end_rich(&mut self, g: RichGroup) {
let (node, start, gen_) = RichGroup::close(g);
require_rich_ok(self.active_rich == node && gen_ == self.gen_ && (node as u64) < self.decl.span_len.len() as u64 && start == self.decl.span_off[node as u64 as usize] && start <= self.decl.spans.len() as u64 as u32);
self.decl.span_len[node as u64 as usize] = self.decl.spans.len() as u64 as u32 - start;
self.active_rich = NO_NODE;
self.last_node = node;
}
}

impl<Msg> View<Msg> {
/// Declares an unkeyed `Box` container (transparent to descendant `Id` scopes) with a trailing-brace body (`@inline`, closed via `defer`).
#[inline]
pub fn box_(&mut self, b: Box, body: impl FnOnce(&mut View<Msg>)) {
let g = self.open_box(b);
{
body(self);
}
self.end(g);
}
}

impl<Msg> View<Msg> {
/// Declares a keyed `Box` container with a trailing-brace body (`@inline`, closed via `defer`).
#[inline]
pub fn box_keyed(&mut self, key: &str, b: Box, body: impl FnOnce(&mut View<Msg>)) {
let g = self.open_box_keyed(key, b);
{
body(self);
}
self.end(g);
}
}

impl<Msg> View<Msg> {
/// Declares an unkeyed `Row` container (transparent to descendant `Id` scopes) with a trailing-brace body (`@inline`, closed via `defer`).
#[inline]
pub fn row(&mut self, b: Box, body: impl FnOnce(&mut View<Msg>)) {
let g = self.open_row(b);
{
body(self);
}
self.end(g);
}
}

impl<Msg> View<Msg> {
/// Declares a keyed `Row` container with a trailing-brace body (`@inline`, closed via `defer`).
#[inline]
pub fn row_keyed(&mut self, key: &str, b: Box, body: impl FnOnce(&mut View<Msg>)) {
let g = self.open_row_keyed(key, b);
{
body(self);
}
self.end(g);
}
}

impl<Msg> View<Msg> {
/// Declares an unkeyed `Col` container (transparent to descendant `Id` scopes) with a trailing-brace body (`@inline`, closed via `defer`).
#[inline]
pub fn col(&mut self, b: Box, body: impl FnOnce(&mut View<Msg>)) {
let g = self.open_col(b);
{
body(self);
}
self.end(g);
}
}

impl<Msg> View<Msg> {
/// Declares a keyed `Col` container with a trailing-brace body (`@inline`, closed via `defer`).
#[inline]
pub fn col_keyed(&mut self, key: &str, b: Box, body: impl FnOnce(&mut View<Msg>)) {
let g = self.open_col_keyed(key, b);
{
body(self);
}
self.end(g);
}
}

impl<Msg> View<Msg> {
/// Declares a `Scroll` container with a trailing-brace body (`@inline`, closed via `defer`).
#[inline]
pub fn scroll(&mut self, key: &str, scroll: Scroll, body: impl FnOnce(&mut View<Msg>)) {
let g = self.open_scroll(key, scroll);
{
body(self);
}
self.end(g);
}
}

impl<Msg> View<Msg> {
/// Declares an `Overlay` container with a trailing-brace body (`@inline`, closed via `defer`).
#[inline]
pub fn overlay(&mut self, key: &str, overlay: Overlay, body: impl FnOnce(&mut View<Msg>)) {
let g = self.open_overlay(key, overlay);
{
body(self);
}
self.end(g);
}
}

impl<Msg> View<Msg> {
/// Declares an inline `RichText` leaf with a trailing-brace body (`@inline`, closed via `defer`).
#[inline]
pub fn rich(&mut self, options: TextOptions, body: impl FnOnce(&mut View<Msg>)) {
let g = self.open_rich(options);
{
body(self);
}
self.end_rich(g);
}
}

impl<Msg> View<Msg> {
/// Declares a named key scope to isolate descendant keys (`@inline`, closed via `defer`).
#[inline]
pub fn keyed(&mut self, key: &str, body: impl FnOnce(&mut View<Msg>)) {
let tok = self.push_key(key);
{
body(self);
}
self.pop_scope(tok);
}
}

impl<Msg> View<Msg> {
/// Declares an indexed key scope for loop iterations with identical child keys (`@inline`, closed via `defer`).
#[inline]
pub fn indexed(&mut self, at: u64, body: impl FnOnce(&mut View<Msg>)) {
let tok = self.push_index(at);
{
body(self);
}
self.pop_scope(tok);
}
}

impl<Msg> View<Msg> {
/// Verifies every opened container has been closed and flushes staged input spans into `v.decl`
/// before layout or painting reads `v.decl`. Zero-alloc on warm frames once capacity is reached.
pub fn finish_build(&mut self) {
require_closed(self.open.len() as u64, self.active_rich);
view_flush_input_spans(self);
self.last_input_slot = -1;
}
}
