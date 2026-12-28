//! `pkg/tui/engine/focus.blood`.
use crate::*;

/// Retained focus state across frames: current focus, hover, overlay trap stack, and trap flag.
#[derive(Clone, Debug)]
pub struct FocusState {
pub current: Id,
pub hovered: Id,
pub saved: Vec<Id>,
pub trap_ids: Vec<Id>,
pub in_trap: bool,
pub(crate) layout_synced: bool,
pub(crate) layout_trap: u32,
pub(crate) layout_trap_id: Id,
pub(crate) layout_len: u64,
pub(crate) layout_fp: u64,
pub(crate) layout_collapsed: Vec<u32>,
pub(crate) layout_kept_scroll_clipped: Id,
}

impl FocusState {
/// Creates an empty focus state with capacity for a shallow trap stack.
pub fn new() -> FocusState {
FocusState { current: Id::none(), hovered: Id::none(), saved: Vec::with_capacity(8), trap_ids: Vec::with_capacity(8), in_trap: false, layout_synced: false, layout_trap: NO_NODE, layout_trap_id: Id::none(), layout_len: 0, layout_fp: 0, layout_collapsed: Vec::new(), layout_kept_scroll_clipped: Id::none() }
}
}

impl FocusState {
/// Clears hover state without touching keyboard focus.
pub fn clear_hover(&mut self) {
self.hovered = Id::none();
}
}

/// Whether `node` was discovered and recorded in `l.overlays` during layout (excluding overlays
/// skipped past `MAX_TREE_DEPTH`).
#[inline]
pub fn is_laid_overlay(l: &Laid, node: u32) -> bool {
for i in 0..l.overlays.len() as u64 {
if l.overlays[i as usize] == node {
return true;
}
}
false
}

/// Returns the index of the last `Overlay` node with `FOCUS_TRAP` set, or `NO_NODE`.
pub fn active_trap(d: &Decl) -> u32 {
let n = d.len();
let mut found: u32 = NO_NODE;
for i in 0..n {
let ff = d.focus_flags[i as usize];
if matches!(d.kind[i as usize], NodeKind::Overlay) && (ff & FOCUS_TRAP) != 0 {
found = i as u32;
}
}
found
}

/// Like `active_trap`, restricted to overlays actually recorded in `l.overlays` when `l` covers `d`.
pub fn active_trap_in_layout(d: &Decl, l: &Laid) -> u32 {
let n = d.len();
if (l.rect.len() as u64) < n {
return active_trap(d);
}
let mut found: u32 = NO_NODE;
for i in 0..l.overlays.len() as u64 {
let idx = l.overlays[i as usize] as u64;
if idx < n && matches!(d.kind[idx as usize], NodeKind::Overlay) && (d.focus_flags[idx as usize] & FOCUS_TRAP) != 0 {
found = idx as u32;
}
}
found
}

/// Whether `node` holds a real identity, can receive focus, and is not disabled (ignoring
/// `FOCUS_COLLAPSED`).
#[inline]
pub(crate) fn has_focus_identity(d: &Decl, node: u32) -> bool {
let n = d.len();
if node == NO_NODE || node as u64 >= n {
return false;
}
let idx = node as u64;
if d.id[idx as usize].is_none() {
return false;
}
let ff = d.focus_flags[idx as usize];
(ff & FOCUS_CAN) != 0 && (ff & FOCUS_DISABLED) == 0
}

/// Whether `node` holds a real identity, can receive focus, and is neither disabled nor collapsed.
pub fn is_focusable(d: &Decl, node: u32) -> bool {
has_focus_identity(d, node) && (d.focus_flags[node as u64 as usize] & FOCUS_COLLAPSED) == 0
}

/// Whether `kind` requires non-empty inner content bounds (excluding border/padding) to be usable.
#[inline]
pub(crate) fn uses_inner_bounds(kind: NodeKind) -> bool {
matches!(kind, NodeKind::Button | NodeKind::Input)
}

/// Whether laid-out `node` has collapsed out of view (empty visible content bounds for `Button`
/// and `Input`, or empty visible outer bounds for other nodes). Zero heap allocations.
pub fn tui_node_is_collapsed(d: &Decl, l: &Laid, node: u64) -> bool {
if node >= d.len() {
return true;
}
if uses_inner_bounds(d.kind[node as usize]) {
node_visible_inner_rect(d, l, node).is_empty()
} else {
node_visible_rect(d, l, node).is_empty()
}
}

