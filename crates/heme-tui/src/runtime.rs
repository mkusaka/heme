//! `pkg/tui/runtime.blood`.
use crate::*;

/// What an application update asks the runtime to do after handling a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
None,
Redraw,
Quit,
}
rt::shown_piece!(Action);
impl std::fmt::Display for Action {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Action::None => f.write_str("Action.None"),
Action::Redraw => f.write_str("Action.Redraw"),
Action::Quit => f.write_str("Action.Quit"),
}
}
}

/// Entry options for a `Runtime` and its `terminal.Host`.
#[derive(Clone, Debug)]
pub struct RunConfig {
pub alt_screen: bool,
pub inline_rows: u16,
/// Enables mouse tracking (disabled automatically in inline mode, when `alt_screen: false`).
pub mouse: bool,
pub kitty: bool,
pub probes: bool,
pub tick_ms: u64,
pub title: Str,
pub init_cap: u64,
}

/// Retained TUI runtime: one `View`, layout, focus, terminal grid, encoder, input stream and
/// host output buffers, all reused across frames.
#[derive(Clone, Debug)]
pub struct Runtime<Msg> {
pub view: View<Msg>,
pub laid: Laid,
pub focus: FocusState,
pub grid: heme_terminal::Grid,
pub enc: heme_terminal::Encoder,
pub keys: heme_terminal::InputStream,
pub modes: heme_terminal::Modes,
pub out: Bytes,
pub rx: Bytes,
pub caps: heme_terminal::Caps,
pub mode: heme_ui_tokens::Theme,
pub theme: Theme,
pub cols: u16,
pub rows: u16,
pub inline_rows: u16,
pub(crate) out_inline_rows: u16,
pub dirty: bool,
pub layout_dirty: bool,
pub focused_win: bool,
pub title: Str,
pub progress: heme_terminal::ProgressState,
pub cursor_shape: heme_terminal::CursorShape,
pub meta_dirty: u8,
pub frame_count: u64,
pub hover_chain: Vec<Id>,
pub prev_hover_chain: Vec<Id>,
pub last_hover_msg_id: Id,
pub mouse_col: i16,
pub mouse_row: i16,
pub host_cursor_dirty: bool,
pub out_cursor_end: u64,
pub ground: heme_terminal::Ground,
pub(crate) out_has_progress: bool,
pub(crate) host_progress_active: bool,
pub(crate) rx_chunks: Vec<RxChunk>,
pub(crate) pending_resumed: bool,
pub(crate) out_meta_mask: u8,
pub(crate) out_flushed: bool,
pub(crate) out_written_from: u64,
/// Inline height (rows) of the most recently written frame awaiting `Host.set_inline_rows` shrink.
/// Kept independent of `out_inline_rows` / `out_written_from` so later un-flushed re-encodes
/// (e.g. title/cursor metadata followed by an unchanged render) cannot erase a pending shrink.
pub(crate) pending_inline_rows: u16,
pub(crate) last_hover_owner_id: u64,
pub(crate) host: HostState,
pub(crate) canvas: CanvasScratch,
}

pub(crate) fn max_term_cols() -> u16 {
heme_terminal::MAX_TERM_COLS as u16
}

pub(crate) fn max_term_rows() -> u16 {
heme_terminal::MAX_TERM_ROWS as u16
}

pub(crate) fn clamp_cols(cols: u16) -> u16 {
let max_c = max_term_cols();
if cols == 0 {
1
} else if cols > max_c {
max_c
} else {
cols
}
}

pub(crate) fn clamp_rows(rows: u16) -> u16 {
let max_r = max_term_rows();
if rows == 0 {
1
} else if rows > max_r {
max_r
} else {
rows
}
}

pub(crate) fn u16_from_u32(v: u32) -> u16 {
if v > 65535 {
65535
} else {
v as u16
}
}

pub(crate) const META_TITLE: u8 = 1;

pub(crate) const META_PROGRESS: u8 = 2;

pub(crate) const META_CURSOR: u8 = 4;

/// Cap on eager `Runtime.out` preallocation (256 KiB); larger worst-case frames grow on demand.
pub(crate) const INIT_OUT_CAP: u64 = 262_144;

