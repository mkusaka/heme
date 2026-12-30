//! `pkg/tui/engine/settle.blood`.
use crate::*;

/// Reusable O(overlays + canvases) bucket-sort scratch buffers for layered canvas rendering.
#[derive(Clone, Debug)]
pub(crate) struct CanvasScratch {
pub(crate) order: Vec<u64>,
pub(crate) offsets: Vec<u64>,
pub(crate) ov_layer: Vec<u64>,
pub(crate) slot_layer: Vec<u64>,
/// True when the immediately preceding canvas frame requested a one-shot OSC 8 rollover retry.
pub(crate) link_retry: bool,
}

pub(crate) fn canvas_scratch_new() -> CanvasScratch {
CanvasScratch { order: Vec::with_capacity(0), offsets: Vec::with_capacity(0), ov_layer: Vec::with_capacity(0), slot_layer: Vec::with_capacity(0), link_retry: false }
}

pub(crate) fn patch_focus_flags(d: &mut Decl, old_id: Id, new_id: Id) {
let old_node = d.find(old_id);
if old_node != NO_NODE {
let i = old_node as u64;
d.focus_flags[i as usize] = d.focus_flags[i as usize] & (0xff ^ FOCUS_ACTIVE);
}
let new_node = d.find(new_id);
if new_node != NO_NODE {
let j = new_node as u64;
d.focus_flags[j as usize] = d.focus_flags[j as usize] | FOCUS_ACTIVE;
}
}

pub(crate) fn chains_equal(a: &Vec<Id>, b: &Vec<Id>) -> bool {
let n = a.len() as u64;
if n != b.len() as u64 {
return false;
}
for i in 0..n {
if a[i as usize] != b[i as usize] {
return false;
}
}
true
}

pub(crate) fn reset_hover<Msg>(rt: &mut Runtime<Msg>) {
let had_hover = !rt.focus.hovered.is_none() || !rt.hover_chain.is_empty() || !rt.prev_hover_chain.is_empty();
rt.focus.hovered = Id::none();
rt.hover_chain.clear();
rt.prev_hover_chain.clear();
rt.last_hover_msg_id = Id::none();
rt.last_hover_owner_id = 0;
rt.mouse_col = -1;
rt.mouse_row = -1;
if had_hover {
rt.dirty = true;
rt.layout_dirty = true;
}
}

pub(crate) fn backdrop_msg(d: &Decl, l: &Laid) -> Option<u32> {
let n_ov = d.overlays.len() as u64;
let n_nodes = d.len();
let check_laid = l.rect.len() as u64 >= n_nodes;
{
let mut k: u64 = n_ov;
loop {
if k == 0 {
break;
}
let sl = d.overlays[(k - 1) as usize];
let nu = sl.node as u64;
if nu < n_nodes && (d.style[nu as usize].flags & SFLAG_BACKDROP) != 0 && (!check_laid || is_laid_overlay(l, sl.node)) {
if sl.backdrop_msg_idx >= 0 {
return Some(sl.backdrop_msg_idx as u32);
} else {
return None;
}
}
{
k = k - 1;
continue;
};
}
}
None
}

pub(crate) fn is_disabled(d: &Decl, i: u64) -> bool {
(d.focus_flags[i as usize] & FOCUS_DISABLED) != 0
}

pub(crate) fn can_activate(d: &Decl, i: u64) -> bool {
!is_disabled(d, i) && d.msg_idx[i as usize] >= 0
}

pub(crate) fn node_collapsed(d: &Decl, l: &Laid, i: u64) -> bool {
if (d.focus_flags[i as usize] & FOCUS_COLLAPSED) != 0 {
return true;
}
l.rect.len() as u64 == d.len() && tui_node_is_collapsed(d, l, i)
}

pub(crate) fn walk_clickable(d: &Decl, start: u32) -> u32 {
let mut cur = start;
loop {
if cur == NO_NODE {
break NO_NODE;
}
let i = cur as u64;
let ff = d.focus_flags[i as usize];
// Stop at disabled controls so explicit on_click callbacks neither fire nor bubble through.
if is_disabled(d, i) {
break NO_NODE;
}
let can_focus = (ff & FOCUS_CAN) != 0;
if can_focus || can_activate(d, i) {
break cur;
}
if matches!(d.kind[i as usize], NodeKind::Overlay) {
break NO_NODE;
}
cur = d.parent[i as usize];
}
}

pub(crate) fn begin_render<Msg>(rt: &mut Runtime<Msg>, now_ns: u64) {
{ let cols = rt.cols; let rows = rt.rows; let focused = rt.focus.current; let hovered = rt.focus.hovered; rt.view.reset(cols, rows, now_ns, focused, hovered, &rt.theme) };
rt.view.width_method = rt.caps.width_method;
{ let col = rt.mouse_col; let row = rt.mouse_row; rt.view.set_hover_state(&rt.hover_chain, col, row) }
}

