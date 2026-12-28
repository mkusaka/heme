//! `pkg/tui/harness.blood`.
use crate::*;

/// Headless TUI test driver wrapping a retained `Runtime<Msg>` and a virtual nanosecond clock.
#[derive(Clone, Debug)]
pub struct TestApp<Msg> {
pub rt: Runtime<Msg>,
pub now_ns: u64,
}

impl<Msg> TestApp<Msg> {
/// Creates a truecolor, octant-capable Ghostty-like test runtime of `cols x rows`.
pub fn new(cols: u16, rows: u16) -> TestApp<Msg> {
let theme = heme_ui_tokens::Theme::Dark;
let caps = heme_terminal::caps_for_env("xterm-256color", "truecolor", &None, &Some(Str::lit("ghostty")), false);
let rt = Runtime::<Msg>::new(cols, rows, theme, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
TestApp::<Msg> { rt, now_ns: 0 }
}
}

impl<Msg> TestApp<Msg> {
/// Creates a monochrome, ASCII-only `dumb`-terminal test runtime of `cols x rows`.
pub fn new_mono(cols: u16, rows: u16) -> TestApp<Msg> {
let theme = heme_ui_tokens::Theme::Dark;
let caps = heme_terminal::caps_for_env("dumb", "", &None, &None, true);
let rt = Runtime::<Msg>::new(cols, rows, theme, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
TestApp::<Msg> { rt, now_ns: 0 }
}
}

impl<Msg> TestApp<Msg> {
/// Resizes the headless runtime viewport and invalidates the encoder for a full redraw.
pub fn resize(&mut self, cols: u16, rows: u16) {
self.rt.resize(cols, rows);
}
}

impl<Msg> TestApp<Msg> {
/// Advances the harness clock by `dt_ns` nanoseconds.
pub fn tick(&mut self, dt_ns: u64) {
self.now_ns = self.now_ns.wrapping_add(dt_ns);
}
}

impl<Msg> TestApp<Msg> {
/// Routes a key press event for `code` and `mods` into the runtime.
pub fn press(&mut self, code: u32, mods: u8) -> Option<u32> {
let ev = heme_terminal::Event::Key { code, mods, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None };
self.rt.route_event(ev)
}
}

impl<Msg> TestApp<Msg> {
/// Routes a left mouse press at cell `(col, row)` into the runtime.
pub fn click(&mut self, col: u16, row: u16) -> Option<u32> {
let ev = heme_terminal::Event::Mouse { kind: heme_terminal::MOUSE_PRESS, button: 0, col: col as u32, row: row as u32, mods: 0, sub_x: 128, sub_y: 128 };
self.rt.route_event(ev)
}
}

impl<Msg> TestApp<Msg> {
/// Feeds raw terminal bytes through the runtime input decoder and returns decoded events.
pub fn feed_bytes(&mut self, bytes: &[u8]) -> Vec<heme_terminal::Event> {
let mut events = Vec::with_capacity(16);
{ let now_ns = self.now_ns; self.rt.step_bytes(bytes, now_ns, &mut events) };
events
}
}

impl<Msg> TestApp<Msg> {
/// One captured screen row, trailing ASCII spaces trimmed.
pub fn row(&self, row: u64) -> Str {
self.rt.capture_row(row)
}
}

impl<Msg> TestApp<Msg> {
/// Every captured screen row joined by newlines.
pub fn text(&self) -> Str {
self.rt.capture_text()
}
}

impl<Msg> TestApp<Msg> {
/// Whether the captured screen text contains `needle`.
pub fn contains(&self, needle: &str) -> bool {
let all = self.rt.capture_text();
rt::text::contains(&all, needle)
}
}

impl<Msg> TestApp<Msg> {
/// Byte length of the last encoded ANSI frame.
pub fn ansi_len(&self) -> u64 {
self.rt.out.len() as u64
}
}

impl<Msg> TestApp<Msg> {
/// Last encoded ANSI frame as lossy UTF-8 text.
pub fn ansi_str(&self) -> Str {
rt::text::from_utf8_lossy(&self.rt.out)
}
}

impl<Msg> TestApp<Msg> {
/// Builds, lays out, paints and encodes one frame using `f` directly on the runtime view.
#[inline]
pub fn draw(&mut self, mut f: impl FnMut(&mut View<Msg>)) -> u64 {
// Mirror Runtime.render's loop directly because block-formal expansion forbids forwarding `f`.
let settled = 'find_1: { for _pass in 0u8..RENDER_PASSES {
{ let now_ns = self.now_ns; begin_render(&mut self.rt, now_ns) };
f(&mut self.rt.view);
if !end_pass_needs_redraw(&mut self.rt) {
break 'find_1 true;
}
}
false
 };
paint_and_encode(&mut self.rt, settled)
}
}

