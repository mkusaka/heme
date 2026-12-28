//! `pkg/tui/engine/host.blood`.
use crate::*;

/// Provenance of a contiguous `Runtime.rx` byte range: raw wire bytes, a host-synthesized
/// report, or a host-resize boundary that applies pixel/mode geometry at that exact offset.
#[derive(Clone, Copy, Debug)]
pub(crate) enum RxChunkKind {
Raw,
Report,
HostSize(heme_terminal::Winsize),
}

/// Contiguous byte range or host-resize boundary in `Runtime.rx` sharing one provenance
/// (host-synthesized report vs raw wire bytes) so repeated `poll_host` reads before draining
/// never merge or cross boundaries.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RxChunk {
pub end: u64,
pub kind: RxChunkKind,
}

/// Private host-side resize, ground-report, theme-override, and metadata tracking state
/// kept behind `Runtime.host` and accessed only within this file.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HostState {
pub(crate) custom_palette: bool,
pub(crate) seen_ground: bool,
pub(crate) seen_ground_light: bool,
pub(crate) seen_ground_rgb: Option<u32>,
pub(crate) out_progress_visible: bool,
pub(crate) term_rows: u16,
pub(crate) inband_resize: bool,
pub(crate) host_meta_dirty: u8,
}

pub(crate) fn host_state_new(term_rows: u16, host_meta_dirty: u8) -> HostState {
HostState { term_rows, host_meta_dirty, custom_palette: false, seen_ground: false, seen_ground_light: false, seen_ground_rgb: None, out_progress_visible: false, inband_resize: false }
}

pub(crate) fn host_set_custom_palette<Msg>(rt: &mut Runtime<Msg>, custom: bool) {
rt.host.custom_palette = custom;
}

pub(crate) fn host_mark_meta_dirty<Msg>(rt: &mut Runtime<Msg>, bit: u8) {
rt.host.host_meta_dirty = rt.host.host_meta_dirty | bit;
}

/// Resizes the runtime grid and invalidates the encoder for a full redraw. When `resumed` is true
/// (after `SIGTSTP`/`SIGCONT`), calls `Encoder.note_resume()` so the tracked inline cursor resets
/// to row 0 (matching `exit.c`'s inline reservation replay) instead of retaining a stale offset.
pub(crate) fn resize_runtime<Msg>(rt: &mut Runtime<Msg>, cols: u16, rows: u16, rows_clamped: bool, resumed: bool) {
let c = clamp_cols(cols);
let r0 = clamp_rows(rows);
let r = if rt.inline_rows > 0 && r0 > rt.inline_rows {
rt.inline_rows
} else {
r0
};
rt.cols = c;
rt.rows = r;
rt.host.term_rows = r0;
if (rt.mouse_col >= 0 && rt.mouse_col as u16 >= c) || (rt.mouse_row >= 0 && rt.mouse_row as u16 >= r) {
reset_hover(rt);
}
heme_terminal::resize(&mut rt.grid, c as u64, r as u64);
if rt.inline_rows > 0 {
heme_terminal::inline_area(&mut rt.enc, r as u64);
}
rt.enc.rows_clamped = rows_clamped;
if resumed {
rt.enc.note_resume();
} else {
heme_terminal::encoder_forget(&mut rt.enc);
}
rt.dirty = true;
rt.layout_dirty = true;
}