pub(crate) fn hover_msg_id(d: &Decl, msg_node: u32) -> Id {
let raw_hid = d.id[msg_node as u64 as usize];
if raw_hid.is_none() {
Id { bits: msg_node as u64 | 0x8000_0000_0000_0000 }
} else {
raw_hid
}
}

/// Nearest keyed ancestor `Id.bits` for an anonymous hover handler node, or `0` for keyed nodes
/// (whose own `Id` already encodes their ancestor chain) or unowned anonymous nodes.
pub(crate) fn hover_owner_id(d: &Decl, msg_node: u32) -> u64 {
let n = d.len();
let mu = msg_node as u64;
if mu >= n || !d.id[mu as usize].is_none() {
return 0;
}
let mut cur = d.parent[mu as usize];
let mut guard = 0u64;
while cur != NO_NODE && (cur as u64) < n && guard < MAX_TREE_DEPTH {
let ci = cur as u64;
let cid = d.id[ci as usize];
if !cid.is_none() {
return cid.bits;
}
if matches!(d.kind[ci as usize], NodeKind::Overlay) {
break;
}
cur = d.parent[ci as usize];
guard = guard + 1;
}
0
}

/// Re-hits `(c, r)` against the laid-out tree, refreshes `hover_chain` and `focus.hovered`, and
/// returns `(chain_changed, hover_msg_node)`. `FOCUS_HOVERED` is stamped during rebuild in
/// `view_push_node`.
pub(crate) fn rehit_hover<Msg>(rt: &mut Runtime<Msg>, c: u16, r: u16) -> (bool, u32) {
let hit = hit_test(&rt.view.decl, &rt.laid, c, r);
rt.hover_chain.clear();
let mut msg_node = NO_NODE;
if let Some(h) = hit {
let n_nodes = rt.view.decl.len();
let mut cur = h.node;
let mut guard = 0u64;
while cur != NO_NODE && (cur as u64) < n_nodes && guard < MAX_TREE_DEPTH {
let ci = cur as u64;
let cid = rt.view.decl.id[ci as usize];
if !cid.is_none() {
rt.hover_chain.push(cid);
}
if msg_node == NO_NODE && rt.view.decl.hover_msg_idx[ci as usize] >= 0 {
msg_node = cur;
}
if matches!(rt.view.decl.kind[ci as usize], NodeKind::Overlay) {
break;
}
cur = rt.view.decl.parent[ci as usize];
guard = guard + 1;
}
}
rt.focus.hovered = if !rt.hover_chain.is_empty() {
rt.hover_chain[0]
} else {
Id::none()
};
let changed = !chains_equal(&rt.hover_chain, &rt.prev_hover_chain);
if changed {
rt.prev_hover_chain.clear();
rt.prev_hover_chain.extend_from_slice(&rt.hover_chain);
rt.dirty = true;
rt.layout_dirty = true;
}
(changed, msg_node)
}

/// Lays out `rt.view.decl`, syncs automatic focus and stored hover against the new geometry, and
/// returns `true` when focus or hover chain changed so callers can run one bounded redraw pass.
pub(crate) fn sync_layout_focus<Msg>(rt: &mut Runtime<Msg>) -> bool {
rt.laid.width_method = rt.caps.width_method;
{ let cols = rt.cols; let rows = rt.rows; layout(&rt.view.decl, cols, rows, &mut rt.laid) };
sync_collapsed_focus(&mut rt.view.decl, &rt.laid);
let old_focus = rt.focus.current;
rt.focus.sync_with_layout(&rt.view.decl, &rt.laid);
let focus_changed = rt.focus.current != old_focus;
if focus_changed {
{ let new_id = rt.focus.current; patch_focus_flags(&mut rt.view.decl, old_focus, new_id) };
}
rt.view.focused = rt.focus.current;
let hover_changed = if rt.mouse_col >= 0 && rt.mouse_row >= 0 {
let (hc, msg_node) = { let c = rt.mouse_col as u16; let r = rt.mouse_row as u16; rehit_hover(rt, c, r) };
if msg_node == NO_NODE || hover_msg_id(&rt.view.decl, msg_node) != rt.last_hover_msg_id || hover_owner_id(&rt.view.decl, msg_node) != rt.last_hover_owner_id {
rt.last_hover_msg_id = Id::none();
rt.last_hover_owner_id = 0;
}
rt.view.hovered = rt.focus.hovered;
{ let col = rt.mouse_col; let row = rt.mouse_row; rt.view.set_hover_state(&rt.hover_chain, col, row) };
hc
} else if !rt.focus.hovered.is_none() || !rt.hover_chain.is_empty() || !rt.prev_hover_chain.is_empty() {
reset_hover(rt);
rt.view.hovered = Id::none();
{ let col = rt.mouse_col; let row = rt.mouse_row; rt.view.set_hover_state(&rt.hover_chain, col, row) };
true
} else {
false
};
focus_changed || hover_changed
}

