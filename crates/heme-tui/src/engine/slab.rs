//! `pkg/tui/engine/slab.blood`.
use crate::*;

/// Sentinel index for a missing parent, child, or sibling (`u32.MAX`).
pub const NO_NODE: u32 = 0xffff_ffff;

/// Sentinel index when a node has no attached message.
pub const NO_MSG: i32 = -1;

/// Per-node focus and interaction bitflags stored in `Decl.focus_flags`.
pub const FOCUS_CAN: u8 = 1;

pub const FOCUS_DISABLED: u8 = 2;

pub const FOCUS_SELECTED: u8 = 4;

pub const FOCUS_HOVERED: u8 = 8;

pub const FOCUS_ACTIVE: u8 = 16;

pub const FOCUS_TRAP: u8 = 32;

pub const FOCUS_PRIMARY: u8 = 64;

pub const FOCUS_COLLAPSED: u8 = 128;

/// Maximum tree depth walked by layout, hit testing, painting, and focus traversal.
pub const MAX_TREE_DEPTH: u64 = 128;

/// Discriminant for every node in `Decl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
Box,
Row,
Col,
Text,
RichText,
Spacer,
Divider,
DividerV,
Button,
Badge,
Progress,
Scroll,
Overlay,
Canvas,
Input,
}
rt::shown_piece!(NodeKind);
impl std::fmt::Display for NodeKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
NodeKind::Box => f.write_str("NodeKind.Box"),
NodeKind::Row => f.write_str("NodeKind.Row"),
NodeKind::Col => f.write_str("NodeKind.Col"),
NodeKind::Text => f.write_str("NodeKind.Text"),
NodeKind::RichText => f.write_str("NodeKind.RichText"),
NodeKind::Spacer => f.write_str("NodeKind.Spacer"),
NodeKind::Divider => f.write_str("NodeKind.Divider"),
NodeKind::DividerV => f.write_str("NodeKind.DividerV"),
NodeKind::Button => f.write_str("NodeKind.Button"),
NodeKind::Badge => f.write_str("NodeKind.Badge"),
NodeKind::Progress => f.write_str("NodeKind.Progress"),
NodeKind::Scroll => f.write_str("NodeKind.Scroll"),
NodeKind::Overlay => f.write_str("NodeKind.Overlay"),
NodeKind::Canvas => f.write_str("NodeKind.Canvas"),
NodeKind::Input => f.write_str("NodeKind.Input"),
}
}
}

/// One inline styled byte slice (`size_of == 16`, `align_of == 4`).
/// `off` is an absolute byte offset into `Decl.text` for `RichText` nodes, and a display-text-relative
/// byte offset for `Input` spans (attached via `View.input_span`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RichSpan {
pub off: u32,
pub len: u32,
pub fg: u32,
pub bg: u32,
}
rt::shown_piece!(RichSpan);
impl std::fmt::Display for RichSpan {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "RichSpan {{ off: {}, len: {}, fg: {}, bg: {} }}", self.off, self.len, self.fg, self.bg)
}
}

/// Sparse OSC 8 hyperlink URL range in `Decl.link_text` attached to `Decl.spans[span]`.
/// Kept outside `RichSpan` and `Decl.text` so `RichSpan` stays 16 B, rich span text stays
/// contiguous, and unlinked frames allocate nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpanLink {
pub span: u32,
pub off: u32,
pub len: u32,
}
rt::shown_piece!(SpanLink);
impl std::fmt::Display for SpanLink {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "SpanLink {{ span: {}, off: {}, len: {} }}", self.span, self.off, self.len)
}
}

/// Recorded `Canvas` box for direct `terminal.Grid` painting after layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CanvasSlot {
pub id: Id,
pub node: u32,
pub tag: u32,
}
rt::shown_piece!(CanvasSlot);
impl std::fmt::Display for CanvasSlot {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "CanvasSlot {{ id: {}, node: {}, tag: {} }}", self.id, self.node, self.tag)
}
}

/// Recorded `Input` metadata (cursor offset and scroll) for focused hardware cursor placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputSlot {
pub id: Id,
pub node: u32,
pub cursor_col: u32,
pub cursor_row: u32,
pub scroll_x: u32,
pub scroll_y: u32,
pub multiline: bool,
pub is_placeholder: bool,
}
rt::shown_piece!(InputSlot);
impl std::fmt::Display for InputSlot {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "InputSlot {{ id: {}, node: {}, cursor_col: {}, cursor_row: {}, scroll_x: {}, scroll_y: {}, multiline: {}, is_placeholder: {} }}", self.id, self.node, self.cursor_col, self.cursor_row, self.scroll_x, self.scroll_y, self.multiline, self.is_placeholder)
}
}