/// Whether `node` is collapsed in laid-out geometry `l`, reusing `tui_node_is_collapsed` (the
/// same helper `sync_collapsed_focus` records into `FOCUS_COLLAPSED`) without relying on
/// pre-refreshed flags. Falls back to the stored `FOCUS_COLLAPSED` bit when `l` does not cover
/// all nodes of `d`.
#[inline]
pub(crate) fn is_collapsed_in_layout(d: &Decl, l: &Laid, node: u64) -> bool {
let n = d.len();
if node >= n {
return true;
}
if (l.rect.len() as u64) < n {
(d.focus_flags[node as usize] & FOCUS_COLLAPSED) != 0
} else {
tui_node_is_collapsed(d, l, node)
}
}

/// Whether `node` holds a real identity, can receive focus, is enabled, and is not collapsed in `l`.
#[inline]
pub(crate) fn is_focusable_in_layout(d: &Decl, l: &Laid, node: u32) -> bool {
has_focus_identity(d, node) && !is_collapsed_in_layout(d, l, node as u64)
}

/// Whether laid-out `node` has non-empty own geometry (`inner` for `Button` and `Input`, `rect`
/// otherwise).
pub(crate) fn has_layout_size(d: &Decl, l: &Laid, node: u64) -> bool {
if node >= d.len() || node >= l.rect.len() as u64 || node >= l.inner.len() as u64 {
return false;
}
if uses_inner_bounds(d.kind[node as usize]) {
!l.inner[node as usize].is_empty()
} else {
!l.rect[node as usize].is_empty()
}
}

/// Whether laid-out `node` still has non-empty layout geometry and is only clipped by an enclosing
/// non-empty `Scroll` viewport (rather than zero-sized itself or hidden by a collapsed container
/// or non-scroll ancestor). Zero heap allocations (mirrors `node_bounds`'s 128-entry chain).
pub(crate) fn tui_node_is_scroll_clipped(d: &Decl, l: &Laid, node: u64) -> bool {
let n = d.len();
if node >= n || (l.rect.len() as u64) < n || (l.inner.len() as u64) < n || (l.pos_x.len() as u64) < n || (l.pos_y.len() as u64) < n || (l.in_x.len() as u64) < n || (l.in_y.len() as u64) < n {
return false;
}
if !has_layout_size(d, l, node) || l.cols == 0 || l.rows == 0 {
return false;
}
let mut chain: [u32; 128] = [0u32; 128];
let mut len = 0u64;
let mut cur = node as u32;
let mut reached_top = false;
while cur != NO_NODE && len < MAX_TREE_DEPTH {
let cu = cur as u64;
if cu >= n {
return false;
}
chain[len as usize] = cur;
len += 1;
if matches!(d.kind[cu as usize], NodeKind::Overlay) {
reached_top = true;
break;
}
cur = d.parent[cu as usize];
}
if !reached_top && cur != NO_NODE {
return false;
}
let mut saw_scroll = false;
let mut has_clip = true;
let mut cx0 = 0i64;
let mut cy0 = 0i64;
let mut cx1 = l.cols as i64;
let mut cy1 = l.rows as i64;
let mut k = len;
while k > 1 {
k -= 1;
let a = chain[k as usize] as u64;
let st = d.style[a as usize];
let kind = d.kind[a as usize];
let clips = clips_children(st, kind);
if clips {
let r = l.rect[a as usize];
let inner = l.inner[a as usize];
if r.is_empty() || inner.is_empty() {
return false;
}
let ax0 = l.pos_x[a as usize];
let ay0 = l.pos_y[a as usize];
let ax1 = ax0 + r.w as i64;
let ay1 = ay0 + r.h as i64;
let vx0 = if has_clip {
ax0.max(cx0)
} else {
ax0
};
let vy0 = if has_clip {
ay0.max(cy0)
} else {
ay0
};
let vx1 = if has_clip {
ax1.min(cx1)
} else {
ax1
};
let vy1 = if has_clip {
ay1.min(cy1)
} else {
ay1
};
if vx1 <= vx0 || vy1 <= vy0 {
return false;
}
let ix0 = l.in_x[a as usize];
let iy0 = l.in_y[a as usize];
let clip_w = if matches!(kind, NodeKind::Scroll) {
tui_scroll_content_w(d, l, a, inner.w as u64, inner.h as u64)
} else {
inner.w as u64
};
let nx0 = ix0.max(vx0);
let ny0 = iy0.max(vy0);
let nx1 = (ix0 + clip_w as i64).min(vx1);
let ny1 = (iy0 + inner.h as i64).min(vy1);
if nx1 <= nx0 || ny1 <= ny0 {
return false;
}
if matches!(kind, NodeKind::Scroll) {
saw_scroll = true;
// A non-empty Scroll viewport can reveal any child in its content space;
// drop the viewport clip and continue enforcing nested non-scroll clippers.
has_clip = false;
} else {
cx0 = nx0;
cy0 = ny0;
cx1 = nx1;
cy1 = ny1;
has_clip = true;
}
}
}
if !saw_scroll {
return false;
}
if !has_clip {
return true;
}
let use_inner = uses_inner_bounds(d.kind[node as usize]);
let nr = if use_inner {
l.inner[node as usize]
} else {
l.rect[node as usize]
};
let bx0 = if use_inner {
l.in_x[node as usize]
} else {
l.pos_x[node as usize]
};
let by0 = if use_inner {
l.in_y[node as usize]
} else {
l.pos_y[node as usize]
};
(bx0 + nr.w as i64).min(cx1) > bx0.max(cx0) && (by0 + nr.h as i64).min(cy1) > by0.max(cy0)
}