/// One structural layout defect reported by [[lint_layout]].
#[derive(Clone, Debug)]
pub struct LayoutIssue {
pub node: u32,
pub message: Str,
}

/// Whether `node` has a `Scroll` ancestor without crossing a viewport-positioned `Overlay`
/// (scroll content may exceed the viewport, whereas overlays are laid out against it).
pub(crate) fn has_scroll_ancestor(d: &Decl, node: u64) -> bool {
if matches!(d.kind[node as usize], NodeKind::Overlay) {
return false;
}
let start = d.parent[node as usize];
let found: bool = {
let (mut cur, mut guard): (u32, u64) = (start, 0);
loop {
if cur == NO_NODE || guard >= MAX_TREE_DEPTH {
break false;
}
let cu = cur as u64;
if cu >= d.len() {
break false;
}
let k = d.kind[cu as usize];
if matches!(k, NodeKind::Overlay) {
break false;
}
if matches!(k, NodeKind::Scroll) {
break true;
}
{
(cur, guard) = (d.parent[cu as usize], guard + 1);
continue;
};
}
};
found
}

/// Whether `rect` lies completely within a `cols x rows` viewport.
pub(crate) fn rect_in_viewport(rect: heme_ui_tokens::Area, cols: u16, rows: u16) -> bool {
(rect.x as u64 + rect.w as u64) <= cols as u64 && (rect.y as u64 + rect.h as u64) <= rows as u64
}

/// Whether `inner` lies completely within `rect`.
pub(crate) fn inner_in_rect(inner: heme_ui_tokens::Area, rect: heme_ui_tokens::Area) -> bool {
inner.x >= rect.x && inner.y >= rect.y && inner.right() <= rect.right() && inner.bottom() <= rect.bottom()
}

/// Logical origin of node `i` along one axis: uses the wide `i64` coordinate when `wide` is true
/// and `rect_c` sits at the matching `u16` clamp boundary, so scrolled siblings past `0..=65535`
/// stay distinct while direct in-range edits to `Laid.rect` remain visible.
pub(crate) fn node_coord(rect_c: u16, pos: &Vec<i64>, i: u64, wide: bool) -> i64 {
if wide && i < pos.len() as u64 {
let p = pos[i as usize];
if (p < 0 && rect_c == 0) || (p > 65535 && rect_c == 65535) {
return p;
}
}
rect_c as i64
}

/// Whether two non-empty rectangles in wide logical `i64` coordinates intersect.
pub(crate) fn wide_overlap(ax: i64, ay: i64, aw: u16, ah: u16, bx: i64, by: i64, bw: u16, bh: u16) -> bool {
if aw == 0 || ah == 0 || bw == 0 || bh == 0 {
return false;
}
let ar = ax.saturating_add(aw as i64);
let ab = ay.saturating_add(ah as i64);
let br = bx.saturating_add(bw as i64);
let bb = by.saturating_add(bh as i64);
ax < br && bx < ar && ay < bb && by < ab
}

