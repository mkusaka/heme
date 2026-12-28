//! `pkg/tui/engine/hit.blood`.
use crate::*;

/// Returns the deepest last-declared node containing `(qcol, qrow)` within node `i`'s subtree.
/// Scroll containers add their slot offsets to the query for children and only descend inside
/// `l.inner[i]`; nested overlays are skipped because `hit_test` checks them separately.
pub(crate) fn box_contains(px: i64, py: i64, w: u16, h: u16, qx: i64, qy: i64) -> bool {
qx >= px && qy >= py && qx < px + w as i64 && qy < py + h as i64
}

pub(crate) fn scroll_bar_enabled(d: &Decl, idx: u64) -> bool {
let slot_i = d.slot[idx as usize] as u64;
slot_i < d.scrolls.len() as u64 && d.scrolls[slot_i as usize].scrollbar
}

/// Whether `Scroll` node `idx` renders an active vertical scrollbar on the rightmost column of its
/// `inner_w x inner_h` viewport (shared across painting, hit testing, and visible-bounds clipping).
pub fn tui_scroll_has_bar(d: &Decl, l: &Laid, idx: u64, inner_w: u64, inner_h: u64) -> bool {
if inner_w == 0 || inner_h == 0 {
return false;
}
if idx >= d.slot.len() as u64 || idx >= l.content_h.len() as u64 {
return false;
}
if !scroll_bar_enabled(d, idx) {
return false;
}
if idx < l.scroll_bar.len() as u64 {
let state = l.scroll_bar[idx as usize];
if state != SCROLL_BAR_AUTO {
return state == SCROLL_BAR_ON && l.content_h[idx as usize] > inner_h;
}
}
l.content_h[idx as usize] > inner_h
}

/// Inner width of `Scroll` node `idx` excluding the active vertical scrollbar column when visible.
pub fn tui_scroll_content_w(d: &Decl, l: &Laid, idx: u64, inner_w: u64, inner_h: u64) -> u64 {
if tui_scroll_has_bar(d, l, idx, inner_w, inner_h) {
inner_w - 1
} else {
inner_w
}
}

pub(crate) fn hit_node(d: &Decl, l: &Laid, i: u64, qcol: i64, qrow: i64, depth: u64) -> Option<Hit> {
if depth >= MAX_TREE_DEPTH {
return None;
}
let px = l.pos_x[i as usize];
let py = l.pos_y[i as usize];
let rect = l.rect[i as usize];
let kind = d.kind[i as usize];
let mut can_descend = true;
let mut cq_col = qcol;
let mut cq_row = qrow;
if matches!(kind, NodeKind::Scroll) {
let inn = l.inner[i as usize];
let cw = tui_scroll_content_w(d, l, i, inn.w as u64, inn.h as u64) as u16;
if !box_contains(l.in_x[i as usize], l.in_y[i as usize], cw, inn.h, qcol, qrow) {
can_descend = false;
} else if i < d.slot.len() as u64 {
let slot_i = d.slot[i as usize] as u64;
if slot_i < d.scrolls.len() as u64 {
let sl = d.scrolls[slot_i as usize];
cq_col = qcol + sl.offset_x as i64;
cq_row = qrow + sl.offset_y as i64;
}
}
}
let mut result: Option<Hit> = None;
if can_descend {
let first = d.first_child[i as usize];
if first != NO_NODE {
let mut c = first;
loop {
let cu = c as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) {
let cr = l.rect[cu as usize];
if box_contains(l.pos_x[cu as usize], l.pos_y[cu as usize], cr.w, cr.h, cq_col, cq_row) {
let got = hit_node(d, l, cu, cq_col, cq_row, depth + 1);
if let Some(hv) = got {
result = Some(hv);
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
}
if let Some(found) = result {
return Some(found);
}
if box_contains(px, py, rect.w, rect.h, qcol, qrow) {
let lx = (qcol - px) as u64;
let ly = (qrow - py) as u64;
return Some(Hit { node: i as u32, id: d.id[i as usize], local_x: layout_to_u16(lx), local_y: layout_to_u16(ly) });
}
None
}

/// Hit-tests the placed frame at cell `(col, row)`: overlays in reverse declaration order first
/// (a backdrop outside its overlay rect blocks hits behind it), then non-overlay roots in reverse.
/// Returns `.None` when `l` does not match `d.len()` (stale or mismatched layout).
pub fn hit_test(d: &Decl, l: &Laid, col: u16, row: u16) -> Option<Hit> {
let n = d.len();
if l.rect.len() as u64 != n || l.inner.len() as u64 != n || l.pos_x.len() as u64 != n || l.pos_y.len() as u64 != n || l.in_x.len() as u64 != n || l.in_y.len() as u64 != n {
return None;
}
let qcol = col as i64;
let qrow = row as i64;
let ov_count = l.overlays.len() as u64;
{
let mut k: u64 = ov_count;
loop {
if k == 0 {
break;
} else {
let idx = l.overlays[(k - 1) as usize] as u64;
if idx >= n {
{
k = k - 1;
continue;
};
}
let r = l.rect[idx as usize];
if box_contains(l.pos_x[idx as usize], l.pos_y[idx as usize], r.w, r.h, qcol, qrow) {
return hit_node(d, l, idx, qcol, qrow, 0);
}
if (d.style[idx as usize].flags & SFLAG_BACKDROP) != 0 {
return None;
}
{
k = k - 1;
continue;
};
}
}
}
{
let mut k: u64 = n;
loop {
if k == 0 {
break;
} else {
let idx = k - 1;
if d.parent[idx as usize] == NO_NODE && !matches!(d.kind[idx as usize], NodeKind::Overlay) {
let r = l.rect[idx as usize];
if box_contains(l.pos_x[idx as usize], l.pos_y[idx as usize], r.w, r.h, qcol, qrow) {
let got = hit_node(d, l, idx, qcol, qrow, 0);
if let Some(hv) = got {
return Some(hv);
}
}
}
{
k = idx;
continue;
};
}
}
}
None
}