/// Marks or clears `FOCUS_COLLAPSED` on every focusable node from its laid-out visible bounds
/// (visible content bounds for `Button` and `Input`, outer bounds otherwise, accounting for scroll
/// offsets and clipping ancestors). Zero heap allocations.
pub fn sync_collapsed_focus(d: &mut Decl, l: &Laid) {
let n = d.len();
if (l.rect.len() as u64) < n {
return;
}
for i in 0..n {
let mut ff = d.focus_flags[i as usize];
if matches!(d.kind[i as usize], NodeKind::Overlay) && (ff & FOCUS_TRAP) != 0 && !is_laid_overlay(l, i as u32) {
d.focus_flags[i as usize] = ff & (0xff ^ FOCUS_TRAP);
ff = d.focus_flags[i as usize];
}
if (ff & FOCUS_CAN) != 0 {
if tui_node_is_collapsed(d, l, i) {
d.focus_flags[i as usize] = ff | FOCUS_COLLAPSED;
} else if (ff & FOCUS_COLLAPSED) != 0 {
d.focus_flags[i as usize] = ff & (0xff ^ FOCUS_COLLAPSED);
}
}
}
}

/// Whether `node` lies directly inside `trap`'s subtree without crossing a nested `Overlay`
/// boundary (matching `focus_child` / `focus_advance`), or anywhere when `trap == NO_NODE`.
pub(crate) fn focus_in_scope(d: &Decl, trap: u32, node: u32) -> bool {
if trap == NO_NODE {
return true;
}
let n = d.len();
let res: bool = {
let (mut cur, mut guard): (u32, u64) = (node, 0);
loop {
if cur == NO_NODE || cur as u64 >= n || guard >= MAX_TREE_DEPTH {
break false;
} else if cur == trap {
break true;
} else if matches!(d.kind[cur as u64 as usize], NodeKind::Overlay) {
break false;
} else {
{
(cur, guard) = (d.parent[cur as u64 as usize], guard + 1);
continue;
};
}
}
};
res
}

/// First root node at or after `from` (a node whose `parent` is `NO_NODE`), or `NO_NODE`.
pub(crate) fn next_root(d: &Decl, from: u64) -> u32 {
let n = d.len();
let res: u32 = {
let mut i: u64 = from;
loop {
if i >= n {
break NO_NODE;
} else if d.parent[i as usize] == NO_NODE {
break i as u32;
} else {
{
i = i + 1;
continue;
};
}
}
};
res
}