/// Recorded `Scroll` viewport offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollSlot {
pub id: Id,
pub node: u32,
pub offset_y: u32,
pub offset_x: u32,
pub scrollbar: bool,
}
rt::shown_piece!(ScrollSlot);
impl std::fmt::Display for ScrollSlot {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ScrollSlot {{ id: {}, node: {}, offset_y: {}, offset_x: {}, scrollbar: {} }}", self.id, self.node, self.offset_y, self.offset_x, self.scrollbar)
}
}

/// Recorded `Overlay` anchoring, backdrop dimming, and outside-click dispatch slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlaySlot {
pub node: u32,
pub anchor: u8,
pub backdrop_alpha: u8,
pub offset_x: i16,
pub offset_y: i16,
pub backdrop_msg_idx: i32,
}
rt::shown_piece!(OverlaySlot);
impl std::fmt::Display for OverlaySlot {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "OverlaySlot {{ node: {}, anchor: {}, backdrop_alpha: {}, offset_x: {}, offset_y: {}, backdrop_msg_idx: {} }}", self.node, self.anchor, self.backdrop_alpha, self.offset_x, self.offset_y, self.backdrop_msg_idx)
}
}

/// Phase-1 flat SoA frame declaration.
/// `aux_color` holds a raw `term`-packed secondary color (`border_color` for containers, buttons, and inputs,
/// `track_color` for `Progress`, `0` elsewhere).
/// `slot` holds the index into `scrolls`/`inputs`/`canvases`/`overlays` (or `permille` for `Progress`).
/// `span_attr` holds `ui.tokens.ATTR_*` parallel to `spans` so `RichSpan` stays 16 B.
/// `pad_sides` packs `(top << 24) | (right << 16) | (bottom << 8) | left` directly (full `0..=255` range).
#[derive(Clone, Debug)]
pub struct Decl {
pub id: Vec<Id>,
pub kind: Vec<NodeKind>,
pub parent: Vec<u32>,
pub first_child: Vec<u32>,
pub last_child: Vec<u32>,
pub next_sibling: Vec<u32>,
pub style: Vec<TuiStyle>,
pub w: Vec<Sizing>,
pub h: Vec<Sizing>,
pub min_w: Vec<u16>,
pub max_w: Vec<u16>,
pub min_h: Vec<u16>,
pub max_h: Vec<u16>,
pub text_off: Vec<u32>,
pub text_len: Vec<u32>,
pub span_off: Vec<u32>,
pub span_len: Vec<u32>,
pub aux_color: Vec<u32>,
pub slot: Vec<u32>,
pub msg_idx: Vec<i32>,
pub hover_msg_idx: Vec<i32>,
pub pad_sides: Vec<u32>,
pub focus_flags: Vec<u8>,
pub text: Str,
pub spans: Vec<RichSpan>,
pub span_attr: Vec<u16>,
pub link_text: Str,
/// Entries are ascending by `span` with UTF-8-aligned `off..off+len` into `link_text`.
pub span_links: Vec<SpanLink>,
pub canvases: Vec<CanvasSlot>,
pub active_canvas_slot: u32,
pub inputs: Vec<InputSlot>,
pub scrolls: Vec<ScrollSlot>,
pub overlays: Vec<OverlaySlot>,
}

/// Computes initial `Decl.text` byte capacity for `cap` nodes without overflowing `u64`.
pub(crate) fn decl_text_cap(cap: u64) -> u64 {
if cap == 0 {
256
} else {
cap.saturating_mul(32)
}
}