/// Bounded settling pass cap for chained focus/hover layout updates (e.g. focus moves a widget
/// under a stationary pointer, requiring a third pass to rebuild its hovered label and messages).
pub const RENDER_PASSES: u8 = 4;

/// Paced retry interval (ms) when `render` exits dirty after exhausting `RENDER_PASSES`,
/// so finite multi-pass chains still settle without busy-looping oscillating layouts.
pub(crate) const SETTLE_RETRY_MS: u64 = 16;

/// Maximum queued incoming messages drained per loop iteration before rendering and polling.
pub(crate) const MAX_RX_BATCH: u64 = 256;

pub(crate) fn end_pass_needs_redraw<Msg>(rt: &mut Runtime<Msg>) -> bool {
rt.view.finish_build();
sync_layout_focus(rt)
}

pub(crate) fn paint_and_encode<Msg>(rt: &mut Runtime<Msg>, settled: bool) -> u64 {
paint(&rt.view.decl, &rt.laid, &rt.theme, &mut rt.grid);
rt.canvas.link_retry = false;
rt.dirty = !settled;
rt.layout_dirty = !settled;
encode_frame(rt)
}

/// Updates dirty flags after a canvas paint pass. `paint_base` already retried a base-only
/// rollover; if a canvas or overlay rolled over `rt.grid.links`, schedule at most one follow-up
/// frame (instead of invoking `after_paint` twice) so an over-capacity static frame still settles.
pub(crate) fn finish_canvas_dirty<Msg>(rt: &mut Runtime<Msg>, settled: bool, link_gen: u64) {
let rolled = heme_terminal::link_generation(&rt.grid) != link_gen;
let retry_links = rolled && (rt.layout_dirty || !rt.canvas.link_retry);
rt.canvas.link_retry = retry_links;
rt.dirty = !settled || retry_links;
rt.layout_dirty = !settled;
}

impl<Msg> Runtime<Msg> {
/// Builds, lays out, paints and encodes one incremental frame delta into `rt.out` (clearing the
/// previous `rt.out` and consuming `meta_dirty`), returning the encoded byte count. Pair with
/// `flush` when driving a live host; use `paint_with_canvas` + `commit` to skip intermediate encodes.
#[inline]
pub fn render(&mut self, now_ns: u64, mut draw: impl FnMut(&mut View<Msg>)) -> u64 {
let settled = 'find_6: { for _pass in 0u8..RENDER_PASSES {
begin_render(self, now_ns);
draw(&mut self.view);
if !end_pass_needs_redraw(self) {
break 'find_6 true;
}
}
false
 };
paint_and_encode(self, settled)
}
}

pub(crate) fn has_overlay_canvas(d: &Decl) -> bool {
let n = d.canvases.len() as u64;
for i in 0..n {
if canvas_owner_overlay(d, d.canvases[i as usize].node) != NO_NODE {
return true;
}
}
false
}

pub(crate) const ZERO_U64: [u64; 64] = [0u64; 64];

pub(crate) fn zero_u64s(v: &mut Vec<u64>, len: u64) {
v.clear();
if len == 0 {
return;
}
buf_reserve(v, len);
let mut pos = 0u64;
while pos < len {
let rem = len - pos;
let chunk = if rem > 64 {
64u64
} else {
rem
};
rt::bytes::buf_copy(v, pos, &ZERO_U64, 0, chunk);
pos += chunk;
}
}

/// Bucket-sorts canvas slot indices by `(layer, decl_order)` in O(overlays + canvases) into `scratch`
/// so `canvas_iter_next` visits each canvas once.
/// After returning, layer `li`'s slots occupy `order[start..offsets[li]]` where `start` is `0` for
/// `li == 0` and `offsets[li - 1]` otherwise.
pub(crate) fn bucket_canvases(d: &Decl, l: &Laid, steps: u64, scratch: &mut CanvasScratch) {
let n_nodes = d.len();
let n_dov = d.overlays.len() as u64;
let n_ov = l.overlays.len() as u64;
let cn = d.canvases.len() as u64;
zero_u64s(&mut scratch.ov_layer, n_dov);
for k in 0..n_ov {
let ov_id = l.overlays[k as usize];
let ov = ov_id as u64;
if ov < n_nodes {
let si = d.slot[ov as usize] as u64;
if si < n_dov && d.overlays[si as usize].node == ov_id {
scratch.ov_layer[si as usize] = k + 1;
}
}
}
let end_k = steps + 1;
zero_u64s(&mut scratch.offsets, end_k);
zero_u64s(&mut scratch.slot_layer, cn);
for ci in 0..cn {
let owner = canvas_owner_overlay(d, d.canvases[ci as usize].node);
let li = if owner == NO_NODE {
0u64
} else {
let ou = owner as u64;
let mapped = if ou < n_nodes {
let si = d.slot[ou as usize] as u64;
if si < n_dov && d.overlays[si as usize].node == owner {
scratch.ov_layer[si as usize]
} else {
0
}
} else {
0
};
if mapped == 0 {
steps
} else {
mapped
}
};
scratch.slot_layer[ci as usize] = li;
if li < steps {
scratch.offsets[(li + 1) as usize] = scratch.offsets[(li + 1) as usize] + 1;
}
}
for k in 1..end_k {
scratch.offsets[k as usize] = scratch.offsets[k as usize] + scratch.offsets[(k - 1) as usize];
}
let total = scratch.offsets[steps as usize];
zero_u64s(&mut scratch.order, total);
for ci in 0..cn {
let li = scratch.slot_layer[ci as usize];
if li < steps {
let p = scratch.offsets[li as usize];
scratch.order[p as usize] = ci;
scratch.offsets[li as usize] = p + 1;
}
}
}