/// First traversable child of `cur`, skipping nested `Overlay` subtrees while trapped.
pub(crate) fn focus_child(d: &Decl, cur: u32, trap: u32) -> u32 {
if trap == NO_NODE {
return d.first_child[cur as u64 as usize];
}
let limit = d.len();
let res: u32 = {
let (mut c, mut guard): (u32, u64) = (d.first_child[cur as u64 as usize], 0);
loop {
if c == NO_NODE || guard > limit {
break NO_NODE;
} else if matches!(d.kind[c as u64 as usize], NodeKind::Overlay) {
{
(c, guard) = (d.next_sibling[c as u64 as usize], guard + 1);
continue;
};
} else {
break c;
}
}
};
res
}

/// Depth of `node` within its enclosing overlay or root layer (matching `layout_measure`, where
/// each `Overlay` starts a fresh layer at depth `0`).
pub(crate) fn layer_depth(d: &Decl, node: u32, trap: u32) -> u64 {
let limit = d.len();
{
let (mut cur, mut hops): (u32, u64) = (d.parent[node as u64 as usize], 0);
loop {
if cur == NO_NODE || hops >= MAX_TREE_DEPTH || hops > limit {
break hops;
}
let next_hops = hops + 1;
if cur == trap || matches!(d.kind[cur as u64 as usize], NodeKind::Overlay) {
break next_hops;
}
{
(cur, hops) = (d.parent[cur as u64 as usize], next_hops);
continue;
};
}
}
}

/// Advances one pre-order step from `cur` at `depth`, honoring `MAX_TREE_DEPTH` and `trap`.
/// Matches `layout_measure` by starting a fresh layer at depth `0` when descending into a
/// non-trapping `Overlay` (`trap == NO_NODE`) and restoring the overlay's enclosing-layer depth
/// on ascent so its siblings cannot bypass `MAX_TREE_DEPTH`.
pub(crate) fn focus_advance(d: &Decl, cur: u32, depth: u64, trap: u32) -> (u32, u64) {
let child = focus_child(d, cur, trap);
let eff_depth = if trap == NO_NODE && matches!(d.kind[cur as u64 as usize], NodeKind::Overlay) {
0u64
} else {
depth
};
if child != NO_NODE && eff_depth + 1 < MAX_TREE_DEPTH {
(child, eff_depth + 1)
} else {
let limit = d.len();
let res: (u32, u64) = {
let (mut node, mut dep, mut guard): (u32, u64, u64) = (cur, depth, 0);
loop {
if guard > limit {
break (NO_NODE, 0);
} else if trap != NO_NODE && node == trap {
break (NO_NODE, 0);
} else if trap != NO_NODE && d.next_sibling[node as u64 as usize] != NO_NODE && matches!(d.kind[d.next_sibling[node as u64 as usize] as u64 as usize], NodeKind::Overlay) {
{
(node, guard) = (d.next_sibling[node as u64 as usize], guard + 1);
continue;
};
} else if d.next_sibling[node as u64 as usize] != NO_NODE {
break (d.next_sibling[node as u64 as usize], dep);
} else if d.parent[node as u64 as usize] == NO_NODE {
break (next_root(d, node as u64 + 1), 0);
} else {
let up = d.parent[node as u64 as usize];
let next_dep = if trap == NO_NODE && matches!(d.kind[up as u64 as usize], NodeKind::Overlay) {
layer_depth(d, up, trap)
} else if dep > 0 {
dep - 1
} else {
0
};
{
(node, dep, guard) = (up, next_dep, guard + 1);
continue;
};
}
}
};
res
}
}

/// Starting node for a full traversal: `trap` when trapped, else the first tree root.
pub(crate) fn focus_start(d: &Decl, trap: u32) -> u32 {
if trap != NO_NODE {
trap
} else {
next_root(d, 0)
}
}

/// First focusable node in pre-order within scope, or `Id.none()`.
pub(crate) fn first_focusable(d: &Decl, trap: u32) -> Id {
let limit = d.len();
let res: Id = {
let (mut cur, mut depth, mut guard): (u32, u64, u64) = (focus_start(d, trap), 0, 0);
loop {
if cur == NO_NODE || guard > limit {
break Id::none();
} else if is_focusable(d, cur) && focus_in_scope(d, trap, cur) {
break d.id[cur as u64 as usize];
} else {
let (nx, nd) = focus_advance(d, cur, depth, trap);
{
(cur, depth, guard) = (nx, nd, guard + 1);
continue;
};
}
}
};
res
}