impl Decl {
/// Allocates an empty `Decl` with room for `cap` nodes (and `cap * 32` text bytes, saturating).
pub fn new(cap: u64) -> Decl {
let text_cap = decl_text_cap(cap);
let sub = if cap < 16 {
16u64
} else {
cap / 4
};
Decl { id: Vec::with_capacity(cap as usize), kind: Vec::with_capacity(cap as usize), parent: Vec::with_capacity(cap as usize), first_child: Vec::with_capacity(cap as usize), last_child: Vec::with_capacity(cap as usize), next_sibling: Vec::with_capacity(cap as usize), style: Vec::with_capacity(cap as usize), w: Vec::with_capacity(cap as usize), h: Vec::with_capacity(cap as usize), min_w: Vec::with_capacity(cap as usize), max_w: Vec::with_capacity(cap as usize), min_h: Vec::with_capacity(cap as usize), max_h: Vec::with_capacity(cap as usize), text_off: Vec::with_capacity(cap as usize), text_len: Vec::with_capacity(cap as usize), span_off: Vec::with_capacity(cap as usize), span_len: Vec::with_capacity(cap as usize), aux_color: Vec::with_capacity(cap as usize), slot: Vec::with_capacity(cap as usize), msg_idx: Vec::with_capacity(cap as usize), hover_msg_idx: Vec::with_capacity(cap as usize), pad_sides: Vec::with_capacity(cap as usize), focus_flags: Vec::with_capacity(cap as usize), text: Str::with_capacity(text_cap as usize), spans: Vec::with_capacity(sub as usize), span_attr: Vec::with_capacity(sub as usize), link_text: Str::new(), span_links: Vec::with_capacity(0), canvases: Vec::with_capacity(8), active_canvas_slot: NO_NODE, inputs: Vec::with_capacity(8), scrolls: Vec::with_capacity(8), overlays: Vec::with_capacity(8) }
}
}

impl Decl {
/// Number of declared nodes in this frame.
#[inline]
pub fn len(&self) -> u64 {
self.kind.len() as u64
}
}

impl Decl {
/// Clears every column while keeping allocated capacity (zero heap allocations).
pub fn clear(&mut self) {
self.id.clear();
self.kind.clear();
self.parent.clear();
self.first_child.clear();
self.last_child.clear();
self.next_sibling.clear();
self.style.clear();
self.w.clear();
self.h.clear();
self.min_w.clear();
self.max_w.clear();
self.min_h.clear();
self.max_h.clear();
self.text_off.clear();
self.text_len.clear();
self.span_off.clear();
self.span_len.clear();
self.aux_color.clear();
self.slot.clear();
self.msg_idx.clear();
self.hover_msg_idx.clear();
self.pad_sides.clear();
self.focus_flags.clear();
self.text.clear();
self.spans.clear();
self.span_attr.clear();
self.link_text.clear();
self.span_links.clear();
self.canvases.clear();
self.active_canvas_slot = NO_NODE;
self.inputs.clear();
self.scrolls.clear();
self.overlays.clear();
}
}

impl Decl {
/// Resolves node `i`'s `(top, right, bottom, left)` padding in cells, or `(0, 0, 0, 0)`
/// when `i` is out of bounds.
#[inline]
pub fn node_pad_sides(&self, i: u64) -> (u8, u8, u8, u8) {
if i >= self.pad_sides.len() as u64 {
return (0, 0, 0, 0);
}
let packed = self.pad_sides[i as usize];
(((packed >> 24) & 0xff) as u8, ((packed >> 16) & 0xff) as u8, ((packed >> 8) & 0xff) as u8, (packed & 0xff) as u8)
}
}

impl Decl {
/// Finds the first node index matching `target`, or `NO_NODE`.
pub fn find(&self, target: Id) -> u32 {
if target.is_none() {
return NO_NODE;
}
let n = self.id.len() as u64;
for i in 0..n {
if self.id[i as usize] == target {
return i as u32;
}
}
NO_NODE
}
}

/// Phase-2 whole-cell layout output, parallel to `Decl`.
#[derive(Clone, Debug)]
pub struct Laid {
pub rect: Vec<heme_ui_tokens::Area>,
pub inner: Vec<heme_ui_tokens::Area>,
pub pos_x: Vec<i64>,
pub pos_y: Vec<i64>,
pub in_x: Vec<i64>,
pub in_y: Vec<i64>,
pub pref_w: Vec<u16>,
pub pref_h: Vec<u16>,
pub content_w: Vec<u64>,
pub content_h: Vec<u64>,
pub main_sz: Vec<u64>,
pub main_frozen: Vec<u8>,
pub scroll_bar: Vec<u8>,
pub w_dep_h: Vec<u8>,
pub base_pref_w: Vec<u16>,
pub rem_node: Vec<u32>,
pub rem_val: Vec<u64>,
pub rem_ord: Vec<u32>,
pub probe_keys: Vec<u64>,
pub probe_vals: Vec<u64>,
pub probe_gens: Vec<u32>,
pub overlays: Vec<u32>,
pub ov_stack: Vec<u32>,
pub cols: u16,
pub rows: u16,
pub place_visits: u64,
pub probe_gen: u32,
pub probe_len: u64,
pub probe_on: bool,
pub probe_truncated: bool,
pub reprobe_steps: u64,
pub width_method: heme_ui_tokens::WidthMethod,
}