pub(crate) fn nodes_overlap(l: &Laid, a: u64, b: u64, wide: bool) -> bool {
let ra = l.rect[a as usize];
let rb = l.rect[b as usize];
let ax = node_coord(ra.x, &l.pos_x, a, wide);
let ay = node_coord(ra.y, &l.pos_y, a, wide);
let bx = node_coord(rb.x, &l.pos_x, b, wide);
let by = node_coord(rb.y, &l.pos_y, b, wide);
wide_overlap(ax, ay, ra.w, ra.h, bx, by, rb.w, rb.h)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum AuditMode {
Lint,
Full,
}

/// Checks a stacked container's non-overlay children (including `Scroll` siblings) for overlap:
/// - `Lint`: cheap consecutive-sibling overlap.
/// - `Full`: exhaustive all-pair sibling overlap (O(k^2) per container).
/// `Overlay` children are skipped because layout positions them independently against the viewport;
/// `Box` parents are not passed here so intentional `Box` layering stays allowed.
pub(crate) fn check_siblings(d: &Decl, l: &Laid, parent: u64, n: u64, mode: AuditMode, wide: bool, issues: &mut Vec<AuditIssue>) {
if matches!(mode, AuditMode::Lint) {
let first = d.first_child[parent as usize];
{
let (mut cur, mut prev, mut steps): (u32, u32, u64) = (first, NO_NODE, 0);
loop {
if cur == NO_NODE || cur as u64 >= n || steps > n {
break;
}
let cu = cur as u64;
let next = d.next_sibling[cu as usize];
if matches!(d.kind[cu as usize], NodeKind::Overlay) {
{
(cur, steps) = (next, steps + 1);
continue;
};
}
if prev != NO_NODE && cu < l.rect.len() as u64 && (prev as u64) < l.rect.len() as u64 && nodes_overlap(l, prev as u64, cu, wide) {
issues.push(AuditIssue { rule: Str::lit("sibling_overlap"), node: cur, detail: Str::lit("consecutive siblings overlap") });
}
{
(cur, prev, steps) = (next, cur, steps + 1);
continue;
};
}
}
return;
}
let mut kids: Vec<u32> = Vec::with_capacity(8);
let mut cur = d.first_child[parent as usize];
let mut steps = 0u64;
while cur != NO_NODE && (cur as u64) < n && steps <= n {
let cu = cur as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) && cu < l.rect.len() as u64 {
let r = l.rect[cu as usize];
if r.w > 0 && r.h > 0 {
let rx = node_coord(r.x, &l.pos_x, cu, wide);
let ry = node_coord(r.y, &l.pos_y, cu, wide);
let kn = kids.len() as u64;
for j in 0..kn {
let prev = kids[j as usize];
let pu = prev as u64;
let pr = l.rect[pu as usize];
let px = node_coord(pr.x, &l.pos_x, pu, wide);
let py = node_coord(pr.y, &l.pos_y, pu, wide);
if wide_overlap(px, py, pr.w, pr.h, rx, ry, r.w, r.h) {
issues.push(AuditIssue { rule: Str::lit("sibling_overlap"), node: cur, detail: rt::text(&[&"node ", &cur, &" (", &rx, &",", &ry, &",", &r.w, &"x", &r.h, &") overlaps sibling ", &prev, &" (", &px, &",", &py, &",", &pr.w, &"x", &pr.h, &")"]) });
}
}
kids.push(cur);
}
}
cur = d.next_sibling[cu as usize];
steps += 1;
}
}