/// First focusable node in pre-order within scope using laid-out geometry `l`, or `Id.none()`.
pub(crate) fn first_focusable_with_layout(d: &Decl, l: &Laid, trap: u32) -> Id {
let limit = d.len();
let res: Id = {
let (mut cur, mut depth, mut guard): (u32, u64, u64) = (focus_start(d, trap), 0, 0);
loop {
if cur == NO_NODE || guard > limit {
break Id::none();
} else if is_focusable_in_layout(d, l, cur) && focus_in_scope(d, trap, cur) {
break d.id[cur as u64 as usize];
} else {
let (nx, nd) = focus_advance(d, cur, depth, trap);
{
(cur, depth, guard) = (nx, nd, guard + 1);
continue;
};
}
}
};
res
}

/// Whether `node` belongs to the active focus scope (`trap == NO_NODE` means the whole tree).
pub fn in_focus_scope(d: &Decl, trap: u32, node: u32) -> bool {
focus_in_scope(d, trap, node)
}

/// Synchronizes `f`'s overlay trap stack with `d`, returning the active trap node index.
/// Prunes closed or duplicate frames anywhere in the stack so covered-overlay closes neither leak
/// history nor hijack a later reopen; the oldest dropped frame's saved focus splices into the next
/// surviving frame (or into `f.current` when the trailing top frame(s) closed).
#[inline]
pub(crate) fn sync_traps_with(f: &mut FocusState, d: &Decl, trap: u32, mut is_laid: impl FnMut(u32) -> bool) -> u32 {
let trap_id = if trap == NO_NODE {
Id::none()
} else {
d.id[trap as u64 as usize]
};
let n = if f.trap_ids.len() < f.saved.len() {
f.trap_ids.len() as u64
} else {
f.saved.len() as u64
};
let mut w = 0u64;
let mut carry: Option<Id> = None;
for i in 0..n {
let tid = f.trap_ids[i as usize];
let sv = f.saved[i as usize];
let alive = if trap == NO_NODE {
false
} else if tid == trap_id {
true
} else if tid.is_none() {
false
} else {
let still = d.find(tid);
still != NO_NODE && is_laid(still) && matches!(d.kind[still as u64 as usize], NodeKind::Overlay) && (d.focus_flags[still as u64 as usize] & FOCUS_TRAP) != 0
};
let mut dup = false;
if alive {
for k in 0..w {
if f.trap_ids[k as usize] == tid {
dup = true;
break;
}
}
}
if alive && !dup {
let eff_sv = if let Some(c) = carry {
c
} else {
sv
};
carry = None;
f.trap_ids[w as usize] = tid;
f.saved[w as usize] = eff_sv;
w += 1;
} else if matches!(carry, None) {
carry = Some(sv);
}
}
f.trap_ids.truncate(w as usize);
f.saved.truncate(w as usize);
if let Some(restored) = carry {
f.current = restored;
}
if trap != NO_NODE && (w == 0 || f.trap_ids[(w - 1) as usize] != trap_id) {
let mut found: Option<u64> = None;
for ti in 0..w {
if f.trap_ids[ti as usize] == trap_id {
found = Some(ti);
break;
}
}
if let Some(ti) = found {
// Reordered live overlay brought to top: rotate it above still-live siblings while
// preserving the current top's focus for when this overlay closes again.
let restore = f.saved[(ti + 1) as usize];
for j in ti..(w - 1) {
f.trap_ids[j as usize] = f.trap_ids[(j + 1) as usize];
if j > ti {
f.saved[j as usize] = f.saved[(j + 1) as usize];
}
}
f.trap_ids[(w - 1) as usize] = trap_id;
f.saved[(w - 1) as usize] = f.current;
f.current = restore;
} else {
f.saved.push(f.current);
f.trap_ids.push(trap_id);
}
}
f.in_trap = trap != NO_NODE;
trap
}

pub(crate) const FP_FLAG_MASK: u8 = FOCUS_CAN | FOCUS_DISABLED | FOCUS_TRAP | FOCUS_COLLAPSED;

pub(crate) const FP_STYLE_MASK: u8 = SFLAG_WRAP | SFLAG_CLIP | SFLAG_OVERLAY | SFLAG_BACKDROP;