/// Prepares one canvas callback invocation for slot `ci`, keeping `rt.view.decl.canvases` intact
/// and filtering active helpers via `active_canvas_slot`. Resolves `ci`'s visible inner bounds
/// directly from its node, pushes any clip onto `rt.grid`, and returns
/// `(should_invoke, pushed_clip)`.
pub(crate) fn enter_canvas_step<Msg>(rt: &mut Runtime<Msg>, ci: u64, layered: bool) -> (bool, bool) {
if !layered {
if rt.view.decl.canvases.len() != 1 {
return (true, false);
}
let slot = rt.view.decl.canvases[0];
let ca = node_visible_inner_rect(&rt.view.decl, &rt.laid, slot.node as u64);
heme_terminal::push_clip(&mut rt.grid, ca);
return (true, true);
}
let slot = rt.view.decl.canvases[ci as usize];
let vis = node_visible_inner_rect(&rt.view.decl, &rt.laid, slot.node as u64);
if vis.is_empty() {
return (false, false);
}
rt.view.decl.active_canvas_slot = ci as u32;
heme_terminal::push_clip(&mut rt.grid, vis);
(true, true)
}

/// Advances to canvas layer `li` (0 = base, `k + 1` = overlay `k`), painting overlay `k` when
/// entering it.
pub(crate) fn enter_canvas_layer<Msg>(rt: &mut Runtime<Msg>, li: u64) {
if li == 0 {
return;
}
let ov = rt.laid.overlays[(li - 1) as usize];
paint_overlay_node(&rt.view.decl, &rt.laid, &rt.theme, &mut rt.grid, ov);
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CanvasIter {
pub layered: bool,
pub steps: u64,
pub li: u64,
pub pos: u64,
pub end: u64,
pub layer_entered: bool,
}

pub(crate) fn canvas_iter_begin<Msg>(rt: &mut Runtime<Msg>) -> CanvasIter {
paint_base(&rt.view.decl, &rt.laid, &rt.theme, &mut rt.grid);
let layered = has_overlay_canvas(&rt.view.decl);
let steps = if layered {
1 + rt.laid.overlays.len() as u64
} else {
1
};
if layered {
bucket_canvases(&rt.view.decl, &rt.laid, steps, &mut rt.canvas);
}
CanvasIter { layered, steps, li: 0, pos: 0, end: 0, layer_entered: false }
}

pub(crate) fn canvas_iter_next<Msg>(rt: &mut Runtime<Msg>, it: &mut CanvasIter) -> Option<bool> {
while it.li < it.steps {
if !it.layer_entered {
if it.layered {
enter_canvas_layer(rt, it.li);
it.pos = if it.li == 0 {
0
} else {
rt.canvas.offsets[(it.li - 1) as usize]
};
it.end = rt.canvas.offsets[it.li as usize];
} else {
it.pos = 0;
it.end = 1;
}
it.layer_entered = true;
}
while it.pos < it.end {
let p = it.pos;
it.pos = p + 1;
let ci = if it.layered {
rt.canvas.order[p as usize]
} else {
0
};
let (run, clipped) = enter_canvas_step(rt, ci, it.layered);
if run {
return Some(clipped);
}
}
it.li = it.li + 1;
it.layer_entered = false;
}
if !it.layered {
paint_overlays(&rt.view.decl, &rt.laid, &rt.theme, &mut rt.grid);
}
None
}

pub(crate) fn canvas_iter_leave<Msg>(rt: &mut Runtime<Msg>, clipped: bool) {
if clipped {
heme_terminal::pop_clip(&mut rt.grid);
}
rt.view.decl.active_canvas_slot = NO_NODE;
}

impl<Msg> Runtime<Msg> {
/// Builds, lays out, and paints one frame (including canvases in their owning layer and overlays)
/// without encoding or advancing the terminal diff encoder (re-checking focus and stationary-mouse
/// hover up to `RENDER_PASSES`). Pair with `commit` before `flush` to emit the encoded delta.
/// If a canvas or overlay rolls over `Grid.links`, `is_dirty()` stays `true` for at most one
/// retry frame (re-armed on the next `layout_dirty` redraw) instead of calling `after_paint` twice.
#[inline]
pub fn paint_with_canvas<E9>(&mut self, now_ns: u64, mut draw: impl FnMut(&mut View<Msg>), mut after_paint: impl FnMut(&Decl, &Laid, &mut heme_terminal::Grid) -> Result<(), E9>) -> Result<(), E9> {
let settled = 'find_16: { for _pass in 0u8..RENDER_PASSES {
begin_render(self, now_ns);
draw(&mut self.view);
if !end_pass_needs_redraw(self) {
break 'find_16 true;
}
}
false
 };
let mut it = canvas_iter_begin(self);
let link_gen = heme_terminal::link_generation(&self.grid);
while let Some(clipped) = canvas_iter_next(self, &mut it) {
let end_19__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_19: {
rt::Flow::Value({
match after_paint(&self.view.decl, &self.laid, &mut self.grid) { Ok(v) => v, Err(e) => break 'defer_19 rt::Flow::Return(Err(e)) };
})
};
canvas_iter_leave(self, clipped);
match end_19__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => return v,
}
}
finish_canvas_dirty(self, settled, link_gen);
Ok(())
}
}