impl<Msg> Runtime<Msg> {
/// Creates a runtime for a terminal with `caps`, clamped to terminal bounds.
pub fn new(cols: u16, rows: u16, mode: heme_ui_tokens::Theme, caps: &heme_terminal::Caps, config: &RunConfig) -> Runtime<Msg> {
let c = clamp_cols(cols);
let r0 = clamp_rows(rows);
let inline = !config.alt_screen;
let inline_limit = resolve_inline_rows(config);
let r = if inline && r0 > inline_limit {
inline_limit
} else {
r0
};
let theme = Theme::from(mode, caps.color);
let mut enc = heme_terminal::new_encoder(false);
heme_terminal::encoder_follow(&mut enc, heme_terminal::look_from_caps(caps, mode));
if caps.rep {
enc.rep = true;
}
if inline {
heme_terminal::encoder_inline(&mut enc);
}
enc.rows_clamped = rows as u32 > heme_terminal::MAX_TERM_ROWS;
let mut g = heme_terminal::new_grid(c as u64, r as u64);
g.glyphs = caps.glyphs;
g.width_method = caps.width_method;
let out_cap = heme_terminal::frame_capacity(c as u64, r as u64).min(INIT_OUT_CAP);
let modes = heme_terminal::Modes { mouse: config.mouse && config.alt_screen, kitty: if config.kitty && caps.kitty_keyboard {
if inline {
7
} else {
31
}
} else {
0
}, want: 0, on: 0, preexisting: 0, tried: 0, pixels_ok: false };
let has_title = !config.title.is_empty();
let mut view = View::<Msg>::new(config.init_cap, c, r, &theme);
view.width_method = caps.width_method;
let mut laid = Laid::new(config.init_cap);
laid.width_method = caps.width_method;
Runtime::<Msg> { view, laid, focus: FocusState::new(), grid: g, enc, keys: heme_terminal::input_stream(), modes, out: Bytes::with_capacity(out_cap as usize), rx: Bytes::with_capacity(512), caps: caps.clone(), mode, theme, cols: c, rows: r, inline_rows: inline_limit, dirty: true, focused_win: true, title: config.title.clone(), progress: heme_terminal::ProgressState::Hidden, cursor_shape: heme_terminal::CursorShape::Default, meta_dirty: if has_title {
META_TITLE
} else {
0
}, frame_count: 0, hover_chain: Vec::with_capacity(16), prev_hover_chain: Vec::with_capacity(16), last_hover_msg_id: Id::none(), mouse_col: -1, mouse_row: -1, host: host_state_new(r0, if has_title {
META_TITLE
} else {
0
}), canvas: canvas_scratch_new(), out_inline_rows: 0, layout_dirty: true, host_cursor_dirty: false, out_cursor_end: 0, ground: heme_terminal::Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] }, out_has_progress: false, host_progress_active: false, rx_chunks: Vec::new(), pending_resumed: false, out_meta_mask: 0, out_flushed: true, out_written_from: 0, pending_inline_rows: 0, last_hover_owner_id: 0 }
}
}

impl<Msg> Runtime<Msg> {
/// Resizes the runtime grid and invalidates the encoder for a full redraw.
pub fn resize(&mut self, cols: u16, rows: u16) {
host_resize(self, cols, rows);
}
}

impl<Msg> Runtime<Msg> {
/// Switches the semantic color mode and rebuilds the theme and encoder look.
pub fn set_mode(&mut self, mode: heme_ui_tokens::Theme) {
host_set_custom_palette(self, false);
self.mode = mode;
if self.ground.follow && let Some(value) = self.ground.rgb {
self.ground = self.ground.heard(value, mode, &self.enc.palette);
}
self.theme = Theme::from_ground(mode, self.caps.color, self.ground);
{ let look = heme_terminal::look_from_caps(&self.caps, mode); heme_terminal::encoder_follow(&mut self.enc, look) };
self.dirty = true;
self.layout_dirty = true;
}
}

impl<Msg> Runtime<Msg> {
/// Enables or disables tracking terminal background reports (`Event.Background`).
/// Enabling immediately applies the last reported background, if any, without losing it on disable.
pub fn set_ground_follow(&mut self, follow: bool) {
host_set_ground_follow(self, follow);
}
}

impl<Msg> Runtime<Msg> {
/// Replaces the active semantic theme and marks the runtime dirty for redraw.
pub fn set_theme(&mut self, theme: &Theme) {
host_set_custom_palette(self, true);
self.theme = theme.clone();
self.mode = theme.mode;
self.dirty = true;
self.layout_dirty = true;
}
}

impl<Msg> Runtime<Msg> {
/// Returns a clone of the active semantic theme (zero heap allocations).
pub fn theme(&self) -> Theme {
self.theme.clone()
}
}

impl<Msg> Runtime<Msg> {
/// Deepest named node currently hovered, or `Id.none()`.
pub fn hovered_id(&self) -> Id {
self.focus.hovered
}
}