#[inline]
pub(crate) fn fnv_mix(h: u64, v: u64) -> u64 {
(h ^ v).wrapping_mul(rt::hash::FNV_PRIME)
}

#[inline]
pub(crate) fn sizing_bits(s: Sizing) -> u64 {
match s {
Sizing::Hug => 0,
Sizing::Fixed(cells) => 1 | ((cells as u64) << 3),
Sizing::Fill => 2 | (1u64 << 3),
Sizing::FillWeight(weight) => 2 | ((weight as u64) << 3),
Sizing::Percent(percent) => 3 | ((percent as u64) << 3),
}
}

#[inline]
pub(crate) fn kind_bits(k: NodeKind) -> u64 {
match k {
NodeKind::Box => 0,
NodeKind::Row => 1,
NodeKind::Col => 2,
NodeKind::Text => 3,
NodeKind::RichText => 4,
NodeKind::Spacer => 5,
NodeKind::Divider => 6,
NodeKind::Button => 7,
NodeKind::Badge => 8,
NodeKind::Progress => 9,
NodeKind::Scroll => 10,
NodeKind::Overlay => 11,
NodeKind::Canvas => 12,
NodeKind::Input => 13,
NodeKind::DividerV => 14,
}
}

/// Structural and geometry fingerprint over `d`'s layout-affecting fields (node tree, kinds, sizes,
/// min/max bounds, layout style flags/padding/border/gap/align, overlay/scroll slots, text/spans,
/// and focus-relevant flags — excluding colors and transient
/// `FOCUS_ACTIVE`/`FOCUS_HOVERED`/`FOCUS_SELECTED`/`FOCUS_PRIMARY` bits) so equal-length or
/// resized rebuilt `Decl`s invalidate cached layout trap and collapsed state.
pub fn decl_fingerprint(d: &Decl) -> u64 {
let n = d.len();
let mut h = fnv_mix(rt::hash::FNV_BASIS, n);
h = fnv_mix(h, d.overlays.len() as u64);
h = fnv_mix(h, d.scrolls.len() as u64);
h = fnv_mix(h, d.inputs.len() as u64);
h = fnv_mix(h, d.spans.len() as u64);
h = fnv_mix(h, d.text.len() as u64);
h = fnv_mix(h, rt::Hash::hash(&d.text));
for i in 0..n {
let k = d.kind[i as usize];
let kb = kind_bits(k);
let is_ov: u64 = if matches!(k, NodeKind::Overlay) {
1
} else {
0
};
let ff = (d.focus_flags[i as usize] & FP_FLAG_MASK) as u64;
h = fnv_mix(h, ((d.parent[i as usize] as u64) << 16) | (ff << 8) | kb);
h = fnv_mix(h, ((d.first_child[i as usize] as u64) << 32) | d.next_sibling[i as usize] as u64);
h = fnv_mix(h, (sizing_bits(d.w[i as usize]) << 20) | sizing_bits(d.h[i as usize]));
h = fnv_mix(h, ((d.min_w[i as usize] as u64) << 48) | ((d.max_w[i as usize] as u64) << 32) | ((d.min_h[i as usize] as u64) << 16) | d.max_h[i as usize] as u64);
let st = d.style[i as usize];
let sf = (st.flags & FP_STYLE_MASK) as u64;
let sp = st.border as u64 | ((st.gap as u64) << 8) | ((st.align as u64) << 16) | (sf << 24);
h = fnv_mix(h, sp);
h = fnv_mix(h, ((d.pad_sides[i as usize] as u64) << 32) | d.slot[i as usize] as u64);
h = fnv_mix(h, ((d.text_off[i as usize] as u64) << 32) | d.text_len[i as usize] as u64);
h = fnv_mix(h, ((d.span_off[i as usize] as u64) << 32) | d.span_len[i as usize] as u64);
if is_ov != 0 || ff != 0 {
h = fnv_mix(h, d.id[i as usize].bits);
}
}
for oi in 0..d.overlays.len() as u64 {
let ov = d.overlays[oi as usize];
h = fnv_mix(h, ((ov.node as u64) << 32) | ((ov.anchor as u64) << 24));
h = fnv_mix(h, ((ov.offset_x as i64 as u64 & 0xffff) << 16) | (ov.offset_y as i64 as u64 & 0xffff));
}
for si in 0..d.scrolls.len() as u64 {
let sc = d.scrolls[si as usize];
let sb = if sc.scrollbar {
1u64
} else {
0
};
h = fnv_mix(h, ((sc.node as u64) << 1) | sb);
h = fnv_mix(h, ((sc.offset_x as u64) << 32) | sc.offset_y as u64);
}
for ii in 0..d.inputs.len() as u64 {
let inp = d.inputs[ii as usize];
let ml = if inp.multiline {
1u64
} else {
0
};
h = fnv_mix(h, inp.node as u64);
h = fnv_mix(h, ((inp.scroll_y as u64) << 1) | ml);
}
for spi in 0..d.spans.len() as u64 {
let spn = d.spans[spi as usize];
h = fnv_mix(h, ((spn.off as u64) << 32) | spn.len as u64);
}
h
}