/// Applies an inbound or host-reported resize, mirroring `terminal.Screen`'s `sc_resized`: ignores
/// `0x0` unless `resumed`, deduplicates matching host/in-band resizes, and repaints on resume.
pub(crate) fn apply_resize_event<Msg>(rt: &mut Runtime<Msg>, cols: u32, rows: u32, inband: bool, resumed: bool) {
if cols > 0 && rows > 0 {
let clamped = rows > heme_terminal::MAX_TERM_ROWS;
let cc = clamp_cols(u16_from_u32(cols));
let rr = clamp_rows(u16_from_u32(rows));
if cc != rt.cols || rr != rt.host.term_rows {
resize_runtime(rt, cc, rr, clamped, resumed);
rt.host.inband_resize = inband;
} else if inband && !resumed {
rt.enc.rows_clamped = clamped;
rt.host.inband_resize = true;
} else if resumed || !rt.host.inband_resize {
resize_runtime(rt, cc, rr, clamped, resumed);
if inband {
rt.host.inband_resize = true;
}
}
} else if resumed {
let cur_c = rt.cols;
let cur_r = if rt.host.term_rows > 0 {
rt.host.term_rows
} else {
rt.rows
};
{ let rows_clamped = rt.enc.rows_clamped; resize_runtime(rt, cur_c, cur_r, rows_clamped, true) };
}
}

impl<Msg> Runtime<Msg> {
/// Synchronizes `rt`'s cached cell-pixel geometry and `Modes` state from a host-queried
/// `Winsize` (used on startup, when `WakeChannel.wait_host` drains `SIGWINCH` directly, and for
/// external `Runtime.new` callers).
pub fn note_host_size(&mut self, ws: heme_terminal::Winsize) {
if ws.ws_col > 0 && ws.ws_row > 0 {
let ev = heme_terminal::note_host_resize(&mut self.keys, ws);
{ let form = self.keys.cursor.form; self.modes.hear(ev, form) };
}
}
}

pub(crate) fn note_host_size<Msg>(rt: &mut Runtime<Msg>, ws: heme_terminal::Winsize) {
rt.note_host_size(ws);
}

/// Whether two chunk kinds are data chunks with the same provenance and may merge adjacently.
pub(crate) fn rx_same_data_kind(a: RxChunkKind, b: RxChunkKind) -> bool {
if matches!(a, RxChunkKind::Raw) && matches!(b, RxChunkKind::Raw) {
return true;
}
if matches!(a, RxChunkKind::Report) && matches!(b, RxChunkKind::Report) {
return true;
}
false
}

pub(crate) fn rx_truncate_chunks_past(chunks: &mut Vec<RxChunk>, limit: u64) {
while !chunks.is_empty() && chunks[chunks.len() - 1].end > limit {
chunks.truncate(chunks.len() - 1);
}
}

pub(crate) fn rx_fill_raw_tail(chunks: &mut Vec<RxChunk>, limit: u64, anchor: u64) {
let n = chunks.len() as u64;
if n == 0 && limit > anchor {
chunks.push(RxChunk { end: limit, kind: RxChunkKind::Raw });
} else if n > 0 && chunks[(n - 1) as usize].end < limit {
if matches!(chunks[(n - 1) as usize].kind, RxChunkKind::Raw) {
chunks[(n - 1) as usize] = RxChunk { end: limit, kind: RxChunkKind::Raw };
} else {
chunks.push(RxChunk { end: limit, kind: RxChunkKind::Raw });
}
}
}

pub(crate) fn rx_ends_with_host_size(chunks: &Vec<RxChunk>, len: u64, end: u64, ws: heme_terminal::Winsize) -> bool {
if len == 0 || chunks[(len - 1) as usize].end != end {
return false;
}
if let RxChunkKind::HostSize(prev) = chunks[(len - 1) as usize].kind {
prev == ws
} else {
false
}
}

/// Queues a host resize at the current end of `rt.rx` so undecoded input before it applies in
/// order and later buffered bytes decode with the refreshed pixel/mode geometry.
pub(crate) fn queue_host_size<Msg>(rt: &mut Runtime<Msg>, ws: heme_terminal::Winsize) {
let end = rt.rx.len() as u64;
rx_truncate_chunks_past(&mut rt.rx_chunks, end);
{ let anchor = rt.keys.cursor.at; rx_fill_raw_tail(&mut rt.rx_chunks, end, anchor) };
if rx_ends_with_host_size(&rt.rx_chunks, rt.rx_chunks.len() as u64, end, ws) {
return;
}
rt.rx_chunks.push(RxChunk { end, kind: RxChunkKind::HostSize(ws) });
}