impl<Msg> Runtime<Msg> {
/// Encodes the latest painted frame into `rt.out` without altering current dirty flags and
/// returns the encoded byte count.
pub fn commit(&mut self) -> u64 {
encode_frame(self)
}
}

impl<Msg> Runtime<Msg> {
/// Like `render`, then invokes `after_paint` for each canvas's owning layer (after that layer's
/// background and before higher overlays) so direct canvas painting lands before encoding.
/// If a canvas or overlay rolls over `Grid.links`, the current frame is still encoded (with
/// earlier links cleared) and `is_dirty()` stays `true` for at most one retry frame.
#[inline]
pub fn render_with_canvas<E9>(&mut self, now_ns: u64, mut draw: impl FnMut(&mut View<Msg>), mut after_paint: impl FnMut(&Decl, &Laid, &mut heme_terminal::Grid) -> Result<(), E9>) -> Result<u64, E9> {
let settled = 'find_20: { for _pass in 0u8..RENDER_PASSES {
begin_render(self, now_ns);
draw(&mut self.view);
if !end_pass_needs_redraw(self) {
break 'find_20 true;
}
}
false
 };
let mut it = canvas_iter_begin(self);
let link_gen = heme_terminal::link_generation(&self.grid);
while let Some(clipped) = canvas_iter_next(self, &mut it) {
let end_23__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_23: {
rt::Flow::Value({
match after_paint(&self.view.decl, &self.laid, &mut self.grid) { Ok(v) => v, Err(e) => break 'defer_23 rt::Flow::Return(Err(e)) };
})
};
canvas_iter_leave(self, clipped);
match end_23__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => return v,
}
}
finish_canvas_dirty(self, settled, link_gen);
Ok(encode_frame(self))
}
}

pub(crate) fn route_key<Msg>(rt: &mut Runtime<Msg>, code: u32, mods: u8, kind: u8) -> Option<u32> {
if kind == heme_terminal::KEY_RELEASE {
return None;
}
if code == heme_terminal::KEY_TAB && (mods & (KEY_MOD_MASK & !heme_terminal::MOD_SHIFT)) == 0 {
let old = rt.focus.current;
let changed = if (mods & heme_terminal::MOD_SHIFT) != 0 {
rt.focus.prev(&rt.view.decl)
} else {
rt.focus.next(&rt.view.decl)
};
if changed {
{ let new_id = rt.focus.current; patch_focus_flags(&mut rt.view.decl, old, new_id) };
rt.view.focused = rt.focus.current;
rt.dirty = true;
rt.layout_dirty = true;
}
return None;
}
if (code == heme_terminal::KEY_ENTER || code == 32) && (mods & KEY_MOD_MASK) == 0 {
let f = rt.focus.current;
if f.is_none() {
return None;
}
let node = rt.view.decl.find(f);
if node == NO_NODE {
return None;
}
let i = node as u64;
if !can_activate(&rt.view.decl, i) || node_collapsed(&rt.view.decl, &rt.laid, i) {
return None;
}
let k = rt.view.decl.kind[i as usize];
if matches!(k, NodeKind::Input) {
return None;
}
return Some(rt.view.decl.msg_idx[i as usize] as u32);
}
None
}

