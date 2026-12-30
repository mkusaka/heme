//! `pkg/tui/canvas.blood`.
use crate::*;

/// Returns the visible grid rectangle of `node` after applying scroll offsets and ancestor clips.
pub fn node_visible_rect(d: &Decl, l: &Laid, node: u64) -> heme_ui_tokens::Area {
let (_ix, _iy, vis_rect, _vis_inner) = node_bounds(d, l, node);
vis_rect
}

/// Returns the translated, clipped visible inner area of the canvas whose id is `target`, or
/// `None` when absent, filtered out of the active layer pass, or scrolled/clipped out of view.
pub fn canvas_area(d: &Decl, l: &Laid, target: Id) -> Option<heme_ui_tokens::Area> {
let (lo, hi) = active_canvas_range(d);
for i in lo..hi {
let slot = d.canvases[i as usize];
if slot.id == target {
let (_ix, _iy, _vr, vis) = node_bounds(d, l, slot.node as u64);
if !vis.is_empty() {
return Some(vis);
}
return None;
}
}
None
}

/// Returns the translated, clipped visible inner area of the first active canvas carrying `tag`,
/// or `None` when absent, filtered out of the active layer pass, or scrolled/clipped out of view.
pub fn canvas_area_by_tag(d: &Decl, l: &Laid, tag: u32) -> Option<heme_ui_tokens::Area> {
let (lo, hi) = active_canvas_range(d);
for i in lo..hi {
let slot = d.canvases[i as usize];
if slot.tag == tag {
let (_ix, _iy, _vr, vis) = node_bounds(d, l, slot.node as u64);
if !vis.is_empty() {
return Some(vis);
}
return None;
}
}
None
}

/// Returns the translated (possibly negative) inner origin `(x, y)` of `target` in grid space,
/// useful when a canvas is partially scrolled past the top or left edge of its clip.
pub fn canvas_origin(d: &Decl, l: &Laid, target: Id) -> Option<(i64, i64)> {
let (lo, hi) = active_canvas_range(d);
for i in lo..hi {
let slot = d.canvases[i as usize];
if slot.id == target && (slot.node as u64) < l.in_x.len() as u64 {
let (ix, iy, _vr, _vis) = node_bounds(d, l, slot.node as u64);
return Some((ix, iy));
}
}
None
}

/// Invokes `draw` for canvas `target` when visible, bracketing `g` with its clipped inner area.
#[inline]
pub fn paint_canvas(d: &Decl, l: &Laid, target: Id, g: &mut heme_terminal::Grid, draw: impl FnOnce(heme_ui_tokens::Area, &mut heme_terminal::Grid)) {
if let Some(vis) = canvas_area(d, l, target) {
heme_terminal::push_clip(g, vis);
{
draw(vis, g);
}
heme_terminal::pop_clip(g);
}
}

/// Invokes `draw` once for each active, visible declared canvas, bracketing each call with
/// `terminal.push_clip` / `terminal.pop_clip` for that canvas's translated visible inner area.
#[inline]
pub fn paint_each_canvas(d: &Decl, l: &Laid, g: &mut heme_terminal::Grid, mut draw: impl FnMut(CanvasSlot, heme_ui_tokens::Area, &mut heme_terminal::Grid)) {
let (lo, hi) = active_canvas_range(d);
for i in lo..hi {
let slot = d.canvases[i as usize];
let (_ix, _iy, _vr, vis) = node_bounds(d, l, slot.node as u64);
if !vis.is_empty() {
heme_terminal::push_clip(g, vis);
{
draw(slot, vis, g);
}
heme_terminal::pop_clip(g);
}
}
}