/// Applies `WAIT_RESIZE` / `WAIT_RESUMED` wait bits returned by `WakeChannel.wait_host`, preserving
/// any previously latched `pending_resumed` while keeping ordinary `WAIT_RESIZE` non-resumed.
/// Also refreshes pixel mouse geometry and `Modes` via [[note_host_size]], deferring to the
/// buffered `rt.rx` boundary when undecoded input is pending so queued reports decode in order.
pub(crate) fn apply_wait_resize<Msg>(rt: &mut Runtime<Msg>, ws: heme_terminal::Winsize, ready: i32) {
let res = ((ready & heme_terminal::WAIT_RESUMED) != 0) || rt.pending_resumed;
rt.pending_resumed = false;
if ws.ws_col > 0 && ws.ws_row > 0 {
if rt.rx.len() as u64 > rt.keys.cursor.at || !rt.rx_chunks.is_empty() {
queue_host_size(rt, ws);
} else {
note_host_size(rt, ws);
}
}
apply_resize_event(rt, ws.ws_col as u32, ws.ws_row as u32, false, res);
}

pub(crate) fn host_resize<Msg>(rt: &mut Runtime<Msg>, cols: u16, rows: u16) {
rt.host.inband_resize = false;
let res = rt.pending_resumed;
rt.pending_resumed = false;
resize_runtime(rt, cols, rows, rows as u32 > heme_terminal::MAX_TERM_ROWS, res);
}

pub(crate) fn apply_background<Msg>(rt: &mut Runtime<Msg>, light: bool, rgb: Option<u32>, force_rebuild: bool) {
let new_mode = if light {
heme_ui_tokens::Theme::Light
} else {
heme_ui_tokens::Theme::Dark
};
let was_light = matches!(rt.mode, heme_ui_tokens::Theme::Light);
let target_mode = if rt.host.custom_palette {
rt.mode
} else {
new_mode
};
let rgb_changed = match (rt.ground.rgb, rgb) {
(Some(a), Some(b)) => a != b,
(None, None) => false,
_ => true,
};
let mode_changed = !rt.host.custom_palette && light != was_light;
rt.ground = if let Some(value) = rgb {
rt.ground.heard(value, target_mode, &rt.enc.palette)
} else {
heme_terminal::Ground { follow: true, rgb: None, tones: [0u32; 5], c256: [0u8; 5] }
};
if force_rebuild || mode_changed || rgb_changed {
if mode_changed {
rt.mode = new_mode;
}
if !rt.host.custom_palette {
rt.theme = Theme::from_ground(rt.mode, rt.caps.color, rt.ground);
}
rt.dirty = true;
rt.layout_dirty = true;
}
}

pub(crate) fn host_set_ground_follow<Msg>(rt: &mut Runtime<Msg>, follow: bool) {
if rt.ground.follow == follow {
return;
}
rt.ground = heme_terminal::Ground { follow, rgb: None, tones: [0u32; 5], c256: [0u8; 5] };
if follow && rt.host.seen_ground {
let light = rt.host.seen_ground_light;
let rgb = rt.host.seen_ground_rgb;
apply_background(rt, light, rgb, true);
if matches!(rgb, None) {
{ let ev = heme_terminal::Event::Background { light, rgb }; let form = rt.keys.cursor.form; rt.modes.hear(ev, form) };
}
return;
}
if !rt.host.custom_palette {
rt.theme = Theme::from_ground(rt.mode, rt.caps.color, rt.ground);
}
rt.dirty = true;
rt.layout_dirty = true;
}