pub(crate) fn route_mouse<Msg>(rt: &mut Runtime<Msg>, kind: u8, button: u8, col: u32, row: u32) -> Option<u32> {
let c = u16_from_u32(col);
let r = u16_from_u32(row);
if kind == heme_terminal::MOUSE_LEAVE {
reset_hover(rt);
return None;
}
if kind == heme_terminal::MOUSE_MOVE || kind == heme_terminal::MOUSE_PRESS || kind == heme_terminal::MOUSE_DRAG || kind == heme_terminal::MOUSE_RELEASE {
if c >= rt.cols || r >= rt.rows {
reset_hover(rt);
return None;
} else {
rt.mouse_col = if c > 32767 {
32767
} else {
c as i16
};
rt.mouse_row = if r > 32767 {
32767
} else {
r as i16
};
let (_changed, msg_node) = rehit_hover(rt, c, r);
if kind == heme_terminal::MOUSE_MOVE {
if msg_node != NO_NODE {
let hid = hover_msg_id(&rt.view.decl, msg_node);
let owner = hover_owner_id(&rt.view.decl, msg_node);
if hid != rt.last_hover_msg_id || owner != rt.last_hover_owner_id {
rt.last_hover_msg_id = hid;
rt.last_hover_owner_id = owner;
return Some(rt.view.decl.hover_msg_idx[msg_node as u64 as usize] as u32);
}
} else {
rt.last_hover_msg_id = Id::none();
rt.last_hover_owner_id = 0;
}
return None;
}
if msg_node == NO_NODE || hover_msg_id(&rt.view.decl, msg_node) != rt.last_hover_msg_id || hover_owner_id(&rt.view.decl, msg_node) != rt.last_hover_owner_id {
rt.last_hover_msg_id = Id::none();
rt.last_hover_owner_id = 0;
}
}
}
if kind == heme_terminal::MOUSE_PRESS && button == 0 {
let hit = hit_test(&rt.view.decl, &rt.laid, c, r);
match hit {
None => backdrop_msg(&rt.view.decl, &rt.laid),
Some(h) => {
let node = walk_clickable(&rt.view.decl, h.node);
if node == NO_NODE {
return None;
}
let trap = active_trap_in_layout(&rt.view.decl, &rt.laid);
if trap != NO_NODE && !in_focus_scope(&rt.view.decl, trap, node) {
return None;
}
let i = node as u64;
if node_collapsed(&rt.view.decl, &rt.laid, i) {
return None;
}
let ff = rt.view.decl.focus_flags[i as usize];
let can_focus = (ff & FOCUS_CAN) != 0 && (ff & FOCUS_DISABLED) == 0;
let node_id = rt.view.decl.id[i as usize];
if can_focus && !node_id.is_none() {
let old = rt.focus.current;
let moved = rt.focus.set(&rt.view.decl, node_id);
if moved || rt.focus.current != old {
{ let new_id = rt.focus.current; patch_focus_flags(&mut rt.view.decl, old, new_id) };
rt.view.focused = rt.focus.current;
rt.dirty = true;
rt.layout_dirty = true;
}
}
let mi = rt.view.decl.msg_idx[i as usize];
if mi >= 0 {
return Some(mi as u32);
}
None
},
}
} else {
None
}
}

/// Latches `Decoder.resumed` into `rt.pending_resumed` and consumes it on the next `Event.Resize`.
/// Because `terminal.Event.Resize` carries no `resumed` bit, latching ensures callers that coalesce
/// identical resize events in one drained batch never suppress a SIGCONT resume redraw.
pub(crate) fn take_resumed<Msg>(rt: &mut Runtime<Msg>, ev: heme_terminal::Event) -> bool {
if rt.keys.cursor.resumed {
rt.keys.cursor.resumed = false;
rt.pending_resumed = true;
}
if matches!(ev, heme_terminal::Event::Resize { .. }) {
let res = rt.pending_resumed;
rt.pending_resumed = false;
res
} else {
false
}
}

/// Routes one decoded terminal event with explicit `resumed` provenance into runtime state.
pub(crate) fn route_terminal_event<Msg>(rt: &mut Runtime<Msg>, ev: heme_terminal::Event, resumed: bool) -> Option<u32> {
if rt.ground.follow || !matches!(ev, heme_terminal::Event::Background { .. }) {
{ let form = rt.keys.cursor.form; rt.modes.hear(ev, form) };
}
match ev {
heme_terminal::Event::Resize { cols, rows, width: _, height: _, inband } => {
apply_resize_event(rt, cols, rows, inband, resumed);
None
},
heme_terminal::Event::Focus(gained) => {
rt.focused_win = gained;
if !gained {
reset_hover(rt);
}
rt.dirty = true;
rt.layout_dirty = true;
None
},
heme_terminal::Event::Mode { .. } | heme_terminal::Event::Truecolor | heme_terminal::Event::KittyFlags(_) | heme_terminal::Event::DeviceAttrs => {
if let heme_terminal::Event::Mode { mode, value } = ev {
heme_terminal::encoder_on_mode(&mut rt.enc, mode as u64, value as u64);
}
let old_color = rt.caps.color;
if rt.caps.apply_event(ev) {
apply_caps(rt, old_color, true);
}
None
},
heme_terminal::Event::TermVersion { kind: _, major: _, minor: _, patch: _ } => {
let old_color = rt.caps.color;
let changed = rt.caps.apply_event(ev);
apply_caps(rt, old_color, changed);
None
},
heme_terminal::Event::Background { light, rgb } => {
note_background(rt, light, rgb);
None
},
heme_terminal::Event::Key { code, mods, kind, key: _, us_key: _ } => route_key(rt, code, mods, kind),
heme_terminal::Event::Mouse { kind, button, col, row, mods: _, sub_x: _, sub_y: _ } => route_mouse(rt, kind, button, col, row),
_ => None,
}
}