impl Laid {
/// Allocates an empty `Laid` buffer with room for `cap` nodes.
pub fn new(cap: u64) -> Laid {
Laid { rect: Vec::with_capacity(cap as usize), inner: Vec::with_capacity(cap as usize), pos_x: Vec::with_capacity(cap as usize), pos_y: Vec::with_capacity(cap as usize), in_x: Vec::with_capacity(cap as usize), in_y: Vec::with_capacity(cap as usize), pref_w: Vec::with_capacity(cap as usize), pref_h: Vec::with_capacity(cap as usize), content_w: Vec::with_capacity(cap as usize), content_h: Vec::with_capacity(cap as usize), main_sz: Vec::with_capacity(cap as usize), main_frozen: Vec::with_capacity(cap as usize), scroll_bar: Vec::with_capacity(cap as usize), w_dep_h: Vec::with_capacity(cap as usize), base_pref_w: Vec::with_capacity(cap as usize), rem_node: Vec::with_capacity(cap as usize), rem_val: Vec::with_capacity(cap as usize), rem_ord: Vec::with_capacity(cap as usize), overlays: Vec::with_capacity(8), cols: 0, rows: 0, probe_keys: Vec::new(), probe_vals: Vec::new(), probe_gens: Vec::new(), ov_stack: Vec::new(), place_visits: 0, probe_gen: 1, probe_len: 0, probe_on: false, probe_truncated: false, reprobe_steps: 0, width_method: heme_ui_tokens::WidthMethod::Unicode }
}
}

pub(crate) fn laid_clear_nodes(l: &mut Laid) {
l.rect.clear();
l.inner.clear();
l.pos_x.clear();
l.pos_y.clear();
l.in_x.clear();
l.in_y.clear();
l.pref_w.clear();
l.pref_h.clear();
l.content_w.clear();
l.content_h.clear();
l.main_sz.clear();
l.main_frozen.clear();
l.scroll_bar.clear();
l.w_dep_h.clear();
l.base_pref_w.clear();
l.rem_node.clear();
l.rem_val.clear();
l.rem_ord.clear();
l.overlays.clear();
l.ov_stack.clear();
l.place_visits = 0;
}

impl Laid {
/// Clears `Laid` while keeping capacity and probe-memo backing storage (zero heap allocations).
pub fn clear(&mut self) {
laid_clear_nodes(self);
laid_reset_probe_memo(self);
}
}

/// Invalidates `Laid`'s probe memo for a new frame while retaining its backing table.
pub(crate) fn laid_reset_probe_memo(l: &mut Laid) {
if l.probe_gen == 0xffff_ffff {
let cap = l.probe_gens.len() as u64;
for i in 0..cap {
l.probe_gens[i as usize] = 0;
}
l.probe_gen = 1;
} else {
l.probe_gen += 1;
}
l.probe_len = 0;
l.probe_on = false;
l.probe_truncated = false;
l.reprobe_steps = 0;
}

impl Laid {
/// Resizes `Laid` to `n` zeroed entries while keeping capacity on warm frames.
pub fn prepare(&mut self, n: u64, cols: u16, rows: u16) {
laid_clear_nodes(self);
laid_reset_probe_memo(self);
buf_reserve(&mut self.rem_node, n);
buf_reserve(&mut self.rem_val, n);
buf_reserve(&mut self.rem_ord, n);
self.cols = cols;
self.rows = rows;
let z = heme_ui_tokens::Area::zero();
for _i in 0..n {
self.rect.push(z);
self.inner.push(z);
self.pos_x.push(0);
self.pos_y.push(0);
self.in_x.push(0);
self.in_y.push(0);
self.pref_w.push(0);
self.pref_h.push(0);
self.content_w.push(0);
self.content_h.push(0);
self.main_sz.push(0);
self.main_frozen.push(0);
self.scroll_bar.push(0);
self.w_dep_h.push(0);
self.base_pref_w.push(0);
}
}
}

/// Pointer hit-test result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
pub node: u32,
pub id: Id,
pub local_x: u16,
pub local_y: u16,
}
rt::shown_piece!(Hit);
impl std::fmt::Display for Hit {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Hit {{ node: {}, id: {}, local_x: {}, local_y: {} }}", self.node, self.id, self.local_x, self.local_y)
}
}