impl<Msg> Runtime<Msg> {
/// Whether `id` (or any of its descendants) is currently hovered.
pub fn hovered_contains(&self, id: Id) -> bool {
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

impl<Msg> Runtime<Msg> {
/// Runs overlay-aware hit testing against the current laid-out frame at cell `(col, row)`.
pub fn hit_node_at(&self, col: u16, row: u16) -> Option<Hit> {
hit_test(&self.view.decl, &self.laid, col, row)
}
}

impl<Msg> Runtime<Msg> {
/// Whether `id` equals the hit node at `(col, row)` or an ancestor up to the enclosing overlay.
pub fn hit_chain_contains(&self, col: u16, row: u16, id: Id) -> bool {
if id.is_none() {
return false;
}
match hit_test(&self.view.decl, &self.laid, col, row) {
None => false,
Some(h) => {
let n = self.view.decl.len();
let mut cur = h.node;
let mut guard = 0u64;
while cur != NO_NODE && (cur as u64) < n && guard < MAX_TREE_DEPTH {
let ci = cur as u64;
if self.view.decl.id[ci as usize] == id {
return true;
}
if matches!(self.view.decl.kind[ci as usize], NodeKind::Overlay) {
break;
}
cur = self.view.decl.parent[ci as usize];
guard = guard + 1;
}
false
},
}
}
}

impl<Msg> Runtime<Msg> {
/// Clears hover state, resets pointer coordinates to `-1`, and marks dirty if anything was hovered.
pub fn clear_hover(&mut self) {
reset_hover(self);
}
}

impl<Msg> Runtime<Msg> {
/// Returns the laid-out outer rectangle of the node matching `id`, if present.
pub fn node_rect(&self, id: Id) -> Option<heme_ui_tokens::Area> {
let node = self.view.decl.find(id);
if node != NO_NODE && (node as u64) < self.laid.rect.len() as u64 {
Some(self.laid.rect[node as u64 as usize])
} else {
None
}
}
}

impl<Msg> Runtime<Msg> {
/// Returns the laid-out inner rectangle of the node matching `id`, if present.
pub fn node_inner_rect(&self, id: Id) -> Option<heme_ui_tokens::Area> {
let node = self.view.decl.find(id);
if node != NO_NODE && (node as u64) < self.laid.inner.len() as u64 {
Some(self.laid.inner[node as u64 as usize])
} else {
None
}
}
}

impl<Msg> Runtime<Msg> {
/// Returns the laid-out outer rectangle of node index `node`, if in bounds.
pub fn node_rect_at(&self, node: u32) -> Option<heme_ui_tokens::Area> {
let i = node as u64;
if i < self.view.decl.len() && i < self.laid.rect.len() as u64 {
Some(self.laid.rect[i as usize])
} else {
None
}
}
}

impl<Msg> Runtime<Msg> {
/// Returns the node index matching `id` in the current frame, or `None` if absent.
pub fn find_node(&self, id: Id) -> Option<u32> {
let node = self.view.decl.find(id);
if node != NO_NODE && (node as u64) < self.view.decl.len() {
Some(node)
} else {
None
}
}
}

impl<Msg> Runtime<Msg> {
/// Number of declared nodes in the current frame.
pub fn node_count(&self) -> u64 {
self.view.decl.len()
}
}

impl<Msg> Runtime<Msg> {
/// Returns the `Id` of node index `node`, or `Id.none()` if out of bounds.
pub fn node_id(&self, node: u32) -> Id {
let i = node as u64;
if i < self.view.decl.id.len() as u64 {
self.view.decl.id[i as usize]
} else {
Id::none()
}
}
}

impl<Msg> Runtime<Msg> {
/// Returns the `NodeKind` of node index `node`, or `None` if out of bounds.
pub fn node_kind(&self, node: u32) -> Option<NodeKind> {
let i = node as u64;
if i < self.view.decl.kind.len() as u64 {
Some(self.view.decl.kind[i as usize])
} else {
None
}
}
}

impl<Msg> Runtime<Msg> {
/// Returns the parent node index of `node`, or `None` if out of bounds or root.
pub fn node_parent(&self, node: u32) -> Option<u32> {
let i = node as u64;
if i < self.view.decl.parent.len() as u64 {
let p = self.view.decl.parent[i as usize];
if p != NO_NODE {
Some(p)
} else {
None
}
} else {
None
}
}
}

impl<Msg> Runtime<Msg> {
/// Returns the click message index attached to `node`, if in bounds and valid.
pub fn node_click_msg(&self, node: u32) -> Option<u32> {
let i = node as u64;
if i < self.view.decl.msg_idx.len() as u64 {
let mi = self.view.decl.msg_idx[i as usize];
if mi >= 0 && (mi as u64) < self.view.msgs.len() as u64 {
return Some(mi as u32);
}
}
None
}
}

impl<Msg> Runtime<Msg> {
/// Whether node index `node` has a hover message index attached.
pub fn node_has_hover_msg(&self, node: u32) -> bool {
let i = node as u64;
i < self.view.decl.hover_msg_idx.len() as u64 && self.view.decl.hover_msg_idx[i as usize] >= 0 && (self.view.decl.hover_msg_idx[i as usize] as u64) < self.view.msgs.len() as u64
}
}

impl<Msg> Runtime<Msg> {
/// Drops the current keyboard focus, clears its retained `FOCUS_ACTIVE` flag, and clears
/// `view.focused` without marking the runtime dirty. If a later render has any focusable node,
/// layout-focus sync auto-focuses the first one in scope.
pub fn clear_focus(&mut self) {
let old = self.focus.current;
self.focus.current = Id::none();
self.view.focused = Id::none();
if !old.is_none() {
patch_focus_flags(&mut self.view.decl, old, Id::none());
}
}
}

impl<Msg> Runtime<Msg> {
/// Returns a clone of the message at `ix`, or `None` if out of bounds.
pub fn msg_at(&self, ix: u32) -> Option<Msg>
where Msg: Clone {
self.view.msgs.get(ix as u64 as usize).cloned()
}
}

impl<Msg> Runtime<Msg> {
/// Sets the OSC 2 window title (written once on the next encoded frame, and retained for `flush`
/// even if a later unchanged encode replaces `rt.out` before flushing).
pub fn set_title(&mut self, title: &str) {
self.title = rt::owned(&title);
self.meta_dirty = self.meta_dirty | META_TITLE;
host_mark_meta_dirty(self, META_TITLE);
self.out_meta_mask = self.out_meta_mask & (0xff ^ META_TITLE);
self.dirty = true;
self.layout_dirty = true;
}
}

impl<Msg> Runtime<Msg> {
/// Sets the OSC 9;4 progress state (written once on the next encoded frame, and retained for
/// `flush` even if a later unchanged encode replaces `rt.out` before flushing).
pub fn set_progress(&mut self, p: heme_terminal::ProgressState) {
self.progress = p;
self.meta_dirty = self.meta_dirty | META_PROGRESS;
host_mark_meta_dirty(self, META_PROGRESS);
self.out_meta_mask = self.out_meta_mask & (0xff ^ META_PROGRESS);
self.dirty = true;
self.layout_dirty = true;
}
}

impl<Msg> Runtime<Msg> {
/// Sets the DECSCUSR cursor shape (written once on the next encoded frame).
pub fn set_cursor_shape(&mut self, s: heme_terminal::CursorShape) {
self.cursor_shape = s;
self.meta_dirty = self.meta_dirty | META_CURSOR;
self.host_cursor_dirty = true;
self.dirty = true;
self.layout_dirty = true;
}
}

impl<Msg> Runtime<Msg> {
/// Marks the runtime dirty so the next loop iteration renders.
pub fn mark_dirty(&mut self) {
self.dirty = true;
self.layout_dirty = true;
}
}

impl<Msg> Runtime<Msg> {
/// Whether the runtime needs another frame.
pub fn is_dirty(&self) -> bool {
self.dirty
}
}

impl<Msg> Runtime<Msg> {
/// Byte length of the last encoded frame or metadata write.
pub fn last_len(&self) -> u64 {
self.out.len() as u64
}
}

impl<Msg> Runtime<Msg> {
/// One row of the current painted grid as text, skipping continuation cells and trimming trailing
/// ASCII spaces.
pub fn capture_row(&self, row: u64) -> Str {
if row >= self.grid.rows || self.grid.cols == 0 {
return Str::new();
}
let cols = self.grid.cols;
let mut out = Bytes::with_capacity((cols + 1) as usize);
let base = row * cols;
for c in 0..cols {
let a = self.grid.next_a[(base + c) as usize];
if heme_terminal::unpack_width(a) != 0 {
let gl = heme_terminal::unpack_glyph(a);
if heme_terminal::is_pooled_glyph(gl) {
rt::push_bytes(&mut out, heme_terminal::cell_text(&self.grid, c, row).as_bytes());
} else {
let _ = rt::bytes::bytes_::push_scalar(&mut out, gl);
}
}
}
let mut n = out.len() as u64;
while n > 0 && out[(n - 1) as usize] == 32 {
n -= 1;
}
if n == 0 {
return Str::new();
}
out.truncate(n as usize);
rt::bytes::bytes_::into_str_lossy(out)
}
}

impl<Msg> Runtime<Msg> {
/// Every row of the current painted grid joined by newlines.
pub fn capture_text(&self) -> Str {
let rows = self.grid.rows;
let mut out = Str::with_capacity((rows * (self.grid.cols + 1)) as usize);
for r in 0..rows {
if r > 0 {
out.push_str("\n");
}
out.push_str(&self.capture_row(r));
}
out
}
}