impl<Msg> Runtime<Msg> {
/// Routes one decoded terminal event into runtime state, returning a message index when the
/// focused or clicked node dispatches one.
pub fn route_event(&mut self, ev: heme_terminal::Event) -> Option<u32> {
let res = take_resumed(self, ev);
route_terminal_event(self, ev, res)
}
}

pub(crate) fn is_ctrl_c(ev: heme_terminal::Event) -> bool {
if let heme_terminal::Event::Key { code, mods, kind, key, us_key } = ev {
if kind == heme_terminal::KEY_RELEASE {
return false;
}
let m = mods & KEY_MOD_MASK;
if m == heme_terminal::MOD_CTRL {
if code == 99 || code == 67 || code == 3 {
return true;
}
if key != 0 && (key == 99 || key == 67) {
return true;
}
let non_ascii = key > 127 || (key == 0 && code > 127);
if non_ascii && let Some(u) = us_key && (u == 99 || u == 67) {
return true;
}
}
return code == 3 && m == 0;
}
false
}

/// Runs up to `RENDER_PASSES` render passes directly into `rt.view` until focus/hover
/// settles, returning `true` when no further pass is needed.
pub(crate) fn settle_view<S, Msg>(rt: &mut Runtime<Msg>, state: &mut S, now_ns: u64, mut draw: impl FnMut(&mut S, &mut View<Msg>)) -> bool {
for _pass in 0u8..RENDER_PASSES {
begin_render(rt, now_ns);
draw(state, &mut rt.view);
if !end_pass_needs_redraw(rt) {
return true;
}
}
false
}

/// Applies the `Action` returned for one event, marking `rt` dirty on `Redraw` and returning
/// `true` when the loop should quit (including unhandled Ctrl-C).
pub(crate) fn apply_event_action<Msg>(rt: &mut Runtime<Msg>, routed: Option<u32>, ev: heme_terminal::Event, act: Action) -> bool {
match act {
Action::Quit => true,
Action::Redraw => {
rt.mark_dirty();
false
},
Action::None => matches!(routed, None) && is_ctrl_c(ev),
}
}

/// Dispatches decoded `events` against `state` without compacting `rt.rx`, rebuilding the
/// declaration and layout before the next event whenever `rt` becomes dirty. Returns `true`
/// when a callback requested quit or left Ctrl-C unhandled.
pub(crate) fn dispatch_events<S, Msg: Send + Clone>(rt: &mut Runtime<Msg>, state: &mut S, events: &[heme_terminal::Event], now_ns: u64, mut draw: impl FnMut(&mut S, &mut View<Msg>), mut on: impl FnMut(&mut S, Msg) -> Action, mut on_event: impl FnMut(&mut S, heme_terminal::Event, &[u8]) -> Action) -> bool {
for &ev in events.iter() {
if rt.layout_dirty {
rt.layout_dirty = !settle_view(rt, state, now_ns, &mut draw);
}
let routed = rt.route_event(ev);
let act = match routed {
Some(ix) => match rt.msg_at(ix) {
Some(m) => on(state, m),
None => Action::None,
},
None => on_event(state, ev, &rt.rx),
};
if apply_event_action(rt, routed, ev, act) {
return true;
}
}
false
}

/// Drains at most `max_batch` queued messages from `rx_ch`, returning `(quit, dirty, more_rx)`.
/// `more_rx` is true when the batch filled so the loop can render pending frames and poll
/// non-blockingly before draining again.
pub(crate) fn drain_rx_batch<S, Msg: Send + Clone>(rx_ch: &Channel<Msg>, state: &mut S, mut on: impl FnMut(&mut S, Msg) -> Action, max_batch: u64) -> (bool, bool, bool) {
let mut dirty = false;
let mut drained = 0u64;
while drained < max_batch {
let got = rx_ch.try_recv();
match got {
Ok(msg) => {
match on(state, msg) {
Action::Quit => return (true, dirty, false),
Action::Redraw => {
dirty = true;
},
Action::None => {},
}
drained = drained + 1;
},
Err(_) => break,
}
}
(false, dirty, max_batch > 0 && drained == max_batch)
}