#[inline]
pub(crate) fn focus_in_sorted(xs: &Vec<u32>, target: u32) -> bool {
let mut lo = 0u64;
let mut hi = xs.len() as u64;
while lo < hi {
let mid = lo + (hi - lo) / 2;
let v = xs[mid as usize];
if v == target {
return true;
}
if v < target {
lo = mid + 1;
} else {
hi = mid;
}
}
false
}

pub(crate) fn focus_layout_matches(f: &FocusState, d: &Decl) -> bool {
f.layout_synced && d.len() == f.layout_len && decl_fingerprint(d) == f.layout_fp
}

pub(crate) fn effective_trap_with(f: &FocusState, d: &Decl, use_layout: bool) -> u32 {
if use_layout {
if f.layout_trap == NO_NODE {
return NO_NODE;
}
let lu = f.layout_trap as u64;
if lu < d.len() && matches!(d.kind[lu as usize], NodeKind::Overlay) && (d.focus_flags[lu as usize] & FOCUS_TRAP) != 0 && d.id[lu as usize] == f.layout_trap_id {
return f.layout_trap;
}
}
active_trap(d)
}

#[inline]
pub(crate) fn is_focusable_with(f: &FocusState, d: &Decl, node: u32, use_layout: bool) -> bool {
if use_layout {
has_focus_identity(d, node) && !focus_in_sorted(&f.layout_collapsed, node)
} else {
is_focusable(d, node)
}
}

impl FocusState {
/// Synchronizes `f` with the current frame's trap and focusable set.
/// Callers with laid-out geometry should prefer `FocusState.sync_with_layout` so an already-focused
/// node that is merely scrolled/clipped out of a non-empty `Scroll` viewport keeps focus.
pub fn sync(&mut self, d: &Decl) {
self.layout_synced = false;
self.layout_trap = NO_NODE;
self.layout_trap_id = Id::none();
self.layout_len = 0;
self.layout_fp = 0;
self.layout_collapsed.clear();
self.layout_kept_scroll_clipped = Id::none();
let trap = sync_traps_with(self, d, active_trap(d), |_n| true);
let idx = d.find(self.current);
let valid = is_focusable(d, idx) && focus_in_scope(d, trap, idx);
if !valid {
self.current = first_focusable(d, trap);
}
}
}