pub(crate) fn check_layout(d: &Decl, l: &Laid, mode: AuditMode, issues: &mut Vec<AuditIssue>) {
let dn = d.len();
let rn = l.rect.len() as u64;
let in_len = l.inner.len() as u64;
let n = if dn < rn {
dn
} else {
rn
};
let full = matches!(mode, AuditMode::Full);
let vp_ok = if full {
l.cols >= 20 && l.rows >= 8
} else {
l.cols > 0 && l.rows > 0
};
for i in 0..n {
let rect = l.rect[i as usize];
let k = d.kind[i as usize];
let in_scroll = has_scroll_ancestor(d, i);
let is_ov = matches!(k, NodeKind::Overlay);
if !in_scroll && !rect_in_viewport(rect, l.cols, l.rows) {
let rule: &str = if is_ov {
"overlay_out_of_bounds"
} else {
"rect_outside_viewport"
};
let detail = if full {
rt::text(&[&"node ", &i, &" rect=(", &rect.x, &",", &rect.y, &",", &rect.w, &"x", &rect.h, &") outside ", &l.cols, &"x", &l.rows])
} else {
Str::lit("rect outside viewport")
};
issues.push(AuditIssue { rule: rt::owned(&rule), node: i as u32, detail });
}
if i < in_len && !inner_in_rect(l.inner[i as usize], rect) {
issues.push(AuditIssue { rule: Str::lit("inner_outside_rect"), node: i as u32, detail: if full {
rt::text(&[&"node ", &i, &" inner outside rect"])
} else {
Str::lit("inner outside rect")
} });
}
let par = d.parent[i as usize];
if full && !in_scroll && !is_ov && par != NO_NODE && (par as u64) < in_len {
let pu = par as u64;
if !matches!(d.kind[pu as usize], NodeKind::Scroll) && rect.w > 0 && rect.h > 0 {
let pi = l.inner[pu as usize];
if pi.w > 0 && pi.h > 0 {
if rect.x < pi.x || rect.y < pi.y || rect.right() > pi.right() || rect.bottom() > pi.bottom() {
issues.push(AuditIssue { rule: Str::lit("parent_overflow"), node: i as u32, detail: rt::text(&[&"node ", &i, &" (", &rect.x, &",", &rect.y, &",", &rect.w, &"x", &rect.h, &") exceeds parent ", &par, &" inner (", &pi.x, &",", &pi.y, &",", &pi.w, &"x", &pi.h, &")"]) });
}
}
}
}
if matches!(k, NodeKind::Row | NodeKind::Col | NodeKind::Scroll | NodeKind::Overlay) {
check_siblings(d, l, i, n, mode, in_scroll || matches!(k, NodeKind::Scroll), issues);
}
let control = matches!(k, NodeKind::Button | NodeKind::Input);
let inner_empty = i < in_len && (l.inner[i as usize].w == 0 || l.inner[i as usize].h == 0);
let collapsed_ctrl = control && (if in_scroll {
inner_empty
} else {
tui_node_is_collapsed(d, l, i)
});
if l.cols == 0 || l.rows == 0 || (rect.w != 0 && rect.h != 0 && !collapsed_ctrl) {
continue;
}
let ff = d.focus_flags[i as usize];
let wants_focus = !d.id[i as usize].is_none() && (ff & FOCUS_CAN) != 0 && (ff & FOCUS_DISABLED) == 0;
if wants_focus {
let kind_lbl: &str = if control {
"focusable control"
} else {
"focusable node"
};
issues.push(AuditIssue { rule: Str::lit("zero_size_interactive"), node: i as u32, detail: if full {
rt::text(&[&kind_lbl, &" ", &i, &" collapsed to ", &rect.w, &"x", &rect.h])
} else {
rt::text(&[&kind_lbl, &" collapsed"])
} });
} else if full && vp_ok {
let is_interactive = control || (i < d.msg_idx.len() as u64 && d.msg_idx[i as usize] >= 0) || (i < d.hover_msg_idx.len() as u64 && d.hover_msg_idx[i as usize] >= 0);
let parent_collapsed = par != NO_NODE && (par as u64) < rn && (l.rect[par as u64 as usize].w == 0 || l.rect[par as u64 as usize].h == 0);
if !in_scroll && is_interactive && !parent_collapsed {
issues.push(AuditIssue { rule: Str::lit("zero_size_interactive"), node: i as u32, detail: rt::text(&[&"interactive node ", &i, &" collapsed to ", &rect.w, &"x", &rect.h]) });
}
}
}
}

/// Checks a laid-out frame for out-of-viewport rects, invalid inner areas, consecutive overlapping
/// siblings and collapsed focusable targets (cheap subset of `audit_frame`).
pub fn lint_layout(d: &Decl, l: &Laid) -> Vec<LayoutIssue> {
let mut raw = Vec::with_capacity(8);
check_layout(d, l, AuditMode::Lint, &mut raw);
let mut issues = Vec::with_capacity(raw.len());
for i in 0..raw.len() as u64 {
issues.push(LayoutIssue { node: raw[i as usize].node, message: raw[i as usize].detail.clone() });
}
issues
}