/// Runs the terminal event loop on `rt` until quit or terminal loss, draining messages from
/// `rx_ch` and input from the terminal. `state` is borrowed mutably so the caller keeps the final
/// state after exit. `draw` declares the frame directly into `mut View<Msg>` (and may be invoked
/// multiple times per frame and between batched events while settling focus/hover), `on` updates
/// `state` from routed widget messages or `rx_ch`, and `on_event` receives decoded events that
/// produced no widget message (with `rx` borrowed uncompacted so `Event.Paste` spans stay valid).
/// Returning `Action.None` for Ctrl-C exits cleanly through `terminal.Host.close`. Clears pending
/// frame-flush state before closing its host; create a fresh `Runtime` for any subsequent `run`
/// call or replacement `Host`.
pub fn run<S, Msg: Send + Clone>(rt: &mut Runtime<Msg>, state: &mut S, config: &RunConfig, wch: &heme_terminal::WakeChannel, rx_ch: &Channel<Msg>, mut draw: impl FnMut(&mut S, &mut View<Msg>), mut on: impl FnMut(&mut S, Msg) -> Action, mut on_event: impl FnMut(&mut S, heme_terminal::Event, &[u8]) -> Action) -> i32 {
let h = open_host(config);
run_with_host(rt, state, h, config, wch, rx_ch, &mut draw, &mut on, &mut on_event)
}

pub(crate) fn run_with_host<S, Msg: Send + Clone>(rt: &mut Runtime<Msg>, state: &mut S, mut h: heme_terminal::Host, cfg: &RunConfig, wch: &heme_terminal::WakeChannel, rx_ch: &Channel<Msg>, mut draw: impl FnMut(&mut S, &mut View<Msg>), mut on: impl FnMut(&mut S, Msg) -> Action, mut on_event: impl FnMut(&mut S, heme_terminal::Event, &[u8]) -> Action) -> i32 {
if !h.is_tty() {
clear_flush_state(rt);
return heme_terminal::Host::close(h);
}
let ws = h.size();
if ws.ws_col > 0 && ws.ws_row > 0 {
rt.resize(ws.ws_col, ws.ws_row);
note_host_size(rt, ws);
}
let mut scratch: [u8; 4096] = [0u8; 4096];
let mut events = Vec::with_capacity(64);
let mut quit = false;
let mut status = 0i32;
let mut next_tick = if cfg.tick_ms > 0 {
add_ns(h.now(), cfg.tick_ms)
} else {
0
};
while !quit && h.is_tty() {
// Drain prequeued or woken messages before rendering/blocking.
let (rx_quit, rx_dirty, more_rx) = drain_rx_batch(rx_ch, state, &mut on, MAX_RX_BATCH);
if rx_dirty {
rt.mark_dirty();
}
if rx_quit {
break;
}
if rt.modes.want != 0 {
if !h.apply(&mut rt.modes) {
status = 1;
break;
}
}
let mut retry_dl = 0u64;
if rt.is_dirty() {
let now = h.now();
let settled = settle_view(rt, state, now, &mut draw);
let _ = paint_and_encode(rt, settled);
if !rt.flush(&mut h) {
status = 1;
break;
}
if rt.is_dirty() {
retry_dl = add_ns(h.now(), SETTLE_RETRY_MS);
}
}
let wait_base = min_deadline(next_tick, retry_dl);
let deadline = rt.keys.wait_deadline(wait_base);
compact_rx_impl(rt);
let poll_dl = if more_rx {
1u64
} else {
deadline
};
let ready = rt.poll_host(&mut h, wch, poll_dl, &mut scratch);
if ready < 0 {
status = 1;
break;
}
let input_ready = (ready & heme_terminal::WAIT_INPUT) != 0 || !rt.rx.is_empty();
let mut has_now = false;
let mut ev_now = 0u64;
let dl_due = if !input_ready && rt.keys.deadline != 0 {
let key_timed_out = ready == 0 && !more_rx && (wait_base == 0 || wait_base >= rt.keys.deadline);
if key_timed_out {
true
} else {
ev_now = h.now();
has_now = true;
deadline_due(if ready == 0 {
heme_terminal::WAIT_WAKE
} else {
ready
}, rt.keys.deadline, ev_now)
}
} else {
false
};
if input_ready || dl_due {
if !has_now {
ev_now = h.now();
}
events.clear();
drain_events(rt, ev_now, &mut events);
h.sync_input_deadline(rt.keys.deadline);
if dispatch_events(rt, state, &events, ev_now, &mut draw, &mut on, &mut on_event) {
quit = true;
}
}
if cfg.tick_ms > 0 {
let now2 = h.now();
if now2 >= next_tick {
next_tick = add_ns(now2, cfg.tick_ms);
rt.mark_dirty();
}
}
}
clear_host_progress(rt, &mut h);
clear_flush_state(rt);
let hc = heme_terminal::Host::close(h);
if hc != 0 {
hc
} else {
status
}
}