pub(crate) fn note_background<Msg>(rt: &mut Runtime<Msg>, light: bool, rgb: Option<u32>) {
rt.host.seen_ground = true;
rt.host.seen_ground_light = light;
rt.host.seen_ground_rgb = rgb;
if rt.ground.follow {
apply_background(rt, light, rgb, false);
}
}

/// Syncs runtime grid, layout, view, theme, and encoder after a capability update, triggering a
/// full `terminal.redraw` whenever visible capabilities or encoder flags changed (matching `sc_apply_caps`).
pub(crate) fn apply_caps<Msg>(rt: &mut Runtime<Msg>, old_color: heme_terminal::ColorDepth, changed: bool) {
let enc_changed = rt.enc.bce != rt.caps.bce || rt.enc.rep != rt.caps.rep || rt.enc.explicit_cursor_pos != rt.caps.explicit_cursor_pos;
rt.enc.bce = rt.caps.bce;
rt.enc.rep = rt.caps.rep;
if !rt.caps.kitty_keyboard {
rt.modes.kitty = 0;
}
if changed || enc_changed {
if rt.caps.color != old_color && !rt.host.custom_palette {
rt.theme = Theme::from_ground(rt.mode, rt.caps.color, rt.ground);
}
rt.grid.glyphs = rt.caps.glyphs;
rt.grid.width_method = rt.caps.width_method;
rt.laid.width_method = rt.caps.width_method;
rt.view.width_method = rt.caps.width_method;
{ let look = heme_terminal::look_from_caps(&rt.caps, rt.mode); heme_terminal::encoder_follow(&mut rt.enc, look) };
heme_terminal::redraw(&mut rt.grid, &mut rt.enc);
rt.dirty = true;
rt.layout_dirty = true;
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FlushAction {
Grow(u16),
Write { start: u64, total: u64 },
Shrink(u16),
Done,
}

pub(crate) fn flush_next<Msg>(rt: &Runtime<Msg>, inline_cap: u16, prev_inline: u16) -> FlushAction {
if rt.out_flushed && rt.pending_inline_rows == 0 {
return FlushAction::Done;
}
let total = rt.out.len() as u64;
let start = if rt.out_flushed {
total
} else if rt.out_written_from > total {
total
} else {
rt.out_written_from
};
if total > start {
if rt.inline_rows > 0 && inline_cap > 0 && rt.out_inline_rows > 0 {
let cur_rows = rt.out_inline_rows.min(inline_cap);
if cur_rows > prev_inline {
return FlushAction::Grow(cur_rows);
}
}
return FlushAction::Write { start, total };
}
let shrink_rows = if rt.inline_rows > 0 && inline_cap > 0 && rt.pending_inline_rows > 0 {
rt.pending_inline_rows.min(inline_cap)
} else {
0
};
if shrink_rows > 0 && shrink_rows < prev_inline {
return FlushAction::Shrink(shrink_rows);
}
FlushAction::Done
}

pub(crate) fn flush_mark_written<Msg>(rt: &mut Runtime<Msg>, total: u64, wrote_frame: bool) {
rt.out_written_from = total;
if wrote_frame && rt.out_inline_rows > 0 {
rt.pending_inline_rows = rt.out_inline_rows;
}
if rt.out_has_progress {
rt.host_progress_active = rt.host.out_progress_visible;
rt.out_has_progress = false;
}
if rt.out_meta_mask != 0 {
rt.host.host_meta_dirty = rt.host.host_meta_dirty & (0xff ^ rt.out_meta_mask);
rt.out_meta_mask = 0;
}
}

pub(crate) fn clear_flush_state<Msg>(rt: &mut Runtime<Msg>) {
rt.pending_inline_rows = 0;
rt.out_inline_rows = 0;
rt.out_written_from = 0;
rt.out_cursor_end = 0;
rt.out_has_progress = false;
rt.out_meta_mask = 0;
rt.out_flushed = true;
}

impl<Msg> Runtime<Msg> {
/// Applies pending terminal modes and cursor shape, then writes the last unflushed encoded frame
/// to the host. Idempotent across repeated calls without a new encode (leaving `rt.out` intact for
/// inspection), and preserves the consumed cursor-shape prefix offset across partial-flush retries.
/// Partial-flush retries must target the same `Host`; create a fresh `Runtime` for a replacement
/// `Host` (`resize` retains the prior inline cursor offset and per-host mode/meta tracking;
/// `run` clears pending flush state before closing its host).
pub fn flush(&mut self, h: &mut heme_terminal::Host) -> bool {
if !h.apply(&mut self.modes) {
return false;
}
if self.host_cursor_dirty {
if !h.set_cursor_shape(self.cursor_shape) {
return false;
}
self.host_cursor_dirty = false;
self.meta_dirty = self.meta_dirty & (0xff ^ META_CURSOR);
if self.out_cursor_end > self.out_written_from {
self.out_written_from = self.out_cursor_end;
}
self.out_cursor_end = 0;
} else {
self.out_cursor_end = 0;
}
if !self.out_flushed || self.pending_inline_rows > 0 {
let inline_cap: u16 = h.options().inline;
if let FlushAction::Grow(rows) = flush_next(self, inline_cap, h.inline_rows()) {
if !h.set_inline_rows(rows) {
return false;
}
}
match flush_next(self, inline_cap, h.inline_rows()) {
FlushAction::Write { start, total } => {
let buf = &self.out[..];
if !h.write(&buf[start as usize..total as usize]) {
return false;
}
flush_mark_written(self, total, true);
},
FlushAction::Shrink(..) | FlushAction::Done => {
{ let total = self.out.len() as u64; flush_mark_written(self, total, false) };
},
FlushAction::Grow(..) => return false,
}
if let FlushAction::Shrink(rows) = flush_next(self, inline_cap, h.inline_rows()) {
if !h.set_inline_rows(rows) {
return false;
}
}
clear_flush_state(self);
}
if self.host.host_meta_dirty != 0 {
let mut mb = Bytes::with_capacity(64);
if (self.host.host_meta_dirty & META_TITLE) != 0 {
heme_terminal::write_title(&mut mb, &self.title);
}
if (self.host.host_meta_dirty & META_PROGRESS) != 0 {
heme_terminal::write_progress(&mut mb, self.progress);
}
if !mb.is_empty() && !h.write(&mb) {
return false;
}
if (self.host.host_meta_dirty & META_PROGRESS) != 0 {
self.host_progress_active = !matches!(self.progress, heme_terminal::ProgressState::Hidden);
}
self.meta_dirty = self.meta_dirty & (0xff ^ self.host.host_meta_dirty);
self.host.host_meta_dirty = 0;
}
true
}
}

pub(crate) fn encode_frame<Msg>(rt: &mut Runtime<Msg>) -> u64 {
rt.out.clear();
rt.out_inline_rows = 0;
rt.out_cursor_end = 0;
rt.out_written_from = 0;
rt.out_has_progress = false;
rt.out_meta_mask = 0;
if rt.meta_dirty != 0 {
if (rt.meta_dirty & META_CURSOR) != 0 {
{ let shape = rt.cursor_shape; heme_terminal::write_cursor_shape(&mut rt.out, shape) };
rt.out_cursor_end = rt.out.len() as u64;
}
if (rt.meta_dirty & META_TITLE) != 0 {
heme_terminal::write_title(&mut rt.out, &rt.title);
rt.out_meta_mask = rt.out_meta_mask | META_TITLE;
}
if (rt.meta_dirty & META_PROGRESS) != 0 {
{ let state = rt.progress; heme_terminal::write_progress(&mut rt.out, state) };
rt.out_has_progress = true;
rt.host.out_progress_visible = !matches!(rt.progress, heme_terminal::ProgressState::Hidden);
rt.out_meta_mask = rt.out_meta_mask | META_PROGRESS;
}
rt.meta_dirty = 0;
}
let had_area = if rt.inline_rows > 0 && rt.enc.inline && rt.enc.area > 0 {
rt.enc.area.min(65535) as u16
} else {
0
};
let _ = heme_terminal::diff(&mut rt.grid, &mut rt.enc, &mut rt.out);
rt.out_inline_rows = had_area;
rt.frame_count = rt.frame_count + 1;
let n = rt.out.len() as u64;
rt.out_flushed = n == 0 && rt.pending_inline_rows == 0;
n
}

pub(crate) fn clear_host_progress<Msg>(rt: &mut Runtime<Msg>, h: &mut heme_terminal::Host) {
if rt.host_progress_active {
if h.is_tty() {
let mut clear = Bytes::with_capacity(16);
heme_terminal::write_progress(&mut clear, heme_terminal::ProgressState::Hidden);
let _ = h.write(&clear);
}
rt.host_progress_active = false;
rt.progress = heme_terminal::ProgressState::Hidden;
rt.meta_dirty = rt.meta_dirty & (0xff ^ META_PROGRESS);
rt.host.host_meta_dirty = rt.host.host_meta_dirty & (0xff ^ META_PROGRESS);
rt.out_meta_mask = rt.out_meta_mask & (0xff ^ META_PROGRESS);
}
}

/// Compacts already-decoded bytes out of `rt.rx`. Callers should read any `Event.Paste` /
/// `Event.Unknown` spans out of `rt.rx` before the next `step_bytes` or `compact_rx` call.
pub(crate) fn compact_rx_impl<Msg>(rt: &mut Runtime<Msg>) {
let before = rt.rx.len() as u64;
heme_terminal::compact_input(&mut rt.keys, &mut rt.rx);
let n = rt.rx_chunks.len() as u64;
if n == 0 {
return;
}
let after = rt.rx.len() as u64;
let dropped = before.saturating_sub(after);
let mut w = 0u64;
for i in 0..n {
let ch = rt.rx_chunks[i as usize];
if let RxChunkKind::HostSize(ws) = ch.kind {
if ch.end <= dropped {
note_host_size(rt, ws);
continue;
}
let ne = (ch.end - dropped).min(after);
let dup: bool = rx_ends_with_host_size(&rt.rx_chunks, w, ne, ws);
if !dup {
rt.rx_chunks[w as usize] = RxChunk { end: ne, kind: ch.kind };
w = w + 1;
}
continue;
}
if ch.end > dropped {
let ne = (ch.end - dropped).min(after);
if ne > 0 {
if w > 0 && rx_same_data_kind(rt.rx_chunks[(w - 1) as usize].kind, ch.kind) {
rt.rx_chunks[(w - 1) as usize] = RxChunk { end: ne, kind: ch.kind };
} else {
rt.rx_chunks[w as usize] = RxChunk { end: ne, kind: ch.kind };
w = w + 1;
}
}
}
}
rt.rx_chunks.truncate(w as usize);
}

impl<Msg> Runtime<Msg> {
pub fn compact_rx(&mut self) {
compact_rx_impl(self);
}
}

/// Records that `rt.rx[prev_len..new_len]` came from a host-synthesized report (`is_report`) or
/// raw wire bytes (`!is_report`). Stays empty (zero-alloc) when only raw bytes are pending.
pub(crate) fn note_rx_bytes<Msg>(rt: &mut Runtime<Msg>, prev_len: u64, new_len: u64, is_report: bool) {
if new_len <= prev_len {
return;
}
rx_truncate_chunks_past(&mut rt.rx_chunks, prev_len);
let kind: RxChunkKind = if is_report {
RxChunkKind::Report
} else {
RxChunkKind::Raw
};
if rt.rx_chunks.is_empty() && !is_report {
return;
}
{ let anchor = rt.keys.observed; rx_fill_raw_tail(&mut rt.rx_chunks, prev_len, anchor) };
let m = rt.rx_chunks.len() as u64;
if m > 0 && rx_same_data_kind(rt.rx_chunks[(m - 1) as usize].kind, kind) {
rt.rx_chunks[(m - 1) as usize] = RxChunk { end: new_len, kind };
} else {
rt.rx_chunks.push(RxChunk { end: new_len, kind });
}
}

pub(crate) fn record_decoded<Msg>(rt: &mut Runtime<Msg>, ev: heme_terminal::Event, out: &mut Vec<heme_terminal::Event>) {
if rt.keys.cursor.resumed {
rt.keys.cursor.resumed = false;
rt.pending_resumed = true;
}
out.push(ev);
}

pub(crate) fn drain_events<Msg>(rt: &mut Runtime<Msg>, now_ns: u64, out: &mut Vec<heme_terminal::Event>) {
let cn = rt.rx_chunks.len() as u64;
if cn == 0 {
loop {
let ev = heme_terminal::decode(&mut rt.keys, &rt.rx, now_ns);
if matches!(ev, heme_terminal::Event::None) {
break;
}
record_decoded(rt, ev, out);
}
return;
}
let total = rt.rx.len() as u64;
let mut covered = 0u64;
let mut decoded = false;
for ci in 0..cn {
let ch = rt.rx_chunks[ci as usize];
if let RxChunkKind::HostSize(ws) = ch.kind {
note_host_size(rt, ws);
continue;
}
let limit = ch.end.min(total);
if limit <= covered {
continue;
}
covered = limit;
decoded = true;
let is_report: bool = matches!(ch.kind, RxChunkKind::Report);
loop {
let ev = if is_report {
heme_terminal::decode_host_report(&mut rt.keys, &(&rt.rx)[..limit as usize], now_ns)
} else {
heme_terminal::decode(&mut rt.keys, &(&rt.rx)[..limit as usize], now_ns)
};
if matches!(ev, heme_terminal::Event::None) {
break;
}
record_decoded(rt, ev, out);
}
}
rt.rx_chunks.clear();
if !decoded || covered < total {
loop {
let ev = heme_terminal::decode(&mut rt.keys, &rt.rx, now_ns);
if matches!(ev, heme_terminal::Event::None) {
break;
}
record_decoded(rt, ev, out);
}
}
}

impl<Msg> Runtime<Msg> {
/// Like `step_bytes`, tagging `bytes` as a host-synthesized report (`terminal.decode_host_report`)
/// when `is_report` is true (for example `host.last_read_was_report()`).
pub fn step_host_bytes(&mut self, bytes: &[u8], is_report: bool, now_ns: u64, out: &mut Vec<heme_terminal::Event>) {
compact_rx_impl(self);
if !bytes.is_empty() {
let prev_len = self.rx.len() as u64;
rt::push_bytes(&mut self.rx, bytes);
{ let new_len = self.rx.len() as u64; note_rx_bytes(self, prev_len, new_len, is_report) };
}
drain_events(self, now_ns, out);
}
}

impl<Msg> Runtime<Msg> {
/// Appends raw terminal `bytes` and decodes every complete event into `out`.
/// Compacts previously consumed bytes *before* appending so returned `Paste` spans remain valid
/// inside `rt.rx` until the next `step_bytes` or `compact_rx` call.
pub fn step_bytes(&mut self, bytes: &[u8], now_ns: u64, out: &mut Vec<heme_terminal::Event>) {
self.step_host_bytes(bytes, false, now_ns, out);
}
}

/// Resolves the inline row limit (default 12, clamped to `MAX_TERM_ROWS`) shared by `open_host` and `Runtime.new`.
pub(crate) fn resolve_inline_rows(cfg: &RunConfig) -> u16 {
if cfg.alt_screen {
return 0;
}
let want = if cfg.inline_rows > 0 {
cfg.inline_rows
} else {
12
};
clamp_rows(want)
}

/// Opens the terminal host described by `config`.
pub fn open_host(config: &RunConfig) -> heme_terminal::Host {
let inline = resolve_inline_rows(config);
heme_terminal::Host::open_options(heme_terminal::HostOptions { mouse: config.mouse && config.alt_screen, kitty: config.kitty, probes: config.probes, inline })
}

pub(crate) fn left_ns(deadline: u64, now: u64) -> i64 {
if deadline == 0 {
return -1;
}
if deadline <= now {
return 0;
}
let diff = deadline - now;
let max_i = 9223372036854775807u64;
if diff > max_i {
max_i as i64
} else {
diff as i64
}
}

impl<Msg> Runtime<Msg> {
/// Waits for input, resize, wake or timeout on `h`, updating size and input buffers.
/// Callers should pass `scratch.len >= 32` (the inline resize-report size); shorter buffers fall
/// back to a local 64-byte stack buffer so `Host.read` never tears down the TTY or defers resizes.
pub fn poll_host(&mut self, h: &mut heme_terminal::Host, wch: &heme_terminal::WakeChannel, deadline: u64, scratch: &mut [u8]) -> i32 {
h.sync_input_deadline(self.keys.deadline);
loop {
let left = left_ns(deadline, h.now());
let ready = wch.wait_host(h, -1, left);
if ready == -libc::EINTR {
continue;
}
if ready < 0 {
return ready;
}
let mut out_ready = ready;
if (ready & (heme_terminal::WAIT_RESIZE | heme_terminal::WAIT_RESUMED)) != 0 {
apply_wait_resize(self, h.size(), ready);
}
if (ready & heme_terminal::WAIT_INPUT) != 0 {
let now = h.now();
let dl = if now == 0 {
1u64
} else {
now
};
let n = if scratch.len() as u64 >= heme_terminal::HOST_MIN_READ_BUF {
let got = h.read(dl, scratch);
if got > 0 {
let is_rep = h.last_read_was_report();
let prev_len = self.rx.len() as u64;
rt::push_bytes(&mut self.rx, &scratch[..got as u64 as usize]);
{ let new_len = self.rx.len() as u64; note_rx_bytes(self, prev_len, new_len, is_rep) };
}
got
} else {
let mut fb: [u8; 64] = [0u8; 64];
let got = h.read(dl, &mut fb);
if got > 0 {
let is_rep = h.last_read_was_report();
let prev_len = self.rx.len() as u64;
rt::push_bytes(&mut self.rx, &fb[..got as u64 as usize]);
{ let new_len = self.rx.len() as u64; note_rx_bytes(self, prev_len, new_len, is_rep) };
}
got
};
if n < 0 {
return -1;
}
if n > 0 {
out_ready = out_ready | heme_terminal::WAIT_INPUT;
}
}
return out_ready;
}
}
}

pub(crate) fn add_ns(now: u64, delta_ms: u64) -> u64 {
if delta_ms == 0 {
return 0;
}
if delta_ms > 18446744073709 {
return 0xffff_ffff_ffff_ffff;
}
let add = delta_ms * 1_000_000;
if now > 0xffff_ffff_ffff_ffff - add {
0xffff_ffff_ffff_ffff
} else {
now + add
}
}

pub(crate) fn min_deadline(a: u64, b: u64) -> u64 {
if a == 0 {
b
} else if b == 0 {
a
} else if a < b {
a
} else {
b
}
}

/// Whether a pending decoder `deadline` is due to flush after `poll_host` returned `ready`
/// (either on timeout `ready == 0` or on a non-input wake/resize once `now >= deadline`).
#[inline]
pub(crate) fn deadline_due(ready: i32, deadline: u64, now: u64) -> bool {
deadline != 0 && (ready == 0 || now >= deadline)
}