/// Compares two golden strings line by line; `None` when equal, else the first differing
/// 1-based line number with both lines.
pub fn golden_diff(want: &str, got: &str) -> Option<Str> {
if want == got {
return None;
}
let wl = rt::text::split(want, "\n");
let gl = rt::text::split(got, "\n");
let wn = wl.len() as u64;
let gn = gl.len() as u64;
let min_n = if wn < gn {
wn
} else {
gn
};
let diff_at = {
let mut i: u64 = 0;
loop {
if i >= min_n {
break min_n;
}
if wl[i as usize] != gl[i as usize] {
break i;
}
{
i = i + 1;
continue;
};
}
};
if diff_at >= min_n && wn == gn {
return None;
}
let wline = if diff_at < wn {
wl[diff_at as usize].clone()
} else {
Str::lit("<missing>")
};
let gline = if diff_at < gn {
gl[diff_at as usize].clone()
} else {
Str::lit("<missing>")
};
let mut msg = Str::with_capacity(96);
msg.push_str("line ");
rt::text::push_u64(&mut msg, diff_at + 1);
msg.push_str("\n  want: ");
msg.push_str(&wline);
msg.push_str("\n   got: ");
msg.push_str(&gline);
Some(msg)
}

/// Cell span of a `width == 2` leading cell: `terminal.Grid` packs width in 2 bits (`2` for every
/// cluster of width `>= 2`), so multi-scalar pooled clusters wider than 2 resolve via `g.pool`.
pub(crate) fn wide_span(g: &heme_terminal::Grid, gl: u32) -> u64 {
if heme_terminal::is_pooled_glyph(gl) {
let s = heme_terminal::pool_str(&g.pool, heme_terminal::pooled_glyph_index(gl));
if !s.is_empty() {
let cw = heme_ui_tokens::cluster_width_with(&s, 0, s.len() as u64, g.width_method);
if cw > 2 {
return cw;
}
}
}
2
}

/// One structural, layout, or cell-grid defect reported by [[audit_frame]].
#[derive(Clone, Debug)]
pub struct AuditIssue {
pub rule: Str,
pub node: u32,
pub detail: Str,
}