impl FocusState {
/// Synchronizes `f` with the current frame's trap, focusable set, and laid-out geometry.
/// Evaluates collapsedness directly from `l` without requiring a prior `sync_collapsed_focus`
/// call, preserving existing focus when the node is only clipped out of a non-empty `Scroll`
/// viewport while still moving focus off removed, disabled, out-of-scope, or genuinely collapsed
/// nodes.
pub fn sync_with_layout(&mut self, d: &Decl, l: &Laid) {
let trap = sync_traps_with(self, d, active_trap_in_layout(d, l), |nd| (l.rect.len() as u64) < d.len() || is_laid_overlay(l, nd));
let n = d.len();
let has_layout = l.rect.len() as u64 >= n;
self.layout_synced = has_layout;
self.layout_trap = trap;
self.layout_trap_id = if trap == NO_NODE {
Id::none()
} else {
d.id[trap as u64 as usize]
};
self.layout_len = n;
self.layout_fp = if has_layout {
decl_fingerprint(d)
} else {
0
};
self.layout_collapsed.clear();
if has_layout {
for i in 0..n {
if (d.focus_flags[i as usize] & FOCUS_CAN) != 0 && tui_node_is_collapsed(d, l, i) {
self.layout_collapsed.push(i as u32);
}
}
}
self.layout_kept_scroll_clipped = Id::none();
let idx = d.find(self.current);
let has_id = has_focus_identity(d, idx);
let collapsed = has_id && is_collapsed_in_layout(d, l, idx as u64);
let scroll_clipped = collapsed && tui_node_is_scroll_clipped(d, l, idx as u64);
let keep = has_id && (!collapsed || scroll_clipped);
if keep && focus_in_scope(d, trap, idx) {
if has_layout && scroll_clipped {
self.layout_kept_scroll_clipped = self.current;
}
} else {
self.current = first_focusable_with_layout(d, l, trap);
}
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FocusDir {
Next,
Prev,
}

pub(crate) fn focus_step(f: &mut FocusState, d: &Decl, dir: FocusDir) -> bool {
let use_layout = focus_layout_matches(f, d);
let trap = effective_trap_with(f, d, use_layout);
let limit = d.len();
let (r_first, r_last, r_prev, r_next, r_saw) = {
let (mut cur, mut depth, mut guard, mut first, mut last, mut prev_id, mut next_id, mut saw_cur): (u32, u64, u64, Id, Id, Id, Id, bool) = (focus_start(d, trap), 0, 0, Id::none(), Id::none(), Id::none(), Id::none(), false);
loop {
if cur == NO_NODE || guard > limit {
break (first, last, prev_id, next_id, saw_cur);
} else {
let can = is_focusable_with(f, d, cur, use_layout);
let id = d.id[cur as u64 as usize];
let cur_match = !id.is_none() && id == f.current;
let in_scope = (can || cur_match) && focus_in_scope(d, trap, cur);
let hit = can && in_scope;
let is_cur = cur_match && in_scope;
let first2 = if hit && first.is_none() {
id
} else {
first
};
let last2 = if hit {
id
} else {
last
};
let prev2 = if hit && !saw_cur && !is_cur {
id
} else {
prev_id
};
let next2 = if hit && saw_cur && next_id.is_none() {
id
} else {
next_id
};
let (nx, nd) = focus_advance(d, cur, depth, trap);
{
(cur, depth, guard, first, last, prev_id, next_id, saw_cur) = (nx, nd, guard + 1, first2, last2, prev2, next2, saw_cur || is_cur);
continue;
};
}
}
};
if r_first.is_none() {
if use_layout && r_saw && !f.current.is_none() && f.current == f.layout_kept_scroll_clipped {
return false;
}
let had = !f.current.is_none();
f.current = Id::none();
f.layout_kept_scroll_clipped = Id::none();
return had;
}
let old = f.current;
let target = if !r_saw {
r_first
} else if matches!(dir, FocusDir::Next) {
if !r_next.is_none() {
r_next
} else {
r_first
}
} else {
if !r_prev.is_none() {
r_prev
} else {
r_last
}
};
f.current = target;
f.layout_kept_scroll_clipped = Id::none();
target != old
}

impl FocusState {
/// Moves focus to the next focusable node in scope, wrapping around. Returns whether focus changed.
pub fn next(&mut self, d: &Decl) -> bool {
focus_step(self, d, FocusDir::Next)
}
}

impl FocusState {
/// Moves focus to the previous focusable node in scope, wrapping around. Returns whether focus changed.
pub fn prev(&mut self, d: &Decl) -> bool {
focus_step(self, d, FocusDir::Prev)
}
}

impl FocusState {
/// Sets focus to `target` when it is focusable and in scope. Returns whether focus changed.
pub fn set(&mut self, d: &Decl, target: Id) -> bool {
let use_layout = focus_layout_matches(self, d);
let trap = effective_trap_with(self, d, use_layout);
let idx = d.find(target);
let ok = idx != NO_NODE && is_focusable_with(self, d, idx, use_layout) && focus_in_scope(d, trap, idx);
if !ok {
return false;
}
let old = self.current;
self.current = target;
self.layout_kept_scroll_clipped = Id::none();
old != target
}
}