/// Programmatic frame audit across layout, identity uniqueness, interactive hit targets,
/// overlay bounds, and painted terminal grid cells (zero-alloc on the normal render path;
/// intended for headless tests and `--audit` / `--capture` verification; exhaustive sibling overlap
/// is O(k^2) per container).
pub fn audit_frame(d: &Decl, l: &Laid, g: &heme_terminal::Grid) -> Vec<AuditIssue> {
let mut issues = Vec::with_capacity(8);
let n = if d.len() < l.rect.len() as u64 {
d.len()
} else {
l.rect.len() as u64
};
check_layout(d, l, AuditMode::Full, &mut issues);
// Duplicate non-zero node IDs break hover chains and click targeting; focusable nodes require a key.
let mut seen = rt::Map::<u64, u32>::new();
for i in 0..n {
let bits = d.id[i as usize].bits;
if bits == 0 {
if i < d.focus_flags.len() as u64 && (d.focus_flags[i as usize] & FOCUS_CAN) != 0 {
issues.push(AuditIssue { rule: Str::lit("unkeyed_focusable"), node: i as u32, detail: rt::text(&[&"node ", &i, &" is focusable without an Id"]) });
}
continue;
}
match seen.get_cloned(&bits) {
Some(first) => {
issues.push(AuditIssue { rule: Str::lit("duplicate_id"), node: i as u32, detail: rt::text(&[&"node ", &i, &" duplicates Id bits ", &bits, &" from node ", &first]) });
},
None => {
let _ = seen.insert(bits, i as u32);
},
}
}
// Grid cell integrity: no invalid sentinel width (3), no invisible printable ASCII (fg == bg).
let total = g.cols * g.rows;
let g_len = if (g.next_a.len() as u64) < total {
g.next_a.len() as u64
} else {
total
};
let b_len = if (g.next_b.len() as u64) < g_len {
g.next_b.len() as u64
} else {
g_len
};
let mut grid_warns = 0u64;
let mut rem_cont = 0u64;
for idx in 0..b_len {
if grid_warns >= 8 {
break;
}
let a = g.next_a[idx as usize];
let b = g.next_b[idx as usize];
let w = heme_terminal::unpack_width(a);
let col = if g.cols > 0 {
idx % g.cols
} else {
0
};
let row = if g.cols > 0 {
idx / g.cols
} else {
0
};
if col == 0 {
rem_cont = 0;
}
if w == 3 {
issues.push(AuditIssue { rule: Str::lit("grid_invalid_sentinel"), node: NO_NODE, detail: rt::text(&[&"cell (", &col, &",", &row, &") has invalid width sentinel 3"]) });
grid_warns += 1;
}
if w == 0 {
let bad_cont = rem_cont == 0 || heme_terminal::unpack_glyph(a) != 0;
if bad_cont {
issues.push(AuditIssue { rule: Str::lit("grid_orphan_cont"), node: NO_NODE, detail: rt::text(&[&"cell (", &col, &",", &row, &") is an orphan continuation cell (width 0 without leading wide cell)"]) });
grid_warns += 1;
rem_cont = 0;
} else {
rem_cont -= 1;
}
} else if w == 2 {
let span = wide_span(g, heme_terminal::unpack_glyph(a));
rem_cont = span - 1;
let mut bad_lead = span > g.cols - col || span > b_len - idx;
if !bad_lead {
for k in 1..span {
let ca = g.next_a[(idx + k) as usize];
if heme_terminal::unpack_width(ca) != 0 || heme_terminal::unpack_glyph(ca) != 0 {
bad_lead = true;
break;
}
}
}
if bad_lead {
issues.push(AuditIssue { rule: Str::lit("grid_split_wide"), node: NO_NODE, detail: rt::text(&[&"cell (", &col, &",", &row, &") is a split wide cell (width ", &span, &" missing trailing continuation cell)"]) });
grid_warns += 1;
}
} else {
rem_cont = 0;
}
let cp = heme_terminal::unpack_glyph(a);
if w == 1 && cp >= 0x21 && cp <= 0x7e {
let fg = heme_terminal::unpack_fg_raw(b);
let bg = heme_terminal::unpack_bg_raw(b);
if fg != 0 && fg == bg {
issues.push(AuditIssue { rule: Str::lit("grid_invisible_ascii"), node: NO_NODE, detail: rt::text(&[&"cell (", &col, &",", &row, &") cp=", &cp, &" has fg == bg == ", &fg]) });
grid_warns += 1;
}
}
}
issues
}

/// Checks that runtime focus (when non-empty) points to a currently mounted, enabled node, and
/// that `hover_chain` contains neither `Id.none()` nor duplicate IDs.
pub fn audit_focus<Msg>(rt: &Runtime<Msg>) -> Vec<AuditIssue> {
let mut issues = Vec::with_capacity(2);
let f = rt.focus.current;
if !f.is_none() {
let idx = rt.view.decl.find(f);
if idx == NO_NODE {
issues.push(AuditIssue { rule: Str::lit("focus_orphan"), node: NO_NODE, detail: rt::text(&[&"focus Id ", &f.bits, &" does not exist in current frame Decl"]) });
} else {
let iu = idx as u64;
if (rt.view.decl.focus_flags[iu as usize] & FOCUS_DISABLED) != 0 {
issues.push(AuditIssue { rule: Str::lit("focus_disabled"), node: idx, detail: rt::text(&[&"focus points to disabled node ", &idx]) });
}
}
}
let hn = rt.hover_chain.len() as u64;
for i in 0..hn {
let id = rt.hover_chain[i as usize];
if id.is_none() {
issues.push(AuditIssue { rule: Str::lit("hover_none_id"), node: NO_NODE, detail: rt::text(&[&"hover_chain[", &i, &"] is Id.none()"]) });
break;
}
for j in 0..i {
if rt.hover_chain[j as usize] == id {
issues.push(AuditIssue { rule: Str::lit("hover_duplicate_id"), node: NO_NODE, detail: rt::text(&[&"hover_chain duplicates Id ", &id.bits]) });
break;
}
}
}
issues
}
